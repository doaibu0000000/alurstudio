//! Native Windows screen capture, DirectShow device discovery, filmstrip extraction,
//! and frame-accurate trim/export engine backing AlurStudio's CapCut 10.0-matched
//! built-in Screen Recorder.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::screen_recorder_audio::{
    SCREEN_AUDIO_CHANNELS, SCREEN_AUDIO_SAMPLE_RATE, ScreenAudioPipeSession,
    enumerate_wasapi_capture_device_names,
};
use media::decode::decode_video_frame_at;
use media::probe::{fit_even_dimensions, probe_with_ffprobe};
use media::{RgbaFrame, hidden_command};
use timeline::{
    HeadFrameShape, SCREEN_RECORD_DEFAULT_FPS, ScreenRecordCameraMode, ScreenRecordRect,
    ScreenRecordTrimRange,
};

/// Pixel width/height of the live square RGBA webcam preview stream feeding `HeadFrameWindow`.
pub(crate) const WEBCAM_PREVIEW_SIZE_PX: u32 = 240;

/// Discovered Windows DirectShow video & audio capture devices.
#[derive(Debug, Clone, Default)]
pub(crate) struct DshowDeviceInventory {
    pub cameras: Vec<String>,
    pub microphones: Vec<String>,
}

/// Optional camera & microphone configuration passed into `ScreenCaptureSession::start_with_options`.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScreenCaptureOptions {
    pub mic_device: Option<String>,
    pub mic_enabled_live: Option<Arc<AtomicBool>>,
    pub mic_level_bits: Option<Arc<AtomicU32>>,
    pub camera_device: Option<String>,
    pub camera_mode: ScreenRecordCameraMode,
    pub head_frame_rect: Option<ScreenRecordRect>,
    pub head_frame_shape: HeadFrameShape,
}

/// Lock-free / mutex-backed live webcam frame sink shared between `WebcamPreviewStream`
/// (before recording) and `ScreenCaptureSession` (during recording) so `HeadFrameWindow`
/// stays continuously live without double-opening the DirectShow camera device.
#[derive(Default)]
pub(crate) struct WebcamFrameSink {
    latest: Mutex<Option<RgbaFrame>>,
    seq: AtomicU64,
    first_frame_ready: AtomicBool,
}

impl WebcamFrameSink {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn reset(&self) {
        self.first_frame_ready.store(false, Ordering::Release);
        if let Ok(mut guard) = self.latest.lock() {
            *guard = None;
        }
    }

    pub(crate) fn push_frame(&self, frame: RgbaFrame) {
        if let Ok(mut guard) = self.latest.lock() {
            *guard = Some(frame);
        }
        self.seq.fetch_add(1, Ordering::Release);
        self.first_frame_ready.store(true, Ordering::Release);
    }

    pub(crate) fn is_first_frame_ready(&self) -> bool {
        self.first_frame_ready.load(Ordering::Acquire)
    }

    pub(crate) fn current_seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }

    pub(crate) fn take_latest_if_newer(&self, last_seq: &mut u64) -> Option<RgbaFrame> {
        let cur = self.seq.load(Ordering::Acquire);
        if cur == *last_seq {
            return None;
        }
        let guard = self.latest.lock().ok()?;
        let frame = guard.clone()?;
        *last_seq = cur;
        Some(frame)
    }
}

/// Live pre-recording webcam preview stream for `HeadFrameWindow` (`240×240` RGBA at 20 fps).
/// Synchronously releases the DirectShow camera when dropped or stopped so `ScreenCaptureSession`
/// can immediately open the same camera with zero device lock conflict.
pub(crate) struct WebcamPreviewStream {
    camera_name: String,
    child: Arc<Mutex<Option<Child>>>,
    reader_join: Option<JoinHandle<()>>,
}

impl WebcamPreviewStream {
    pub(crate) fn start(
        camera_name: String,
        sink: Arc<WebcamFrameSink>,
        repaint_ctx: Option<eframe::egui::Context>,
    ) -> Option<Self> {
        if camera_name.trim().is_empty() {
            return None;
        }
        #[cfg(target_os = "windows")]
        {
            let mut cmd = hidden_command("ffmpeg");
            cmd.args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-threads",
                "1",
                "-f",
                "dshow",
                "-i",
                &format!("video={camera_name}"),
                "-vf",
                "crop=min(iw\\,ih):min(iw\\,ih),scale=240:240,fps=20",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

            let mut child = cmd.spawn().ok()?;
            let stdout = child.stdout.take()?;
            let child_arc = Arc::new(Mutex::new(Some(child)));
            let reader_join = spawn_raw_rgba_preview_reader(
                stdout,
                WEBCAM_PREVIEW_SIZE_PX,
                WEBCAM_PREVIEW_SIZE_PX,
                sink,
                repaint_ctx,
            );
            Some(Self {
                camera_name,
                child: child_arc,
                reader_join,
            })
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (camera_name, sink, repaint_ctx);
            None
        }
    }

    pub(crate) fn camera_name(&self) -> &str {
        &self.camera_name
    }

    pub(crate) fn stop(&mut self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        if let Some(h) = self.reader_join.take() {
            let _ = h.join();
        }
    }
}

impl Drop for WebcamPreviewStream {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_raw_rgba_preview_reader(
    mut stdout: ChildStdout,
    width: u32,
    height: u32,
    sink: Arc<WebcamFrameSink>,
    repaint_ctx: Option<eframe::egui::Context>,
) -> Option<JoinHandle<()>> {
    let frame_bytes = (width as usize) * (height as usize) * 4;
    std::thread::Builder::new()
        .name("alurstudio-cam-preview".into())
        .spawn(move || {
            let mut buf = vec![0u8; frame_bytes];
            loop {
                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }
                sink.push_frame(RgbaFrame {
                    width,
                    height,
                    rgba: buf.clone(),
                });
                if let Some(ref ctx) = repaint_ctx {
                    ctx.request_repaint();
                }
            }
        })
        .ok()
}

/// Pure Win32 `winmm.dll` (`waveIn*`) live microphone level monitor driving CapCut 10.2's
/// `VideoRecordPanel.qml:222-246` animated `#00C1CD` microphone level capsule with zero
/// `ffmpeg.exe` subprocesses and near-zero idle CPU.
pub(crate) struct MicLevelMonitor {
    device_name: Option<String>,
    stop: Arc<AtomicBool>,
    level_bits: Arc<AtomicU32>,
    join: Option<JoinHandle<()>>,
}

impl MicLevelMonitor {
    pub(crate) fn start(
        device_name: Option<String>,
        repaint_ctx: Option<eframe::egui::Context>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let level_bits = Arc::new(AtomicU32::new(0.0_f32.to_bits()));

        #[cfg(target_os = "windows")]
        let join = {
            let stop_bg = Arc::clone(&stop);
            let level_bg = Arc::clone(&level_bits);
            let dev_name = device_name.clone();
            std::thread::Builder::new()
                .name("alurstudio-rec-mic-meter".into())
                .spawn(move || {
                    run_winmm_mic_level_loop(dev_name.as_deref(), stop_bg, level_bg, repaint_ctx);
                })
                .ok()
        };
        #[cfg(not(target_os = "windows"))]
        let join = {
            let _ = repaint_ctx;
            None
        };

        Self {
            device_name,
            stop,
            level_bits,
            join,
        }
    }

    pub(crate) fn device_name(&self) -> Option<&str> {
        self.device_name.as_deref()
    }

