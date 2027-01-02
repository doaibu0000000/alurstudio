//! Pure-Win32 WASAPI Loopback (System/Desktop Audio) + optional Microphone capture and real-time
//! `44100 Hz` stereo `s16le` PCM mixer for AlurStudio's built-in Screen Recorder.
//!
//! Matches CapCut Desktop `10.2.0.4372` (`cccreator.dll` `TEWindowsAudioRecord.cpp`,
//! `TEAudioCaptureReaderUnit.cpp`, `TEAudioDeviceImpl.cpp`, `videoeditor.dll`
//! `video_record_manager.cpp` `screen_audio_track_` + `screen_audio_clip_` + `SetMicrophoneClip`):
//! - Always captures Windows System Audio from the default playback endpoint (`eRender`,
//!   `AUDCLNT_STREAMFLAGS_LOOPBACK`) even when no microphone is connected or microphone is muted.
//! - Runs a silent shared-mode `IAudioRenderClient` keep-alive on the same `eRender` endpoint so
//!   WASAPI clocks continuous zero-jitter packets even across completely silent desktop intervals.
//! - Optionally captures & mixes the selected microphone (`eCapture`) with instant live mute/unmute
//!   via `Arc<AtomicBool>` and live RMS metering (`Arc<AtomicU32>`).
//! - Streams wall-clock-synchronized `44100 Hz` stereo `s16le` PCM to FFmpeg over an overlapped
//!   Windows Named Pipe (`\\.\pipe\alurstudio_rec_audio_<pid>_<stamp>_<seg>`) with zero extra
//!   Cargo dependencies and zero post-record remux latency.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread::JoinHandle;

/// Target output sample rate matching CapCut `10.2.0.4372` Screen Recorder MP4 audio streams
/// (`Stream #0:1: aac (LC), 44100 Hz, stereo, fltp`).
pub(crate) const SCREEN_AUDIO_SAMPLE_RATE: u32 = 44_100;
pub(crate) const SCREEN_AUDIO_CHANNELS: u16 = 2;

/// Decoded native WASAPI sample encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WasapiSampleEncoding {
    Float32,
    Pcm16,
    Pcm24,
    Pcm32,
}

/// Normalized audio format descriptor extracted from a Win32 `WAVEFORMATEX` / `WAVEFORMATEXTENSIBLE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WasapiMixFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub block_align: u16,
    pub encoding: WasapiSampleEncoding,
}

/// Converts a raw WASAPI packet (`num_frames` interleaved samples) into interleaved stereo `f32`
/// pairs `[L0, R0, L1, R1, ...]` appended to `out`.
///
/// Handles mono, stereo, and multi-channel (4ch / 5.1 / 7.1 ITU downmix), `Float32`, `Pcm16`,
/// `Pcm24`, `Pcm32`, and `AUDCLNT_BUFFERFLAGS_SILENT` (without touching `raw` when silent).
pub(crate) fn convert_packet_to_stereo_f32(
    raw: &[u8],
    fmt: WasapiMixFormat,
    num_frames: usize,
    is_silent: bool,
    out: &mut Vec<f32>,
) {
    if num_frames == 0 {
        return;
    }
    if is_silent || fmt.channels == 0 || fmt.block_align == 0 {
        out.resize(out.len() + num_frames * 2, 0.0);
        return;
    }

    let ch = fmt.channels as usize;
    let stride = fmt.block_align as usize;
    let bytes_per_sample = match fmt.encoding {
        WasapiSampleEncoding::Float32 | WasapiSampleEncoding::Pcm32 => 4usize,
        WasapiSampleEncoding::Pcm24 => 3usize,
        WasapiSampleEncoding::Pcm16 => 2usize,
    };
    if stride < ch * bytes_per_sample {
        out.resize(out.len() + num_frames * 2, 0.0);
        return;
    }

    let read_sample = |frame_slice: &[u8], c: usize| -> f32 {
        let off = c * bytes_per_sample;
        if off + bytes_per_sample > frame_slice.len() {
            return 0.0;
        }
        let s = match fmt.encoding {
            WasapiSampleEncoding::Float32 => f32::from_le_bytes([
                frame_slice[off],
                frame_slice[off + 1],
                frame_slice[off + 2],
                frame_slice[off + 3],
            ]),
            WasapiSampleEncoding::Pcm16 => {
                i16::from_le_bytes([frame_slice[off], frame_slice[off + 1]]) as f32 / 32768.0
            }
            WasapiSampleEncoding::Pcm24 => {
                let b0 = frame_slice[off] as i32;
                let b1 = (frame_slice[off + 1] as i32) << 8;
                let b2 = (frame_slice[off + 2] as i8 as i32) << 16;
                (b0 | b1 | b2) as f32 / 8_388_608.0
            }
            WasapiSampleEncoding::Pcm32 => i32::from_le_bytes([
                frame_slice[off],
                frame_slice[off + 1],
                frame_slice[off + 2],
                frame_slice[off + 3],
            ]) as f32
                / 2_147_483_648.0,
        };
        if s.is_finite() { s } else { 0.0 }
    };

    out.reserve(num_frames * 2);
    let available_frames = (raw.len() / stride).min(num_frames);
    for f in 0..available_frames {
        let frame_slice = &raw[f * stride..(f + 1) * stride];
        let (l, r) = match ch {
            1 => {
                let m = read_sample(frame_slice, 0);
                (m, m)
            }
            2 => (read_sample(frame_slice, 0), read_sample(frame_slice, 1)),
            4 => {
                // Quad: FL, FR, RL, RR
                let l = read_sample(frame_slice, 0) + 0.7071 * read_sample(frame_slice, 2);
                let r = read_sample(frame_slice, 1) + 0.7071 * read_sample(frame_slice, 3);
                (l, r)
            }
            6 => {
                // 5.1: FL(0), FR(1), C(2), LFE(3), RL(4), RR(5)
                let c = 0.7071 * read_sample(frame_slice, 2);
                let l = read_sample(frame_slice, 0) + c + 0.7071 * read_sample(frame_slice, 4);
                let r = read_sample(frame_slice, 1) + c + 0.7071 * read_sample(frame_slice, 5);
                (l, r)
            }
            _ if ch >= 8 => {
                // 7.1: FL(0), FR(1), C(2), LFE(3), RL(4), RR(5), SL(6), SR(7)
                let c = 0.7071 * read_sample(frame_slice, 2);
                let l = read_sample(frame_slice, 0)
                    + c
                    + 0.7071 * read_sample(frame_slice, 4)
                    + 0.7071 * read_sample(frame_slice, 6);
                let r = read_sample(frame_slice, 1)
                    + c
                    + 0.7071 * read_sample(frame_slice, 5)
                    + 0.7071 * read_sample(frame_slice, 7);
                (l, r)
            }
            _ => (read_sample(frame_slice, 0), read_sample(frame_slice, 1)),
        };
        out.push(l);
        out.push(r);
    }
    if available_frames < num_frames {
        out.resize(out.len() + (num_frames - available_frames) * 2, 0.0);
    }
}

