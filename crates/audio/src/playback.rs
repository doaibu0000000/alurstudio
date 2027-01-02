use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use capcut_core::editor::audio_speed_ffmpeg_filter;
use media::ChildHandle;

use crate::mixer::TimelineAudioClipSpec;

#[cfg(target_os = "windows")]
use std::collections::VecDeque;
#[cfg(target_os = "windows")]
use std::io::Read;
#[cfg(target_os = "windows")]
use std::process::Stdio;
#[cfg(target_os = "windows")]
use std::sync::atomic::Ordering;
#[cfg(target_os = "windows")]
use std::time::Duration;

#[cfg(target_os = "windows")]
use capcut_core::editor::AudioFillChannelMode;
#[cfg(target_os = "windows")]
use media::{PLAYBACK_BRIDGE_MAX_SECS, TIMELINE_PREWARM_SECS, hidden_ffmpeg};

#[cfg(target_os = "windows")]
use crate::dsp::{
    AudioMasterLimiter, pcm16_stereo_levels, shape_audio_scrub_grain, stereo_f32_peak_levels,
};
#[cfg(target_os = "windows")]
use crate::mixer::{compute_chunk_overlap, mix_stereo_frames_into_bus_with_fill};

#[cfg(target_os = "windows")]
mod winmm_waveout {
    #[repr(C, packed)]
    pub struct WaveFormatEx {
        pub w_format_tag: u16,
        pub n_channels: u16,
        pub n_samples_per_sec: u32,
        pub n_avg_bytes_per_sec: u32,
        pub n_block_align: u16,
        pub w_bits_per_sample: u16,
        pub cb_size: u16,
    }

    #[repr(C)]
    pub struct WaveHdr {
        pub lp_data: *mut u8,
        pub dw_buffer_length: u32,
        pub dw_bytes_recorded: u32,
        pub dw_user: usize,
        pub dw_flags: u32,
        pub dw_loops: u32,
        pub lp_next: *mut WaveHdr,
        pub reserved: usize,
    }

