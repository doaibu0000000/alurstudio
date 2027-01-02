use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::{ChildHandle, RepaintNotifier, RgbaFrame, hidden_ffmpeg};

// 2. Coalesced Single-Worker Seek Engine (`lvve::PlayerWin::SeekTime` + `FlushSeekCmd`)
// ---------------------------------------------------------------------------

/// Mirrors CapCut `lvve::adapter::SeekMode` / `lyra::player::SeekMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekMode {
    /// Fast keyframe-assisted preview seek while dragging (fallback before scrub cache finishes).
    FastScrub,
    /// Exact 1:1 physical-pixel Lanczos-3 still decode when resting or clicking a target frame.
    Exact,
}

/// Decoded single-frame result returned by `SeekFrameWorker::poll_result` / `poll_results`.
pub struct SeekResult {
    /// Coalescing slot key (`0` = Media bin single preview, `clip_id` = Timeline visual layer).
    pub slot_key: u64,
    pub asset_id: u64,
    pub mode: SeekMode,
    /// Actual decoded timestamp in seconds (used to avoid downgrading fresher live frames).
    pub time_secs: f64,
    pub image: RgbaFrame,
}

pub(crate) struct SeekRequest {
    pub(crate) slot_key: u64,
    asset_id: u64,
    path: String,
    pub(crate) time_secs: f64,
    target_phys: (u32, u32),
    pub(crate) mode: SeekMode,
    generation: u64,
    notify_repaint: RepaintNotifier,
}

pub(crate) struct SeekWorkerShared {
    pub(crate) pending: Vec<SeekRequest>,
    in_flight: Option<(u64, u64, SeekMode, f64)>,
    active_job_cancel: Option<Arc<AtomicBool>>,
    shutdown: bool,
}

/// Single persistent latest-wins seek worker replacing per-frame uncancellable `ffmpeg` spawns.
///
/// Matches CapCut 10.0's `lvve::PlayerWin::FlushSeekCmd()` + `CancelSpecificFramesAsync()`:
/// - At most ONE seek `ffmpeg` process ever runs at a time (zero process storms).
/// - Requests coalesce latest-wins **per `slot_key`** so overlapping multi-track Video layers
///   each receive their exact decoded frame without cancelling sibling layers.
/// - `flush_and_cancel()` terminates any active `ffmpeg` seek in `< 0.1ms` so starting playback
///   immediately gets 100% CPU with zero lingering seek jobs.
pub struct SeekFrameWorker {
    pub(crate) state: Arc<(Mutex<SeekWorkerShared>, Condvar)>,
    pub(crate) generation: Arc<AtomicU64>,
    active_child: ChildHandle,
    pub(crate) latest_results: Arc<Mutex<Vec<(u64, SeekResult)>>>,
    worker_started: bool,
}

impl Default for SeekFrameWorker {
    fn default() -> Self {
        Self {
            state: Arc::new((
                Mutex::new(SeekWorkerShared {
                    pending: Vec::new(),
                    in_flight: None,
                    active_job_cancel: None,
                    shutdown: false,
                }),
                Condvar::new(),
            )),
            generation: Arc::new(AtomicU64::new(1)),
            active_child: ChildHandle::default(),
            latest_results: Arc::new(Mutex::new(Vec::new())),
            worker_started: false,
        }
    }
}

impl SeekFrameWorker {
    fn ensure_started(&mut self) {
        if self.worker_started {
            return;
        }
        self.worker_started = true;
        let state = Arc::clone(&self.state);
        let generation = Arc::clone(&self.generation);
        let active_child = self.active_child.clone();
        let latest_results = Arc::clone(&self.latest_results);
        std::thread::spawn(move || {
            run_seek_worker_loop(&state, &generation, &active_child, &latest_results);
        });
    }

    /// Submits a coalesced seek request for the default single-preview slot (`slot_key = 0`).
    pub fn request(
        &mut self,
        asset_id: u64,
        path: String,
        time_secs: f64,
        target_phys: (u32, u32),
        mode: SeekMode,
        notify_repaint: RepaintNotifier,
    ) {
        self.request_for_slot(0, asset_id, path, time_secs, target_phys, mode, notify_repaint);
    }