    pub(crate) fn current_level(&self) -> f32 {
        f32::from_bits(self.level_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }
}

impl Drop for MicLevelMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

/// Resolves a DirectShow microphone display name to its matching WinMM `waveIn` device index,
/// falling back to `WAVE_MAPPER` (`0xFFFF_FFFF`) when no substring matches.
pub(crate) fn resolve_winmm_device_id(target_name: Option<&str>, winmm_names: &[String]) -> u32 {
    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    let Some(target) = target_name.map(str::trim).filter(|s| !s.is_empty()) else {
        return WAVE_MAPPER;
    };
    let lower_target = target.to_ascii_lowercase();
    for (idx, cand) in winmm_names.iter().enumerate() {
        let lower_cand = cand.trim().to_ascii_lowercase();
        if !lower_cand.is_empty()
            && (lower_target == lower_cand
                || lower_target.starts_with(&lower_cand)
                || lower_cand.starts_with(&lower_target)
                || lower_target.contains(&lower_cand))
        {
            return idx as u32;
        }
    }
    WAVE_MAPPER
}

#[cfg(target_os = "windows")]
fn run_winmm_mic_level_loop(
    device_name: Option<&str>,
    stop: Arc<AtomicBool>,
    level_bits: Arc<AtomicU32>,
    repaint_ctx: Option<eframe::egui::Context>,
) {
    use std::ffi::c_void;

    const WAVE_FORMAT_PCM: u16 = 1;
    const CALLBACK_NULL: u32 = 0;
    const WHDR_DONE: u32 = 0x0000_0001;
    const MMSYSERR_NOERROR: u32 = 0;

    #[repr(C)]
    struct WaveInCapsW {
        w_mid: u16,
        w_pid: u16,
        v_driver_version: u32,
        sz_pname: [u16; 32],
        dw_formats: u32,
        w_channels: u16,
        w_reserved1: u16,
    }

    #[repr(C)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut u8,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveInGetNumDevs() -> u32;
        fn waveInGetDevCapsW(u_device_id: usize, pwic: *mut WaveInCapsW, cbwic: u32) -> u32;
        fn waveInOpen(
            phwi: *mut *mut c_void,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        fn waveInPrepareHeader(hwi: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInUnprepareHeader(hwi: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInAddBuffer(hwi: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveInStart(hwi: *mut c_void) -> u32;
        fn waveInReset(hwi: *mut c_void) -> u32;
        fn waveInClose(hwi: *mut c_void) -> u32;
    }

    // Enumerate WinMM input device names to match the selected DirectShow mic.
    let mut winmm_names = Vec::new();
    // SAFETY: pure WinMM count/caps query.
    let count = unsafe { waveInGetNumDevs() };
    for idx in 0..count {
        let mut caps = WaveInCapsW {
            w_mid: 0,
            w_pid: 0,
            v_driver_version: 0,
            sz_pname: [0u16; 32],
            dw_formats: 0,
            w_channels: 0,
            w_reserved1: 0,
        };
        // SAFETY: `caps` matches `WAVEINCAPSW`.
        if unsafe {
            waveInGetDevCapsW(
                idx as usize,
                &mut caps,
                std::mem::size_of::<WaveInCapsW>() as u32,
            )
        } == MMSYSERR_NOERROR
        {
            let end = caps
                .sz_pname
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(caps.sz_pname.len());
            winmm_names.push(String::from_utf16_lossy(&caps.sz_pname[..end]));
        } else {
            winmm_names.push(String::new());
        }
    }
    let dev_id = resolve_winmm_device_id(device_name, &winmm_names);

    let fmt = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: 1,
        n_samples_per_sec: 16_000,
        n_avg_bytes_per_sec: 32_000,
        n_block_align: 2,
        w_bits_per_sample: 16,
        cb_size: 0,
    };

    let mut hwi: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid `WaveFormatEx` and out-pointer.
    let open_res = unsafe { waveInOpen(&mut hwi, dev_id, &fmt, 0, 0, CALLBACK_NULL) };
    if open_res != MMSYSERR_NOERROR || hwi.is_null() {
        return;
    }

    const BUF_COUNT: usize = 3;
    const BUF_SAMPLES: usize = 512;
    const BUF_BYTES: usize = BUF_SAMPLES * 2;
    let mut buffers: Vec<Vec<u8>> = (0..BUF_COUNT).map(|_| vec![0u8; BUF_BYTES]).collect();
    let mut hdrs: Vec<WaveHdr> = buffers
        .iter_mut()
        .map(|b| WaveHdr {
            lp_data: b.as_mut_ptr(),
            dw_buffer_length: BUF_BYTES as u32,
            dw_bytes_recorded: 0,
            dw_user: 0,
            dw_flags: 0,
            dw_loops: 0,
            lp_next: std::ptr::null_mut(),
            reserved: 0,
        })
        .collect();
    let hdr_sz = std::mem::size_of::<WaveHdr>() as u32;

    // SAFETY: `buffers` and `hdrs` stay pinned until after `waveInReset` + `waveInUnprepareHeader`.
    unsafe {
        for hdr in &mut hdrs {
            if waveInPrepareHeader(hwi, hdr, hdr_sz) == MMSYSERR_NOERROR {
                let _ = waveInAddBuffer(hwi, hdr, hdr_sz);
            }
        }
        let _ = waveInStart(hwi);
    }

    let mut smoothed = 0.0_f32;
    let mut last_repainted_level = -1.0_f32;
    while !stop.load(Ordering::Acquire) {
        let mut got_any = false;
        for idx in 0..BUF_COUNT {
            if (hdrs[idx].dw_flags & WHDR_DONE) != 0 {
                got_any = true;
                let recorded = (hdrs[idx].dw_bytes_recorded as usize).min(BUF_BYTES);
                let mut sum_sq = 0.0_f64;
                let mut n = 0_usize;
                for pair in buffers[idx][..recorded].chunks_exact(2) {
                    let s = i16::from_le_bytes([pair[0], pair[1]]) as f64 / 32768.0;
                    sum_sq += s * s;
                    n += 1;
                }
                let rms = if n > 0 { (sum_sq / n as f64).sqrt() as f32 } else { 0.0 };
                // Perceptual curve so normal speech fills 35-85% of CapCut's 15px capsule cleanly.
                let target = (rms * 4.5).sqrt().clamp(0.0, 1.0);
                smoothed = if target > smoothed {
                    smoothed * 0.35 + target * 0.65
                } else {
                    smoothed * 0.72 + target * 0.28
                };
                if smoothed < 0.015 {
                    smoothed = 0.0;
                }
                level_bits.store(smoothed.to_bits(), Ordering::Relaxed);
                if (smoothed - last_repainted_level).abs() >= 0.02 {
                    last_repainted_level = smoothed;
                    if let Some(ref ctx) = repaint_ctx {
                        ctx.request_repaint();
                    }
                }
                hdrs[idx].dw_bytes_recorded = 0;
                hdrs[idx].dw_flags &= !WHDR_DONE;
                // SAFETY: header already prepared and returned by driver.
                unsafe {
                    let _ = waveInAddBuffer(hwi, &mut hdrs[idx], hdr_sz);
                }
            }
        }
        if !got_any {
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    // SAFETY: stop capture and unprepare all headers before freeing `buffers`.
    unsafe {
        let _ = waveInReset(hwi);
        for hdr in &mut hdrs {
            let _ = waveInUnprepareHeader(hwi, hdr, hdr_sz);
        }
        let _ = waveInClose(hwi);
    }
    level_bits.store(0.0_f32.to_bits(), Ordering::Relaxed);
}

/// Computes normalized `[x_norm, y_norm, w_norm, h_norm]` of `head_frame` inside `capture`.
pub(crate) fn normalize_head_frame_rect(
    head_frame: ScreenRecordRect,
    capture: ScreenRecordRect,
) -> [f32; 4] {
    let cw = capture.w.max(1) as f32;
    let ch = capture.h.max(1) as f32;
    [
        ((head_frame.x - capture.x) as f32 / cw).clamp(0.0, 1.0),
        ((head_frame.y - capture.y) as f32 / ch).clamp(0.0, 1.0),
        (head_frame.w as f32 / cw).clamp(0.05, 1.0),
        (head_frame.h as f32 / ch).clamp(0.05, 1.0),
    ]
}

/// Writes a fast anti-aliased grayscale circular alpha mask (`P5` PGM) for FFmpeg `alphamerge`
/// single-track circular webcam overlays (`< 1 ms`, zero external crates).
pub(crate) fn write_circle_mask_pgm(path: &Path, width: u32, height: u32) -> Result<(), String> {
    let w = width.max(2);
    let h = height.max(2);
    let mut data = Vec::with_capacity((w * h) as usize + 32);
    data.extend_from_slice(format!("P5\n{w} {h}\n255\n").as_bytes());
    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;
    let r = (w.min(h) as f32) * 0.5 - 0.5;
    for y in 0..h {
        let dy = y as f32 - cy;
        for x in 0..w {
            let dx = x as f32 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = ((r + 0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            data.push(alpha);
        }
    }
    std::fs::write(path, data).map_err(|e| format!("Failed to write circle mask: {e}"))
}

/// Metadata for a finished, finalized screen recording MP4 file.
#[derive(Debug, Clone)]
pub(crate) struct CompletedRecording {
    pub path: PathBuf,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    /// Optional separate camera track MP4 recorded in `SeparateTracks` mode.
    pub camera_path: Option<PathBuf>,
    /// Normalized `[x_norm, y_norm, w_norm, h_norm]` of `HeadFrameWindow` inside capture rect.
    pub camera_rect_norm: Option<[f32; 4]>,
    /// True when `HeadFrameShape::Circle` was selected during recording.
    pub camera_is_circle: bool,
    /// True when camera capture was active (single-track or separate-tracks).
    pub has_camera: bool,
    /// True when microphone voice capture was enabled (drives CapCut 10.2 recommended tool buckets).
    pub has_audio: bool,
    /// True when the recorded MP4 actually contains an audio track (Windows System Audio loopback
    /// and/or Microphone), driving `RecordPlaybackWindow` synchronized audio playback.
    pub has_audio_stream: bool,
}

/// Active FFmpeg `gdigrab` screen capture session supporting Windows WASAPI Loopback system audio
/// + optional live-toggleable Microphone mixing, multi-segment Pause/Resume, single-track or
/// separate-tracks webcam capture, live `HeadFrameWindow` stdout preview tee, and graceful `q\n`
/// shutdown so MP4 `moov` atoms and AAC audio tracks are always written cleanly.
pub(crate) struct ScreenCaptureSession {
    phys_rect: ScreenRecordRect,
    phys_head_frame: Option<ScreenRecordRect>,
    camera_rect_norm: Option<[f32; 4]>,
    fps: u32,
    mic_device: Option<String>,
    mic_enabled_live: Arc<AtomicBool>,
    mic_level_bits: Arc<AtomicU32>,
    camera_device: Option<String>,
    camera_mode: ScreenRecordCameraMode,
    head_frame_shape: HeadFrameShape,
    circle_mask_path: Option<PathBuf>,
    session_dir: PathBuf,
    final_path: PathBuf,
    final_camera_path: PathBuf,
    segments: Vec<PathBuf>,
    camera_segments: Vec<PathBuf>,
    active_child: Option<Child>,
    active_audio_pipe: Option<ScreenAudioPipeSession>,
    active_preview_join: Option<JoinHandle<()>>,
    active_segment: Option<PathBuf>,
    active_camera_segment: Option<PathBuf>,
    preview_sink: Option<Arc<WebcamFrameSink>>,
    repaint_ctx: Option<eframe::egui::Context>,
    next_segment_idx: usize,
}

impl ScreenCaptureSession {
    /// Starts recording the given logical capture rect at display scale `ppp` (screen + optional mic).
    #[cfg(test)]
    pub(crate) fn start(
        logical_rect: ScreenRecordRect,
        ppp: f32,
        mic_device: Option<String>,
    ) -> Result<Self, String> {
        Self::start_with_options(
            logical_rect,
            ppp,
            ScreenCaptureOptions {
                mic_device,
                ..Default::default()
            },
            None,
            None,
        )
    }

    /// Starts recording with full CapCut 10.2 camera mode (`SeparateTracks` / `SingleTrack`),
    /// `HeadFrameWindow` geometry/shape, optional microphone, and live preview tee sink.
    pub(crate) fn start_with_options(
        logical_rect: ScreenRecordRect,
        ppp: f32,
        options: ScreenCaptureOptions,
        preview_sink: Option<Arc<WebcamFrameSink>>,
        repaint_ctx: Option<eframe::egui::Context>,
    ) -> Result<Self, String> {
        let (screen_pw, screen_ph) = primary_screen_size_physical();
        let scale = ppp.clamp(0.5, 4.0) as f64;
        let phys_rect = timeline::clamp_even_capture_rect(
            logical_rect.x as f64 * scale,
            logical_rect.y as f64 * scale,
            logical_rect.w as f64 * scale,
            logical_rect.h as f64 * scale,
            screen_pw as f64,
            screen_ph as f64,
        );

        let camera_device = options
            .camera_device
            .filter(|c| !c.trim().is_empty());
        let mic_device = options.mic_device.filter(|m| !m.trim().is_empty());
        let mic_enabled_live = options
            .mic_enabled_live
            .unwrap_or_else(|| Arc::new(AtomicBool::new(mic_device.is_some())));
        let mic_level_bits = options
            .mic_level_bits
            .unwrap_or_else(|| Arc::new(AtomicU32::new(0.0_f32.to_bits())));

        let (phys_head_frame, camera_rect_norm) = if camera_device.is_some() {
            let logical_hf = options
                .head_frame_rect
                .or_else(|| timeline::default_head_frame_rect(logical_rect))
                .unwrap_or_else(|| {
                    ScreenRecordRect::new(logical_rect.x + 10, logical_rect.y + 10, 100, 100)
                });
            let norm = normalize_head_frame_rect(logical_hf, logical_rect);
            let hf_w = (((logical_hf.w as f64 * scale).round() as i32).max(64) / 2) * 2;
            let hf_h = (((logical_hf.h as f64 * scale).round() as i32).max(64) / 2) * 2;
            let hf_x = (logical_hf.x as f64 * scale).round() as i32;
            let hf_y = (logical_hf.y as f64 * scale).round() as i32;
            (Some(ScreenRecordRect::new(hf_x, hf_y, hf_w, hf_h)), Some(norm))
        } else {
            (None, None)
        };

        let recordings_root = recordings_storage_dir();
        std::fs::create_dir_all(&recordings_root)
            .map_err(|e| format!("Could not create recordings folder: {e}"))?;

        let stamp = unix_millis();
        let session_dir = recordings_root.join(format!(".session_{stamp}"));
        std::fs::create_dir_all(&session_dir)
            .map_err(|e| format!("Could not create capture session folder: {e}"))?;
        let final_path = recordings_root.join(format!("screen_{stamp}.mp4"));
        let final_camera_path = recordings_root.join(format!("camera_{stamp}.mp4"));

        let circle_mask_path = if camera_device.is_some()
            && options.camera_mode == ScreenRecordCameraMode::SingleTrack
            && options.head_frame_shape == HeadFrameShape::Circle
        {
            if let Some(hf) = phys_head_frame {
                let mp = session_dir.join("head_circle_mask.pgm");
                write_circle_mask_pgm(&mp, hf.w as u32, hf.h as u32)?;
                Some(mp)
            } else {
                None
            }
        } else {
            None
        };

        let mut session = Self {
            phys_rect,
            phys_head_frame,
            camera_rect_norm,
            fps: SCREEN_RECORD_DEFAULT_FPS,
            mic_device,
            mic_enabled_live,
            mic_level_bits,
            camera_device,
            camera_mode: options.camera_mode,
            head_frame_shape: options.head_frame_shape,
            circle_mask_path,
            session_dir,
            final_path,
            final_camera_path,
            segments: Vec::new(),
            camera_segments: Vec::new(),
            active_child: None,
            active_audio_pipe: None,
            active_preview_join: None,
            active_segment: None,
            active_camera_segment: None,
            preview_sink,
            repaint_ctx,
            next_segment_idx: 0,
        };
        session.spawn_next_segment()?;
        Ok(session)
    }

    /// Gracefully stops the currently recording FFmpeg segment and keeps it for later concat.
    pub(crate) fn pause(&mut self) -> Result<(), String> {
        self.stop_active_segment()
    }

    /// Starts a new recording segment after a pause.
    pub(crate) fn resume(&mut self) -> Result<(), String> {
        if self.active_child.is_some() {
            return Ok(());
        }
        self.spawn_next_segment()
    }

    /// Gracefully stops recording, stitches multi-segment pauses into a single MP4 (and optional
    /// separate camera MP4), and probes metadata.
    pub(crate) fn finish(mut self) -> Result<CompletedRecording, String> {
        self.stop_active_segment()?;

        let valid_segments: Vec<PathBuf> = self
            .segments
            .iter()
            .filter(|p| std::fs::metadata(p).map(|m| m.len() > 512).unwrap_or(false))
            .cloned()
            .collect();

        if valid_segments.is_empty() {
            let _ = std::fs::remove_dir_all(&self.session_dir);
            return Err("Couldn't record: no video frames were captured.".to_string());
        }

        finalize_segments_to_mp4(
            &valid_segments,
            &self.session_dir,
            "concat_list.txt",
            &self.final_path,
        )?;

        let valid_cam_segments: Vec<PathBuf> = self
            .camera_segments
            .iter()
            .filter(|p| std::fs::metadata(p).map(|m| m.len() > 512).unwrap_or(false))
            .cloned()
            .collect();

        let camera_path = if !valid_cam_segments.is_empty() {
            if finalize_segments_to_mp4(
                &valid_cam_segments,
                &self.session_dir,
                "concat_cam_list.txt",
                &self.final_camera_path,
            )
            .is_ok()
            {
                Some(self.final_camera_path.clone())
            } else {
                None
            }
        } else {
            None
        };

        let _ = std::fs::remove_dir_all(&self.session_dir);

        let (dur, w, h, fps) = probe_with_ffprobe(&self.final_path);
        let has_audio_stream = probe_has_audio_stream(&self.final_path);
        Ok(CompletedRecording {
            path: self.final_path.clone(),
            duration_secs: dur.max(0.2),
            width: if w > 0 { w } else { self.phys_rect.w as u32 },
            height: if h > 0 { h } else { self.phys_rect.h as u32 },
            fps: if fps > 0.5 {
                fps
            } else {
                SCREEN_RECORD_DEFAULT_FPS as f32
            },
            has_camera: self.camera_device.is_some(),
            has_audio: self.mic_device.is_some(),
            has_audio_stream,
            camera_path,
            camera_rect_norm: self.camera_rect_norm,
            camera_is_circle: self.head_frame_shape == HeadFrameShape::Circle,
        })
    }

    /// Aborts the recording session and removes all temporary files.
    pub(crate) fn cancel(mut self) {
        if let Some(ref pipe) = self.active_audio_pipe {
            pipe.signal_stop();
        }
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(pipe) = self.active_audio_pipe.take() {
            pipe.finish();
        }
        if let Some(h) = self.active_preview_join.take() {
            let _ = h.join();
        }
        let _ = std::fs::remove_dir_all(&self.session_dir);
    }

    fn spawn_next_segment(&mut self) -> Result<(), String> {
        let seg_idx = self.next_segment_idx;
        let seg_path = self.session_dir.join(format!("seg_{seg_idx:03}.mp4"));
        let separate_cam_path = if self.camera_device.is_some()
            && self.camera_mode == ScreenRecordCameraMode::SeparateTracks
        {
            Some(self.session_dir.join(format!("cam_seg_{seg_idx:03}.mp4")))
        } else {
            None
        };
        self.next_segment_idx += 1;

        let mut cmd = hidden_command("ffmpeg");
        cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);

        let mut wants_preview_stdout = false;
        let mut spawned_audio_pipe: Option<ScreenAudioPipeSession> = None;
        let cam_status_tag = if self.camera_device.is_some() {
            "open"
        } else {
            "close"
        };
        let mic_status_tag = if self.mic_device.is_some()
            || self.mic_enabled_live.load(Ordering::Acquire)
        {
            "open"
        } else {
            "close"
        };

        #[cfg(target_os = "windows")]
        {
            // Input 0: Desktop region capture (`gdigrab`, 30 fps)
            cmd.args([
                "-thread_queue_size",
                "1024",
                "-f",
                "gdigrab",
                "-framerate",
                &self.fps.to_string(),
                "-draw_mouse",
                "1",
                "-offset_x",
                &self.phys_rect.x.to_string(),
                "-offset_y",
                &self.phys_rect.y.to_string(),
                "-video_size",
                &format!("{}x{}", self.phys_rect.w, self.phys_rect.h),
                "-i",
                "desktop",
            ]);

            // Input 1: Continuous Windows System Audio (WASAPI Loopback) + optional live Microphone
            // mixer streamed at `44100 Hz` stereo `s16le` over an overlapped Windows Named Pipe,
            // matching CapCut 10.2 (`TEWindowsAudioRecord.cpp` + `screen_audio_track_`).
            let mut next_input_idx: usize = 1;
            let sys_audio_idx = match ScreenAudioPipeSession::start(
                self.mic_device.clone(),
                Arc::clone(&self.mic_enabled_live),
                Arc::clone(&self.mic_level_bits),
                self.repaint_ctx.clone(),
            ) {
                Ok(pipe) => {
                    let idx = next_input_idx;
                    next_input_idx += 1;
                    cmd.args([
                        "-thread_queue_size",
                        "1024",
                        "-f",
                        "s16le",
                        "-ar",
                        &SCREEN_AUDIO_SAMPLE_RATE.to_string(),
                        "-ac",
                        &SCREEN_AUDIO_CHANNELS.to_string(),
                        "-i",
                        pipe.pipe_name(),
                    ]);
                    spawned_audio_pipe = Some(pipe);
                    Some(idx)
                }
                Err(_) => None,
            };

            let cam_input_idx = if let Some(ref cam) = self.camera_device {
                let idx = next_input_idx;
                next_input_idx += 1;
                cmd.args([
                    "-thread_queue_size",
                    "256",
                    "-f",
                    "dshow",
                    "-i",
                    &format!("video={cam}"),
                ]);
                Some(idx)
            } else {
                None
            };
            let mask_input_idx = if let Some(ref mask_path) = self.circle_mask_path {
                let idx = next_input_idx;
                cmd.args(["-loop", "1", "-i"]);
                cmd.arg(mask_path);
                Some(idx)
            } else {
                None
            };

            let append_video_encode_args = |c: &mut std::process::Command| {
                // Match CapCut 10.2 `ffprobe` (`h264 Main`, `yuv420p`, `bt709`, low-latency fast encode).
                c.args([
                    "-c:v",
                    "libx264",
                    "-preset",
                    "superfast",
                    "-tune",
                    "zerolatency",
                    "-profile:v",
                    "main",
                    "-crf",
                    "20",
                    "-pix_fmt",
                    "yuv420p",
                    "-colorspace",
                    "bt709",
                    "-color_primaries",
                    "bt709",
                    "-color_trc",
                    "bt709",
                    "-threads",
                    "2",
                ]);
            };
            let append_audio_encode_args = |c: &mut std::process::Command| {
                // Match CapCut 10.2 `ffprobe` (`aac (LC)`, `44100 Hz`, `stereo`, `fltp`).
                c.args([
                    "-c:a",
                    "aac",
                    "-ar",
                    &SCREEN_AUDIO_SAMPLE_RATE.to_string(),
                    "-ac",
                    &SCREEN_AUDIO_CHANNELS.to_string(),
                    "-b:a",
                    "192k",
                ]);
            };

            if let Some(cidx) = cam_input_idx {
                let tee_preview = self.preview_sink.is_some();
                if tee_preview {
                    wants_preview_stdout = true;
                }
                match self.camera_mode {
                    ScreenRecordCameraMode::SeparateTracks => {
                        let fc = if tee_preview {
                            format!(
                                "[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),split=2[cam_enc][cam_p];\
                                 [cam_enc]scale=480:480[cam_out];\
                                 [cam_p]scale=240:240,fps=15[cam_prev]"
                            )
                        } else {
                            format!("[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),scale=480:480[cam_out]")
                        };
                        cmd.args(["-filter_complex", &fc]);

                        // Output 1: Clean screen video + WASAPI System Audio (& optional live Mic)
                        cmd.args(["-map", "0:v:0"]);
                        if let Some(aidx) = sys_audio_idx {
                            cmd.args(["-map", &format!("{aidx}:a:0")]);
                        }
                        append_video_encode_args(&mut cmd);
                        if sys_audio_idx.is_some() {
                            append_audio_encode_args(&mut cmd);
                        }
                        cmd.args([
                            "-metadata",
                            "is_screen_recording=true",
                            "-metadata",
                            &format!("front_camera_status={cam_status_tag}"),
                            "-metadata",
                            &format!("microphone_status={mic_status_tag}"),
                            "-metadata",
                            "Mouse_cursor=close",
                            "-movflags",
                            "+faststart",
                        ])
                        .arg(&seg_path);

                        // Output 2: Separate camera track MP4
                        if let Some(ref cam_seg) = separate_cam_path {
                            cmd.args(["-map", "[cam_out]"]);
                            append_video_encode_args(&mut cmd);
                            cmd.args(["-movflags", "+faststart"]).arg(cam_seg);
                        }

                        // Output 3: Live 240×240 RGBA preview stream for `HeadFrameWindow`
                        if tee_preview {
                            cmd.args([
                                "-map", "[cam_prev]", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
                            ]);
                        }
                    }
                    ScreenRecordCameraMode::SingleTrack => {
                        let hf = self
                            .phys_head_frame
                            .or_else(|| timeline::default_head_frame_rect(self.phys_rect))
                            .unwrap_or_else(|| {
                                ScreenRecordRect::new(
                                    self.phys_rect.x + 10,
                                    self.phys_rect.y + 10,
                                    100,
                                    100,
                                )
                            });
                        let ox = (hf.x - self.phys_rect.x).clamp(0, (self.phys_rect.w - hf.w).max(0));
                        let oy = (hf.y - self.phys_rect.y).clamp(0, (self.phys_rect.h - hf.h).max(0));
                        let (hw, hh) = (hf.w.max(64), hf.h.max(64));

                        let fc = if let Some(midx) = mask_input_idx {
                            if tee_preview {
                                format!(
                                    "[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),split=2[cam_a][cam_p];\
                                     [cam_a]scale={hw}:{hh},format=rgba[cam_s];\
                                     [{midx}:v]format=gray[m];\
                                     [cam_s][m]alphamerge[cam_ov];\
                                     [0:v][cam_ov]overlay=x={ox}:y={oy}:shortest=1[comp_out];\
                                     [cam_p]scale=240:240,fps=15[cam_prev]"
                                )
                            } else {
                                format!(
                                    "[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),scale={hw}:{hh},format=rgba[cam_s];\
                                     [{midx}:v]format=gray[m];\
                                     [cam_s][m]alphamerge[cam_ov];\
                                     [0:v][cam_ov]overlay=x={ox}:y={oy}:shortest=1[comp_out]"
                                )
                            }
                        } else if tee_preview {
                            format!(
                                "[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),split=2[cam_a][cam_p];\
                                 [cam_a]scale={hw}:{hh}[cam_ov];\
                                 [0:v][cam_ov]overlay=x={ox}:y={oy}:shortest=1[comp_out];\
                                 [cam_p]scale=240:240,fps=15[cam_prev]"
                            )
                        } else {
                            format!(
                                "[{cidx}:v]crop=min(iw\\,ih):min(iw\\,ih),scale={hw}:{hh}[cam_ov];\
                                 [0:v][cam_ov]overlay=x={ox}:y={oy}:shortest=1[comp_out]"
                            )
                        };

                        cmd.args(["-filter_complex", &fc, "-map", "[comp_out]"]);
                        if let Some(aidx) = sys_audio_idx {
                            cmd.args(["-map", &format!("{aidx}:a:0")]);
                        }
                        append_video_encode_args(&mut cmd);
                        if sys_audio_idx.is_some() {
                            append_audio_encode_args(&mut cmd);
                        }
                        cmd.args([
                            "-metadata",
                            "is_screen_recording=true",
                            "-metadata",
                            &format!("front_camera_status={cam_status_tag}"),
                            "-metadata",
                            &format!("microphone_status={mic_status_tag}"),
                            "-metadata",
                            "Mouse_cursor=close",
                            "-movflags",
                            "+faststart",
                        ])
                        .arg(&seg_path);

                        if tee_preview {
                            cmd.args([
                                "-map", "[cam_prev]", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
                            ]);
                        }
                    }
                }
            } else {
                cmd.args(["-map", "0:v:0"]);
                if let Some(aidx) = sys_audio_idx {
                    cmd.args(["-map", &format!("{aidx}:a:0")]);
                }
                append_video_encode_args(&mut cmd);
                if sys_audio_idx.is_some() {
                    append_audio_encode_args(&mut cmd);
                }
                cmd.args([
                    "-metadata",
                    "is_screen_recording=true",
                    "-metadata",
                    &format!("front_camera_status={cam_status_tag}"),
                    "-metadata",
                    &format!("microphone_status={mic_status_tag}"),
                    "-metadata",
                    "Mouse_cursor=close",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&seg_path);
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (cam_status_tag, mic_status_tag);
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                &format!(
                    "color=c=#18181b:s={}x{}:r={}",
                    self.phys_rect.w, self.phys_rect.h, self.fps
                ),
                "-f",
                "lavfi",
                "-i",
                "anullsrc=channel_layout=stereo:sample_rate=44100",
                "-shortest",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-crf",
                "22",
                "-pix_fmt",
                "yuv420p",
                "-threads",
                "1",
                "-c:a",
                "aac",
                "-ar",
                "44100",
                "-ac",
                "2",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
            ])
            .arg(&seg_path);
        }

        cmd.stdin(Stdio::piped())
            .stdout(if wants_preview_stdout {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::null());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                if let Some(pipe) = spawned_audio_pipe.take() {
                    pipe.finish();
                }
                return Err(format!("Couldn't start FFmpeg screen capture: {e}"));
            }
        };
        if wants_preview_stdout {
            if let (Some(stdout), Some(sink)) = (child.stdout.take(), self.preview_sink.clone()) {
                self.active_preview_join = spawn_raw_rgba_preview_reader(
                    stdout,
                    WEBCAM_PREVIEW_SIZE_PX,
                    WEBCAM_PREVIEW_SIZE_PX,
                    sink,
                    self.repaint_ctx.clone(),
                );
            }
        }
        self.active_child = Some(child);
        self.active_audio_pipe = spawned_audio_pipe;
        self.active_segment = Some(seg_path);
        self.active_camera_segment = separate_cam_path;
        Ok(())
    }

    fn stop_active_segment(&mut self) -> Result<(), String> {
        let Some(mut child) = self.active_child.take() else {
            if let Some(pipe) = self.active_audio_pipe.take() {
                pipe.finish();
            }
            return Ok(());
        };
        let seg_path = self.active_segment.take();
        let cam_seg_path = self.active_camera_segment.take();

        // Signal WASAPI audio pump to stop & close pipe (EOF) right alongside `q\n` so both
        // video (`gdigrab`) and audio (`s16le` pipe) terminate cleanly on the exact same timestamp.
        if let Some(ref pipe) = self.active_audio_pipe {
            pipe.signal_stop();
        }
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }

        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
            }
        }

        if let Some(pipe) = self.active_audio_pipe.take() {
            pipe.finish();
        }
        if let Some(h) = self.active_preview_join.take() {
            let _ = h.join();
        }
        if let Some(path) = seg_path {
            self.segments.push(path);
        }
        if let Some(cpath) = cam_seg_path {
            self.camera_segments.push(cpath);
        }
        Ok(())
    }
}

/// Probes whether `path` contains at least one audio stream via `ffprobe`.
pub(crate) fn probe_has_audio_stream(path: &Path) -> bool {
    let Ok(out) = hidden_command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
    else {
        return false;
    };
    out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "audio"
}

fn finalize_segments_to_mp4(
    valid_segments: &[PathBuf],
    session_dir: &Path,
    manifest_name: &str,
    dest_path: &Path,
) -> Result<(), String> {
    if valid_segments.len() == 1 {
        if std::fs::rename(&valid_segments[0], dest_path).is_err() {
            std::fs::copy(&valid_segments[0], dest_path)
                .map_err(|e| format!("Failed to finalize screen recording: {e}"))?;
        }
        return Ok(());
    }
    let list_path = session_dir.join(manifest_name);
    let mut list_content = String::new();
    for seg in valid_segments {
        let escaped = seg.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
        list_content.push_str(&format!("file '{escaped}'\n"));
    }
    std::fs::write(&list_path, list_content)
        .map_err(|e| format!("Failed to write concat manifest: {e}"))?;

    let status = hidden_command("ffmpeg")
        .args([
            "-y", "-hide_banner", "-loglevel", "error", "-threads", "1", "-f", "concat", "-safe",
            "0", "-i",
        ])
        .arg(&list_path)
        .args(["-c", "copy", "-movflags", "+faststart"])
        .arg(dest_path)
        .status()
        .map_err(|e| format!("Failed to launch FFmpeg concat: {e}"))?;
    if !status.success() {
        return Err("Failed to merge paused screen recording segments.".to_string());
    }
    Ok(())
}

impl Drop for ScreenCaptureSession {
    fn drop(&mut self) {
        if let Some(ref pipe) = self.active_audio_pipe {
            pipe.signal_stop();
        }
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(pipe) = self.active_audio_pipe.take() {
            pipe.finish();
        }
        if let Some(h) = self.active_preview_join.take() {
            let _ = h.join();
        }
    }
}

/// Exports the recorded video (full fast copy or frame-accurate trimmed re-encode) to `dest_path`.
pub(crate) fn export_trimmed_recording(
    src_path: &Path,
    dest_path: &Path,
    trim: ScreenRecordTrimRange,
) -> Result<PathBuf, String> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not prepare destination folder: {e}"))?;
    }

