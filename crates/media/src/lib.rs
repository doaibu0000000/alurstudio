//! GUI-agnostic media probing, frame decoding, in-memory scrub cache, cancellable seek worker,
//! and video decode primitives for AlurStudio (`crates/media/README.md`).

use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub mod cache;
pub mod decode;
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
    parse_image_dimensions, parse_mp4_header, parse_wav_header, probe_with_ffprobe,
};
pub use seek::{SeekFrameWorker, SeekMode, SeekResult};
pub use video_slot::{
    PlaybackShared, ReversePlaybackWindow, TimelineVideoClipSpec, TimelineVideoSlot,
    compute_reverse_playback_windows, run_video_decode_loop,
};

/// Maximum smooth bridge duration while `ffmpeg` Lanczos-3 warms up frame #0 (`~0..95ms`).
pub const PLAYBACK_BRIDGE_MAX_SECS: f64 = 0.45;
/// Lookahead window (seconds) for pre-warming upcoming audio & video clips before a Timeline seam.
pub const TIMELINE_PREWARM_SECS: f64 = 0.65;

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


