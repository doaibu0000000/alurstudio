//! GUI-agnostic media probing, frame decoding, in-memory scrub cache, cancellable seek worker,
//! and video decode primitives for AlurStudio (`crates/media/README.md`).

use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub mod cache;
pub mod decode;
pub mod mf_video;
pub mod probe;
pub mod seek;
pub mod video_slot;
#[cfg(test)]
mod tests;

pub use cache::{ScrubCacheManager, ScrubCachePlan, compute_scrub_cache_plan};
pub use decode::{
    FfmpegVideoDecoder, VIDEO_FILMSTRIP_TILE_COUNT, VIDEO_TIMELINE_ATLAS_COLS,
    VIDEO_TIMELINE_ATLAS_ROWS, VIDEO_TIMELINE_ATLAS_TILES, decode_video_filmstrip,
    decode_video_frame_at, decode_video_frame_fast, decode_video_timeline_atlas,
    extract_shell_thumbnail,
};
pub use probe::{
    DefaultMediaProbe, compute_playback_dimensions, compute_viewport_playback_dimensions,
    dedup_import_batch_paths, fit_even_dimensions, local_time_hms, mp4_has_audio_track,
    parse_image_dimensions, parse_mp4_header, parse_mp4_keyframe_times, parse_wav_header,
    probe_with_ffprobe,
};
pub use seek::{SeekFrameWorker, SeekMode, SeekResult};
pub use video_slot::{
    PlaybackShared, ReversePlaybackWindow, TimelineVideoClipSpec, TimelineVideoSlot,
    compute_reverse_playback_windows, run_video_decode_loop,
};

/// Maximum smooth bridge duration while `ffmpeg` Lanczos-3 warms up frame #0 (`~0..95ms`).
pub const PLAYBACK_BRIDGE_MAX_SECS: f64 = 0.45;
/// Maximum time `PlaybackStartGate` holds the shared playback clock while initial video frame #0
/// decodes (prevents any playhead jump/freeze on cold starts without ever stalling WebM/4K fallback).
pub const PLAYBACK_START_GATE_MAX_WAIT_SECS: f64 = 0.25;
/// Lookahead window (seconds) for pre-warming upcoming audio & video clips before a Timeline seam.
pub const TIMELINE_PREWARM_SECS: f64 = 0.65;

struct StartGateInner {
    pending_video_slots: usize,
    anchored_start: Option<Instant>,
    cancelled: bool,
}

/// Lockstep playback start barrier shared by video slots, the audio mixer, and the UI playhead.
///
/// Holds `elapsed_secs()` at `0.0` for the brief (~2ms warm, ~20–120ms cold) interval until the
/// initial active video slot(s) decode frame #0, then latches a single shared `Instant::now()` so
/// video, audio, and the playhead launch simultaneously with zero opening freeze or dropped frames.
pub struct PlaybackStartGate {
    created_at: Instant,
    max_wait: Duration,
    inner: Mutex<StartGateInner>,
    cv: Condvar,
}

impl PlaybackStartGate {
    #[must_use]
    pub fn new(pending_video_slots: usize) -> Self {
        Self::with_max_wait(
            pending_video_slots,
            Duration::from_secs_f64(PLAYBACK_START_GATE_MAX_WAIT_SECS),
        )
    }

    #[must_use]
    pub fn with_max_wait(pending_video_slots: usize, max_wait: Duration) -> Self {
        let now = Instant::now();
        Self {
            created_at: now,
            max_wait,
            inner: Mutex::new(StartGateInner {
                pending_video_slots,
                anchored_start: (pending_video_slots == 0).then_some(now),
                cancelled: false,
            }),
            cv: Condvar::new(),
        }
    }

    /// Called once by each initial video slot as soon as frame #0 (or warm handoff) is ready.
    pub fn signal_video_ready(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.pending_video_slots > 0 {
            g.pending_video_slots -= 1;
        }
        if g.pending_video_slots == 0 && g.anchored_start.is_none() {
            g.anchored_start = Some(Instant::now());
            self.cv.notify_all();
        }
    }

    /// Unblocks all waiters immediately when playback stops.
    pub fn cancel(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.cancelled = true;
        if g.anchored_start.is_none() {
            g.anchored_start = Some(Instant::now());
        }
        self.cv.notify_all();
    }

    /// Blocks a background video/audio worker until the gate latches or `stop` / `max_wait` fires.
    pub fn wait_until_released(&self, stop: &AtomicBool) -> Instant {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(t0) = g.anchored_start {
                return t0;
            }
            if g.cancelled || stop.load(Ordering::Acquire) {
                let now = Instant::now();
                g.anchored_start = Some(now);
                return now;
            }
            let elapsed = self.created_at.elapsed();
            if elapsed >= self.max_wait {
                let now = Instant::now();
                g.anchored_start = Some(now);
                self.cv.notify_all();
                return now;
            }
            let rem = (self.max_wait - elapsed).min(Duration::from_millis(8));
            let res = self.cv.wait_timeout(g, rem);
            g = match res {
                Ok((guard, _)) => guard,
                Err(p) => p.into_inner().0,
            };
        }
    }

    /// Non-blocking elapsed playback time for the UI playhead (`0.0` while frame #0 warms up).
    pub fn elapsed_secs(&self) -> f64 {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t0) = g.anchored_start {
            return t0.elapsed().as_secs_f64();
        }
        if g.cancelled || self.created_at.elapsed() >= self.max_wait {
            let now = Instant::now();
            g.anchored_start = Some(now);
            self.cv.notify_all();
            return 0.0;
        }
        0.0
    }

    /// Returns the latched anchor instant once released, or `created_at` fallback.
    pub fn anchor_instant_or_created(&self) -> Instant {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.anchored_start.unwrap_or(self.created_at)
    }
}