    if !trim.needs_trim {
        if src_path != dest_path {
            std::fs::copy(src_path, dest_path)
                .map_err(|e| format!("Failed to save recording copy: {e}"))?;
        }
        return Ok(dest_path.to_path_buf());
    }

    let start = format!("{:.3}", trim.start_secs.max(0.0));
    let dur = format!("{:.3}", trim.trimmed_secs.max(0.1));
    let output = hidden_command("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-threads",
            "1",
            "-ss",
            &start,
            "-i",
        ])
        .arg(src_path)
        .args([
            "-t",
            &dur,
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-profile:v",
            "main",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-threads",
            "2",
            "-c:a",
            "aac",
            "-ar",
            &SCREEN_AUDIO_SAMPLE_RATE.to_string(),
            "-ac",
            &SCREEN_AUDIO_CHANNELS.to_string(),
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ])
        .arg(dest_path)
        .output()
        .map_err(|e| format!("Failed to invoke FFmpeg trim: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Trim export failed: {}", stderr.trim()));
    }
    Ok(dest_path.to_path_buf())
}

/// Decodes `count` evenly spaced thumbnails (`96×54`) for `RecordPlaybackWindow`'s filmstrip bar.
/// Uses a single in-process Windows Media Foundation (`MfVideoReader`, zero `ffmpeg.exe` spawn)
/// sequential pass first (~40 ms), falling back to `decode_video_frame_at` only when unavailable.
pub(crate) fn extract_filmstrip_thumbnails(
    path: &Path,
    duration_secs: f64,
    count: usize,
) -> Vec<RgbaFrame> {
    let n = count.clamp(1, 16);
    let dur = duration_secs.max(0.1);
    let mut frames = Vec::with_capacity(n);

    #[cfg(target_os = "windows")]
    if let Some(path_str) = path.to_str() {
        if let Some(mut reader) = media::mf_video::MfVideoReader::open(path_str, 0.0) {
            let mut buf = vec![0u8; 96 * 54 * 4];
            for i in 0..n {
                let frac = if n == 1 {
                    0.0
                } else {
                    (i as f64 + 0.5) / n as f64
                };
                let ts = (frac * dur).min((dur - 0.04).max(0.0));
                if reader
                    .read_next_rgba_frame(Some((ts - 0.025).max(0.0)), 96, 54, &mut buf)
                    .is_some()
                {
                    frames.push(RgbaFrame {
                        width: 96,
                        height: 54,
                        rgba: buf.clone(),
                    });
                } else if let Some(last) = frames.last().cloned() {
                    frames.push(last);
                }
            }
            if !frames.is_empty() {
                return frames;
            }
        }
    }

    for i in 0..n {
        let frac = if n == 1 {
            0.0
        } else {
            (i as f64 + 0.5) / n as f64
        };
        let ts = (frac * dur).min((dur - 0.04).max(0.0));
        if let Some(frame) = decode_video_frame_at(path, ts, Some((96, 54))) {
            frames.push(frame);
        }
    }
    frames
}