    /// Submits a coalesced seek request for `slot_key` (`0` = Media bin preview, `clip_id` = Timeline
    /// visual layer).
    ///
    /// - Coalesces latest-wins per `slot_key` so overlapping Video layers on different Timeline
    ///   tracks do not drop each other's decodes.
    /// - For `SeekMode::Exact`: cancels an in-flight decode for the same slot immediately so the
    ///   exact frame starts now.
    /// - For `SeekMode::FastScrub`: lets an in-flight `FastScrub` for the same slot & asset
    ///   complete (~40ms) while replacing any queued request for that slot with the newest time.
    #[allow(clippy::too_many_arguments)]
    pub fn request_for_slot(
        &mut self,
        slot_key: u64,
        asset_id: u64,
        path: String,
        time_secs: f64,
        target_phys: (u32, u32),
        mode: SeekMode,
        notify_repaint: RepaintNotifier,
    ) {
        self.ensure_started();
        let req_gen = self.generation.load(Ordering::Acquire);
        let (lock, cv) = &*self.state;
        let mut should_kill = false;
        {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            if slot_key == 0 {
                // Switching to single-asset Media bin preview drops stale Timeline layer seeks.
                g.pending.retain(|r| r.slot_key == 0);
            } else {
                // Timeline layer seeks drop stale Media bin preview seeks.
                g.pending.retain(|r| r.slot_key != 0);
            }
            if let Some((in_slot, in_asset, in_mode, in_time)) = g.in_flight {
                let abort_in_flight = if (slot_key == 0) != (in_slot == 0) {
                    true
                } else if in_slot == slot_key {
                    match mode {
                        SeekMode::Exact => true,
                        SeekMode::FastScrub => {
                            in_asset != asset_id
                                || in_mode == SeekMode::Exact
                                || time_secs < in_time - 0.01
                                || (time_secs - in_time) > 0.50
                        }
                    }
                } else {
                    false
                };
                if abort_in_flight {
                    if let Some(ref c) = g.active_job_cancel {
                        c.store(true, Ordering::Release);
                    }
                    should_kill = true;
                }
            }
            let req = SeekRequest {
                slot_key,
                asset_id,
                path,
                time_secs: time_secs.max(0.0),
                target_phys,
                mode,
                generation: req_gen,
                notify_repaint,
            };
            if let Some(existing) = g.pending.iter_mut().find(|r| r.slot_key == slot_key) {
                *existing = req;
            } else {
                g.pending.push(req);
            }
        }
        if should_kill {
            self.active_child.kill_now();
        }
        cv.notify_one();
    }

    /// Cancels queued/in-flight Timeline layer seeks (`slot_key != 0`) that are no longer active
    /// in the current Player frame, keeping only slots in `active_slots`.
    pub fn retain_slots(&mut self, active_slots: &[u64]) {
        let (lock, _) = &*self.state;
        let mut should_kill = false;
        {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            g.pending
                .retain(|r| r.slot_key == 0 || active_slots.contains(&r.slot_key));
            if let Some((in_slot, _, _, _)) = g.in_flight {
                if in_slot != 0 && !active_slots.contains(&in_slot) {
                    if let Some(ref c) = g.active_job_cancel {
                        c.store(true, Ordering::Release);
                    }
                    should_kill = true;
                }
            }
        }
        if should_kill {
            self.active_child.kill_now();
        }
    }

    /// CapCut `lvve::PlayerWin::FlushSeekCmd()` + `CancelSpecificFramesAsync()` equivalent:
    /// discards queued/completed seek frames and kills any in-flight seek `ffmpeg` in `< 0.1ms`.
    pub fn flush_and_cancel(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let (lock, _) = &*self.state;
        {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            g.pending.clear();
            if let Some(ref c) = g.active_job_cancel {
                c.store(true, Ordering::Release);
            }
        }
        if let Ok(mut res) = self.latest_results.lock() {
            res.clear();
        }
        self.active_child.kill_now();
    }