/// Stateful streaming linear resampler converting interleaved stereo `f32` from `in_rate` to
/// `out_rate` (`44100 Hz`) with sub-sample phase continuity across packets.
pub(crate) struct StereoLinearResampler {
    in_rate: u32,
    out_rate: u32,
    step: f64,
    phase: f64,
    prev: [f32; 2],
    has_prev: bool,
}

impl StereoLinearResampler {
    pub(crate) fn new(in_rate: u32, out_rate: u32) -> Self {
        let ir = in_rate.max(8_000);
        let or = out_rate.max(8_000);
        Self {
            in_rate: ir,
            out_rate: or,
            step: ir as f64 / or as f64,
            phase: 0.0,
            prev: [0.0, 0.0],
            has_prev: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
        self.prev = [0.0, 0.0];
        self.has_prev = false;
    }

    /// Resamples interleaved stereo `input` (`[L, R, ...]`) into `out` (appends stereo `f32` frames).
    pub(crate) fn process(&mut self, input: &[f32], out: &mut VecDeque<[f32; 2]>) {
        let n = input.len() / 2;
        if n == 0 {
            return;
        }
        if self.in_rate == self.out_rate {
            for pair in input.chunks_exact(2) {
                out.push_back([pair[0], pair[1]]);
            }
            self.prev = [input[(n - 1) * 2], input[(n - 1) * 2 + 1]];
            self.has_prev = true;
            return;
        }

        if !self.has_prev {
            self.prev = [input[0], input[1]];
            self.has_prev = true;
        }

        // Virtual stream index 0 is `self.prev`, indices 1..=n are `input[0..n]`.
        let get_frame = |idx: usize| -> [f32; 2] {
            if idx == 0 {
                self.prev
            } else {
                let k = (idx - 1).min(n - 1);
                [input[k * 2], input[k * 2 + 1]]
            }
        };

        let limit = n as f64;
        while self.phase < limit {
            let i0 = self.phase.floor() as usize;
            let frac = (self.phase - i0 as f64) as f32;
            let a = get_frame(i0);
            let b = get_frame(i0 + 1);
            out.push_back([
                a[0] + (b[0] - a[0]) * frac,
                a[1] + (b[1] - a[1]) * frac,
            ]);
            self.phase += self.step;
        }
        self.phase -= limit;
        self.prev = [input[(n - 1) * 2], input[(n - 1) * 2 + 1]];
    }
}

/// Smooth soft-knee limiter preventing digital harsh clipping when system audio and microphone
/// sum above `0 dBFS`. Leaves normal signals `|x| <= 0.92` 100% bit-transparent.
#[inline]
pub(crate) fn soft_clip_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= 0.92 {
        return x;
    }
    // Smooth asymptotic knee mapping `[0.92, inf)` into `[0.92, 0.999]`.
    let excess = ax - 0.92;
    let shaped = 0.92 + 0.079 * (excess / (excess + 0.079));
    shaped.copysign(x)
}