/// Decodes a single preview frame for `RecordPlaybackWindow`'s 16:9 stage.
/// Uses fast in-process Windows Media Foundation (`MfVideoReader`, zero `ffmpeg.exe` spawn)
/// first and falls back cleanly to `decode_video_frame_at` if MF cannot open the container.
pub(crate) fn decode_review_preview_frame(
    path: &Path,
    time_secs: f64,
    src_w: u32,
    src_h: u32,
) -> Option<RgbaFrame> {
    let target = fit_even_dimensions(src_w, src_h, 720).or(Some((640, 360)));
    let ts = time_secs.max(0.0);
    #[cfg(target_os = "windows")]
    if let (Some((tw, th)), Some(path_str)) = (target, path.to_str()) {
        if let Some(mut reader) = media::mf_video::MfVideoReader::open(path_str, ts) {
            let mut rgba = vec![0u8; (tw as usize) * (th as usize) * 4];
            if reader
                .read_next_rgba_frame(Some((ts - 0.025).max(0.0)), tw, th, &mut rgba)
                .is_some()
            {
                return Some(RgbaFrame {
                    width: tw,
                    height: th,
                    rgba,
                });
            }
        }
    }
    decode_video_frame_at(path, ts, target)
}

/// Enumerates Windows DirectShow camera & microphone devices (augmented by active WASAPI
/// capture endpoints) without failing if none exist.
pub(crate) fn enumerate_dshow_devices() -> DshowDeviceInventory {
    let mut inv = DshowDeviceInventory::default();
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = hidden_command("ffmpeg")
            .args([
                "-hide_banner",
                "-list_devices",
                "true",
                "-f",
                "dshow",
                "-i",
                "dummy",
            ])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            inv = parse_dshow_device_list(&stderr);
        }
        for wasapi_mic in enumerate_wasapi_capture_device_names() {
            if !inv
                .microphones
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&wasapi_mic))
            {
                inv.microphones.push(wasapi_mic);
            }
        }
    }
    inv
}