    #[link(name = "winmm")]
    unsafe extern "system" {
        pub fn waveOutOpen(
            phwo: *mut isize,
            u_device_id: u32,
            pwfx: *const WaveFormatEx,
            dw_callback: usize,
            dw_instance: usize,
            fdw_open: u32,
        ) -> u32;
        pub fn waveOutPrepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutWrite(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutUnprepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        pub fn waveOutReset(hwo: isize) -> u32;
        pub fn waveOutClose(hwo: isize) -> u32;
    }
}


#[cfg(target_os = "windows")]
#[allow(clippy::too_many_arguments)]
pub fn run_audio_playback_loop(
    path: &str,
    start_secs: f64,
    started_at: Instant,
    start_gate: Option<Arc<media::PlaybackStartGate>>,
    mark_eof: bool,
    stop: &AtomicBool,
    audio_gain_bits: &AtomicU32,
    child_handle: &ChildHandle,
    shared: &Mutex<media::PlaybackShared>,
    notify_repaint: &media::RepaintNotifier,
) {
    use winmm_waveout::{
        WaveFormatEx, WaveHdr, waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset,
        waveOutUnprepareHeader, waveOutWrite,
    };

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WHDR_PREPARED: u32 = 0x0000_0002;
    const SAMPLE_RATE: u32 = 44_100;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    const BLOCK_ALIGN: u16 = CHANNELS * (BITS / 8);
    // ~40ms chunk of 44.1 kHz 16-bit stereo PCM (1764 frames * 4 bytes = 7056 bytes).
    const CHUNK_BYTES: usize = 7056;
    const RING_SLOTS: usize = 4;

    enum AudioByteSource {
        Mf {
            reader: crate::mf_audio::MfAudioReader,
            frames: Vec<(i16, i16)>,
            pending: Vec<u8>,
            pending_pos: usize,
        },
        Ffmpeg {
            stdout: std::process::ChildStdout,
        },
    }

    impl AudioByteSource {
        fn read_chunk(&mut self, dst: &mut [u8], stop: &AtomicBool) -> usize {
            match self {
                Self::Mf {
                    reader,
                    frames,
                    pending,
                    pending_pos,
                } => {
                    let mut filled = 0_usize;
                    while filled < dst.len() && !stop.load(Ordering::Acquire) {
                        if *pending_pos < pending.len() {
                            let take = (dst.len() - filled).min(pending.len() - *pending_pos);
                            dst[filled..filled + take]
                                .copy_from_slice(&pending[*pending_pos..*pending_pos + take]);
                            *pending_pos += take;
                            filled += take;
                            continue;
                        }
                        pending.clear();
                        *pending_pos = 0;
                        if !reader.read_next_stereo_frames(frames) {
                            break;
                        }
                        pending.reserve(frames.len() * 4);
                        for &(l, r) in frames.iter() {
                            pending.extend_from_slice(&l.to_le_bytes());
                            pending.extend_from_slice(&r.to_le_bytes());
                        }
                    }
                    filled
                }
                Self::Ffmpeg { stdout } => {
                    let mut filled = 0_usize;
                    while filled < dst.len() && !stop.load(Ordering::Acquire) {
                        match stdout.read(&mut dst[filled..]) {
                            Ok(0) => break,
                            Ok(n) => filled += n,
                            Err(_) => {
                                filled = 0;
                                break;
                            }
                        }
                    }
                    filled
                }
            }
        }
    }

    let mut source = if let Some(reader) = crate::mf_audio::MfAudioReader::open(path, start_secs) {
        AudioByteSource::Mf {
            reader,
            frames: Vec::with_capacity(2048),
            pending: Vec::with_capacity(8192),
            pending_pos: 0,
        }
    } else {
        let seek = format!("{:.3}", start_secs.max(0.0));
        let Ok(mut child) = hidden_ffmpeg()
            .args([
                "-v",
                "error",
                "-analyzeduration",
                "100000",
                "-probesize",
                "200000",
                "-threads",
                "1",
                "-fflags",
                "nobuffer",
                "-ss",
                &seek,
                "-i",
                path,
                "-vn",
            ])
            .args(["-f", "s16le", "-ac", "2", "-ar", "44100", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };

        if !child_handle.install_or_kill(child, stop) {
            return;
        }
        AudioByteSource::Ffmpeg { stdout }
    };

    let fmt = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: CHANNELS,
        n_samples_per_sec: SAMPLE_RATE,
        n_avg_bytes_per_sec: SAMPLE_RATE * (BLOCK_ALIGN as u32),
        n_block_align: BLOCK_ALIGN,
        w_bits_per_sample: BITS,
        cb_size: 0,
    };

    let mut hwo: isize = 0;
    // SAFETY: `fmt` and `hwo` are valid stack-allocated structs for `waveOutOpen`.
    let open_res = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, 0) };
    if open_res != 0 || hwo == 0 {
        child_handle.take_and_reap();
        return;
    }

    let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
    let mut buffers: Vec<Box<[u8]>> = (0..RING_SLOTS)
        .map(|_| vec![0u8; CHUNK_BYTES].into_boxed_slice())
        .collect();
    let mut headers: Vec<Box<WaveHdr>> = (0..RING_SLOTS)
        .map(|i| {
            Box::new(WaveHdr {
                lp_data: buffers[i].as_mut_ptr(),
                dw_buffer_length: 0,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: WHDR_DONE,
                dw_loops: 0,
                lp_next: std::ptr::null_mut(),
                reserved: 0,
            })
        })
        .collect();

    let mut slot = 0_usize;
    let mut total_bytes_queued = 0_u64;
    let mut read_tmp = vec![0u8; CHUNK_BYTES];
    let mut synced_initial = mark_eof; // Audio-only starts at 0; video+audio aligns to `started_at`.
    let initial_gain = f32::from_bits(audio_gain_bits.load(Ordering::Relaxed));
    let mut limiter = AudioMasterLimiter::new(SAMPLE_RATE, initial_gain);
    let mut last_audio_repaint = Instant::now();

    while !stop.load(Ordering::Acquire) {
        let mut filled = source.read_chunk(&mut read_tmp, stop);
        if filled < 4 || stop.load(Ordering::Acquire) {
            break;
        }
        if !synced_initial {
            synced_initial = true;
            let anchor = match start_gate {
                Some(ref gate) => gate.wait_until_released(stop),
                None => started_at,
            };
            if stop.load(Ordering::Acquire) {
                break;
            }
            let delay = anchor.elapsed().as_secs_f64().min(PLAYBACK_BRIDGE_MAX_SECS);
            let mut skip_rem = (((delay * SAMPLE_RATE as f64).round() as usize)
                * (BLOCK_ALIGN as usize))
                & !3;
            let mut discard_buf = [0u8; 4096];
            if skip_rem >= filled {
                skip_rem -= filled;
                while skip_rem > 0 && !stop.load(Ordering::Acquire) {
                    let want = skip_rem.min(discard_buf.len());
                    let n = source.read_chunk(&mut discard_buf[..want], stop);
                    if n == 0 {
                        filled = 0;
                        break;
                    }
                    skip_rem -= n;
                }
                if filled == 0 || stop.load(Ordering::Acquire) {
                    break;
                }
                continue;
            } else if skip_rem >= 4 {
                read_tmp.copy_within(skip_rem..filled, 0);
                filled -= skip_rem;
            }
        }

        // Align down to 4-byte stereo frame boundary.
        let valid_len = (filled / 4) * 4;
        if valid_len < 4 {
            continue;
        }

        // Wait until the ring slot finishes playing.
        while !stop.load(Ordering::Acquire) {
            let flags = unsafe { std::ptr::read_volatile(&headers[slot].dw_flags) };
            if (flags & WHDR_DONE) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        if stop.load(Ordering::Acquire) {
            break;
        }

        // Apply real-time Timeline clip volume gain + CapCut `ClimiterV2`-style 5ms lookahead peak
        // limiter before both `waveOut` speaker output and VU metering (zero hard-clipping "gember").
        let gain = f32::from_bits(audio_gain_bits.load(Ordering::Relaxed));
        limiter.process_stereo_pcm16(&mut read_tmp[..valid_len], gain);

        // SAFETY: Slot is marked `WHDR_DONE`, so Windows is no longer reading its buffer.
        unsafe {
            if (headers[slot].dw_flags & WHDR_PREPARED) != 0 {
                waveOutUnprepareHeader(hwo, headers[slot].as_mut(), hdr_size);
            }
            buffers[slot][..valid_len].copy_from_slice(&read_tmp[..valid_len]);
            headers[slot].lp_data = buffers[slot].as_mut_ptr();
            headers[slot].dw_buffer_length = valid_len as u32;
            headers[slot].dw_flags = 0;
            if waveOutPrepareHeader(hwo, headers[slot].as_mut(), hdr_size) == 0 {
                let _ = waveOutWrite(hwo, headers[slot].as_mut(), hdr_size);
            }
        }

        let levels = pcm16_stereo_levels(&read_tmp[..valid_len]);
        total_bytes_queued += valid_len as u64;
        if let Ok(mut g) = shared.lock() {
            g.audio_levels = levels;
            if mark_eof {
                let played_secs = total_bytes_queued as f64 / (SAMPLE_RATE as f64 * BLOCK_ALIGN as f64);
                g.current_time_secs = start_secs + played_secs;
            }
        }
        // In video+audio playback, video frames already drive 30 Hz UI repaints; throttle
        // audio-triggered repaints so the Editor UI never double-repaints at 60-75 Hz.
        if mark_eof || last_audio_repaint.elapsed() >= Duration::from_millis(50) {
            last_audio_repaint = Instant::now();
            notify_repaint();
        }
        slot = (slot + 1) % RING_SLOTS;
    }

    if stop.load(Ordering::Acquire) {
        // SAFETY: `hwo` is a valid open `HWAVEOUT`; reset halts playback immediately.
        unsafe {
            let _ = waveOutReset(hwo);
        }
    } else {
        // Drain queued audio buffers smoothly on natural EOF.
        let drain_start = Instant::now();
        while !stop.load(Ordering::Acquire) && drain_start.elapsed() < Duration::from_millis(220) {
            let all_done = headers.iter().all(|h| {
                let flags = unsafe { std::ptr::read_volatile(&h.dw_flags) };
                (flags & WHDR_DONE) != 0 || (flags & WHDR_PREPARED) == 0
            });
            if all_done {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        unsafe {
            let _ = waveOutReset(hwo);
        }
    }

    // SAFETY: Playback has been reset; unprepare every header before dropping boxes and closing device.
    unsafe {
        for h in &mut headers {
            if (h.dw_flags & WHDR_PREPARED) != 0 {
                let _ = waveOutUnprepareHeader(hwo, h.as_mut(), hdr_size);
            }
        }
        let _ = waveOutClose(hwo);
    }

    child_handle.take_and_reap();

    if let Ok(mut g) = shared.lock() {
        g.audio_levels = [0.0, 0.0];
        if mark_eof && !stop.load(Ordering::Acquire) {
            g.finished = true;
        }
    }
    notify_repaint();
}

#[cfg(not(target_os = "windows"))]
#[allow(clippy::too_many_arguments)]
pub fn run_audio_playback_loop(
    _path: &str,
    _start_secs: f64,
    _started_at: Instant,
    _start_gate: Option<Arc<media::PlaybackStartGate>>,
    _mark_eof: bool,
    _stop: &AtomicBool,
    _audio_gain_bits: &AtomicU32,
    _child_handle: &ChildHandle,
    _shared: &Mutex<media::PlaybackShared>,
    _notify_repaint: &media::RepaintNotifier,
) {
}


/// Shared real-time stereo VU meter output updated by the Timeline audio mixer thread.
#[derive(Debug, Default, Clone, Copy)]
pub struct TimelineAudioShared {
    pub audio_levels: [f32; 2],
}

#[cfg(target_os = "windows")]
struct ActiveAudioClipQueue {
    frames: VecDeque<(i16, i16)>,
    started: bool,
    eof: bool,
}

#[cfg(target_os = "windows")]
struct ActiveAudioClipStream {
    clip_id: u64,
    clip_start_sample: i64,
    clip_end_sample: i64,
    fill_channel: AudioFillChannelMode,
    smoothed_gain: f32,
    fade_in_rem: usize,
    missed_frames: usize,
    stop: Arc<AtomicBool>,
    child: ChildHandle,
    queue: Arc<(Mutex<ActiveAudioClipQueue>, Condvar)>,
    reader: Option<std::thread::JoinHandle<()>>,
}

#[cfg(target_os = "windows")]
impl ActiveAudioClipStream {
    const MAX_QUEUED_FRAMES: usize = 44_100 / 2;
    const FADE_IN_SAMPLES: usize = 64;

    fn spawn(
        spec: &TimelineAudioClipSpec,
        clip_start_sample: i64,
        clip_end_sample: i64,
        src_seek_secs: f64,
        initial_gain: f32,
        global_children: &Arc<Mutex<Vec<ChildHandle>>>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let child = ChildHandle::default();
        if let Ok(mut list) = global_children.lock() {
            list.push(child.clone());
        }
        let queue = Arc::new((
            Mutex::new(ActiveAudioClipQueue {
                frames: VecDeque::with_capacity(8192),
                started: false,
                eof: false,
            }),
            Condvar::new(),
        ));
        let r_path = spec.path.clone();
        let r_vocal_iso = spec.vocal_isolation;
        let r_voice_filter_af = spec.voice_filter_af.clone();
        let r_speed_rate = spec.speed_rate;
        let r_change_pitch = spec.change_audio_pitch;
        let r_stop = Arc::clone(&stop);
        let r_child = child.clone();
        let r_queue = Arc::clone(&queue);
        let reader = std::thread::spawn(move || {
            run_clip_audio_reader(
                &r_path,
                src_seek_secs,
                r_vocal_iso,
                r_voice_filter_af.as_deref(),
                r_speed_rate,
                r_change_pitch,
                &r_stop,
                &r_child,
                &r_queue,
            );
        });
        Self {
            clip_id: spec.clip_id,
            clip_start_sample,
            clip_end_sample,
            fill_channel: spec.fill_channel,
            smoothed_gain: initial_gain.max(0.0),
            fade_in_rem: Self::FADE_IN_SAMPLES,
            missed_frames: 0,
            stop,
            child,
            queue,
            reader: Some(reader),
        }
    }

    fn is_ready_or_eof(&self) -> bool {
        let (lock, _) = &*self.queue;
        lock.lock()
            .map_or(true, |g| g.started || g.eof)
    }

    fn discard_or_record_skip(&mut self, mut frames: usize) {
        let (lock, cv) = &*self.queue;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        let avail = g.frames.len().min(frames);
        g.frames.drain(..avail);
        frames -= avail;
        self.missed_frames += frames;
        if avail > 0 {
            cv.notify_one();
        }
    }

    fn pull_frames(&mut self, count: usize, out: &mut Vec<(i16, i16)>) {
        out.clear();
        let (lock, cv) = &*self.queue;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());

        // Drain any phase-alignment skip accumulated while warming up.
        if self.missed_frames > 0 && !g.frames.is_empty() {
            let drop_n = self.missed_frames.min(g.frames.len());
            g.frames.drain(..drop_n);
            self.missed_frames -= drop_n;
            cv.notify_one();
        }
        if self.missed_frames > 0 {
            // Still catching up past missed startup samples: emit silence for this chunk
            // without blocking any other active audio track.
            self.missed_frames += count;
            return;
        }

        // If stream hasn't produced its first bytes yet (only possible when starting playback
        // right before a clip boundary), stay non-blocking and record missed frames for phase lock.
        if !g.started && !g.eof {
            self.missed_frames += count;
            return;
        }

        // Briefly wait (<= 2ms) if already running and momentarily low on frames.
        if g.frames.len() < count && !g.eof {
            let wait_res = cv.wait_timeout(g, Duration::from_millis(2));
            g = match wait_res {
                Ok((guard, _)) => guard,
                Err(p) => p.into_inner().0,
            };
        }

        let take_n = count.min(g.frames.len());
        out.extend(g.frames.drain(..take_n));
        if take_n > 0 {
            cv.notify_one();
        }
    }

    fn stop_nonblocking(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.child.kill_now();
        let (_, cv) = &*self.queue;
        cv.notify_all();
        if let Some(h) = self.reader.take() {
            std::thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ActiveAudioClipStream {
    fn drop(&mut self) {
        self.stop_nonblocking();
    }
}

/// Builds the unified 44.1 kHz stereo FFmpeg `-af` chain for a real-time Timeline clip reader:
/// normalizes arbitrary input sample rates/layouts to `44100 Hz stereo` first so pitch-shifting
/// Voice filters and `Change audio pitch` speed ratios scale with exact accuracy.
#[must_use]
pub fn build_clip_reader_audio_filter(
    vocal_isolation: Option<bool>,
    voice_filter_af: Option<&str>,
    speed_rate: f32,
    change_audio_pitch: bool,
) -> Option<String> {
    let mut stages: Vec<String> = Vec::new();
    if let Some(keep_vocal) = vocal_isolation {
        stages.push(if keep_vocal {
            "highpass=f=180,lowpass=f=3800,afftdn".to_owned()
        } else {
            "pan=stereo|c0=c0-c1|c1=c1-c0".to_owned()
        });
    }
    if let Some(vf) = voice_filter_af.map(str::trim).filter(|s| !s.is_empty()) {
        stages.push(vf.to_owned());
    }
    if let Some(speed_af) = audio_speed_ffmpeg_filter(speed_rate, change_audio_pitch, 44_100) {
        stages.push(speed_af);
    }
    if stages.is_empty() {
        return None;
    }
    Some(format!(
        "aresample=44100,aformat=channel_layouts=stereo,{}",
        stages.join(",")
    ))
}

#[cfg(target_os = "windows")]
#[allow(clippy::too_many_arguments)]
fn run_clip_audio_reader(
    path: &str,
    src_seek_secs: f64,
    vocal_isolation: Option<bool>,
    voice_filter_af: Option<&str>,
    speed_rate: f32,
    change_audio_pitch: bool,
    stop: &AtomicBool,
    child_handle: &ChildHandle,
    queue: &(Mutex<ActiveAudioClipQueue>, Condvar),
) {
    let (lock, cv) = queue;
    let af_opt = build_clip_reader_audio_filter(
        vocal_isolation,
        voice_filter_af,
        speed_rate,
        change_audio_pitch,
    );

    // Fast path: native in-process Windows Media Foundation (`mfplat.dll` + `mfreadwrite.dll`)
    // decodes AAC / MP4 / MOV / MP3 / M4A / WAV / FLAC directly to 44.1 kHz stereo PCM with
    // ZERO `ffmpeg.exe` subprocesses when no custom FFmpeg `-af` filter chain is active.
    if af_opt.is_none() {
        if let Some(mut mf) = crate::mf_audio::MfAudioReader::open(path, src_seek_secs) {
            let mut frames_batch: Vec<(i16, i16)> = Vec::with_capacity(2048);
            while !stop.load(Ordering::Acquire) {
                if !mf.read_next_stereo_frames(&mut frames_batch) {
                    break;
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                while g.frames.len() >= ActiveAudioClipStream::MAX_QUEUED_FRAMES
                    && !stop.load(Ordering::Acquire)
                {
                    g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                g.frames.extend(frames_batch.iter().copied());
                g.started = true;
                cv.notify_all();
            }
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            g.eof = true;
            cv.notify_all();
            return;
        }
    }

    let seek = format!("{:.3}", src_seek_secs.max(0.0));
    let mut cmd = hidden_ffmpeg();
    cmd.args([
        "-v",
        "error",
        "-analyzeduration",
        "100000",
        "-probesize",
        "200000",
        "-threads",
        "1",
        "-fflags",
        "nobuffer",
        "-ss",
        &seek,
        "-i",
        path,
        "-vn",
    ]);
    if let Some(ref af) = af_opt {
        cmd.args(["-af", af]);
    }
    let Ok(mut child) = cmd
        .args(["-f", "s16le", "-ac", "2", "-ar", "44100", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.eof = true;
        cv.notify_all();
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.eof = true;
        cv.notify_all();
        return;
    };

    if !child_handle.install_or_kill(child, stop) {
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.eof = true;
        cv.notify_all();
        return;
    }

    let mut raw = [0u8; 4096];
    let mut carry_len = 0_usize;
    let mut carry = [0u8; 4];
    let mut frames_batch: Vec<(i16, i16)> = Vec::with_capacity(1024);

    while !stop.load(Ordering::Acquire) {
        let n = match stdout.read(&mut raw) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if stop.load(Ordering::Acquire) {
            break;
        }
        frames_batch.clear();
        let mut pos = 0_usize;
        if carry_len > 0 {
            let need = 4 - carry_len;
            if n < need {
                carry[carry_len..carry_len + n].copy_from_slice(&raw[..n]);
                carry_len += n;
                continue;
            }
            carry[carry_len..4].copy_from_slice(&raw[..need]);
            let l = i16::from_le_bytes([carry[0], carry[1]]);
            let r = i16::from_le_bytes([carry[2], carry[3]]);
            frames_batch.push((l, r));
            carry_len = 0;
            pos = need;
        }
        let rem = n - pos;
        let full_bytes = (rem / 4) * 4;
        for chunk in raw[pos..pos + full_bytes].chunks_exact(4) {
            frames_batch.push((
                i16::from_le_bytes([chunk[0], chunk[1]]),
                i16::from_le_bytes([chunk[2], chunk[3]]),
            ));
        }
        let tail = rem - full_bytes;
        if tail > 0 {
            carry[..tail].copy_from_slice(&raw[pos + full_bytes..n]);
            carry_len = tail;
        }
        if frames_batch.is_empty() {
            continue;
        }

        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        while g.frames.len() >= ActiveAudioClipStream::MAX_QUEUED_FRAMES
            && !stop.load(Ordering::Acquire)
        {
            g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        g.frames.extend(frames_batch.iter().copied());
        g.started = true;
        cv.notify_all();
    }

    child_handle.take_and_reap();
    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
    g.eof = true;
    cv.notify_all();
}

#[cfg(target_os = "windows")]
#[allow(clippy::too_many_arguments)]
pub fn run_timeline_audio_mixer_loop(
    audio_clips: Vec<TimelineAudioClipSpec>,
    start_secs: f64,
    total_duration_secs: f64,
    started_at: Instant,
    start_gate: Option<Arc<media::PlaybackStartGate>>,
    stop: &AtomicBool,
    live_gains: &Mutex<HashMap<u64, f32>>,
    global_children: &Arc<Mutex<Vec<ChildHandle>>>,
    shared: &Mutex<TimelineAudioShared>,
    notify_repaint: &media::RepaintNotifier,
) {
    use winmm_waveout::{
        WaveFormatEx, WaveHdr, waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset,
        waveOutUnprepareHeader, waveOutWrite,
    };

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WHDR_DONE: u32 = 0x0000_0001;
    const WHDR_PREPARED: u32 = 0x0000_0002;
    const SAMPLE_RATE: u32 = 44_100;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    const BLOCK_ALIGN: u16 = CHANNELS * (BITS / 8);
    // 1024 stereo frames = 23.22ms per hardware buffer (tight live mute/volume & overlap response).
    const CHUNK_FRAMES: usize = 1024;
    const CHUNK_BYTES: usize = CHUNK_FRAMES * (BLOCK_ALIGN as usize);
    const RING_SLOTS: usize = 4;
    let prewarm_samples: i64 = (TIMELINE_PREWARM_SECS * f64::from(SAMPLE_RATE)).round() as i64;
    let gain_slew_alpha = 1.0 - (-1.0_f32 / (0.010 * SAMPLE_RATE as f32)).exp();

    let total_end_sample: i64 = (total_duration_secs * f64::from(SAMPLE_RATE)).round() as i64;
    let mut bus_sample_pos: i64 = (start_secs.max(0.0) * f64::from(SAMPLE_RATE)).round() as i64;
    let mut streams: HashMap<u64, ActiveAudioClipStream> = HashMap::new();
    let mut spawned_ids: HashMap<u64, ()> = HashMap::new();

    let spawn_upcoming = |bus_pos: i64,
                          streams: &mut HashMap<u64, ActiveAudioClipStream>,
                          spawned_ids: &mut HashMap<u64, ()>| {
        let gains_snap = live_gains.lock().ok().map(|g| g.clone());
        for spec in &audio_clips {
            if spawned_ids.contains_key(&spec.clip_id) {
                continue;
            }
            let c_start = (spec.start_secs * f64::from(SAMPLE_RATE)).round() as i64;
            let c_end = (spec.end_secs * f64::from(SAMPLE_RATE)).round() as i64;
            if c_end <= bus_pos {
                spawned_ids.insert(spec.clip_id, ());
                continue;
            }
            if bus_pos + prewarm_samples >= c_start {
                let effective_start = bus_pos.max(c_start);
                let speed = f64::from(spec.speed_rate.clamp(0.1, 100.0));
                let src_seek = (spec.trim_in_secs
                    + (((effective_start - c_start) as f64) / f64::from(SAMPLE_RATE)) * speed)
                    .clamp(spec.trim_in_secs, (spec.trim_out_secs - 0.001).max(spec.trim_in_secs));
                let init_gain = gains_snap
                    .as_ref()
                    .and_then(|g| g.get(&spec.clip_id).copied())
                    .unwrap_or(spec.gain);
                let stream = ActiveAudioClipStream::spawn(
                    spec,
                    c_start,
                    c_end,
                    src_seek,
                    init_gain,
                    global_children,
                );
                streams.insert(spec.clip_id, stream);
                spawned_ids.insert(spec.clip_id, ());
            }
        }
    };

    // Spawn audio reader thread(s) FIRST so Media Foundation audio init overlaps with `waveOutOpen`!
    spawn_upcoming(bus_sample_pos, &mut streams, &mut spawned_ids);

    let fmt = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: CHANNELS,
        n_samples_per_sec: SAMPLE_RATE,
        n_avg_bytes_per_sec: SAMPLE_RATE * u32::from(BLOCK_ALIGN),
        n_block_align: BLOCK_ALIGN,
        w_bits_per_sample: BITS,
        cb_size: 0,
    };

    let mut hwo: isize = 0;
    // SAFETY: `fmt` and `hwo` are valid stack-allocated structs for `waveOutOpen`.
    let open_res = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, 0) };
    if open_res != 0 || hwo == 0 {
        for mut s in streams.into_values() {
            s.stop_nonblocking();
        }
        return;
    }

    let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
    let mut buffers: Vec<Box<[u8]>> = (0..RING_SLOTS)
        .map(|_| vec![0u8; CHUNK_BYTES].into_boxed_slice())
        .collect();
    let mut headers: Vec<Box<WaveHdr>> = (0..RING_SLOTS)
        .map(|i| {
            Box::new(WaveHdr {
                lp_data: buffers[i].as_mut_ptr(),
                dw_buffer_length: 0,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: WHDR_DONE,
                dw_loops: 0,
                lp_next: std::ptr::null_mut(),
                reserved: 0,
            })
        })
        .collect();

    // Wait for initial video frame #0 (`start_gate`) AND initial audio PCM packet #0 so audio,
    // video, and playhead launch in exact lockstep with zero opening audio lead or video freeze!
    let initial_active_ids: Vec<u64> = streams
        .values()
        .filter(|s| s.clip_start_sample <= bus_sample_pos && s.clip_end_sample > bus_sample_pos)
        .map(|s| s.clip_id)
        .collect();
    let clock_anchor = match start_gate {
        Some(ref gate) => gate.wait_until_released(stop),
        None => started_at,
    };
    if !initial_active_ids.is_empty() && !stop.load(Ordering::Acquire) {
        while !stop.load(Ordering::Acquire)
            && clock_anchor.elapsed().as_secs_f64() < PLAYBACK_BRIDGE_MAX_SECS
        {
            if initial_active_ids
                .iter()
                .all(|id| streams.get(id).is_none_or(ActiveAudioClipStream::is_ready_or_eof))
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let delay = clock_anchor.elapsed().as_secs_f64().min(PLAYBACK_BRIDGE_MAX_SECS);
        let skip_frames = (delay * f64::from(SAMPLE_RATE)).round() as usize;
        if skip_frames > 0 {
            bus_sample_pos += skip_frames as i64;
            for id in &initial_active_ids {
                if let Some(s) = streams.get_mut(id) {
                    s.discard_or_record_skip(skip_frames);
                }
            }
        }
    }

    let mut slot = 0_usize;
    let mut mix_l = [0.0_f32; CHUNK_FRAMES];
    let mut mix_r = [0.0_f32; CHUNK_FRAMES];
    let mut out_pcm16 = [0u8; CHUNK_BYTES];
    let mut pull_tmp: Vec<(i16, i16)> = Vec::with_capacity(CHUNK_FRAMES);
    let mut limiter = AudioMasterLimiter::new(SAMPLE_RATE, 1.0);
    let mut last_audio_repaint = Instant::now();

    while !stop.load(Ordering::Acquire) && bus_sample_pos < total_end_sample {
        spawn_upcoming(bus_sample_pos, &mut streams, &mut spawned_ids);

        // Wait until the next hardware ring buffer slot finishes playing (`44.1 kHz` real-time clock).
        while !stop.load(Ordering::Acquire) {
            let flags = unsafe { std::ptr::read_volatile(&headers[slot].dw_flags) };
            if (flags & WHDR_DONE) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        if stop.load(Ordering::Acquire) {
            break;
        }

        let rem_frames = ((total_end_sample - bus_sample_pos) as usize).min(CHUNK_FRAMES);
        mix_l[..rem_frames].fill(0.0);
        mix_r[..rem_frames].fill(0.0);

        let gains_snap = live_gains.lock().ok().map(|g| g.clone());
        let mut finished_ids: Vec<u64> = Vec::new();
        for stream in streams.values_mut() {
            if bus_sample_pos >= stream.clip_end_sample {
                finished_ids.push(stream.clip_id);
                continue;
            }
            if let Some((from, to)) = compute_chunk_overlap(
                bus_sample_pos,
                rem_frames,
                stream.clip_start_sample,
                stream.clip_end_sample,
            ) {
                let need = to - from;
                stream.pull_frames(need, &mut pull_tmp);
                let target_gain = gains_snap
                    .as_ref()
                    .and_then(|g| g.get(&stream.clip_id).copied())
                    .unwrap_or(stream.smoothed_gain);
                mix_stereo_frames_into_bus_with_fill(
                    &pull_tmp,
                    from,
                    &mut mix_l[..rem_frames],
                    &mut mix_r[..rem_frames],
                    &mut stream.smoothed_gain,
                    target_gain,
                    gain_slew_alpha,
                    &mut stream.fade_in_rem,
                    ActiveAudioClipStream::FADE_IN_SAMPLES,
                    stream.fill_channel,
                );
            }
        }
        for id in finished_ids {
            if let Some(mut s) = streams.remove(&id) {
                s.stop_nonblocking();
            }
        }

        // Measure pre-limiter floating-point stereo peak dBFS -> CapCut `AudioIndicatorIcon` VU meter,
        // then run combined stereo bus through `ClimiterV2` lookahead peak limiter (zero hard clipping).
        let levels = stereo_f32_peak_levels(&mix_l[..rem_frames], &mix_r[..rem_frames]);
        let valid_bytes = rem_frames * (BLOCK_ALIGN as usize);
        limiter.process_stereo_f32_to_pcm16(
            &mix_l[..rem_frames],
            &mix_r[..rem_frames],
            &mut out_pcm16[..valid_bytes],
        );

        // SAFETY: Ring slot is marked `WHDR_DONE`, so Windows is no longer reading its buffer.
        unsafe {
            if (headers[slot].dw_flags & WHDR_PREPARED) != 0 {
                waveOutUnprepareHeader(hwo, headers[slot].as_mut(), hdr_size);
            }
            buffers[slot][..valid_bytes].copy_from_slice(&out_pcm16[..valid_bytes]);
            headers[slot].lp_data = buffers[slot].as_mut_ptr();
            headers[slot].dw_buffer_length = valid_bytes as u32;
            headers[slot].dw_flags = 0;
            if waveOutPrepareHeader(hwo, headers[slot].as_mut(), hdr_size) == 0 {
                let _ = waveOutWrite(hwo, headers[slot].as_mut(), hdr_size);
            }
        }

        if let Ok(mut g) = shared.lock() {
            g.audio_levels = levels;
        }
        // Hardware audio chunks fire every 23.2 ms (43 Hz); throttle audio-driven UI repaints to
        // <= 22 Hz so video frames (30 Hz) govern redraw cadence instead of double-repainting at ~73 Hz.
        if last_audio_repaint.elapsed() >= Duration::from_millis(45) {
            last_audio_repaint = Instant::now();
            notify_repaint();
        }
        bus_sample_pos += rem_frames as i64;
        slot = (slot + 1) % RING_SLOTS;
    }

    for mut s in streams.into_values() {
        s.stop_nonblocking();
    }

    if stop.load(Ordering::Acquire) {
        unsafe {
            let _ = waveOutReset(hwo);
        }
    } else {
        let drain_start = Instant::now();
        while !stop.load(Ordering::Acquire) && drain_start.elapsed() < Duration::from_millis(160) {
            let all_done = headers.iter().all(|h| {
                let flags = unsafe { std::ptr::read_volatile(&h.dw_flags) };
                (flags & WHDR_DONE) != 0 || (flags & WHDR_PREPARED) == 0
            });
            if all_done {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        unsafe {
            let _ = waveOutReset(hwo);
        }
    }

    unsafe {
        for h in &mut headers {
            if (h.dw_flags & WHDR_PREPARED) != 0 {
                let _ = waveOutUnprepareHeader(hwo, h.as_mut(), hdr_size);
            }
        }
        let _ = waveOutClose(hwo);
    }

    if let Ok(mut g) = shared.lock() {
        g.audio_levels = [0.0, 0.0];
    }
    notify_repaint();
}

#[cfg(not(target_os = "windows"))]
#[allow(clippy::too_many_arguments)]
pub fn run_timeline_audio_mixer_loop(
    _audio_clips: Vec<TimelineAudioClipSpec>,
    _start_secs: f64,
    _total_duration_secs: f64,
    _started_at: Instant,
    _start_gate: Option<Arc<media::PlaybackStartGate>>,
    _stop: &AtomicBool,
    _live_gains: &Mutex<HashMap<u64, f32>>,
    _global_children: &Arc<Mutex<Vec<ChildHandle>>>,
    _shared: &Mutex<TimelineAudioShared>,
    _notify_repaint: &media::RepaintNotifier,
) {
}


// ---------------------------------------------------------------------------
// 5. Coalesced Hover-Audio Scrub Grain Player (Preview Axis `video and audio`)
// ---------------------------------------------------------------------------

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
struct AudioScrubReq {
    path: String,
    src_secs: f64,
    gain: f32,
}

/// Non-blocking single-slot audio scrub grain worker used by CapCut 10.0 `Preview axis` when
/// `"Preview video and audio"` (`CommandDefine.Type.previewImageAudio`) is active.
/// Coalesces rapid hover movements into the latest slot so UI never blocks or queues up.
pub struct AudioScrubWorker {
    pending: Arc<(Mutex<(Option<AudioScrubReq>, bool)>, Condvar)>,
    started: bool,
}

impl Default for AudioScrubWorker {
    fn default() -> Self {
        Self {
            pending: Arc::new((Mutex::new((None, false)), Condvar::new())),
            started: false,
        }
    }
}

impl AudioScrubWorker {
    /// Queues (or coalesces) a clickless 60ms stereo audio scrub grain at `src_secs`.
    pub fn request_grain(&mut self, path: String, src_secs: f64, gain: f32) {
        if gain <= 1e-4 {
            return;
        }
        if !self.started {
            self.started = true;
            let shared = Arc::clone(&self.pending);
            let _ = std::thread::Builder::new()
                .name("alurstudio-audio-scrub".into())
                .spawn(move || run_audio_scrub_worker(shared));
        }
        let (lock, cvar) = &*self.pending;
        if let Ok(mut guard) = lock.lock() {
            guard.0 = Some(AudioScrubReq {
                path,
                src_secs: src_secs.max(0.0),
                gain: gain.clamp(0.0, 2.0),
            });
            cvar.notify_one();
        }
    }

    /// Discards any pending unplayed audio scrub request (e.g. when leaving timeline or switching to video-only).
    pub fn clear(&self) {
        let (lock, _) = &*self.pending;
        if let Ok(mut guard) = lock.lock() {
            guard.0 = None;
        }
    }
}

impl Drop for AudioScrubWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.pending;
        if let Ok(mut guard) = lock.lock() {
            guard.0 = None;
            guard.1 = true;
            cvar.notify_one();
        }
    }
}


#[cfg(target_os = "windows")]
fn run_audio_scrub_worker(shared: Arc<(Mutex<(Option<AudioScrubReq>, bool)>, Condvar)>) {
    use winmm_waveout::{
        WaveFormatEx, WaveHdr, waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset,
        waveOutUnprepareHeader, waveOutWrite,
    };

    const SAMPLE_RATE: u32 = 44_100;
    const WAVE_FORMAT_PCM: u16 = 1;
    const WAVE_MAPPER: u32 = u32::MAX;
    const WHDR_DONE: u32 = 0x0000_0001;

    let fmt = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: 2,
        n_samples_per_sec: SAMPLE_RATE,
        n_avg_bytes_per_sec: SAMPLE_RATE * 4,
        n_block_align: 4,
        w_bits_per_sample: 16,
        cb_size: 0,
    };
    let mut hwo: isize = 0;
    // SAFETY: `fmt` and `hwo` are valid stack-allocated structs for `waveOutOpen`.
    if unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, 0) } != 0 || hwo == 0 {
        return;
    }
    let hdr_size = std::mem::size_of::<WaveHdr>() as u32;

    let (lock, cvar) = &*shared;
    loop {
        let req = {
            let Ok(mut guard) = lock.lock() else {
                break;
            };
            while guard.0.is_none() && !guard.1 {
                guard = match cvar.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if guard.1 {
                break;
            }
            guard.0.take()
        };
        let Some(req) = req else {
            continue;
        };
        const GRAIN_FRAMES: usize = (SAMPLE_RATE as usize * 60) / 1000;
        let mut pcm: Vec<u8> = if let Some(mut mf) =
            crate::mf_audio::MfAudioReader::open(&req.path, req.src_secs)
        {
            let mut out_bytes = Vec::with_capacity(GRAIN_FRAMES * 4);
            let mut tmp_frames = Vec::with_capacity(2048);
            while out_bytes.len() < GRAIN_FRAMES * 4 && mf.read_next_stereo_frames(&mut tmp_frames) {
                for &(l, r) in &tmp_frames {
                    out_bytes.extend_from_slice(&l.to_le_bytes());
                    out_bytes.extend_from_slice(&r.to_le_bytes());
                    if out_bytes.len() >= GRAIN_FRAMES * 4 {
                        break;
                    }
                }
            }
            out_bytes
        } else {
            let Ok(out) = hidden_ffmpeg()
                .args([
                    "-v",
                    "error",
                    "-threads",
                    "1",
                    "-ss",
                    &format!("{:.3}", req.src_secs),
                    "-i",
                    &req.path,
                    "-t",
                    "0.060",
                    "-vn",
                    "-sn",
                    "-dn",
                    "-f",
                    "s16le",
                    "-ac",
                    "2",
                    "-ar",
                    "44100",
                    "pipe:1",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
            else {
                continue;
            };
            out.stdout
        };
        let usable = (pcm.len() / 4) * 4;
        if usable < 256 {
            continue;
        }
        pcm.truncate(usable);
        shape_audio_scrub_grain(&mut pcm, req.gain, SAMPLE_RATE);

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
        // SAFETY: `pcm` and `hdr` stay alive on stack until `WHDR_DONE` or `waveOutReset`.
        unsafe {
            if waveOutPrepareHeader(hwo, &mut hdr, hdr_size) == 0 {
                let _ = waveOutWrite(hwo, &mut hdr, hdr_size);
                let deadline = Instant::now() + Duration::from_millis(85);
                while (hdr.dw_flags & WHDR_DONE) == 0 && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
                if (hdr.dw_flags & WHDR_DONE) == 0 {
                    let _ = waveOutReset(hwo);
                }
                let _ = waveOutUnprepareHeader(hwo, &mut hdr, hdr_size);
            }
        }
    }
    // SAFETY: flush and close `waveOut` handle cleanly on exit.
    unsafe {
        let _ = waveOutReset(hwo);
        let _ = waveOutClose(hwo);
    }
}

#[cfg(not(target_os = "windows"))]
fn run_audio_scrub_worker(_shared: Arc<(Mutex<(Option<AudioScrubReq>, bool)>, Condvar)>) {}