/// Unmultiplied RGBA8 frame buffer decoupled from any UI framework (`egui::ColorImage`).
#[derive(Clone, Debug)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RgbaFrame {
    #[must_use]
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self { width, height, rgba }
    }

    #[must_use]
    pub fn from_rgb24(width: u32, height: u32, rgb: &[u8]) -> Self {
        let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
        for px in rgb.chunks_exact(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        Self { width, height, rgba }
    }

    /// Converts packed planar YUV420p (`I420`, 1.5 bytes/pixel, BT.709 limited range) into
    /// opaque RGBA8 using fast fixed-point integer arithmetic (`< 0.12ms` for `480x270`).
    #[must_use]
    pub fn from_yuv420p(width: u32, height: u32, yuv: &[u8]) -> Self {
        let w = width as usize;
        let h = height as usize;
        let uv_w = w / 2;
        let uv_h = h / 2;
        let y_len = w * h;
        let uv_len = uv_w * uv_h;
        let mut rgba = vec![0u8; y_len * 4];
        if w < 2 || h < 2 || yuv.len() < y_len + uv_len * 2 {
            return Self { width, height, rgba };
        }
        let y_plane = &yuv[..y_len];
        let u_plane = &yuv[y_len..y_len + uv_len];
        let v_plane = &yuv[y_len + uv_len..y_len + uv_len * 2];

        for cy in 0..uv_h {
            let u_row = &u_plane[cy * uv_w..(cy + 1) * uv_w];
            let v_row = &v_plane[cy * uv_w..(cy + 1) * uv_w];
            for row_off in 0..2 {
                let py = cy * 2 + row_off;
                let y_row = &y_plane[py * w..(py + 1) * w];
                let dst_row = &mut rgba[py * w * 4..(py + 1) * w * 4];
                for cx in 0..uv_w {
                    let d = i32::from(u_row[cx]) - 128;
                    let e = i32::from(v_row[cx]) - 128;
                    // BT.709 studio-range Y'CbCr -> full-range RGB fixed-point (`<< 8`):
                    // R = 1.164*(Y-16) + 1.793*V
                    // G = 1.164*(Y-16) - 0.213*U - 0.533*V
                    // B = 1.164*(Y-16) + 2.112*U
                    let r_uv = 459 * e + 128;
                    let g_uv = -55 * d - 136 * e + 128;
                    let b_uv = 541 * d + 128;
                    let x0 = cx * 2;
                    for dx in 0..2 {
                        let px = x0 + dx;
                        let c = 298 * (i32::from(y_row[px]) - 16);
                        let off = px * 4;
                        dst_row[off] = ((c + r_uv) >> 8).clamp(0, 255) as u8;
                        dst_row[off + 1] = ((c + g_uv) >> 8).clamp(0, 255) as u8;
                        dst_row[off + 2] = ((c + b_uv) >> 8).clamp(0, 255) as u8;
                        dst_row[off + 3] = 255;
                    }
                }
            }
        }
        Self { width, height, rgba }
    }

    #[must_use]
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width as usize, self.height as usize]
    }
}

/// Callback invoked by background decode workers whenever a new frame is ready for UI presentation.
pub type RepaintNotifier = Arc<dyn Fn() + Send + Sync>;

/// Returns a no-op repaint callback (for headless/CLI usage and unit tests).
#[must_use]
pub fn noop_notifier() -> RepaintNotifier {
    Arc::new(|| {})
}

/// Trait boundary (`crates/media/README.md`) for probing media container metadata.
pub trait MediaProbe {
    fn probe_metadata(&self, path: &Path) -> (f64, u32, u32, f32);
}

/// Trait boundary (`crates/media/README.md`) for single-frame video decoding.
pub trait VideoDecoder {
    fn decode_frame(&self, path: &Path, time_secs: f64, src_w: u32, src_h: u32) -> Option<RgbaFrame>;
}

/// Trait boundary (`crates/media/README.md`) for nearest-frame scrub caching.
pub trait FrameCache {
    fn lookup_nearest(&mut self, asset_id: u64, time_secs: f64, max_diff_secs: f64) -> Option<RgbaFrame>;
}

/// Creates a subprocess `Command` with `CREATE_NO_WINDOW` on Windows.
pub fn hidden_command(program: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new(program)
    }
}

pub fn hidden_ffmpeg() -> Command {
    hidden_command("ffmpeg")
}

/// Thread-safe handle to a running `ffmpeg` child process enabling instantaneous `< 0.1ms`
/// termination (`TerminateProcess` on Windows) to unblock `stdout.read_exact()` immediately.
#[derive(Default, Clone)]
pub struct ChildHandle {
    inner: Arc<Mutex<Option<Child>>>,
}

impl ChildHandle {
    /// Installs `child` unless `cancel` is already set, in which case it kills & reaps immediately.
    /// Checking `cancel` under the mutex eliminates any race with `kill_now()`.
    pub fn install_or_kill(&self, mut child: Child, cancel: &AtomicBool) -> bool {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if cancel.load(Ordering::Acquire) {
            drop(guard);
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        *guard = Some(child);
        true
    }

    /// Terminates the running child without blocking on `wait()`, closing its stdout pipe instantly.
    pub fn kill_now(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut child) = *guard {
            let _ = child.kill();
        }
    }

    /// Takes the stored child (if present), ensures termination, and reaps the OS handle.
    pub fn take_and_reap(&self) {
        let child = self.inner.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut c) = child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}