/// Parses FFmpeg DirectShow `-list_devices true` output into camera and microphone lists.
pub(crate) fn parse_dshow_device_list(stderr: &str) -> DshowDeviceInventory {
    let mut inv = DshowDeviceInventory::default();
    for line in stderr.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Alternative name") {
            continue;
        }
        let Some(first_q) = trimmed.find('"') else {
            continue;
        };
        let rest = &trimmed[first_q + 1..];
        let Some(end_q) = rest.find('"') else {
            continue;
        };
        let name = rest[..end_q].trim();
        if name.is_empty() {
            continue;
        }
        let after = &rest[end_q + 1..];
        if after.contains("(video)") {
            inv.cameras.push(name.to_string());
        } else if after.contains("(audio)") {
            inv.microphones.push(name.to_string());
        }
    }
    inv
}

/// Returns the default AlurStudio recordings folder (`%LOCALAPPDATA%\AlurStudio\User Data\Recordings`).
pub(crate) fn recordings_storage_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("AlurStudio")
            .join("User Data")
            .join("Recordings");
    }
    std::env::temp_dir().join("AlurStudioRecordings")
}

/// Returns the default folder for `RecordPlaybackWindow`'s `Download` button.
pub(crate) fn default_download_dir() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = PathBuf::from(&profile).join("Downloads");
        if dl.exists() {
            return dl.to_string_lossy().into_owned();
        }
        let vids = PathBuf::from(&profile).join("Videos");
        if vids.exists() {
            return vids.to_string_lossy().into_owned();
        }
        return profile;
    }
    recordings_storage_dir().to_string_lossy().into_owned()
}

/// Generates a fresh CapCut-style recording filename (`screen_<unix_ms>.mp4`).
pub(crate) fn next_recording_filename() -> String {
    format!("screen_{}.mp4", unix_millis())
}

/// Computes CapCut 10.2's `Download` subfolder name (`<unix_ms>` extracted from `screen_<ts>.mp4`,
/// e.g. `Downloads\1798863803046\screen_1798863803046.mp4` matching `RecordPlaybackViewModel::saveBtn`).
pub(crate) fn download_subfolder_name(src_path: &Path) -> String {
    if let Some(stem) = src_path.file_stem().and_then(|s| s.to_str()) {
        if let Some(rest) = stem.strip_prefix("screen_") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return digits;
            }
        }
    }
    unix_millis().to_string()
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Returns the primary display physical pixel dimensions `(width, height)`.
pub(crate) fn primary_screen_size_physical() -> (u32, u32) {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(n_index: i32) -> i32;
        }
        const SM_CXSCREEN: i32 = 0;
        const SM_CYSCREEN: i32 = 1;
        // SAFETY: `GetSystemMetrics` is a pure Win32 query with constant metric indices.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        if w >= 320 && h >= 240 {
            return (w as u32, h as u32);
        }
    }
    (1920, 1080)
}

/// Returns the primary display logical dimensions `(width, height)` for `pixels_per_point`.
pub(crate) fn primary_screen_size_logical(ppp: f32) -> (f32, f32) {
    let (pw, ph) = primary_screen_size_physical();
    let scale = ppp.clamp(0.5, 4.0);
    (pw as f32 / scale, ph as f32 / scale)
}

/// Sets or clears Win32 `WDA_EXCLUDEFROMCAPTURE` (`0x11` vs `WDA_NONE = 0x00`) on a top-level
/// viewport window found by unique title.
/// Matches live CapCut 10.2 `JY Record Window` / `VideoRecordPanel`: `WDA_NONE` during pre-record
/// region selection (`HoverWindow` / `SelectingRegion`), and `WDA_EXCLUDEFROMCAPTURE` during
/// `Countdown` / `Recording` / `Paused` so `gdigrab` excludes overlays from the recorded video.
#[cfg(target_os = "windows")]
pub(crate) fn set_window_capture_exclusion(
    window_title: &str,
    exclude: bool,
    last_state: (isize, bool),
) -> (isize, bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowDisplayAffinity(hwnd: isize, dw_affinity: u32) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the duration of `FindWindowW`.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 {
        return (0, false);
    }
    if last_state == (hwnd, exclude) {
        return last_state;
    }

    const WDA_NONE: u32 = 0x0000_0000;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    let flag = if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    // SAFETY: `hwnd` is a valid top-level window owned by the current process.
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, flag);
    }
    (hwnd, exclude)
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn set_window_capture_exclusion(
    _window_title: &str,
    exclude: bool,
    last_state: (isize, bool),
) -> (isize, bool) {
    (last_state.0, exclude)
}