/// Mixes `sys_frames` with optional `mic_frames` and writes interleaved stereo `s16le` bytes
/// into `out_bytes`.
pub(crate) fn mix_and_encode_s16le(
    sys_frames: &[[f32; 2]],
    mic_frames: Option<&[[f32; 2]]>,
    out_bytes: &mut Vec<u8>,
) {
    out_bytes.clear();
    out_bytes.reserve(sys_frames.len() * 4);
    for (i, &[sl, sr]) in sys_frames.iter().enumerate() {
        let [ml, mr] = mic_frames
            .and_then(|m| m.get(i).copied())
            .unwrap_or([0.0, 0.0]);
        let l = soft_clip_sample(sl + ml);
        let r = soft_clip_sample(sr + mr);
        let il = (l * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
        let ir = (r * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
        out_bytes.extend_from_slice(&il.to_le_bytes());
        out_bytes.extend_from_slice(&ir.to_le_bytes());
    }
}

/// Computes perceptual RMS VU level `[0.0..=1.0]` from interleaved stereo `f32` frames matching
/// CapCut `VideoRecordPanel.qml:222-246`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn compute_mic_rms_level(frames: &[f32]) -> f32 {
    if frames.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    for &s in frames {
        let sf = if s.is_finite() { s as f64 } else { 0.0 };
        sum_sq += sf * sf;
    }
    let rms = (sum_sq / frames.len() as f64).sqrt() as f32;
    let level = (rms * 4.5).sqrt().clamp(0.0, 1.0);
    if level < 0.015 { 0.0 } else { level }
}

/// Active background WASAPI System Audio + optional Microphone -> Named Pipe streamer for one
/// FFmpeg recording segment.
pub(crate) struct ScreenAudioPipeSession {
    pipe_name: String,
    stop_flag: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

static NEXT_AUDIO_PIPE_SEQ: AtomicU64 = AtomicU64::new(1);

impl ScreenAudioPipeSession {
    /// Creates a Windows Named Pipe and launches the WASAPI loopback + optional microphone pump
    /// thread BEFORE FFmpeg opens `pipe_name()`.
    pub(crate) fn start(
        mic_device_name: Option<String>,
        mic_enabled_live: Arc<AtomicBool>,
        mic_level_bits: Arc<AtomicU32>,
        repaint_ctx: Option<eframe::egui::Context>,
    ) -> Result<Self, String> {
        let seq = NEXT_AUDIO_PIPE_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let pipe_name = format!(r"\\.\pipe\alurstudio_rec_audio_{pid}_{seq}");
        let stop_flag = Arc::new(AtomicBool::new(false));

        #[cfg(target_os = "windows")]
        {
            let hpipe = win_wasapi::create_outbound_named_pipe(&pipe_name)?;
            let stop_bg = Arc::clone(&stop_flag);
            let join = std::thread::Builder::new()
                .name(format!("alurstudio-rec-wasapi-{seq}"))
                .spawn(move || {
                    win_wasapi::run_wasapi_pipe_pump(
                        hpipe,
                        stop_bg,
                        mic_device_name,
                        mic_enabled_live,
                        mic_level_bits,
                        repaint_ctx,
                    );
                })
                .map_err(|e| {
                    win_wasapi::close_handle_raw(hpipe);
                    format!("Failed to start WASAPI audio capture thread: {e}")
                })?;

            Ok(Self {
                pipe_name,
                stop_flag,
                join: Some(join),
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (mic_device_name, mic_enabled_live, mic_level_bits, repaint_ctx);
            Ok(Self {
                pipe_name,
                stop_flag,
                join: None,
            })
        }
    }

    pub(crate) fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Signals the audio pump thread to stop writing and close the named pipe (sending clean EOF
    /// to FFmpeg immediately). Non-blocking; call `finish()` after FFmpeg exits to join the thread.
    pub(crate) fn signal_stop(&self) {
        self.stop_flag.store(true, Ordering::Release);
    }

    /// Stops and joins the background WASAPI pump thread cleanly.
    pub(crate) fn finish(mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ScreenAudioPipeSession {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

/// Enumerates active Windows WASAPI microphone (`eCapture`) friendly names via `IMMDeviceEnumerator`
/// so microphones are always discovered reliably alongside DirectShow.
pub(crate) fn enumerate_wasapi_capture_device_names() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        win_wasapi::enumerate_capture_friendly_names()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "windows")]
mod win_wasapi {
    use super::{
        SCREEN_AUDIO_SAMPLE_RATE, StereoLinearResampler, WasapiMixFormat, WasapiSampleEncoding,
        compute_mic_rms_level, convert_packet_to_stereo_f32, mix_and_encode_s16le,
    };
    use core::ffi::c_void;
    use std::collections::VecDeque;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    const COINIT_MULTITHREADED: u32 = 0x0;
    const CLSCTX_ALL: u32 = 0x17;
    const E_RENDER: u32 = 0;
    const E_CAPTURE: u32 = 1;
    const E_CONSOLE: u32 = 0;
    const DEVICE_STATE_ACTIVE: u32 = 0x0000_0001;
    const STGM_READ: u32 = 0x0000_0000;
    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
    const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
    const AUDCLNT_E_DEVICE_INVALIDATED: i32 = 0x8889_0004_u32 as i32;
    const WAVE_FORMAT_PCM: u16 = 0x0001;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
    const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
    const VT_LPWSTR: u16 = 31;

    const PIPE_ACCESS_OUTBOUND: u32 = 0x0000_0002;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const PIPE_TYPE_BYTE: u32 = 0x0000_0000;
    const PIPE_WAIT: u32 = 0x0000_0000;
    const INVALID_HANDLE_VALUE: isize = -1;
    const ERROR_IO_PENDING: u32 = 997;
    const ERROR_PIPE_CONNECTED: u32 = 535;
    const WAIT_OBJECT_0: u32 = 0;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xbcde_0395,
        data2: 0xe52f,
        data3: 0x467c,
        data4: [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e],
    };
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xa956_64d2,
        data2: 0x9614,
        data3: 0x4f35,
        data4: [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6],
    };
    const IID_I_AUDIO_CLIENT: Guid = Guid {
        data1: 0x1cb9_ad4c,
        data2: 0xdbfa,
        data3: 0x4c32,
        data4: [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
    };
    const IID_I_AUDIO_RENDER_CLIENT: Guid = Guid {
        data1: 0xf294_acfc,
        data2: 0x3146,
        data3: 0x4483,
        data4: [0xa7, 0xbf, 0xad, 0xdc, 0xa7, 0xc2, 0x60, 0xe2],
    };
    const IID_I_AUDIO_CAPTURE_CLIENT: Guid = Guid {
        data1: 0xc8ad_bd64,
        data2: 0xe71e,
        data3: 0x48a0,
        data4: [0xa4, 0xde, 0x18, 0x5c, 0x39, 0x5c, 0xd3, 0x17],
    };
    const KSDATAFORMAT_SUBTYPE_PCM: Guid = Guid {
        data1: 0x0000_0001,
        data2: 0x0000,
        data3: 0x0010,
        data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
    };
    const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid {
        data1: 0x0000_0003,
        data2: 0x0000,
        data3: 0x0010,
        data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
    };

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }

    const PKEY_DEVICE_FRIENDLY_NAME: PropertyKey = PropertyKey {
        fmtid: Guid {
            data1: 0xa45c_254e,
            data2: 0xdf1c,
            data3: 0x4efd,
            data4: [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0],
        },
        pid: 14,
    };

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        res1: u16,
        res2: u16,
        res3: u16,
        ptr_val: *mut u16,
        extra: usize,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct WaveFormatExtensible {
        format: WaveFormatEx,
        w_valid_bits_per_sample: u16,
        dw_channel_mask: u32,
        sub_format: Guid,
    }

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        h_event: isize,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(pv: *mut c_void);
        fn PropVariantClear(pvar: *mut PropVariant) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            lp_name: *const u16,
            dw_open_mode: u32,
            dw_pipe_mode: u32,
            n_max_instances: u32,
            n_out_buffer_size: u32,
            n_in_buffer_size: u32,
            n_default_time_out: u32,
            lp_security_attributes: *mut c_void,
        ) -> isize;
        fn ConnectNamedPipe(h_named_pipe: isize, lp_overlapped: *mut Overlapped) -> i32;
        fn WriteFile(
            h_file: isize,
            lp_buffer: *const u8,
            n_number_of_bytes_to_write: u32,
            lp_number_of_bytes_written: *mut u32,
            lp_overlapped: *mut c_void,
        ) -> i32;
        fn GetOverlappedResult(
            h_file: isize,
            lp_overlapped: *mut Overlapped,
            lp_number_of_bytes_transferred: *mut u32,
            b_wait: i32,
        ) -> i32;
        fn CancelIoEx(h_file: isize, lp_overlapped: *mut Overlapped) -> i32;
        fn CreateEventW(
            lp_event_attributes: *mut c_void,
            b_manual_reset: i32,
            b_initial_state: i32,
            lp_name: *const u16,
        ) -> isize;
        fn WaitForSingleObject(h_handle: isize, dw_milliseconds: u32) -> u32;
        fn CloseHandle(h_object: isize) -> i32;
        fn GetLastError() -> u32;
    }

    // Minimal COM vtable helpers verified directly against Windows SDK `mmdeviceapi.h` & `audioclient.h`.
    #[inline]
    unsafe fn com_vtable(obj: *mut c_void) -> *const *const c_void {
        unsafe { *(obj as *const *const *const c_void) }
    }

    unsafe fn com_release(obj: *mut c_void) {
        if obj.is_null() {
            return;
        }
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*com_vtable(obj).add(2));
            release(obj);
        }
    }

    unsafe fn enumerator_get_default_endpoint(
        enumerator: *mut c_void,
        data_flow: u32,
        role: u32,
    ) -> Result<*mut c_void, i32> {
        let mut dev: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(enumerator).add(4));
            f(enumerator, data_flow, role, &mut dev)
        };
        if hr >= 0 && !dev.is_null() {
            Ok(dev)
        } else {
            Err(hr)
        }
    }

    unsafe fn enumerator_enum_endpoints(
        enumerator: *mut c_void,
        data_flow: u32,
    ) -> Result<*mut c_void, i32> {
        let mut coll: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(enumerator).add(3));
            f(enumerator, data_flow, DEVICE_STATE_ACTIVE, &mut coll)
        };
        if hr >= 0 && !coll.is_null() {
            Ok(coll)
        } else {
            Err(hr)
        }
    }

    unsafe fn collection_get_count(coll: *mut c_void) -> u32 {
        let mut count: u32 = 0;
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*com_vtable(coll).add(3));
            f(coll, &mut count)
        };
        if hr >= 0 { count } else { 0 }
    }

    unsafe fn collection_item(coll: *mut c_void, idx: u32) -> Option<*mut c_void> {
        let mut dev: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(coll).add(4));
            f(coll, idx, &mut dev)
        };
        if hr >= 0 && !dev.is_null() {
            Some(dev)
        } else {
            None
        }
    }

    unsafe fn device_friendly_name(dev: *mut c_void) -> Option<String> {
        let mut props: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(dev).add(4)); // IMMDevice::OpenPropertyStore
            f(dev, STGM_READ, &mut props)
        };
        if hr < 0 || props.is_null() {
            return None;
        }
        let mut var = PropVariant {
            vt: 0,
            res1: 0,
            res2: 0,
            res3: 0,
            ptr_val: std::ptr::null_mut(),
            extra: 0,
        };
        // IPropertyStore::GetValue is slot 5 (QueryInterface=0, AddRef=1, Release=2, GetCount=3, GetAt=4, GetValue=5)
        let hr_val = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> i32 =
                std::mem::transmute(*com_vtable(props).add(5));
            f(props, &PKEY_DEVICE_FRIENDLY_NAME, &mut var)
        };
        let out = if hr_val >= 0 && var.vt == VT_LPWSTR && !var.ptr_val.is_null() {
            let mut len = 0usize;
            unsafe {
                while *var.ptr_val.add(len) != 0 && len < 512 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(var.ptr_val, len);
                Some(String::from_utf16_lossy(slice))
            }
        } else {
            None
        };
        unsafe {
            let _ = PropVariantClear(&mut var);
            com_release(props);
        }
        out
    }

    unsafe fn device_activate_audio_client(dev: *mut c_void) -> Result<*mut c_void, i32> {
        let mut client: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(
                *mut c_void,
                *const Guid,
                u32,
                *mut c_void,
                *mut *mut c_void,
            ) -> i32 = std::mem::transmute(*com_vtable(dev).add(3));
            f(dev, &IID_I_AUDIO_CLIENT, CLSCTX_ALL, std::ptr::null_mut(), &mut client)
        };
        if hr >= 0 && !client.is_null() {
            Ok(client)
        } else {
            Err(hr)
        }
    }

    unsafe fn audio_client_get_mix_format(client: *mut c_void) -> Result<*mut WaveFormatEx, i32> {
        let mut fmt: *mut WaveFormatEx = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormatEx) -> i32 =
                std::mem::transmute(*com_vtable(client).add(8));
            f(client, &mut fmt)
        };
        if hr >= 0 && !fmt.is_null() {
            Ok(fmt)
        } else {
            Err(hr)
        }
    }

    unsafe fn audio_client_initialize(
        client: *mut c_void,
        stream_flags: u32,
        buffer_duration_100ns: i64,
        wfx: *const WaveFormatEx,
    ) -> i32 {
        unsafe {
            let f: unsafe extern "system" fn(
                *mut c_void,
                u32,
                u32,
                i64,
                i64,
                *const WaveFormatEx,
                *const Guid,
            ) -> i32 = std::mem::transmute(*com_vtable(client).add(3));
            f(
                client,
                AUDCLNT_SHAREMODE_SHARED,
                stream_flags,
                buffer_duration_100ns,
                0,
                wfx,
                std::ptr::null(),
            )
        }
    }

    unsafe fn audio_client_get_buffer_size(client: *mut c_void) -> Result<u32, i32> {
        let mut frames: u32 = 0;
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*com_vtable(client).add(4));
            f(client, &mut frames)
        };
        if hr >= 0 { Ok(frames) } else { Err(hr) }
    }

    unsafe fn audio_client_get_current_padding(client: *mut c_void) -> Result<u32, i32> {
        let mut frames: u32 = 0;
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*com_vtable(client).add(6));
            f(client, &mut frames)
        };
        if hr >= 0 { Ok(frames) } else { Err(hr) }
    }

    unsafe fn audio_client_start(client: *mut c_void) -> i32 {
        unsafe {
            let f: unsafe extern "system" fn(*mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(client).add(10));
            f(client)
        }
    }

    unsafe fn audio_client_stop(client: *mut c_void) -> i32 {
        unsafe {
            let f: unsafe extern "system" fn(*mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(client).add(11));
            f(client)
        }
    }

    unsafe fn audio_client_get_service(
        client: *mut c_void,
        riid: *const Guid,
    ) -> Result<*mut c_void, i32> {
        let mut svc: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 =
                std::mem::transmute(*com_vtable(client).add(14));
            f(client, riid, &mut svc)
        };
        if hr >= 0 && !svc.is_null() {
            Ok(svc)
        } else {
            Err(hr)
        }
    }

    unsafe fn render_client_write_silence(
        render_client: *mut c_void,
        num_frames: u32,
    ) -> i32 {
        if num_frames == 0 {
            return 0;
        }
        let mut data: *mut u8 = std::ptr::null_mut();
        let hr = unsafe {
            let get_buf: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> i32 =
                std::mem::transmute(*com_vtable(render_client).add(3));
            get_buf(render_client, num_frames, &mut data)
        };
        if hr < 0 {
            return hr;
        }
        unsafe {
            let rel_buf: unsafe extern "system" fn(*mut c_void, u32, u32) -> i32 =
                std::mem::transmute(*com_vtable(render_client).add(4));
            rel_buf(render_client, num_frames, AUDCLNT_BUFFERFLAGS_SILENT)
        }
    }

    unsafe fn capture_client_next_packet_size(cap_client: *mut c_void) -> Result<u32, i32> {
        let mut frames: u32 = 0;
        let hr = unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*com_vtable(cap_client).add(5));
            f(cap_client, &mut frames)
        };
        if hr >= 0 { Ok(frames) } else { Err(hr) }
    }

    unsafe fn capture_client_get_buffer(
        cap_client: *mut c_void,
    ) -> Result<(*mut u8, u32, u32), i32> {
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut num_frames: u32 = 0;
        let mut flags: u32 = 0;
        let mut dev_pos: u64 = 0;
        let mut qpc_pos: u64 = 0;
        let hr = unsafe {
            let f: unsafe extern "system" fn(
                *mut c_void,
                *mut *mut u8,
                *mut u32,
                *mut u32,
                *mut u64,
                *mut u64,
            ) -> i32 = std::mem::transmute(*com_vtable(cap_client).add(3));
            f(
                cap_client,
                &mut data,
                &mut num_frames,
                &mut flags,
                &mut dev_pos,
                &mut qpc_pos,
            )
        };
        if hr >= 0 {
            Ok((data, num_frames, flags))
        } else {
            Err(hr)
        }
    }

    unsafe fn capture_client_release_buffer(cap_client: *mut c_void, num_frames: u32) {
        unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                std::mem::transmute(*com_vtable(cap_client).add(4));
            let _ = f(cap_client, num_frames);
        }
    }

    unsafe fn parse_mix_format(wfx_ptr: *const WaveFormatEx) -> Option<WasapiMixFormat> {
        if wfx_ptr.is_null() {
            return None;
        }
        let wfx = unsafe { std::ptr::read_unaligned(wfx_ptr) };
        let tag = wfx.w_format_tag;
        let channels = wfx.n_channels;
        let sample_rate = wfx.n_samples_per_sec;
        let block_align = wfx.n_block_align;
        let bits = wfx.w_bits_per_sample;
        let cb_size = wfx.cb_size;

        let encoding = if tag == WAVE_FORMAT_IEEE_FLOAT && bits == 32 {
            WasapiSampleEncoding::Float32
        } else if tag == WAVE_FORMAT_PCM {
            match bits {
                16 => WasapiSampleEncoding::Pcm16,
                24 => WasapiSampleEncoding::Pcm24,
                32 => WasapiSampleEncoding::Pcm32,
                _ => return None,
            }
        } else if tag == WAVE_FORMAT_EXTENSIBLE && cb_size >= 22 {
            let ext = unsafe { std::ptr::read_unaligned(wfx_ptr as *const WaveFormatExtensible) };
            let sub = ext.sub_format;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && bits == 32 {
                WasapiSampleEncoding::Float32
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM {
                match bits {
                    16 => WasapiSampleEncoding::Pcm16,
                    24 => WasapiSampleEncoding::Pcm24,
                    32 => WasapiSampleEncoding::Pcm32,
                    _ => return None,
                }
            } else {
                return None;
            }
        } else {
            return None;
        };

        Some(WasapiMixFormat {
            sample_rate,
            channels,
            block_align,
            encoding,
        })
    }

    /// Creates an overlapped outbound Windows Named Pipe ready for FFmpeg to open.
    pub(super) fn create_outbound_named_pipe(pipe_name: &str) -> Result<isize, String> {
        let wide: Vec<u16> = OsStr::new(pipe_name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is NUL-terminated UTF-16 alive for the duration of `CreateNamedPipeW`.
        let h = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_OUTBOUND | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                1,
                65_536,
                0,
                0,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("CreateNamedPipeW failed (error {err})"));
        }
        Ok(h)
    }

    pub(super) fn close_handle_raw(h: isize) {
        if h != 0 && h != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }

    /// Enumerates active Windows WASAPI microphone friendly names.
    pub(super) fn enumerate_capture_friendly_names() -> Vec<String> {
        let mut names = Vec::new();
        let hr_com = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED) };
        let need_uninit = hr_com >= 0;

        let mut enumerator: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator,
            )
        };
        if hr >= 0 && !enumerator.is_null() {
            if let Ok(coll) = unsafe { enumerator_enum_endpoints(enumerator, E_CAPTURE) } {
                let count = unsafe { collection_get_count(coll) };
                for idx in 0..count {
                    if let Some(dev) = unsafe { collection_item(coll, idx) } {
                        if let Some(name) = unsafe { device_friendly_name(dev) } {
                            let trimmed = name.trim();
                            if !trimmed.is_empty() && !names.iter().any(|n| n == trimmed) {
                                names.push(trimmed.to_string());
                            }
                        }
                        unsafe { com_release(dev) };
                    }
                }
                unsafe { com_release(coll) };
            }
            unsafe { com_release(enumerator) };
        }

        if need_uninit {
            unsafe { CoUninitialize() };
        }
        names
    }

    /// Active WASAPI capture stream (either `eRender` loopback with silent render keep-alive,
    /// or `eCapture` microphone).
    struct WasapiCaptureHandle {
        capture_audio_client: *mut c_void,
        capture_client: *mut c_void,
        render_audio_client: *mut c_void,
        render_client: *mut c_void,
        render_buf_frames: u32,
        fmt: WasapiMixFormat,
        resampler: StereoLinearResampler,
    }

    impl WasapiCaptureHandle {
        unsafe fn open_loopback(enumerator: *mut c_void) -> Option<Self> {
            let dev = unsafe { enumerator_get_default_endpoint(enumerator, E_RENDER, E_CONSOLE) }.ok()?;

            // 1. Optional silent render keep-alive so Windows keeps clocking loopback packets
            //    continuously even when no application is currently playing audio.
            let mut render_audio_client = std::ptr::null_mut();
            let mut render_client = std::ptr::null_mut();
            let mut render_buf_frames = 0u32;
            if let Ok(rc_audio) = unsafe { device_activate_audio_client(dev) } {
                if let Ok(rwfx) = unsafe { audio_client_get_mix_format(rc_audio) } {
                    let hr_init = unsafe { audio_client_initialize(rc_audio, 0, 1_000_000, rwfx) };
                    unsafe { CoTaskMemFree(rwfx.cast::<c_void>()) };
                    if hr_init >= 0 {
                        if let (Ok(bf), Ok(rsvc)) = (
                            unsafe { audio_client_get_buffer_size(rc_audio) },
                            unsafe { audio_client_get_service(rc_audio, &IID_I_AUDIO_RENDER_CLIENT) },
                        ) {
                            let _ = unsafe { render_client_write_silence(rsvc, bf) };
                            if unsafe { audio_client_start(rc_audio) } >= 0 {
                                render_audio_client = rc_audio;
                                render_client = rsvc;
                                render_buf_frames = bf;
                            } else {
                                unsafe {
                                    com_release(rsvc);
                                    com_release(rc_audio);
                                }
                            }
                        } else {
                            unsafe { com_release(rc_audio) };
                        }
                    } else {
                        unsafe { com_release(rc_audio) };
                    }
                } else {
                    unsafe { com_release(rc_audio) };
                }
            }

            // 2. Shared-mode loopback capture client on the exact same `eRender` device.
            let cap_audio = match unsafe { device_activate_audio_client(dev) } {
                Ok(c) => c,
                Err(_) => {
                    unsafe {
                        Self::release_raw(std::ptr::null_mut(), std::ptr::null_mut(), render_audio_client, render_client);
                        com_release(dev);
                    }
                    return None;
                }
            };
            unsafe { com_release(dev) };

            let wfx_ptr = match unsafe { audio_client_get_mix_format(cap_audio) } {
                Ok(p) => p,
                Err(_) => {
                    unsafe {
                        Self::release_raw(cap_audio, std::ptr::null_mut(), render_audio_client, render_client);
                    }
                    return None;
                }
            };
            let parsed = unsafe { parse_mix_format(wfx_ptr) };
            let hr_init = unsafe {
                audio_client_initialize(cap_audio, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, wfx_ptr)
            };
            unsafe { CoTaskMemFree(wfx_ptr.cast::<c_void>()) };

            let Some(fmt) = parsed else {
                unsafe {
                    Self::release_raw(cap_audio, std::ptr::null_mut(), render_audio_client, render_client);
                }
                return None;
            };
            if hr_init < 0 {
                unsafe {
                    Self::release_raw(cap_audio, std::ptr::null_mut(), render_audio_client, render_client);
                }
                return None;
            }
            let cap_svc = match unsafe {
                audio_client_get_service(cap_audio, &IID_I_AUDIO_CAPTURE_CLIENT)
            } {
                Ok(s) => s,
                Err(_) => {
                    unsafe {
                        Self::release_raw(cap_audio, std::ptr::null_mut(), render_audio_client, render_client);
                    }
                    return None;
                }
            };
            if unsafe { audio_client_start(cap_audio) } < 0 {
                unsafe {
                    Self::release_raw(cap_audio, cap_svc, render_audio_client, render_client);
                }
                return None;
            }

            Some(Self {
                capture_audio_client: cap_audio,
                capture_client: cap_svc,
                render_audio_client,
                render_client,
                render_buf_frames,
                fmt,
                resampler: StereoLinearResampler::new(fmt.sample_rate, SCREEN_AUDIO_SAMPLE_RATE),
            })
        }

        unsafe fn open_microphone(enumerator: *mut c_void, preferred_name: Option<&str>) -> Option<Self> {
            let mut chosen_dev: *mut c_void = std::ptr::null_mut();
            if let Some(target) = preferred_name.map(str::trim).filter(|s| !s.is_empty()) {
                let target_lower = target.to_ascii_lowercase();
                if let Ok(coll) = unsafe { enumerator_enum_endpoints(enumerator, E_CAPTURE) } {
                    let count = unsafe { collection_get_count(coll) };
                    for idx in 0..count {
                        if let Some(dev) = unsafe { collection_item(coll, idx) } {
                            let matched = unsafe { device_friendly_name(dev) }.is_some_and(|n| {
                                let nl = n.trim().to_ascii_lowercase();
                                nl == target_lower
                                    || nl.contains(&target_lower)
                                    || target_lower.contains(&nl)
                            });
                            if matched {
                                chosen_dev = dev;
                                break;
                            }
                            unsafe { com_release(dev) };
                        }
                    }
                    unsafe { com_release(coll) };
                }
            }
            if chosen_dev.is_null() {
                chosen_dev =
                    unsafe { enumerator_get_default_endpoint(enumerator, E_CAPTURE, E_CONSOLE) }
                        .ok()?;
            }

            let cap_audio = match unsafe { device_activate_audio_client(chosen_dev) } {
                Ok(c) => c,
                Err(_) => {
                    unsafe { com_release(chosen_dev) };
                    return None;
                }
            };
            unsafe { com_release(chosen_dev) };

            let wfx_ptr = match unsafe { audio_client_get_mix_format(cap_audio) } {
                Ok(p) => p,
                Err(_) => {
                    unsafe { com_release(cap_audio) };
                    return None;
                }
            };
            let parsed = unsafe { parse_mix_format(wfx_ptr) };
            let hr_init = unsafe { audio_client_initialize(cap_audio, 0, 1_000_000, wfx_ptr) };
            unsafe { CoTaskMemFree(wfx_ptr.cast::<c_void>()) };

            let Some(fmt) = parsed else {
                unsafe { com_release(cap_audio) };
                return None;
            };
            if hr_init < 0 {
                unsafe { com_release(cap_audio) };
                return None;
            }
            let cap_svc = match unsafe {
                audio_client_get_service(cap_audio, &IID_I_AUDIO_CAPTURE_CLIENT)
            } {
                Ok(s) => s,
                Err(_) => {
                    unsafe { com_release(cap_audio) };
                    return None;
                }
            };
            if unsafe { audio_client_start(cap_audio) } < 0 {
                unsafe {
                    com_release(cap_svc);
                    com_release(cap_audio);
                }
                return None;
            }

            Some(Self {
                capture_audio_client: cap_audio,
                capture_client: cap_svc,
                render_audio_client: std::ptr::null_mut(),
                render_client: std::ptr::null_mut(),
                render_buf_frames: 0,
                fmt,
                resampler: StereoLinearResampler::new(fmt.sample_rate, SCREEN_AUDIO_SAMPLE_RATE),
            })
        }

        unsafe fn release_raw(
            cap_audio: *mut c_void,
            cap_svc: *mut c_void,
            ren_audio: *mut c_void,
            ren_svc: *mut c_void,
        ) {
            unsafe {
                if !cap_audio.is_null() {
                    let _ = audio_client_stop(cap_audio);
                }
                if !ren_audio.is_null() {
                    let _ = audio_client_stop(ren_audio);
                }
                com_release(cap_svc);
                com_release(cap_audio);
                com_release(ren_svc);
                com_release(ren_audio);
            }
        }

        /// Tops up the silent render keep-alive buffer so Windows never stalls loopback clocking.
        fn pump_silent_keepalive(&mut self) {
            if self.render_audio_client.is_null()
                || self.render_client.is_null()
                || self.render_buf_frames == 0
            {
                return;
            }
            if let Ok(padding) = unsafe { audio_client_get_current_padding(self.render_audio_client) } {
                let avail = self.render_buf_frames.saturating_sub(padding);
                if avail >= self.render_buf_frames / 4 {
                    let _ = unsafe { render_client_write_silence(self.render_client, avail) };
                }
            }
        }

        /// Discards any packets already sitting in WASAPI before the recording clock starts.
        fn flush_queued_packets(&mut self) {
            loop {
                match unsafe { capture_client_next_packet_size(self.capture_client) } {
                    Ok(n) if n > 0 => {
                        if let Ok((_, num_frames, _)) =
                            unsafe { capture_client_get_buffer(self.capture_client) }
                        {
                            unsafe { capture_client_release_buffer(self.capture_client, num_frames) };
                        } else {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            self.resampler.reset();
        }

        /// Drains all ready WASAPI packets into `out_fifo` (`44100 Hz` stereo `f32`).
        /// Returns `Err(true)` when the Windows audio endpoint was invalidated (hot-plug/switch).
        fn drain_into(
            &mut self,
            scratch_f32: &mut Vec<f32>,
            out_fifo: &mut VecDeque<[f32; 2]>,
            out_rms: Option<&mut f32>,
        ) -> Result<(), bool> {
            self.pump_silent_keepalive();
            let mut latest_rms = None;
            loop {
                let next = match unsafe { capture_client_next_packet_size(self.capture_client) } {
                    Ok(n) => n,
                    Err(hr) => return Err(hr == AUDCLNT_E_DEVICE_INVALIDATED),
                };
                if next == 0 {
                    break;
                }
                let (data_ptr, num_frames, flags) =
                    match unsafe { capture_client_get_buffer(self.capture_client) } {
                        Ok(v) => v,
                        Err(hr) => return Err(hr == AUDCLNT_E_DEVICE_INVALIDATED),
                    };
                let is_silent = (flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data_ptr.is_null();
                scratch_f32.clear();
                let byte_len = (num_frames as usize).saturating_mul(self.fmt.block_align as usize);
                if is_silent || byte_len == 0 {
                    convert_packet_to_stereo_f32(&[], self.fmt, num_frames as usize, true, scratch_f32);
                } else {
                    // SAFETY: WASAPI guarantees `data_ptr` is valid for `num_frames * block_align`
                    // bytes until `ReleaseBuffer`.
                    let raw = unsafe { std::slice::from_raw_parts(data_ptr, byte_len) };
                    convert_packet_to_stereo_f32(raw, self.fmt, num_frames as usize, false, scratch_f32);
                }
                unsafe { capture_client_release_buffer(self.capture_client, num_frames) };

                if out_rms.is_some() {
                    latest_rms = Some(compute_mic_rms_level(scratch_f32));
                }
                self.resampler.process(scratch_f32, out_fifo);
            }
            if let (Some(slot), Some(val)) = (out_rms, latest_rms) {
                *slot = val;
            }
            Ok(())
        }
    }

    impl Drop for WasapiCaptureHandle {
        fn drop(&mut self) {
            unsafe {
                Self::release_raw(
                    self.capture_audio_client,
                    self.capture_client,
                    self.render_audio_client,
                    self.render_client,
                );
            }
        }
    }

    fn connect_pipe_cancellable(hpipe: isize, stop: &AtomicBool) -> bool {
        let hevent = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        if hevent == 0 {
            return false;
        }
        let mut ov = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0,
            h_event: hevent,
        };
        let connected = unsafe { ConnectNamedPipe(hpipe, &mut ov) };
        let ok = if connected != 0 {
            true
        } else {
            let err = unsafe { GetLastError() };
            if err == ERROR_PIPE_CONNECTED {
                true
            } else if err == ERROR_IO_PENDING {
                let deadline = Instant::now() + Duration::from_secs(8);
                let mut done = false;
                while !stop.load(Ordering::Acquire) && Instant::now() < deadline {
                    if unsafe { WaitForSingleObject(hevent, 20) } == WAIT_OBJECT_0 {
                        let mut dummy = 0u32;
                        done = unsafe { GetOverlappedResult(hpipe, &mut ov, &mut dummy, 0) } != 0;
                        break;
                    }
                }
                if !done {
                    unsafe {
                        let _ = CancelIoEx(hpipe, &mut ov);
                    }
                }
                done
            } else {
                false
            }
        };
        unsafe {
            let _ = CloseHandle(hevent);
        }
        ok
    }

    fn write_pipe_all_cancellable(hpipe: isize, hevent: isize, mut data: &[u8], stop: &AtomicBool) -> bool {
        while !data.is_empty() {
            if stop.load(Ordering::Acquire) {
                return false;
            }
            let mut ov = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                h_event: hevent,
            };
            let mut written: u32 = 0;
            let ok = unsafe {
                WriteFile(
                    hpipe,
                    data.as_ptr(),
                    data.len().min(u32::MAX as usize) as u32,
                    &mut written,
                    (&mut ov as *mut Overlapped).cast::<c_void>(),
                )
            };
            if ok != 0 {
                let n = (written as usize).min(data.len());
                data = &data[n..];
                continue;
            }
            let err = unsafe { GetLastError() };
            if err != ERROR_IO_PENDING {
                return false;
            }
            loop {
                if stop.load(Ordering::Acquire) {
                    unsafe {
                        let _ = CancelIoEx(hpipe, &mut ov);
                    }
                    return false;
                }
                if unsafe { WaitForSingleObject(hevent, 20) } == WAIT_OBJECT_0 {
                    let mut xfer: u32 = 0;
                    if unsafe { GetOverlappedResult(hpipe, &mut ov, &mut xfer, 0) } == 0 {
                        return false;
                    }
                    let n = (xfer as usize).min(data.len());
                    data = &data[n..];
                    break;
                }
            }
        }
        true
    }

    pub(super) fn run_wasapi_pipe_pump(
        hpipe: isize,
        stop: Arc<AtomicBool>,
        mic_device_name: Option<String>,
        mic_enabled_live: Arc<AtomicBool>,
        mic_level_bits: Arc<AtomicU32>,
        repaint_ctx: Option<eframe::egui::Context>,
    ) {
        let hr_com = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED) };
        let need_uninit = hr_com >= 0;

        let mut enumerator: *mut c_void = std::ptr::null_mut();
        let has_enum = unsafe {
            CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator,
            )
        } >= 0
            && !enumerator.is_null();

        // Pre-open WASAPI Loopback before FFmpeg connects so first audio sample has near-zero latency.
        let mut loopback = if has_enum {
            unsafe { WasapiCaptureHandle::open_loopback(enumerator) }
        } else {
            None
        };
        let mut mic_cap: Option<WasapiCaptureHandle> = if has_enum && mic_enabled_live.load(Ordering::Acquire) {
            unsafe { WasapiCaptureHandle::open_microphone(enumerator, mic_device_name.as_deref()) }
        } else {
            None
        };

        if connect_pipe_cancellable(hpipe, &stop) {
            // Discard packets buffered while FFmpeg initialized `gdigrab` so audio `t=0` matches video `t=0`.
            if let Some(ref mut lb) = loopback {
                lb.flush_queued_packets();
            }
            if let Some(ref mut mc) = mic_cap {
                mc.flush_queued_packets();
            }

            let write_event = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
            if write_event != 0 {
                let mut sys_fifo: VecDeque<[f32; 2]> = VecDeque::with_capacity(8192);
                let mut mic_fifo: VecDeque<[f32; 2]> = VecDeque::with_capacity(8192);
                let mut scratch_f32: Vec<f32> = Vec::with_capacity(4096);
                let mut sys_chunk: Vec<[f32; 2]> = Vec::with_capacity(2048);
                let mut mic_chunk: Vec<[f32; 2]> = Vec::with_capacity(2048);
                let mut pcm_bytes: Vec<u8> = Vec::with_capacity(8192);

                let t0 = Instant::now();
                let mut last_sys_packet_at = Instant::now();
                let mut emitted_frames: u64 = 0;
                let mut last_reopen_try = Instant::now() - Duration::from_secs(2);
                let mut smoothed_mic = 0.0_f32;
                let mut last_repainted_mic = -1.0_f32;

                // Keep FIFO latency bounded (`<= 140ms`) to prevent unbounded drift if OS stalls.
                const MAX_FIFO_FRAMES: usize = (SCREEN_AUDIO_SAMPLE_RATE as usize * 140) / 1000;
                const CHUNK_MIN_FRAMES: usize = 441; // 10ms @ 44.1 kHz

                while !stop.load(Ordering::Acquire) {
                    // 1. Drain Windows System Audio (WASAPI Loopback)
                    if let Some(ref mut lb) = loopback {
                        let before = sys_fifo.len();
                        if let Err(invalidated) = lb.drain_into(&mut scratch_f32, &mut sys_fifo, None) {
                            if invalidated {
                                loopback = None;
                            }
                        } else if sys_fifo.len() > before {
                            last_sys_packet_at = Instant::now();
                        }
                    } else if has_enum && last_reopen_try.elapsed() >= Duration::from_millis(500) {
                        last_reopen_try = Instant::now();
                        loopback = unsafe { WasapiCaptureHandle::open_loopback(enumerator) };
                        if let Some(ref mut lb) = loopback {
                            lb.flush_queued_packets();
                        }
                    }

                    // 2. Live microphone toggle sync (instant mute/unmute mid-recording!)
                    let want_mic = mic_enabled_live.load(Ordering::Acquire);
                    if want_mic && mic_cap.is_none() && has_enum {
                        mic_cap = unsafe {
                            WasapiCaptureHandle::open_microphone(enumerator, mic_device_name.as_deref())
                        };
                        if let Some(ref mut mc) = mic_cap {
                            mc.flush_queued_packets();
                        }
                    } else if !want_mic && mic_cap.is_some() {
                        mic_cap = None;
                        mic_fifo.clear();
                        smoothed_mic = 0.0;
                        mic_level_bits.store(0.0_f32.to_bits(), Ordering::Relaxed);
                    }

                    if let Some(ref mut mc) = mic_cap {
                        let mut raw_rms = smoothed_mic;
                        if let Err(invalidated) =
                            mc.drain_into(&mut scratch_f32, &mut mic_fifo, Some(&mut raw_rms))
                        {
                            if invalidated {
                                mic_cap = None;
                            }
                        } else {
                            smoothed_mic = if raw_rms > smoothed_mic {
                                smoothed_mic * 0.35 + raw_rms * 0.65
                            } else {
                                smoothed_mic * 0.72 + raw_rms * 0.28
                            };
                            if smoothed_mic < 0.015 {
                                smoothed_mic = 0.0;
                            }
                            mic_level_bits.store(smoothed_mic.to_bits(), Ordering::Relaxed);
                            if (smoothed_mic - last_repainted_mic).abs() >= 0.02 {
                                last_repainted_mic = smoothed_mic;
                                if let Some(ref ctx) = repaint_ctx {
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }

                    while sys_fifo.len() > MAX_FIFO_FRAMES {
                        sys_fifo.pop_front();
                    }
                    while mic_fifo.len() > MAX_FIFO_FRAMES {
                        mic_fifo.pop_front();
                    }

                    // 3. Emit crackle-free hardware-clocked 44.1 kHz stereo frames directly from
                    //    WASAPI loopback packets (zero underrun clicks!), falling back seamlessly
                    //    to wall-clock digital silence only if loopback is unavailable or stalls
                    //    for > 80ms.
                    let emit_count = if sys_fifo.len() >= CHUNK_MIN_FRAMES {
                        sys_fifo.len().min(2048)
                    } else if loopback.is_none()
                        || last_sys_packet_at.elapsed() >= Duration::from_millis(80)
                    {
                        let expected_frames = (t0.elapsed().as_secs_f64()
                            * SCREEN_AUDIO_SAMPLE_RATE as f64)
                            .floor() as u64;
                        let due = expected_frames.saturating_sub(emitted_frames) as usize;
                        if due >= CHUNK_MIN_FRAMES {
                            due.min(2048)
                        } else {
                            0
                        }
                    } else {
                        0
                    };

                    if emit_count > 0 {
                        sys_chunk.clear();
                        for _ in 0..emit_count {
                            sys_chunk.push(sys_fifo.pop_front().unwrap_or([0.0, 0.0]));
                        }
                        let mic_slice = if want_mic && !mic_fifo.is_empty() {
                            mic_chunk.clear();
                            for _ in 0..emit_count {
                                mic_chunk.push(mic_fifo.pop_front().unwrap_or([0.0, 0.0]));
                            }
                            Some(mic_chunk.as_slice())
                        } else {
                            None
                        };
                        mix_and_encode_s16le(&sys_chunk, mic_slice, &mut pcm_bytes);
                        if !write_pipe_all_cancellable(hpipe, write_event, &pcm_bytes, &stop) {
                            break;
                        }
                        emitted_frames += emit_count as u64;
                    } else {
                        std::thread::sleep(Duration::from_millis(4));
                    }
                }

                unsafe {
                    let _ = CloseHandle(write_event);
                }
            }
        }

        // Clean teardown: close server handle directly (WITHOUT `DisconnectNamedPipe` / blocking
        // `FlushFileBuffers`) so FFmpeg drains all buffered PCM bytes and immediately receives EOF.
        drop(mic_cap);
        drop(loopback);
        if has_enum {
            unsafe { com_release(enumerator) };
        }
        mic_level_bits.store(0.0_f32.to_bits(), Ordering::Relaxed);
        unsafe {
            let _ = CloseHandle(hpipe);
        }
        if need_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_packet_handles_float32_pcm16_pcm24_surround_and_silent_flag() {
        // 1. Stereo Float32
        let mut raw = Vec::new();
        raw.extend_from_slice(&0.5_f32.to_le_bytes());
        raw.extend_from_slice(&(-0.25_f32).to_le_bytes());
        let mut out = Vec::new();
        convert_packet_to_stereo_f32(
            &raw,
            WasapiMixFormat {
                sample_rate: 48_000,
                channels: 2,
                block_align: 8,
                encoding: WasapiSampleEncoding::Float32,
            },
            1,
            false,
            &mut out,
        );
        assert_eq!(out, vec![0.5, -0.25]);

        // 2. SILENT flag produces exact zeros without reading raw bytes
        out.clear();
        convert_packet_to_stereo_f32(
            &[],
            WasapiMixFormat {
                sample_rate: 48_000,
                channels: 2,
                block_align: 8,
                encoding: WasapiSampleEncoding::Float32,
            },
            3,
            true,
            &mut out,
        );
        assert_eq!(out, vec![0.0; 6]);

        // 3. 5.1 Surround Float32 downmixes center + rear channels into stereo
        let mut raw_51 = Vec::new();
        for s in [0.2_f32, 0.3, 0.4, 0.0, 0.1, -0.1] {
            raw_51.extend_from_slice(&s.to_le_bytes());
        }
        out.clear();
        convert_packet_to_stereo_f32(
            &raw_51,
            WasapiMixFormat {
                sample_rate: 48_000,
                channels: 6,
                block_align: 24,
                encoding: WasapiSampleEncoding::Float32,
            },
            1,
            false,
            &mut out,
        );
        assert!((out[0] - (0.2 + 0.7071 * 0.4 + 0.7071 * 0.1)).abs() < 1e-4);
        assert!((out[1] - (0.3 + 0.7071 * 0.4 - 0.7071 * 0.1)).abs() < 1e-4);

        // 4. Mono PCM16 duplicates into L and R
        let mono_raw = 16384_i16.to_le_bytes();
        out.clear();
        convert_packet_to_stereo_f32(
            &mono_raw,
            WasapiMixFormat {
                sample_rate: 44_100,
                channels: 1,
                block_align: 2,
                encoding: WasapiSampleEncoding::Pcm16,
            },
            1,
            false,
            &mut out,
        );
        assert!((out[0] - 0.5).abs() < 1e-4);
        assert!((out[1] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn stereo_resampler_converts_48khz_to_44100hz_accurately() {
        let mut rs = StereoLinearResampler::new(48_000, 44_100);
        let mut in_buf = Vec::with_capacity(4800 * 2);
        for i in 0..4800usize {
            let t = i as f32 / 48_000.0;
            let s = (std::f32::consts::TAU * 440.0 * t).sin() * 0.5;
            in_buf.push(s);
            in_buf.push(-s);
        }
        let mut out = VecDeque::new();
        rs.process(&in_buf, &mut out);
        // 0.1s at 48 kHz -> ~4410 frames at 44.1 kHz
        assert!(
            (out.len() as isize - 4410).abs() <= 2,
            "expected ~4410 resampled frames, got {}",
            out.len()
        );
        // Verify stereo inversion preserved and non-silent signal
        let peak = out.iter().map(|f| f[0].abs()).fold(0.0_f32, f32::max);
        assert!(peak > 0.45 && peak <= 0.51, "unexpected peak {peak}");
    }

    #[test]
    fn mix_and_encode_s16le_mixes_system_and_mic_with_soft_clipping() {
        let sys = [[0.7_f32, -0.7], [0.25, 0.25]];
        let mic = [[0.8_f32, -0.8], [0.25, -0.25]];
        let mut bytes = Vec::new();
        mix_and_encode_s16le(&sys, Some(&mic), &mut bytes);
        assert_eq!(bytes.len(), 8);
        let l0 = i16::from_le_bytes([bytes[0], bytes[1]]);
        let r0 = i16::from_le_bytes([bytes[2], bytes[3]]);
        let l1 = i16::from_le_bytes([bytes[4], bytes[5]]);
        let r1 = i16::from_le_bytes([bytes[6], bytes[7]]);
        // Overdriven sum (+1.5 / -1.5) soft-clips cleanly below full-scale without wrapping
        assert!(l0 > 30_000 && l0 < 32_767, "l0={l0}");
        assert!(r0 < -30_000 && r0 > -32_767, "r0={r0}");
        // Clean linear region (0.5 and 0.0) stays exact
        assert!((l1 - 16384).abs() <= 1, "l1={l1}");
        assert_eq!(r1, 0);
    }
}