    /// Polls one completed seek frame matching the current non-flushed generation.
    pub fn poll_result(&self) -> Option<SeekResult> {
        let cur_gen = self.generation.load(Ordering::Acquire);
        let mut guard = self.latest_results.lock().ok()?;
        while let Some((res_gen, res)) = guard.pop() {
            if res_gen == cur_gen {
                return Some(res);
            }
        }
        None
    }

    /// Drains all completed per-slot seek frames matching the current non-flushed generation.
    pub fn poll_results(&self) -> Vec<SeekResult> {
        let cur_gen = self.generation.load(Ordering::Acquire);
        let Ok(mut guard) = self.latest_results.lock() else {
            return Vec::new();
        };
        let drained: Vec<(u64, SeekResult)> = guard.drain(..).collect();
        drained
            .into_iter()
            .filter_map(|(res_gen, res)| (res_gen == cur_gen).then_some(res))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn enqueue_without_spawn_for_test(
        &mut self,
        asset_id: u64,
        time_secs: f64,
        mode: SeekMode,
    ) {
        self.enqueue_slot_without_spawn_for_test(0, asset_id, time_secs, mode);
    }

    #[cfg(test)]
    pub(crate) fn enqueue_slot_without_spawn_for_test(
        &mut self,
        slot_key: u64,
        asset_id: u64,
        time_secs: f64,
        mode: SeekMode,
    ) {
        let req_gen = self.generation.load(Ordering::Acquire);
        let (lock, _) = &*self.state;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        let req = SeekRequest {
            slot_key,
            asset_id,
            path: String::new(),
            time_secs,
            target_phys: (320, 180),
            mode,
            generation: req_gen,
            notify_repaint: crate::noop_notifier(),
        };
        if let Some(existing) = g.pending.iter_mut().find(|r| r.slot_key == slot_key) {
            *existing = req;
        } else {
            g.pending.push(req);
        }
    }
}

impl Drop for SeekFrameWorker {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let (lock, cv) = &*self.state;
        {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            g.shutdown = true;
            g.pending.clear();
            if let Some(ref c) = g.active_job_cancel {
                c.store(true, Ordering::Release);
            }
        }
        self.active_child.kill_now();
        cv.notify_all();
    }
}

fn run_seek_worker_loop(
    state: &(Mutex<SeekWorkerShared>, Condvar),
    generation: &AtomicU64,
    active_child: &ChildHandle,
    latest_results: &Mutex<Vec<(u64, SeekResult)>>,
) {
    let (lock, cv) = state;
    loop {
        let (req, job_cancel) = {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            while g.pending.is_empty() && !g.shutdown {
                let wait_res = cv.wait_timeout(g, Duration::from_secs(10));
                g = match wait_res {
                    Ok((guard, timeout)) => {
                        if timeout.timed_out() && guard.pending.is_empty() {
                            crate::mf_video::prune_stale_warm_readers(Duration::from_secs(10));
                        }
                        guard
                    }
                    Err(p) => p.into_inner().0,
                };
            }
            if g.shutdown {
                return;
            }
            // Pop from the end so higher-track layers submitted last decode first.
            let req = g.pending.pop().unwrap();
            let cancel = Arc::new(AtomicBool::new(false));
            g.in_flight = Some((req.slot_key, req.asset_id, req.mode, req.time_secs));
            g.active_job_cancel = Some(Arc::clone(&cancel));
            (req, cancel)
        };

        let decoded = decode_seek_frame_cancellable(&req, &job_cancel, active_child);

        {
            let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
            g.in_flight = None;
            g.active_job_cancel = None;
        }

        if let Some((decoded_secs, image)) = decoded {
            if !job_cancel.load(Ordering::Acquire)
                && req.generation == generation.load(Ordering::Acquire)
            {
                if let Ok(mut out) = latest_results.lock() {
                    let item = (
                        req.generation,
                        SeekResult {
                            slot_key: req.slot_key,
                            asset_id: req.asset_id,
                            mode: req.mode,
                            time_secs: decoded_secs,
                            image,
                        },
                    );
                    if let Some(existing) =
                        out.iter_mut().find(|(_, r)| r.slot_key == req.slot_key)
                    {
                        *existing = item;
                    } else {
                        out.push(item);
                    }
                }
                (req.notify_repaint)();
            }
        }
    }
}