/// Binds a floating child overlay (`VideoRecordPanel` / `HeadFrameWindow`) to its owner
/// (`RecordArea`) via Win32 `GWLP_HWNDPARENT` and raises it above the owner without stealing
/// focus, matching CapCut 10.2 `VideoRecordSystemWindow.qml:194-199` (`transientParent = obj`).
/// Guarantees the floating control bar can never fall behind `RecordArea` when the user clicks
/// or drags the selection box.
#[cfg(target_os = "windows")]
pub(crate) fn set_window_owner_above(
    child_title: &str,
    owner_hwnd: isize,
    last_bound: (isize, isize),
) -> (isize, isize) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    if owner_hwnd == 0 {
        return (0, 0);
    }
    let wide: Vec<u16> = OsStr::new(child_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the duration of `FindWindowW`.
    let child_hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if child_hwnd == 0 || child_hwnd == owner_hwnd {
        return (0, 0);
    }
    if last_bound == (child_hwnd, owner_hwnd) {
        return last_bound;
    }

    const GWLP_HWNDPARENT: i32 = -8;
    const HWND_TOPMOST: isize = -1;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    // SAFETY: Both `child_hwnd` and `owner_hwnd` are top-level windows owned by this process.
    unsafe {
        let _ = SetWindowLongPtrW(child_hwnd, GWLP_HWNDPARENT, owner_hwnd);
        let _ = SetWindowPos(
            child_hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    (child_hwnd, owner_hwnd)
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn set_window_owner_above(
    _child_title: &str,
    _owner_hwnd: isize,
    last_bound: (isize, isize),
) -> (isize, isize) {
    last_bound
}

#[cfg(target_os = "windows")]
static OVERLAY_ORIG_WNDPROC: std::sync::atomic::AtomicIsize =
    std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
unsafe extern "system" fn overlay_nccalcsize_wndproc(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CallWindowProcW(
            prev: isize,
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
    }

    const WM_NCCALCSIZE: u32 = 0x0083;
    // Undo winit's `MARKER_UNDECORATED_SHADOW` `+1px` top/bottom `WM_NCCALCSIZE` inset
    // (`params.rgrc[0].top += 1; bottom += 1`), which shifts the entire OpenGL client surface
    // downward by 1 physical pixel (`ClientToScreen(0, 0) == (0, 1)`) and makes the desktop
    // visibly drop down by 1px when `RecordArea` opens. Returning `0` keeps `ClientToScreen(0, 0)`
    // at exact `(0, 0)` (0px shift, matching CapCut 10.2 `JY Record Window` 1:1).
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }

    let orig = OVERLAY_ORIG_WNDPROC.load(Ordering::Acquire);
    if orig != 0 {
        unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
    } else {
        0
    }
}

/// Disables Windows 11 DWM open/close zoom+fade transition animations (`DWMWA_TRANSITIONS_FORCEDISABLED`),
/// disables rounded window corners (`DWMWCP_DONOTROUND`), and removes `winit`'s `+1px` undecorated
/// `WM_NCCALCSIZE` top inset on a floating screen-recorder overlay HWND.
///
/// Called on Frame 0 **while the viewport is still hidden** (`.with_visible(false)`), before
/// `SetWindowRgn` and `ViewportCommand::Visible(true)` reveal it after the first `swap_buffers()`,
/// so `RecordArea`, `VideoRecordPanel`, and `HeadFrameWindow` appear and close instantaneously in
/// a single VSync frame with exact `0px` desktop alignment (matching CapCut 10.2 `JY Record Window`).
///
/// Note: DWM attributes and the `WM_NCCALCSIZE` hook both persist even when `winit` updates
/// `GWL_STYLE` / `GWL_EXSTYLE` during `ShowWindow` or `MousePassthrough` transitions.
#[cfg(target_os = "windows")]
pub(crate) fn configure_overlay_window_no_transitions(
    window_title: &str,
    last_hwnd: isize,
) -> isize {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the `FindWindowW` call.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 || hwnd == last_hwnd {
        return hwnd;
    }

    const GWLP_WNDPROC: i32 = -4;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;
    let disable_transitions: u32 = 1;
    let corner_pref: u32 = DWMWCP_DONOTROUND;

    // SAFETY: `hwnd` is a valid top-level overlay window owned by this process; attribute sizes match Win32 DWM ABI.
    unsafe {
        let hook_ptr = overlay_nccalcsize_wndproc as *const () as isize;
        let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook_ptr);
        if prev != 0 && prev != hook_ptr {
            OVERLAY_ORIG_WNDPROC.store(prev, Ordering::Release);
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &disable_transitions,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref,
            std::mem::size_of::<u32>() as u32,
        );
        // Trigger `WM_NCCALCSIZE` immediately while still hidden so `ClientToScreen(0, 0)` snaps
        // to exact `(0, 0)` before `SetWindowRgn` and Frame 0 `swap_buffers()`.
        let _ = SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    hwnd
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn configure_overlay_window_no_transitions(
    _window_title: &str,
    last_hwnd: isize,
) -> isize {
    last_hwnd
}

/// Captures the primary display (`SM_CXSCREEN` × `SM_CYSCREEN`, physical pixels) as a top-down
/// `RgbaFrame` via pure Win32 GDI `BitBlt(SRCCOPY)` + `GetDIBits` (~8 ms, zero subprocesses).
/// Matches CapCut 10.2 `RecordArea.qml:85-92` (`staticImage` / `VECreator.dll` `screenStaticImage`)
/// so the region selector shows the real bright/dimmed desktop even when the root OpenGL context
/// keeps `.with_transparent(false)` for native Win11 DWM shadow and performance.
pub(crate) fn capture_primary_desktop_rgba() -> Option<RgbaFrame> {
    #[cfg(target_os = "windows")]
    {
        use core::ffi::c_void;

        const SRCCOPY: u32 = 0x00CC_0020;
        const BI_RGB: u32 = 0;
        const DIB_RGB_COLORS: u32 = 0;

        #[repr(C)]
        struct BitmapInfoHeader {
            bi_size: u32,
            bi_width: i32,
            bi_height: i32,
            bi_planes: u16,
            bi_bit_count: u16,
            bi_compression: u32,
            bi_size_image: u32,
            bi_x_pels_per_meter: i32,
            bi_y_pels_per_meter: i32,
            bi_clr_used: u32,
            bi_clr_important: u32,
        }

        #[repr(C)]
        struct BitmapInfo {
            bmi_header: BitmapInfoHeader,
            bmi_colors: [u32; 1],
        }

        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDC(hwnd: isize) -> isize;
            fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
        }

        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn CreateCompatibleDC(hdc: isize) -> isize;
            fn DeleteDC(hdc: isize) -> i32;
            fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
            fn SelectObject(hdc: isize, h: isize) -> isize;
            fn DeleteObject(ho: isize) -> i32;
            fn BitBlt(
                hdc: isize,
                x: i32,
                y: i32,
                cx: i32,
                cy: i32,
                hdc_src: isize,
                x1: i32,
                y1: i32,
                rop: u32,
            ) -> i32;
            fn GetDIBits(
                hdc: isize,
                hbm: isize,
                start: u32,
                c_lines: u32,
                lpv_bits: *mut c_void,
                lpbmi: *mut c_void,
                usage: u32,
            ) -> i32;
        }

        let (pw, ph) = primary_screen_size_physical();
        if pw < 64 || ph < 64 {
            return None;
        }

        // SAFETY: All GDI handles (`screen_dc`, `mem_dc`, `hbmp`, `old_obj`) are checked for 0
        // and explicitly restored/released on every exit path.
        unsafe {
            let screen_dc = GetDC(0);
            if screen_dc == 0 {
                return None;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc == 0 {
                let _ = ReleaseDC(0, screen_dc);
                return None;
            }
            let hbmp = CreateCompatibleBitmap(screen_dc, pw as i32, ph as i32);
            if hbmp == 0 {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(0, screen_dc);
                return None;
            }
            let old_obj = SelectObject(mem_dc, hbmp);
            let blt_ok = BitBlt(
                mem_dc,
                0,
                0,
                pw as i32,
                ph as i32,
                screen_dc,
                0,
                0,
                SRCCOPY,
            ) != 0;
            // Deselect `hbmp` from `mem_dc` BEFORE `GetDIBits` per Win32 GDI specification.
            let _ = SelectObject(mem_dc, old_obj);

            let mut rgba = vec![0u8; (pw as usize) * (ph as usize) * 4];
            let mut bi = BitmapInfo {
                bmi_header: BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    bi_width: pw as i32,
                    bi_height: -(ph as i32), // Top-down DIB
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: BI_RGB,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [0],
            };

            let scanlines = if blt_ok {
                GetDIBits(
                    mem_dc,
                    hbmp,
                    0,
                    ph,
                    rgba.as_mut_ptr().cast::<c_void>(),
                    (&mut bi as *mut BitmapInfo).cast::<c_void>(),
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };

            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(0, screen_dc);

            if !blt_ok || scanlines == 0 {
                return None;
            }

            // Convert Windows BGRA DIB pixels to opaque RGBA in-place.
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }

            Some(RgbaFrame {
                width: pw,
                height: ph,
                rgba,
            })
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Hardware Win32 DWM clipping region shape (`SetWindowRgn`) matching CapCut 10.2 `FusionUI.dll`
/// (`setWindowRgn` / `CreateEllipticRgn` / `SetWindowRgn`). Physically excludes unused transparent
/// areas of floating overlay HWNDs so opaque OpenGL swapchains never show black corners or cover
/// the live desktop during `Countdown`, `Recording`, or `Paused`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WindowRegionShape {
    /// Clears any clipping region (`SetWindowRgn(hwnd, 0, 1)`) for full-window rendering.
    FullRect,
    /// Union of physical `(x, y, w, h, radius_px)` rounded rectangles (`radius_px == 0` -> rect).
    RoundedRects(Vec<(i32, i32, i32, i32, i32)>),
    /// Cutout region for `RecordArea` during `Countdown`, `Recording`, and `Paused`:
    /// 4 white border strips + `sizeRec` badge pill + optional `240×240` countdown circle.
    RecordFrameCutout {
        border_strips: [(i32, i32, i32, i32); 4],
        badge_rect: (i32, i32, i32, i32, i32),
        countdown_circle: Option<(i32, i32, i32)>,
    },
    /// Cutout region for `HeadFrameWindow` webcam PiP (Circle or Rounded Rectangle, plus optional
    /// hover `1px` border strips, 4 corner resize circles, and bottom `115×40` control pill).
    HeadFrame {
        inner: (i32, i32, i32, i32),
        is_circle: bool,
        rect_radius_px: i32,
        hover_border_strips: Option<[(i32, i32, i32, i32); 4]>,
        hover_corner_dots: Option<[(i32, i32, i32); 4]>,
        hover_pill: Option<(i32, i32, i32, i32, i32)>,
    },
}

#[cfg(target_os = "windows")]
unsafe fn build_win32_region(shape: &WindowRegionShape) -> isize {
    const RGN_OR: i32 = 2;

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
        fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
        fn CreateEllipticRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
        fn CombineRgn(hrgn_dst: isize, hrgn_src1: isize, hrgn_src2: isize, i_mode: i32) -> i32;
        fn DeleteObject(ho: isize) -> i32;
    }

    unsafe fn make_rect(x: i32, y: i32, w: i32, h: i32) -> isize {
        if w <= 0 || h <= 0 {
            return 0;
        }
        unsafe { CreateRectRgn(x, y, x + w, y + h) }
    }

    unsafe fn make_round_rect(x: i32, y: i32, w: i32, h: i32, radius: i32) -> isize {
        if w <= 0 || h <= 0 {
            return 0;
        }
        if radius <= 0 {
            return unsafe { CreateRectRgn(x, y, x + w, y + h) };
        }
        let diam = (radius * 2).min(w).min(h);
        // Win32 `CreateRoundRectRgn` is exclusive on bottom-right by an extra 1px vs `CreateRectRgn`.
        unsafe { CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, diam, diam) }
    }

    unsafe fn make_ellipse(x: i32, y: i32, w: i32, h: i32) -> isize {
        if w <= 0 || h <= 0 {
            return 0;
        }
        unsafe { CreateEllipticRgn(x, y, x + w + 1, y + h + 1) }
    }

    unsafe fn union_into(acc: &mut isize, add: isize) {
        if add == 0 {
            return;
        }
        if *acc == 0 {
            *acc = add;
            return;
        }
        unsafe {
            let _ = CombineRgn(*acc, *acc, add, RGN_OR);
            let _ = DeleteObject(add);
        }
    }

    let mut acc: isize = 0;
    match shape {
        WindowRegionShape::FullRect => return 0,
        WindowRegionShape::RoundedRects(rects) => {
            for &(x, y, w, h, r) in rects {
                let rgn = unsafe { make_round_rect(x, y, w, h, r) };
                unsafe { union_into(&mut acc, rgn) };
            }
        }
        WindowRegionShape::RecordFrameCutout {
            border_strips,
            badge_rect,
            countdown_circle,
        } => {
            for &(x, y, w, h) in border_strips {
                let rgn = unsafe { make_rect(x, y, w, h) };
                unsafe { union_into(&mut acc, rgn) };
            }
            let (bx, by, bw, bh, br) = *badge_rect;
            let badge_rgn = unsafe { make_round_rect(bx, by, bw, bh, br) };
            unsafe { union_into(&mut acc, badge_rgn) };
            if let Some((cx, cy, r)) = *countdown_circle {
                if r > 0 {
                    let circ = unsafe { make_ellipse(cx - r, cy - r, r * 2, r * 2) };
                    unsafe { union_into(&mut acc, circ) };
                }
            }
        }
        WindowRegionShape::HeadFrame {
            inner,
            is_circle,
            rect_radius_px,
            hover_border_strips,
            hover_corner_dots,
            hover_pill,
        } => {
            let (ix, iy, iw, ih) = *inner;
            let base = if *is_circle {
                unsafe { make_ellipse(ix, iy, iw, ih) }
            } else {
                unsafe { make_round_rect(ix, iy, iw, ih, *rect_radius_px) }
            };
            unsafe { union_into(&mut acc, base) };
            if let Some(strips) = hover_border_strips {
                for &(x, y, w, h) in strips {
                    let rgn = unsafe { make_rect(x, y, w, h) };
                    unsafe { union_into(&mut acc, rgn) };
                }
            }
            if let Some(dots) = hover_corner_dots {
                for &(cx, cy, r) in dots {
                    if r > 0 {
                        let dot = unsafe { make_ellipse(cx - r, cy - r, r * 2, r * 2) };
                        unsafe { union_into(&mut acc, dot) };
                    }
                }
            }
            if let Some((px, py, pw, ph, pr)) = *hover_pill {
                let pill = unsafe { make_round_rect(px, py, pw, ph, pr) };
                unsafe { union_into(&mut acc, pill) };
            }
        }
    }
    acc
}

/// Applies `shape` to the top-level window named `window_title` via Win32 `SetWindowRgn`,
/// skipping redundant GDI calls when `(hwnd, shape)` matches `cache`.
/// Returns the resolved `HWND` (or `0` if the window hasn't been created yet).
#[cfg(target_os = "windows")]
pub(crate) fn apply_window_region_by_title(
    window_title: &str,
    shape: &WindowRegionShape,
    cache: &mut Option<(isize, WindowRegionShape)>,
) -> isize {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct WinPoint {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, b_redraw: i32) -> i32;
        fn GetWindowRect(hwnd: isize, lp_rect: *mut WinRect) -> i32;
        fn ClientToScreen(hwnd: isize, lp_point: *mut WinPoint) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn OffsetRgn(hrgn: isize, x: i32, y: i32) -> i32;
        fn DeleteObject(ho: isize) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the duration of `FindWindowW`.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 {
        return 0;
    }
    if cache
        .as_ref()
        .is_some_and(|(cached_hwnd, cached_shape)| *cached_hwnd == hwnd && cached_shape == shape)
    {
        return hwnd;
    }

    // SAFETY: On success `SetWindowRgn` takes ownership of `hrgn`; on failure we free `hrgn`.
    unsafe {
        // Compute exact client-origin offset inside window coordinates (`(0, 1)` on winit
        // undecorated Windows because `WM_NCCALCSIZE` shifts `top += 1` for undecorated shadow).
        // Shifting the region by `(dx, dy)` excludes winit's 1px non-client top border line and
        // aligns `SetWindowRgn` pixel-for-pixel with the OpenGL client framebuffer.
        let mut wr = WinRect::default();
        let mut client_pt = WinPoint::default();
        let (dx, dy) = if GetWindowRect(hwnd, &mut wr) != 0 && ClientToScreen(hwnd, &mut client_pt) != 0
        {
            (client_pt.x - wr.left, client_pt.y - wr.top)
        } else {
            (0, 0)
        };

        match shape {
            WindowRegionShape::FullRect => {
                if SetWindowRgn(hwnd, 0, 1) != 0 {
                    *cache = Some((hwnd, shape.clone()));
                }
            }
            _ => {
                let rgn = build_win32_region(shape);
                if rgn != 0 {
                    if dx != 0 || dy != 0 {
                        let _ = OffsetRgn(rgn, dx, dy);
                    }
                    if SetWindowRgn(hwnd, rgn, 1) != 0 {
                        *cache = Some((hwnd, shape.clone()));
                    } else {
                        let _ = DeleteObject(rgn);
                    }
                }
            }
        }
    }
    hwnd
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn apply_window_region_by_title(
    _window_title: &str,
    _shape: &WindowRegionShape,
    _cache: &mut Option<(isize, WindowRegionShape)>,
) -> isize {
    0
}

/// Opens Windows Explorer with the saved recording file highlighted (`explorer /select,<path>`),
/// matching CapCut Desktop 10.0's post-Download behavior.
pub(crate) fn reveal_recording_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let win_path = path.to_string_lossy().replace('/', "\\");
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{win_path}"))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}

/// Returns the current global cursor position in logical screen pixels (`GetCursorPos / ppp`).
pub(crate) fn current_cursor_pos_logical(ppp: f32) -> Option<(f32, f32)> {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetCursorPos(lp_point: *mut Point) -> i32;
        }
        let mut pt = Point::default();
        // SAFETY: `pt` is a valid stack `POINT` struct.
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            let scale = ppp.clamp(0.5, 4.0);
            return Some((pt.x as f32 / scale, pt.y as f32 / scale));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = ppp;
    }
    None
}

/// Enumerates visible, non-cloaked top-level desktop windows in exact Windows Z-order
/// (front-most first) using `DWMWA_EXTENDED_FRAME_BOUNDS` (shadow-free exact frame bounds),
/// converted to logical screen pixels and excluding any window title in `skip_titles`.
/// Matches CapCut 10.0 `RegionSelectViewModel::refreshWindowArea` (`RecordArea.qml:109-201`).
pub(crate) fn enumerate_visible_desktop_windows(
    ppp: f32,
    skip_titles: &[&str],
) -> Vec<ScreenRecordRect> {
    #[cfg(target_os = "windows")]
    {
        use core::ffi::c_void;

        #[repr(C)]
        #[derive(Default, Clone, Copy)]
        struct WinRect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }

        #[link(name = "user32")]
        unsafe extern "system" {
            fn EnumWindows(
                lp_enum_func: unsafe extern "system" fn(isize, isize) -> i32,
                l_param: isize,
            ) -> i32;
            fn IsWindowVisible(hwnd: isize) -> i32;
            fn IsIconic(hwnd: isize) -> i32;
            fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
            fn GetWindowTextW(hwnd: isize, lp_string: *mut u16, n_max_count: i32) -> i32;
            fn GetClassNameW(hwnd: isize, lp_class_name: *mut u16, n_max_count: i32) -> i32;
            fn GetWindowRect(hwnd: isize, lp_rect: *mut WinRect) -> i32;
        }

        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmGetWindowAttribute(
                hwnd: isize,
                dw_attribute: u32,
                pv_attribute: *mut c_void,
                cb_attribute: u32,
            ) -> i32;
        }

        struct EnumCtx<'a> {
            scale: f64,
            phys_w: i32,
            phys_h: i32,
            logical_w: f64,
            logical_h: f64,
            skip_titles: &'a [&'a str],
            out: Vec<ScreenRecordRect>,
        }

        unsafe extern "system" fn enum_cb(hwnd: isize, l_param: isize) -> i32 {
            // SAFETY: `l_param` points to the live stack `EnumCtx` inside `EnumWindows`.
            let ctx = unsafe { &mut *(l_param as *mut EnumCtx<'_>) };
            // SAFETY: `hwnd` is provided directly by Win32 `EnumWindows`.
            unsafe {
                if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                    return 1;
                }
                const GWL_EXSTYLE: i32 = -20;
                const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
                const WS_EX_NOACTIVATE: isize = 0x0800_0000;
                let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if (ex_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) != 0 {
                    return 1;
                }

                // Skip Windows 10/11 cloaked UWP/shell windows (`DWMWA_CLOAKED = 14`).
                const DWMWA_CLOAKED: u32 = 14;
                let mut cloaked: u32 = 0;
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    (&mut cloaked as *mut u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                ) == 0
                    && cloaked != 0
                {
                    return 1;
                }

                // Read window title & skip untitled system helpers or our own recorder overlays.
                let mut title_buf = [0u16; 256];
                let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                if tlen <= 0 {
                    return 1;
                }
                let title = String::from_utf16_lossy(&title_buf[..tlen as usize]);
                if ctx.skip_titles.iter().any(|s| *s == title) {
                    return 1;
                }

                // Skip desktop wallpaper / taskbar / Windows shell chrome classes.
                let mut class_buf = [0u16; 128];
                let clen = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
                if clen > 0 {
                    let cls = String::from_utf16_lossy(&class_buf[..clen as usize]);
                    if matches!(
                        cls.as_str(),
                        "Progman"
                            | "WorkerW"
                            | "Shell_TrayWnd"
                            | "Shell_SecondaryTrayWnd"
                            | "Windows.UI.Core.CoreWindow"
                            | "ApplicationManager_DesktopShellWindow"
                            | "EdgeUiInputTopWndClass"
                            | "DummyDWMListenerWindow"
                            | "ForegroundStaging"
                    ) {
                        return 1;
                    }
                }

                // Prefer shadow-free DWM extended frame bounds (`DWMWA_EXTENDED_FRAME_BOUNDS = 9`).
                const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
                let mut wr = WinRect::default();
                let dwm_ok = DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&mut wr as *mut WinRect).cast::<c_void>(),
                    std::mem::size_of::<WinRect>() as u32,
                ) == 0;
                if !dwm_ok && GetWindowRect(hwnd, &mut wr) == 0 {
                    return 1;
                }

                let left = wr.left.clamp(0, ctx.phys_w);
                let top = wr.top.clamp(0, ctx.phys_h);
                let right = wr.right.clamp(0, ctx.phys_w);
                let bottom = wr.bottom.clamp(0, ctx.phys_h);
                let pw = right - left;
                let ph = bottom - top;
                if pw < 64 || ph < 64 {
                    return 1;
                }

                let rect = timeline::clamp_even_capture_rect(
                    left as f64 / ctx.scale,
                    top as f64 / ctx.scale,
                    pw as f64 / ctx.scale,
                    ph as f64 / ctx.scale,
                    ctx.logical_w,
                    ctx.logical_h,
                );
                ctx.out.push(rect);
            }
            1
        }

        let (pw, ph) = primary_screen_size_physical();
        let scale = ppp.clamp(0.5, 4.0) as f64;
        let mut ctx = EnumCtx {
            scale,
            phys_w: pw as i32,
            phys_h: ph as i32,
            logical_w: pw as f64 / scale,
            logical_h: ph as f64 / scale,
            skip_titles,
            out: Vec::new(),
        };
        // SAFETY: `ctx` lives on the stack for the entire synchronous `EnumWindows` invocation.
        unsafe {
            let _ = EnumWindows(enum_cb, (&mut ctx as *mut EnumCtx<'_>) as isize);
        }
        ctx.out
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (ppp, skip_titles);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dshow_device_list_extracts_cameras_and_microphones() {
        let sample = r#"
[dshow @ 000001] "Integrated Webcam" (video)
[dshow @ 000001]   Alternative name "@device_pnp_\\?\usb#vid"
[dshow @ 000001] "OBS Virtual Camera" (video)
[dshow @ 000001] "Microphone Array (Realtek(R) Audio)" (audio)
[dshow @ 000001]   Alternative name "@device_cm_{33d9a762}"
[dshow @ 000001] Could not enumerate audio only devices (or none found).
"#;
        let inv = parse_dshow_device_list(sample);
        assert_eq!(inv.cameras, vec!["Integrated Webcam", "OBS Virtual Camera"]);
        assert_eq!(inv.microphones, vec!["Microphone Array (Realtek(R) Audio)"]);
    }

    #[test]
    fn parse_dshow_device_list_handles_empty_gracefully() {
        let sample = "[dshow @ 000001] Could not enumerate video devices (or none found).\n";
        let inv = parse_dshow_device_list(sample);
        assert!(inv.cameras.is_empty());
        assert!(inv.microphones.is_empty());
    }

    #[test]
    fn primary_screen_dimensions_are_valid() {
        let (pw, ph) = primary_screen_size_physical();
        assert!(pw >= 320 && ph >= 240);
        let (lw, lh) = primary_screen_size_logical(1.0);
        assert_eq!(lw as u32, pw);
        assert_eq!(lh as u32, ph);
    }

    #[test]
    fn visible_desktop_window_enumeration_produces_even_in_bounds_rects() {
        let (lw, lh) = primary_screen_size_logical(1.0);
        let wins = enumerate_visible_desktop_windows(
            1.0,
            &["AlurStudio Record Area", "AlurStudio Record Panel"],
        );
        for w in &wins {
            assert!(w.x >= 0 && w.y >= 0);
            assert!(w.w >= 64 && w.h >= 64);
            assert_eq!(w.w % 2, 0);
            assert_eq!(w.h % 2, 0);
            assert!(w.right() <= lw.round() as i32 + 1);
            assert!(w.bottom() <= lh.round() as i32 + 1);
        }
    }

    #[test]
    fn circle_mask_pgm_and_head_frame_normalization_and_winmm_match() {
        let mask_path = std::env::temp_dir().join("alurstudio_test_circle_mask.pgm");
        write_circle_mask_pgm(&mask_path, 64, 64).expect("pgm mask write");
        let bytes = std::fs::read(&mask_path).expect("read mask");
        let _ = std::fs::remove_file(&mask_path);
        assert!(bytes.starts_with(b"P5\n64 64\n255\n"));
        let header_end = b"P5\n64 64\n255\n".len();
        let pixels = &bytes[header_end..];
        assert_eq!(pixels.len(), 64 * 64);
        // Corner pixel is fully transparent (0); center pixel is fully opaque (255).
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[32 * 64 + 32], 255);

        let cap = ScreenRecordRect::new(100, 50, 1000, 500);
        let hf = timeline::default_head_frame_rect(cap).expect("default head frame");
        let norm = normalize_head_frame_rect(hf, cap);
        assert!((norm[0] - 0.01).abs() < 1e-4);
        assert!((norm[1] - 0.50).abs() < 1e-4);
        assert!((norm[2] - 0.24).abs() < 1e-4);
        assert!((norm[3] - 0.48).abs() < 1e-4);

        let winmm = vec![
            "Headset Mic (HyperX)".to_string(),
            "Microphone Array (Realtek(R) Au".to_string(),
        ];
        assert_eq!(
            resolve_winmm_device_id(Some("Microphone Array (Realtek(R) Audio)"), &winmm),
            1
        );
        assert_eq!(resolve_winmm_device_id(None, &winmm), 0xFFFF_FFFF);

        assert_eq!(
            download_subfolder_name(Path::new("C:/Recordings/screen_1798863803046.mp4")),
            "1798863803046"
        );
        assert!(!download_subfolder_name(Path::new("C:/Recordings/custom.mp4")).is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn capture_primary_desktop_rgba_and_win32_window_regions_match_exact_geometry() {
        let (pw, ph) = primary_screen_size_physical();
        let frame = capture_primary_desktop_rgba().expect("desktop BitBlt snapshot must succeed");
        assert_eq!(frame.width, pw);
        assert_eq!(frame.height, ph);
        assert_eq!(frame.rgba.len(), (pw as usize) * (ph as usize) * 4);
        assert_eq!(frame.rgba[3], 255);
        assert_eq!(frame.rgba[frame.rgba.len() - 1], 255);

        #[repr(C)]
        #[derive(Default)]
        struct RgnBox {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }

        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn GetRgnBox(hrgn: isize, lprc: *mut RgnBox) -> i32;
            fn PtInRegion(hrgn: isize, x: i32, y: i32) -> i32;
            fn DeleteObject(ho: isize) -> i32;
        }

        // 1. `VideoRecordPanel` RoundedRects (`350×60` radius `12`): corners excluded, body included!
        let panel_shape = WindowRegionShape::RoundedRects(vec![(0, 0, 350, 60, 12)]);
        // SAFETY: `rgn` is explicitly freed with `DeleteObject`.
        unsafe {
            let rgn = build_win32_region(&panel_shape);
            assert_ne!(rgn, 0);
            let mut bx = RgnBox::default();
            assert_ne!(GetRgnBox(rgn, &mut bx), 0);
            assert_eq!((bx.left, bx.top, bx.right, bx.bottom), (0, 0, 350, 60));
            assert_eq!(PtInRegion(rgn, 0, 0), 0, "rounded corner (0,0) must be excluded");
            assert_eq!(PtInRegion(rgn, 349, 59), 0, "rounded corner (349,59) must be excluded");
            assert_ne!(PtInRegion(rgn, 175, 30), 0, "panel interior must be included");
            let _ = DeleteObject(rgn);
        }

        // 2. `RecordFrameCutout`: hollow interior excluded, border + badge + countdown circle included!
        let cutout_shape = WindowRegionShape::RecordFrameCutout {
            border_strips: [
                (100, 100, 502, 2),
                (100, 400, 502, 2),
                (100, 102, 2, 298),
                (600, 102, 2, 298),
            ],
            badge_rect: (101, 70, 74, 25, 4),
            countdown_circle: Some((351, 251, 120)),
        };
        unsafe {
            let rgn = build_win32_region(&cutout_shape);
            assert_ne!(rgn, 0);
            assert_eq!(PtInRegion(rgn, 10, 10), 0, "outside desktop must be excluded");
            assert_eq!(PtInRegion(rgn, 150, 150), 0, "hollow interior outside circle must be excluded");
            assert_ne!(PtInRegion(rgn, 100, 200), 0, "left border strip must be included");
            assert_ne!(PtInRegion(rgn, 120, 82), 0, "sizeRec badge must be included");
            assert_ne!(PtInRegion(rgn, 351, 251), 0, "countdown circle center must be included");
            let _ = DeleteObject(rgn);
        }

        // 3. `HeadFrame` Circle (`240×240` inside `4px` pad): corners excluded, center included!
        let head_shape = WindowRegionShape::HeadFrame {
            inner: (4, 4, 240, 240),
            is_circle: true,
            rect_radius_px: 12,
            hover_border_strips: None,
            hover_corner_dots: None,
            hover_pill: None,
        };
        unsafe {
            let rgn = build_win32_region(&head_shape);
            assert_ne!(rgn, 0);
            assert_eq!(PtInRegion(rgn, 4, 4), 0, "circle bounding corner must be excluded");
            assert_ne!(PtInRegion(rgn, 124, 124), 0, "circle center must be included");
            let _ = DeleteObject(rgn);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn wasapi_loopback_captures_live_desktop_audio_into_44100hz_aac_mp4_without_microphone() {
        use std::ffi::c_void;

        // Play a brief audible 440 Hz stereo sine wave through Win32 `waveOut` while
        // `ScreenCaptureSession` records with `mic_device: None` (zero microphone), then verify
        // that Windows WASAPI Loopback captured real non-silent audio into `Stream #0:1` (`aac`,
        // `44100 Hz`, `stereo`) and preserved it through `export_trimmed_recording`.
        #[repr(C)]
        struct WaveFormatEx {
            w_format_tag: u16,
            n_channels: u16,
            n_samples_per_sec: u32,
            n_avg_bytes_per_sec: u32,
            n_block_align: u16,
            w_bits_per_sample: u16,
            cb_size: u16,
        }
        #[repr(C)]
        struct WaveHdr {
            lp_data: *mut u8,
            dw_buffer_length: u32,
            dw_bytes_recorded: u32,
            dw_user: usize,
            dw_flags: u32,
            dw_loops: u32,
            lp_next: *mut WaveHdr,
            reserved: usize,
        }
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn waveOutOpen(
                phwo: *mut *mut c_void,
                u_device_id: u32,
                pwfx: *const WaveFormatEx,
                dw_callback: usize,
                dw_instance: usize,
                fdw_open: u32,
            ) -> u32;
            fn waveOutPrepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutWrite(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutReset(hwo: *mut c_void) -> u32;
            fn waveOutUnprepareHeader(hwo: *mut c_void, pwh: *mut WaveHdr, cbwh: u32) -> u32;
            fn waveOutClose(hwo: *mut c_void) -> u32;
        }

        let rect = ScreenRecordRect::new(0, 0, 320, 240);
        let session = ScreenCaptureSession::start(rect, 1.0, None)
            .expect("ScreenCaptureSession must start with WASAPI loopback");

        // Give FFmpeg + WASAPI named pipe ~350ms to connect, then play a 900ms 440 Hz tone.
        std::thread::sleep(Duration::from_millis(350));
        let sr = 44_100u32;
        let n_frames = (sr as usize * 9) / 10;
        let mut pcm = Vec::with_capacity(n_frames * 4);
        for i in 0..n_frames {
            let t = i as f32 / sr as f32;
            let s = ((std::f32::consts::TAU * 440.0 * t).sin() * 0.35 * 32767.0) as i16;
            pcm.extend_from_slice(&s.to_le_bytes());
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let fmt = WaveFormatEx {
            w_format_tag: 1,
            n_channels: 2,
            n_samples_per_sec: sr,
            n_avg_bytes_per_sec: sr * 4,
            n_block_align: 4,
            w_bits_per_sample: 16,
            cb_size: 0,
        };
        let mut hwo: *mut c_void = std::ptr::null_mut();
        let opened = unsafe { waveOutOpen(&mut hwo, 0xFFFF_FFFF, &fmt, 0, 0, 0) } == 0 && !hwo.is_null();
        if opened {
            let mut hdr = WaveHdr {
                lp_data: pcm.as_mut_ptr(),
                dw_buffer_length: pcm.len() as u32,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: 0,
                dw_loops: 0,
                lp_next: std::ptr::null_mut(),
                reserved: 0,
            };
            let hsz = std::mem::size_of::<WaveHdr>() as u32;
            unsafe {
                if waveOutPrepareHeader(hwo, &mut hdr, hsz) == 0 {
                    let _ = waveOutWrite(hwo, &mut hdr, hsz);
                }
            }
            std::thread::sleep(Duration::from_millis(950));
            unsafe {
                let _ = waveOutReset(hwo);
                let _ = waveOutUnprepareHeader(hwo, &mut hdr, hsz);
                let _ = waveOutClose(hwo);
            }
        } else {
            std::thread::sleep(Duration::from_millis(950));
        }

        let completed = session.finish().expect("finish must produce valid MP4");
        assert!(completed.has_audio_stream, "final MP4 must report has_audio_stream == true");
        assert!(
            probe_has_audio_stream(&completed.path),
            "ffprobe must confirm AAC audio stream in finalized MP4"
        );

        let info_out = hidden_command("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=codec_name,sample_rate,channels",
                "-of",
                "default=noprint_wrappers=1",
            ])
            .arg(&completed.path)
            .output()
            .expect("ffprobe audio info");
        let info = String::from_utf8_lossy(&info_out.stdout);
        assert!(info.contains("codec_name=aac"), "expected aac audio, got: {info}");
        assert!(info.contains("sample_rate=44100"), "expected 44100 Hz audio, got: {info}");
        assert!(info.contains("channels=2"), "expected stereo audio, got: {info}");

        if opened {
            let peaks = audio::extract_audio_waveform_peaks(&completed.path);
            let max_peak = peaks.iter().copied().fold(0.0_f32, f32::max);
            assert!(
                max_peak > 0.05,
                "WASAPI loopback must capture real non-silent desktop tone (max_peak={max_peak:.4}, peaks_len={})",
                peaks.len()
            );
        }

        let _ = std::fs::remove_file(&completed.path);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn overlay_nccalcsize_wndproc_eliminates_winit_1px_vertical_client_shift() {
        const WM_NCCALCSIZE: u32 = 0x0083;
        // SAFETY: `WM_NCCALCSIZE` with `wparam = 1` short-circuits immediately to `0` without
        // dereferencing `hwnd` or `lparam`, matching `crisp_nccalcsize_wndproc` and `modal_nccalcsize_wndproc`.
        let res = unsafe { overlay_nccalcsize_wndproc(0, WM_NCCALCSIZE, 1, 0) };
        assert_eq!(res, 0);
        assert_eq!(
            configure_overlay_window_no_transitions("__alurstudio_missing_overlay__", 0),
            0
        );
    }
}
