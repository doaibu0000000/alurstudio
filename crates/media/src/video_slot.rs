use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{ChildHandle, PLAYBACK_BRIDGE_MAX_SECS, RepaintNotifier, RgbaFrame, hidden_ffmpeg};

pub struct PlaybackShared {
    pub latest_frame: Option<(u32, u32, Vec<u8>)>,
    pub current_time_secs: f64,
    pub start_secs: f64,
    pub duration_secs: f64,
    pub started_at: Instant,
    pub has_video: bool,
    pub first_video_frame_ready: bool,
    pub audio_levels: [f32; 2],
    pub finished: bool,
}


#[allow(clippy::too_many_arguments)]
pub fn run_video_decode_loop(
    path: &str,
    start_secs: f64,
    duration_secs: f64,
    w: u32,
    h: u32,
    play_fps: f64,
    started_at: Instant,
    stop: &AtomicBool,
    child_handle: &ChildHandle,
    shared: &Mutex<PlaybackShared>,
    notify_repaint: &RepaintNotifier,
) {
    // High-sharpness Lanczos-3 downscale with accurate rounding + full chroma interpolation,
    // matching CapCut's native-DPI Player sharpness (avoids `fast_bilinear` text smearing).
    let vf = format!(
        "scale={w}:{h}:flags=lanczos+accurate_rnd+full_chroma_int,fps={play_fps:.3}"
    );
    let seek = format!("{:.3}", start_secs.max(0.0));
    let Ok(mut child) = hidden_ffmpeg()
        .args([
            "-v",
            "error",
            "-analyzeduration",
            "200000",
            "-probesize",
            "500000",
            "-threads",
            "0",
            "-fflags",
            "nobuffer",
            "-ss",
            &seek,
            "-i",
            path,
            "-an",
            "-vf",
            &vf,
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        if let Ok(mut g) = shared.lock() {
            g.finished = true;
        }
        notify_repaint();
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };

    if !child_handle.install_or_kill(child, stop) {
        return;
    }

    let frame_bytes = (w as usize) * (h as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let mut anchor_opt: Option<Instant> = None;
    let mut frame_idx: u64 = 0;
    let mut catchup_skips: u32 = 0;
    let frame_period = 1.0 / play_fps;

    while !stop.load(Ordering::Acquire) {
        if stdout.read_exact(&mut buf).is_err() {
            break;
        }
        let anchor = *anchor_opt.get_or_insert_with(|| {
            let delay = started_at.elapsed().as_secs_f64();
            if delay <= PLAYBACK_BRIDGE_MAX_SECS {
                started_at
            } else {
                Instant::now()
                    .checked_sub(Duration::from_secs_f64(PLAYBACK_BRIDGE_MAX_SECS))
                    .unwrap_or(started_at)
            }
        });
        let target_elapsed = (frame_idx as f64) * frame_period;
        let elapsed_now = anchor.elapsed().as_secs_f64();

        // Catch up past the brief startup bridge (~2–3 frames) in a few milliseconds without
        // snapping the playhead backward or uploading already-passed frames.
        if elapsed_now > target_elapsed + frame_period * 1.25
            && catchup_skips < 15
            && (start_secs + target_elapsed + frame_period * 2.0) < duration_secs
        {
            catchup_skips += 1;
            frame_idx += 1;
            continue;
        }

        while !stop.load(Ordering::Acquire) {
            let elapsed = anchor.elapsed().as_secs_f64();
            if elapsed >= target_elapsed {
                break;
            }
            let rem = target_elapsed - elapsed;
            std::thread::sleep(Duration::from_millis((rem * 1000.0).min(5.0).max(1.0) as u64));
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        let cur_time = (start_secs + target_elapsed).min(duration_secs);
        if let Ok(mut g) = shared.lock() {
            g.latest_frame = Some((w, h, buf.clone()));
            g.current_time_secs = cur_time;
            g.first_video_frame_ready = true;
        }
        notify_repaint();
        frame_idx += 1;
    }

    child_handle.take_and_reap();

    if !stop.load(Ordering::Acquire) {
        if let Ok(mut g) = shared.lock() {
            g.finished = true;
            g.audio_levels = [0.0, 0.0];
        }
        notify_repaint();
    }
}


/// Visual stream specification for one active or upcoming Timeline `Video` clip.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineVideoClipSpec {
    pub clip_id: u64,
    pub asset_id: u64,
    pub path: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub trim_in_secs: f64,
    pub trim_out_secs: f64,
    pub fps: f32,
    pub target_w: u32,
    pub target_h: u32,
    /// When `Some(t)`, decodes and holds one crisp Lanczos-3 still frame at `t` (`Freeze`).
    pub frozen_frame_secs: Option<f64>,
    /// Playback speed multiplier (`0.1..=100.0`, default `1.0`).
    pub speed_rate: f32,
}

impl TimelineVideoClipSpec {
    pub fn matches_slot(&self, other: &Self) -> bool {
        self.clip_id == other.clip_id
            && self.asset_id == other.asset_id
            && self.path == other.path
            && self.frozen_frame_secs.map(f64::to_bits) == other.frozen_frame_secs.map(f64::to_bits)
            && (self.trim_in_secs - other.trim_in_secs).abs() <= 1e-3
            && (self.speed_rate - other.speed_rate).abs() <= 1e-3
            && (self.target_w as i32 - other.target_w as i32).abs() <= 16
            && (self.target_h as i32 - other.target_h as i32).abs() <= 16
    }
}


struct TimelineVideoSlotShared {
    latest_frame: Option<(u32, u32, Vec<u8>)>,
    prewarm_frame0: Option<(u32, u32, Vec<u8>)>,
    first_frame_ready: bool,
}

pub struct TimelineVideoSlot {
    pub spec: TimelineVideoClipSpec,
    stop: Arc<AtomicBool>,
    child: ChildHandle,
    shared: Arc<Mutex<TimelineVideoSlotShared>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl TimelineVideoSlot {
    pub fn start(
        spec: TimelineVideoClipSpec,
        slot_timeline_start_secs: f64,
        timeline_start_secs: f64,
        started_at: Instant,
        notify_repaint: RepaintNotifier,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let child = ChildHandle::default();
        let shared = Arc::new(Mutex::new(TimelineVideoSlotShared {
            latest_frame: None,
            prewarm_frame0: None,
            first_frame_ready: false,
        }));
        let t_spec = spec.clone();
        let t_stop = Arc::clone(&stop);
        let t_child = child.clone();
        let t_shared = Arc::clone(&shared);
        let thread = std::thread::spawn(move || {
            run_timeline_video_slot_loop(
                &t_spec,
                slot_timeline_start_secs,
                timeline_start_secs,
                started_at,
                &t_stop,
                &t_child,
                &t_shared,
                &notify_repaint,
            );
        });
        Self {
            spec,
            stop,
            child,
            shared,
            thread: Some(thread),
        }
    }

    pub fn poll_frame(&self) -> (Option<RgbaFrame>, bool) {
        let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let raw = if let Some(frame) = guard.latest_frame.take() {
            guard.prewarm_frame0 = None;
            Some(frame)
        } else {
            guard.prewarm_frame0.take()
        };
        let frame = raw.map(|(w, h, rgba)| {
            RgbaFrame::from_rgba(w, h, rgba)
        });
        (frame, guard.first_frame_ready)
    }

    pub fn stop_nonblocking(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.child.kill_now();
        if let Some(h) = self.thread.take() {
            std::thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}

impl Drop for TimelineVideoSlot {
    fn drop(&mut self) {
        self.stop_nonblocking();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_timeline_video_slot_loop(
    spec: &TimelineVideoClipSpec,
    slot_timeline_start_secs: f64,
    timeline_start_secs: f64,
    started_at: Instant,
    stop: &AtomicBool,
    child_handle: &ChildHandle,
    shared: &Mutex<TimelineVideoSlotShared>,
    notify_repaint: &RepaintNotifier,
) {
    let play_fps = f64::from(spec.fps.clamp(15.0, 30.0));
    let w = spec.target_w.max(2);
    let h = spec.target_h.max(2);
    let speed = f64::from(spec.speed_rate.clamp(0.1, 100.0));

    // Frozen segment (`Freeze`): decode ONE exact Lanczos-3 frame and hold it for `[start..end]`
    // with zero continuous decode CPU usage.
    if let Some(frozen_t) = spec.frozen_frame_secs {
        let seek = format!("{:.3}", frozen_t.max(0.0));
        let vf = format!("scale={w}:{h}:flags=lanczos+accurate_rnd+full_chroma_int");
        let Ok(mut child) = hidden_ffmpeg()
            .args([
                "-v",
                "error",
                "-analyzeduration",
                "200000",
                "-probesize",
                "500000",
                "-ss",
                &seek,
                "-i",
                &spec.path,
                "-an",
                "-frames:v",
                "1",
                "-vf",
                &vf,
            ])
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        if !child_handle.install_or_kill(child, stop) {
            return;
        }
        let frame_bytes = (w as usize) * (h as usize) * 4;
        let mut buf = vec![0u8; frame_bytes];
        if stdout.read_exact(&mut buf).is_ok() && !stop.load(Ordering::Acquire) {
            if let Ok(mut g) = shared.lock() {
                g.prewarm_frame0 = Some((w, h, buf.clone()));
                g.latest_frame = Some((w, h, buf));
                g.first_frame_ready = true;
            }
            notify_repaint();
        }
        child_handle.take_and_reap();
        while !stop.load(Ordering::Acquire) {
            let now_t = timeline_start_secs + started_at.elapsed().as_secs_f64();
            if now_t >= spec.end_secs - 0.001 {
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        return;
    }

    let src_start = (spec.trim_in_secs
        + (slot_timeline_start_secs - spec.start_secs).max(0.0) * speed)
        .clamp(spec.trim_in_secs, (spec.trim_out_secs - 0.001).max(spec.trim_in_secs));

    let vf = if (speed - 1.0).abs() > 1e-3 {
        format!(
            "setpts=(PTS-STARTPTS)/{speed:.5},scale={w}:{h}:flags=lanczos+accurate_rnd+full_chroma_int,fps={play_fps:.3}"
        )
    } else {
        format!(
            "scale={w}:{h}:flags=lanczos+accurate_rnd+full_chroma_int,fps={play_fps:.3}"
        )
    };
    let seek = format!("{:.3}", src_start.max(0.0));
    let Ok(mut child) = hidden_ffmpeg()
        .args([
            "-v",
            "error",
            "-analyzeduration",
            "200000",
            "-probesize",
            "500000",
            "-threads",
            "0",
            "-fflags",
            "nobuffer",
            "-ss",
            &seek,
            "-i",
            &spec.path,
            "-an",
            "-vf",
            &vf,
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };

    if !child_handle.install_or_kill(child, stop) {
        return;
    }

    let frame_bytes = (w as usize) * (h as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let frame_period = 1.0 / play_fps;
    let mut frame_idx: u64 = 0;
    let mut catchup_skips: u32 = 0;

    while !stop.load(Ordering::Acquire) {
        let frame_timeline_t = slot_timeline_start_secs + (frame_idx as f64) * frame_period;
        if frame_idx > 0 && frame_timeline_t >= spec.end_secs - 0.001 {
            break;
        }
        if stdout.read_exact(&mut buf).is_err() {
            break;
        }
        if stop.load(Ordering::Acquire) {
            break;
        }

        // Pre-warmed frame #0 is stashed immediately so promoting this slot at the exact cut
        // boundary displays a crisp 1:1 Lanczos-3 frame with 0ms stall.
        if frame_idx == 0 {
            if let Ok(mut g) = shared.lock() {
                g.prewarm_frame0 = Some((w, h, buf.clone()));
                g.first_frame_ready = true;
            }
        }

        let master_now = timeline_start_secs + started_at.elapsed().as_secs_f64();
        if frame_idx > 0
            && master_now > frame_timeline_t + frame_period * 1.25
            && catchup_skips < 15
            && (frame_timeline_t + frame_period * 2.0) < spec.end_secs
        {
            catchup_skips += 1;
            frame_idx += 1;
            continue;
        }

        while !stop.load(Ordering::Acquire) {
            let now_t = timeline_start_secs + started_at.elapsed().as_secs_f64();
            if now_t >= frame_timeline_t {
                break;
            }
            let rem = frame_timeline_t - now_t;
            std::thread::sleep(Duration::from_millis((rem * 1000.0).min(6.0).max(1.0) as u64));
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        if let Ok(mut g) = shared.lock() {
            g.latest_frame = Some((w, h, buf.clone()));
            g.prewarm_frame0 = None;
            g.first_frame_ready = true;
        }
        notify_repaint();
        frame_idx += 1;
    }

    child_handle.take_and_reap();
}