fn decode_seek_frame_cancellable(
    req: &SeekRequest,
    cancel: &AtomicBool,
    child_handle: &ChildHandle,
) -> Option<(f64, RgbaFrame)> {
    if cancel.load(Ordering::Acquire) {
        return None;
    }
    let cw = (req.target_phys.0.min(1920) & !1).max(2);
    let ch = (req.target_phys.1.min(1920) & !1).max(2);

    // Fast path (Windows): persistent warm in-process Media Foundation decoder for BOTH
    // `FastScrub` and `Exact` (zero `ffmpeg.exe` spawn, 0ms reopen, 2-20ms same-GOP forward
    // delta scrub, ~1.5ms cancellation, and immediate warm decoder handoff into playback!).
    #[cfg(target_os = "windows")]
    {
        let mut reader_opt = crate::mf_video::take_warm_reader_any_pos(&req.path)
            .or_else(|| crate::mf_video::MfVideoReader::open(&req.path, req.time_secs));
        if let Some(mut mf) = reader_opt.take() {
            let mut rgba = vec![0u8; (cw as usize) * (ch as usize) * 4];
            let pts_opt = mf.seek_and_read_rgba(req.time_secs, Some(cancel), cw, ch, &mut rgba);
            // Always return a healthy reader to the warm pool (even if cancelled mid-GOP) so the
            // next seek or Play press reuses the already-open decoder immediately!
            crate::mf_video::return_warm_reader(mf);
            if let Some(pts_secs) = pts_opt {
                if !cancel.load(Ordering::Acquire) {
                    return Some((pts_secs, RgbaFrame::from_rgba(cw, ch, rgba)));
                }
                return None;
            }
            if cancel.load(Ordering::Acquire) {
                return None;
            }
        }
    }

    // Fallback for codecs unsupported by Windows MF (WebM/VP9/AV1/MKV):
    // Exact stills preserve crisp Lanczos-3 sharpening; FastScrub uses fast_bilinear.
    let vf = match req.mode {
        SeekMode::FastScrub => format!("scale={cw}:{ch}:flags=fast_bilinear"),
        SeekMode::Exact => format!("scale={cw}:{ch}:flags=lanczos+accurate_rnd+full_chroma_int"),
    };
    let seek = format!("{:.3}", req.time_secs.max(0.0));
    let mut cmd = hidden_ffmpeg();
    match req.mode {
        SeekMode::FastScrub => {
            cmd.args([
                "-v",
                "error",
                "-analyzeduration",
                "100000",
                "-probesize",
                "200000",
                "-threads",
                "4",
                "-noaccurate_seek",
                "-ss",
                &seek,
                "-i",
                &req.path,
                "-an",
                "-frames:v",
                "1",
                "-vf",
                &vf,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "yuv420p",
                "pipe:1",
            ]);
        }
        SeekMode::Exact => {
            cmd.args([
                "-v",
                "error",
                "-analyzeduration",
                "100000",
                "-probesize",
                "200000",
                "-threads",
                "4",
                "-ss",
                &seek,
                "-i",
                &req.path,
                "-an",
                "-frames:v",
                "1",
                "-vf",
                &vf,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "yuv420p",
                "pipe:1",
            ]);
        }
    }

    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    if !child_handle.install_or_kill(child, cancel) {
        return None;
    }

    let expected = (cw as usize) * (ch as usize) * 3 / 2;
    let mut yuv_buf = vec![0u8; expected];
    let ok = stdout.read_exact(&mut yuv_buf).is_ok() && !cancel.load(Ordering::Acquire);
    child_handle.take_and_reap();
    if ok {
        Some((req.time_secs, RgbaFrame::from_yuv420p(cw, ch, &yuv_buf)))
    } else {
        None
    }
}


