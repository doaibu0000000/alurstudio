use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{
    ChildHandle, PLAYBACK_BRIDGE_MAX_SECS, PlaybackStartGate, RepaintNotifier, RgbaFrame,
    hidden_ffmpeg,
};

pub struct PlaybackShared {
    pub latest_frame: Option<(u32, u32, Vec<u8>)>,
    pub recycled_frame: Option<Vec<u8>>,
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
    start_gate: Option<Arc<PlaybackStartGate>>,
    stop: &AtomicBool,
    child_handle: &ChildHandle,
    shared: &Mutex<PlaybackShared>,
    notify_repaint: &RepaintNotifier,
) {
    let frame_bytes = (w as usize) * (h as usize) * 4;
    let mut buf = vec![0u8; frame_bytes];
    let mut anchor_opt: Option<Instant> = None;
    let frame_period = 1.0 / play_fps;
    let mut gate_signaled = false;
    let signal_gate = |flag: &mut bool| {
        if !*flag {
            *flag = true;
            if let Some(ref g) = start_gate {
                g.signal_video_ready();
            }
        }
    };

    // Fast path (Windows): native in-process Media Foundation NV12 decode + fused bilinear RGBA8
    // downscale with warm decoder handoff from `SeekFrameWorker` (~2ms startup, zero GOP stall!).
    #[cfg(target_os = "windows")]
    {
        let warm_mf = crate::mf_video::take_warm_reader(path, start_secs, 1.5);
        let warm_prev_pts = warm_mf.as_ref().and_then(|r| r.last_pts_secs());
        let mf_opt = warm_mf.or_else(|| crate::mf_video::MfVideoReader::open(path, start_secs));
        if let Some(mut mf) = mf_opt {
            let mut emitted_any = false;
            let warm_already_at_start = warm_prev_pts.is_some_and(|p| {
                (start_secs <= 0.05 && p <= 0.14) || (p - start_secs).abs() <= 0.055
            });
            let mut pts_shift: Option<f64> = warm_already_at_start
                .then(|| warm_prev_pts.map(|p| (p - start_secs).clamp(0.0, 0.25)))
                .flatten();
            let mut min_pts = if warm_already_at_start {
                None
            } else {
                Some((start_secs - 0.018).max(0.0))
            };
            let mut last_present_elapsed = if warm_already_at_start { 0.0 } else { -frame_period };
            if warm_already_at_start {
                // Current frame is already painted on screen; keep `emitted_any = true` after
                // pre-decoding frame #1 so `start_gate` releases in ~2ms with exact 33ms cadence.
                if let Ok(mut g) = shared.lock() {
                    g.first_video_frame_ready = true;
                }
            }
            while !stop.load(Ordering::Acquire) {
                let Some(pts_secs) =
                    mf.read_next_rgba_frame_cancellable(min_pts, Some(stop), w, h, &mut buf)
                else {
                    break;
                };
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let shift = *pts_shift.get_or_insert_with(|| (pts_secs - start_secs).clamp(0.0, 0.25));
                if !emitted_any {
                    emitted_any = true;
                    signal_gate(&mut gate_signaled);
                }
                let anchor = *anchor_opt.get_or_insert_with(|| {
                    if let Some(ref gate) = start_gate {
                        gate.wait_until_released(stop)
                    } else {
                        let delay = started_at.elapsed().as_secs_f64();
                        if delay <= PLAYBACK_BRIDGE_MAX_SECS {
                            started_at
                        } else {
                            Instant::now()
                                .checked_sub(Duration::from_secs_f64(PLAYBACK_BRIDGE_MAX_SECS))
                                .unwrap_or(started_at)
                        }
                    }
                });
                let target_elapsed = ((pts_secs - shift) - start_secs).max(0.0);
                // Pace down to `play_fps` (e.g. 60fps source playing into 30fps preview).
                if target_elapsed - last_present_elapsed < frame_period * 0.75
                    && target_elapsed > 0.0
                {
                    min_pts = Some(start_secs + shift + last_present_elapsed + frame_period * 0.85);
                    continue;
                }
                let elapsed_now = anchor.elapsed().as_secs_f64();
                if elapsed_now > target_elapsed + frame_period * 1.35
                    && (start_secs + elapsed_now + frame_period) < duration_secs
                {
                    min_pts = Some(start_secs + shift + elapsed_now);
                    continue;
                }
                min_pts = None;
                while !stop.load(Ordering::Acquire) {
                    let elapsed = anchor.elapsed().as_secs_f64();
                    if elapsed >= target_elapsed {
                        break;
                    }
                    let rem = target_elapsed - elapsed;
                    std::thread::sleep(Duration::from_millis(
                        (rem * 1000.0).min(5.0).max(1.0) as u64,
                    ));
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                last_present_elapsed = target_elapsed;
                let cur_time = (start_secs + target_elapsed).min(duration_secs);
                if let Ok(mut g) = shared.lock() {
                    let next_buf = g
                        .recycled_frame
                        .take()
                        .filter(|b| b.len() == frame_bytes)
                        .unwrap_or_else(|| vec![0u8; frame_bytes]);
                    let ready = std::mem::replace(&mut buf, next_buf);
                    if let Some((_, _, old)) = g.latest_frame.replace((w, h, ready)) {
                        if old.len() == frame_bytes {
                            g.recycled_frame = Some(old);
                        }
                    }
                    g.current_time_secs = cur_time;
                    g.first_video_frame_ready = true;
                }
                notify_repaint();
            }
            // Return healthy decoder to warm pool on Pause so pressing Space again resumes in ~2ms!
            crate::mf_video::return_warm_reader(mf);
            signal_gate(&mut gate_signaled);
            if emitted_any || stop.load(Ordering::Acquire) {
                if !stop.load(Ordering::Acquire) {
                    if let Ok(mut g) = shared.lock() {
                        g.finished = true;
                        g.audio_levels = [0.0, 0.0];
                    }
                    notify_repaint();
                }
                return;
            }
        }
    }

    // Fallback for codecs unsupported by Windows MF (WebM/VP9/AV1/MKV/ProRes):
    // single-threaded decode + fast bilinear downscale + compact `yuv420p` pipe (~2.4x less RAM,
    // ~5x less CPU vs `-threads 0 / lanczos / rgba`).
    let vf = format!("scale={w}:{h}:flags=fast_bilinear,fps={play_fps:.3}");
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
            "-an",
            "-vf",
            &vf,
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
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

    let yuv_bytes = (w as usize) * (h as usize) * 3 / 2;
    let mut yuv_buf = vec![0u8; yuv_bytes];
    let mut frame_idx: u64 = 0;
    let mut catchup_skips: u32 = 0;

    while !stop.load(Ordering::Acquire) {
        if stdout.read_exact(&mut yuv_buf).is_err() {
            break;
        }
        signal_gate(&mut gate_signaled);
        let anchor = *anchor_opt.get_or_insert_with(|| {
            if let Some(ref gate) = start_gate {
                gate.wait_until_released(stop)
            } else {
                let delay = started_at.elapsed().as_secs_f64();
                if delay <= PLAYBACK_BRIDGE_MAX_SECS {
                    started_at
                } else {
                    Instant::now()
                        .checked_sub(Duration::from_secs_f64(PLAYBACK_BRIDGE_MAX_SECS))
                        .unwrap_or(started_at)
                }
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
        let rgba = RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba;
        let cur_time = (start_secs + target_elapsed).min(duration_secs);
        if let Ok(mut g) = shared.lock() {
            g.latest_frame = Some((w, h, rgba));
            g.current_time_secs = cur_time;
            g.first_video_frame_ready = true;
        }
        notify_repaint();
        frame_idx += 1;
    }

    child_handle.take_and_reap();
    signal_gate(&mut gate_signaled);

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
    /// When `true`, plays the source range `[trim_in_secs .. trim_out_secs]` backward natively
    /// via double-buffered Rust windowed frame reversal (zero transcode, zero SSD bloat).
    pub reversed: bool,
}

impl TimelineVideoClipSpec {
    pub fn matches_slot(&self, other: &Self) -> bool {
        self.clip_id == other.clip_id
            && self.asset_id == other.asset_id
            && self.path == other.path
            && self.reversed == other.reversed
            && self.frozen_frame_secs.map(f64::to_bits) == other.frozen_frame_secs.map(f64::to_bits)
            && (self.trim_in_secs - other.trim_in_secs).abs() <= 1e-3
            && (self.trim_out_secs - other.trim_out_secs).abs() <= 1e-3
            && (self.speed_rate - other.speed_rate).abs() <= 1e-3
            && (self.target_w as i32 - other.target_w as i32).abs() <= 16
            && (self.target_h as i32 - other.target_h as i32).abs() <= 16
    }
}

/// One bounded backward playback window decoded forward and reversed in-place in Rust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReversePlaybackWindow {
    pub tl_start: f64,
    pub tl_end: f64,
    pub src_start: f64,
    pub src_dur: f64,
}

/// Computes contiguous backward source windows covering `[slot_timeline_start_secs .. spec.end_secs]`.
/// Window #0 uses a short `0.75s` span for snappy startup; subsequent windows use `2.50s` prefetched
/// ahead on a background thread while keeping RAM bounded across arbitrarily long 4K clips.
#[must_use]
pub fn compute_reverse_playback_windows(
    spec: &TimelineVideoClipSpec,
    slot_timeline_start_secs: f64,
    play_fps: f64,
) -> Vec<ReversePlaybackWindow> {
    let speed = f64::from(spec.speed_rate.clamp(0.1, 100.0));
    let frame_period = 1.0 / play_fps.clamp(1.0, 240.0);
    let mut cur_tl = slot_timeline_start_secs.clamp(spec.start_secs, spec.end_secs);
    let mut out = Vec::new();
    let mut first = true;

    while cur_tl < spec.end_secs - 1e-4 {
        let base_tl_dur: f64 = if first { 0.45 } else { 2.50 };
        let win_tl_dur = base_tl_dur.min(5.0 / speed).max(frame_period * 4.0);
        let win_tl_end = (cur_tl + win_tl_dur).min(spec.end_secs);
        let src_end = (spec.trim_out_secs - (cur_tl - spec.start_secs).max(0.0) * speed)
            .clamp(spec.trim_in_secs, spec.trim_out_secs);
        let src_start = (spec.trim_out_secs - (win_tl_end - spec.start_secs).max(0.0) * speed)
            .clamp(spec.trim_in_secs, src_end);
        let src_dur = src_end - src_start;
        if src_dur < 1e-4 {
            break;
        }
        out.push(ReversePlaybackWindow {
            tl_start: cur_tl,
            tl_end: win_tl_end,
            src_start,
            src_dur,
        });
        cur_tl = win_tl_end;
        first = false;
    }
    out
}


struct TimelineVideoSlotShared {
    latest_frame: Option<(u32, u32, Vec<u8>)>,
    prewarm_frame0: Option<(u32, u32, Vec<u8>)>,
    recycled_frame: Option<Vec<u8>>,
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
        start_gate: Option<Arc<PlaybackStartGate>>,
        notify_repaint: RepaintNotifier,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let child = ChildHandle::default();
        let shared = Arc::new(Mutex::new(TimelineVideoSlotShared {
            latest_frame: None,
            prewarm_frame0: None,
            recycled_frame: None,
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
                start_gate,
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
        let frame = raw.map(|(w, h, rgba)| RgbaFrame::from_rgba(w, h, rgba));
        (frame, guard.first_frame_ready)
    }

    /// Returns a consumed RGBA frame buffer to the decoder thread for zero-allocation ping-pong reuse.
    pub fn recycle_frame_buf(&self, buf: Vec<u8>) {
        if let Ok(mut guard) = self.shared.lock() {
            guard.recycled_frame = Some(buf);
        }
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
    start_gate: Option<Arc<PlaybackStartGate>>,
    stop: &Arc<AtomicBool>,
    child_handle: &ChildHandle,
    shared: &Mutex<TimelineVideoSlotShared>,
    notify_repaint: &RepaintNotifier,
) {
    let play_fps = f64::from(spec.fps.clamp(15.0, 30.0));
    let w = spec.target_w.max(2);
    let h = spec.target_h.max(2);
    let speed = f64::from(spec.speed_rate.clamp(0.1, 100.0));
    let is_initial_slot = start_gate.is_some();
    let mut gate_signaled = false;
    let signal_gate = |flag: &mut bool| {
        if !*flag {
            *flag = true;
            if let Some(ref g) = start_gate {
                g.signal_video_ready();
            }
        }
    };
    let resolve_clock_anchor = || -> Instant {
        match start_gate {
            Some(ref g) => g.wait_until_released(stop),
            None => started_at,
        }
    };

    // Frozen segment (`Freeze`): decode ONE exact frame and hold it for `[start..end]`
    // with zero continuous decode CPU usage.
    if let Some(frozen_t) = spec.frozen_frame_secs {
        let mut decoded_freeze: Option<Vec<u8>> = None;
        #[cfg(target_os = "windows")]
        {
            if let Some(mut mf) = crate::mf_video::MfVideoReader::open(&spec.path, frozen_t) {
                let mut fbuf = vec![0u8; (w as usize) * (h as usize) * 4];
                if mf
                    .read_next_rgba_frame(Some((frozen_t - 0.025).max(0.0)), w, h, &mut fbuf)
                    .is_some()
                {
                    decoded_freeze = Some(fbuf);
                }
            }
        }
        if decoded_freeze.is_none() {
            let seek = format!("{:.3}", frozen_t.max(0.0));
            let vf = format!("scale={w}:{h}:flags=lanczos+accurate_rnd+full_chroma_int");
            if let Ok(mut child) = hidden_ffmpeg()
                .args([
                    "-v",
                    "error",
                    "-analyzeduration",
                    "100000",
                    "-probesize",
                    "200000",
                    "-threads",
                    "1",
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
                .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdout) = child.stdout.take() {
                    if child_handle.install_or_kill(child, stop) {
                        let yuv_bytes = (w as usize) * (h as usize) * 3 / 2;
                        let mut yuv_buf = vec![0u8; yuv_bytes];
                        if stdout.read_exact(&mut yuv_buf).is_ok() && !stop.load(Ordering::Acquire)
                        {
                            decoded_freeze = Some(RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba);
                        }
                        child_handle.take_and_reap();
                    }
                } else {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
        if let Some(buf) = decoded_freeze {
            if !stop.load(Ordering::Acquire) {
                if let Ok(mut g) = shared.lock() {
                    g.prewarm_frame0 = Some((w, h, buf.clone()));
                    g.latest_frame = Some((w, h, buf));
                    g.first_frame_ready = true;
                }
                notify_repaint();
            }
        }
        signal_gate(&mut gate_signaled);
        let clock_anchor = resolve_clock_anchor();
        while !stop.load(Ordering::Acquire) {
            let now_t = timeline_start_secs + clock_anchor.elapsed().as_secs_f64();
            if now_t >= spec.end_secs - 0.001 {
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        return;
    }

    // Native zero-transcode reverse playback (`Reverse`): double-buffered prefetch worker decodes
    // bounded backward windows forward, reverses frames in-place in pure Rust (`Vec::reverse`),
    // and feeds the master-clock presenter with zero intermediate video re-encoding or SSD bloat.
    if spec.reversed {
        signal_gate(&mut gate_signaled);
        let clock_anchor = resolve_clock_anchor();
        run_reversed_video_slot_loop(
            spec,
            slot_timeline_start_secs,
            timeline_start_secs,
            clock_anchor,
            play_fps,
            w,
            h,
            speed,
            stop,
            child_handle,
            shared,
            notify_repaint,
        );
        return;
    }

    let src_start = (spec.trim_in_secs
        + (slot_timeline_start_secs - spec.start_secs).max(0.0) * speed)
        .clamp(spec.trim_in_secs, (spec.trim_out_secs - 0.001).max(spec.trim_in_secs));
    let frame_period = 1.0 / play_fps;

    // Fast path (Windows): native in-process Media Foundation NV12 decoder with warm reader
    // handoff from `SeekFrameWorker` / prior pause (~2ms startup even mid-7s-GOP!) + B-frame
    // `ctts` PTS-shift alignment (zero 100ms frame-0 -> frame-1 freeze!) + lockstep `start_gate`.
    #[cfg(target_os = "windows")]
    {
        let warm_mf = if is_initial_slot {
            crate::mf_video::take_warm_reader(&spec.path, src_start, 1.5)
        } else {
            None
        };
        let warm_prev_pts = warm_mf.as_ref().and_then(|r| r.last_pts_secs());
        let mf_opt = warm_mf.or_else(|| {
            if is_initial_slot {
                crate::mf_video::MfVideoReader::open(&spec.path, src_start)
            } else {
                crate::mf_video::MfVideoReader::open_with_threads(&spec.path, src_start, 2)
            }
        });
        if let Some(mut mf) = mf_opt {
            let frame_bytes = (w as usize) * (h as usize) * 4;
            let mut buf = vec![0u8; frame_bytes];
            let warm_already_at_start = warm_prev_pts.is_some_and(|p| {
                (src_start <= 0.05 && p <= 0.14) || (p - src_start).abs() <= 0.055
            });
            let mut pts_shift: Option<f64> = warm_already_at_start
                .then(|| warm_prev_pts.map(|p| (p - src_start).clamp(0.0, 0.25)))
                .flatten();
            let mut emitted_any = warm_already_at_start;
            let mut min_pts = if warm_already_at_start {
                None
            } else {
                Some((src_start - 0.018).max(0.0))
            };
            let mut last_tl_t = if warm_already_at_start {
                slot_timeline_start_secs
            } else {
                slot_timeline_start_secs - frame_period
            };
            let mut clock_anchor: Option<Instant> = None;

            if warm_already_at_start {
                if let Ok(mut g) = shared.lock() {
                    g.first_frame_ready = true;
                }
            }

            while !stop.load(Ordering::Acquire) {
                let Some(pts_secs) =
                    mf.read_next_rgba_frame_cancellable(min_pts, Some(stop), w, h, &mut buf)
                else {
                    break;
                };
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let shift = *pts_shift.get_or_insert_with(|| (pts_secs - src_start).clamp(0.0, 0.25));
                let frame_timeline_t = if !emitted_any {
                    slot_timeline_start_secs
                } else {
                    (spec.start_secs
                        + (((pts_secs - shift) - spec.trim_in_secs) / speed).max(0.0))
                    .max(slot_timeline_start_secs)
                };
                if emitted_any && frame_timeline_t >= spec.end_secs - 0.001 {
                    break;
                }

                // Frame #0 (cold) OR Frame #1 (warm handoff): release `start_gate` immediately
                // so playhead, video, and audio launch in lockstep with ~2ms warm latency!
                if !emitted_any {
                    emitted_any = true;
                    if let Ok(mut g) = shared.lock() {
                        g.prewarm_frame0 = Some((w, h, buf.clone()));
                        g.first_frame_ready = true;
                    }
                    signal_gate(&mut gate_signaled);
                } else {
                    signal_gate(&mut gate_signaled);
                    if frame_timeline_t - last_tl_t < frame_period * 0.75 {
                        let next_tl = last_tl_t + frame_period * 0.85;
                        min_pts = Some(
                            spec.trim_in_secs + shift + (next_tl - spec.start_secs).max(0.0) * speed,
                        );
                        continue;
                    }
                }

                let anchor = *clock_anchor.get_or_insert_with(resolve_clock_anchor);
                let master_now = timeline_start_secs + anchor.elapsed().as_secs_f64();
                if emitted_any
                    && frame_timeline_t > slot_timeline_start_secs
                    && master_now > frame_timeline_t + frame_period * 1.35
                    && (master_now + frame_period) < spec.end_secs
                {
                    min_pts = Some(
                        spec.trim_in_secs + shift + (master_now - spec.start_secs).max(0.0) * speed,
                    );
                    continue;
                }
                min_pts = None;

                while !stop.load(Ordering::Acquire) {
                    let now_t = timeline_start_secs + anchor.elapsed().as_secs_f64();
                    if now_t >= frame_timeline_t {
                        break;
                    }
                    let rem = frame_timeline_t - now_t;
                    std::thread::sleep(Duration::from_millis(
                        (rem * 1000.0).min(6.0).max(1.0) as u64,
                    ));
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                last_tl_t = frame_timeline_t;
                if let Ok(mut g) = shared.lock() {
                    let next_buf = g
                        .recycled_frame
                        .take()
                        .filter(|b| b.len() == frame_bytes)
                        .unwrap_or_else(|| vec![0u8; frame_bytes]);
                    let ready = std::mem::replace(&mut buf, next_buf);
                    if let Some((_, _, old)) = g.latest_frame.replace((w, h, ready)) {
                        if old.len() == frame_bytes {
                            g.recycled_frame = Some(old);
                        }
                    }
                    g.prewarm_frame0 = None;
                    g.first_frame_ready = true;
                }
                notify_repaint();
            }
            // Return healthy decoder to warm pool on Pause so resuming Play takes ~2ms!
            if (speed - 1.0).abs() <= 1e-3 {
                crate::mf_video::return_warm_reader(mf);
            }
            signal_gate(&mut gate_signaled);
            if emitted_any || stop.load(Ordering::Acquire) {
                return;
            }
        }
    }

    // Fallback for codecs unsupported by Windows MF (WebM/VP9/AV1/MKV/ProRes):
    // fast bilinear downscale + compact `yuv420p` pipe.
    let vf = if (speed - 1.0).abs() > 1e-3 {
        format!(
            "setpts=(PTS-STARTPTS)/{speed:.5},scale={w}:{h}:flags=fast_bilinear,fps={play_fps:.3}"
        )
    } else {
        format!("scale={w}:{h}:flags=fast_bilinear,fps={play_fps:.3}")
    };
    let seek = format!("{:.3}", src_start.max(0.0));
    let Ok(mut child) = hidden_ffmpeg()
        .args([
            "-v",
            "error",
            "-analyzeduration",
            "100000",
            "-probesize",
            "200000",
            "-threads",
            "4",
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
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        signal_gate(&mut gate_signaled);
        return;
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        signal_gate(&mut gate_signaled);
        return;
    };

    if !child_handle.install_or_kill(child, stop) {
        signal_gate(&mut gate_signaled);
        return;
    }

    let yuv_bytes = (w as usize) * (h as usize) * 3 / 2;
    let mut yuv_buf = vec![0u8; yuv_bytes];
    let mut frame_idx: u64 = 0;
    let mut catchup_skips: u32 = 0;
    let mut clock_anchor: Option<Instant> = None;

    while !stop.load(Ordering::Acquire) {
        let frame_timeline_t = slot_timeline_start_secs + (frame_idx as f64) * frame_period;
        if frame_idx > 0 && frame_timeline_t >= spec.end_secs - 0.001 {
            break;
        }
        if stdout.read_exact(&mut yuv_buf).is_err() {
            break;
        }
        if stop.load(Ordering::Acquire) {
            break;
        }

        // Pre-warmed frame #0 is stashed immediately so promoting this slot at the exact cut
        // boundary displays cleanly with 0ms stall.
        if frame_idx == 0 {
            let rgba0 = RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba;
            if let Ok(mut g) = shared.lock() {
                g.prewarm_frame0 = Some((w, h, rgba0));
                g.first_frame_ready = true;
            }
            signal_gate(&mut gate_signaled);
        }

        let anchor = *clock_anchor.get_or_insert_with(resolve_clock_anchor);
        let master_now = timeline_start_secs + anchor.elapsed().as_secs_f64();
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
            let now_t = timeline_start_secs + anchor.elapsed().as_secs_f64();
            if now_t >= frame_timeline_t {
                break;
            }
            let rem = frame_timeline_t - now_t;
            std::thread::sleep(Duration::from_millis((rem * 1000.0).min(6.0).max(1.0) as u64));
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        let rgba = RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba;
        if let Ok(mut g) = shared.lock() {
            g.latest_frame = Some((w, h, rgba));
            g.prewarm_frame0 = None;
            g.first_frame_ready = true;
        }
        notify_repaint();
        frame_idx += 1;
    }

    child_handle.take_and_reap();
    signal_gate(&mut gate_signaled);
}

#[allow(clippy::too_many_arguments)]
fn run_reversed_video_slot_loop(
    spec: &TimelineVideoClipSpec,
    slot_timeline_start_secs: f64,
    timeline_start_secs: f64,
    started_at: Instant,
    play_fps: f64,
    w: u32,
    h: u32,
    speed: f64,
    stop: &Arc<AtomicBool>,
    child_handle: &ChildHandle,
    shared: &Mutex<TimelineVideoSlotShared>,
    notify_repaint: &RepaintNotifier,
) {
    let windows = compute_reverse_playback_windows(spec, slot_timeline_start_secs, play_fps);
    if windows.is_empty() {
        return;
    }

    let yuv_bytes = (w as usize) * (h as usize) * 3 / 2;
    let frame_period = 1.0 / play_fps;
    let vf = if (speed - 1.0).abs() > 1e-3 {
        format!(
            "setpts=(PTS-STARTPTS)/{speed:.5},fps={play_fps:.3},scale={w}:{h}:flags=fast_bilinear"
        )
    } else {
        format!("fps={play_fps:.3},scale={w}:{h}:flags=fast_bilinear")
    };

    let (tx, rx) = std::sync::mpsc::sync_channel::<(ReversePlaybackWindow, Vec<Vec<u8>>)>(2);
    let path_owned = spec.path.clone();
    let stop_pref = Arc::clone(stop);
    let child_pref = child_handle.clone();

    let prefetch_handle = std::thread::spawn(move || {
        for win in windows {
            if stop_pref.load(Ordering::Acquire) {
                break;
            }
            let seek = format!("{:.4}", win.src_start.max(0.0));
            let dur = format!("{:.4}", win.src_dur.max(0.02));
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
                    "-ss",
                    &seek,
                    "-t",
                    &dur,
                    "-i",
                    &path_owned,
                    "-an",
                    "-vf",
                    &vf,
                ])
                .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                break;
            };
            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                break;
            };
            if !child_pref.install_or_kill(child, &stop_pref) {
                break;
            }
            let est_frames = (((win.tl_end - win.tl_start) * play_fps).ceil() as usize).clamp(1, 240);
            let max_frames = est_frames + 6;
            let mut frames: Vec<Vec<u8>> = Vec::with_capacity(est_frames);
            while !stop_pref.load(Ordering::Acquire) && frames.len() < max_frames {
                let mut buf = vec![0u8; yuv_bytes];
                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }
                frames.push(buf);
            }
            child_pref.take_and_reap();
            if stop_pref.load(Ordering::Acquire) {
                break;
            }
            if frames.is_empty() {
                continue;
            }
            // Pure-Rust O(N) pointer-swap reversal (~0.001 ms for 75 frames), keeping compact
            // YUV420p frames (~2.67x less RAM inside the reverse prefetch window!).
            frames.reverse();
            if tx.send((win, frames)).is_err() {
                break;
            }
        }
    });

    let mut global_frame_idx: u64 = 0;
    let mut catchup_skips: u32 = 0;

    'windows: while !stop.load(Ordering::Acquire) {
        let Ok((win, frames)) = rx.recv() else {
            break;
        };
        let n = frames.len();
        if n == 0 {
            continue;
        }
        let step = ((win.tl_end - win.tl_start) / (n as f64)).max(frame_period * 0.25);
        for (local_i, yuv_buf) in frames.into_iter().enumerate() {
            if stop.load(Ordering::Acquire) {
                break 'windows;
            }
            let frame_timeline_t = win.tl_start + (local_i as f64) * step;
            if global_frame_idx > 0 && frame_timeline_t >= spec.end_secs - 0.001 {
                break 'windows;
            }
            if global_frame_idx == 0 {
                let rgba0 = RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba;
                if let Ok(mut g) = shared.lock() {
                    g.prewarm_frame0 = Some((w, h, rgba0));
                    g.first_frame_ready = true;
                }
            }
            let master_now = timeline_start_secs + started_at.elapsed().as_secs_f64();
            if global_frame_idx > 0
                && master_now > frame_timeline_t + frame_period * 1.25
                && catchup_skips < 24
                && (frame_timeline_t + frame_period * 2.0) < spec.end_secs
            {
                catchup_skips += 1;
                global_frame_idx += 1;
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
                break 'windows;
            }
            let rgba = RgbaFrame::from_yuv420p(w, h, &yuv_buf).rgba;
            if let Ok(mut g) = shared.lock() {
                g.latest_frame = Some((w, h, rgba));
                g.prewarm_frame0 = None;
                g.first_frame_ready = true;
            }
            notify_repaint();
            global_frame_idx += 1;
        }
    }

    drop(rx);
    child_handle.kill_now();
    let _ = prefetch_handle.join();
}


