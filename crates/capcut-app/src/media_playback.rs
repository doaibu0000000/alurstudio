//! Thin `egui` UI adapter composing the GUI-agnostic `media` (video decode, scrub cache,
//! seek worker, pre-warmed video slots) and `audio` (multi-track mixer, lookahead limiter,
//! scrub grain output) engine crates for `capcut-app`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use audio::{
    TimelineAudioShared, run_audio_playback_loop, run_timeline_audio_mixer_loop,
};
use capcut_core::editor::{ImportedMediaAsset, MediaAssetKind};
use eframe::egui;
use media::{
    ChildHandle, PlaybackShared, PlaybackStartGate, RepaintNotifier, RgbaFrame, TimelineVideoSlot,
    run_video_decode_loop,
};

pub use audio::{AudioScrubWorker, TimelineAudioClipSpec};
pub use media::mf_video::clear_warm_readers;
pub use media::{
    SeekMode, TIMELINE_PREWARM_SECS, TimelineVideoClipSpec, compute_viewport_playback_dimensions,
};

#[inline]
fn ctx_notifier(ctx: egui::Context) -> RepaintNotifier {
    Arc::new(move || ctx.request_repaint())
}

#[inline]
fn rgba_to_color_image(frame: RgbaFrame) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba)
}

/// `egui`-adapted wrapper around `media::ScrubCacheManager`.
#[derive(Default)]
pub struct ScrubCacheManager {
    inner: media::ScrubCacheManager,
}

impl ScrubCacheManager {
    pub fn set_playback_active(&self, active: bool) {
        self.inner.set_playback_active(active);
    }

    pub fn ensure_cached(
        &mut self,
        asset: &ImportedMediaAsset,
        target_phys: (u32, u32),
        ctx: egui::Context,
    ) {
        self.inner.ensure_cached(asset, target_phys, ctx_notifier(ctx));
    }

    pub fn remove(&mut self, asset_id: u64) {
        self.inner.remove(asset_id);
    }

    pub fn clear(&mut self) {
        self.inner.clear();
    }

    pub fn lookup_nearest_key(
        &mut self,
        asset_id: u64,
        time_secs: f64,
        max_diff_secs: f64,
    ) -> Option<(u64, usize)> {
        self.inner.lookup_nearest_key(asset_id, time_secs, max_diff_secs)
    }

    pub fn lookup_nearest_key_with_delta(
        &mut self,
        asset_id: u64,
        time_secs: f64,
        max_diff_secs: f64,
    ) -> Option<(u64, usize, f64, f64)> {
        self.inner
            .lookup_nearest_key_with_delta(asset_id, time_secs, max_diff_secs)
    }

    pub fn frame_image(
        &self,
        asset_id: u64,
        cache_gen: u64,
        frame_idx: usize,
    ) -> Option<egui::ColorImage> {
        self.inner
            .frame_image(asset_id, cache_gen, frame_idx)
            .map(rgba_to_color_image)
    }

    #[allow(dead_code)]
    pub fn lookup_nearest(
        &mut self,
        asset_id: u64,
        time_secs: f64,
        max_diff_secs: f64,
    ) -> Option<(usize, egui::ColorImage)> {
        self.inner
            .lookup_nearest(asset_id, time_secs, max_diff_secs)
            .map(|(idx, frame)| (idx, rgba_to_color_image(frame)))
    }
}

/// Decoded single-frame result returned by `SeekFrameWorker::poll_result` / `poll_results`.
pub struct SeekResult {
    pub slot_key: u64,
    pub asset_id: u64,
    pub mode: SeekMode,
    pub time_secs: f64,
    pub image: egui::ColorImage,
}

/// `egui`-adapted wrapper around `media::SeekFrameWorker`.
#[derive(Default)]
pub struct SeekFrameWorker {
    inner: media::SeekFrameWorker,
}

impl SeekFrameWorker {
    pub fn request(
        &mut self,
        asset_id: u64,
        path: String,
        time_secs: f64,
        target_phys: (u32, u32),
        mode: SeekMode,
        ctx: egui::Context,
    ) {
        self.inner
            .request(asset_id, path, time_secs, target_phys, mode, ctx_notifier(ctx));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn request_for_slot(
        &mut self,
        slot_key: u64,
        asset_id: u64,
        path: String,
        time_secs: f64,
        target_phys: (u32, u32),
        mode: SeekMode,
        ctx: egui::Context,
    ) {
        self.inner.request_for_slot(
            slot_key,
            asset_id,
            path,
            time_secs,
            target_phys,
            mode,
            ctx_notifier(ctx),
        );
    }

    pub fn retain_slots(&mut self, active_slots: &[u64]) {
        self.inner.retain_slots(active_slots);
    }

    pub fn flush_and_cancel(&mut self) {
        self.inner.flush_and_cancel();
    }

    #[allow(dead_code)]
    pub fn poll_result(&self) -> Option<SeekResult> {
        self.inner.poll_result().map(|r| SeekResult {
            slot_key: r.slot_key,
            asset_id: r.asset_id,
            mode: r.mode,
            time_secs: r.time_secs,
            image: rgba_to_color_image(r.image),
        })
    }

    pub fn poll_results(&self) -> Vec<SeekResult> {
        self.inner
            .poll_results()
            .into_iter()
            .map(|r| SeekResult {
                slot_key: r.slot_key,
                asset_id: r.asset_id,
                mode: r.mode,
                time_secs: r.time_secs,
                image: rgba_to_color_image(r.image),
            })
            .collect()
    }
}

/// Snapshot polled once per UI frame from `VideoPlaybackEngine`.
pub struct PlaybackUpdate {
    pub frame: Option<egui::ColorImage>,
    pub current_time_secs: f64,
    pub audio_levels: [f32; 2],
    pub finished: bool,
    pub using_bridge: bool,
}

/// Active background video + audio playback session for one imported media asset.
pub struct VideoPlaybackEngine {
    pub asset_id: u64,
    pub target_w: u32,
    pub target_h: u32,
    stop_flag: Arc<AtomicBool>,
    start_gate: Arc<PlaybackStartGate>,
    audio_gain_bits: Arc<AtomicU32>,
    video_child: ChildHandle,
    audio_child: ChildHandle,
    shared: Arc<Mutex<PlaybackShared>>,
    video_thread: Option<std::thread::JoinHandle<()>>,
    audio_thread: Option<std::thread::JoinHandle<()>>,
}

impl VideoPlaybackEngine {
    pub fn start(
        asset: &ImportedMediaAsset,
        start_secs: f64,
        target_phys: (u32, u32),
        ctx: egui::Context,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let audio_gain_bits = Arc::new(AtomicU32::new(1.0_f32.to_bits()));
        let video_child = ChildHandle::default();
        let audio_child = ChildHandle::default();
        let started_at = Instant::now();
        let duration_secs = asset.duration_secs.max(0.1);
        let has_video = asset.kind == MediaAssetKind::Video;
        let start_gate = Arc::new(PlaybackStartGate::new(usize::from(has_video)));
        let shared = Arc::new(Mutex::new(PlaybackShared {
            latest_frame: None,
            recycled_frame: None,
            current_time_secs: start_secs,
            start_secs,
            duration_secs,
            started_at,
            has_video,
            first_video_frame_ready: false,
            audio_levels: [0.0, 0.0],
            finished: false,
        }));

        let path = asset.path.clone();
        let play_fps = f64::from(asset.fps.clamp(15.0, 30.0));
        let (play_w, play_h) = compute_viewport_playback_dimensions(
            asset.width,
            asset.height,
            target_phys.0,
            target_phys.1,
        );
        let notify = ctx_notifier(ctx);

        let video_thread = if has_video {
            let v_stop = Arc::clone(&stop_flag);
            let v_gate = Arc::clone(&start_gate);
            let v_child = video_child.clone();
            let v_shared = Arc::clone(&shared);
            let v_path = path.clone();
            let v_notify = Arc::clone(&notify);
            Some(std::thread::spawn(move || {
                run_video_decode_loop(
                    &v_path,
                    start_secs,
                    duration_secs,
                    play_w,
                    play_h,
                    play_fps,
                    started_at,
                    Some(v_gate),
                    &v_stop,
                    &v_child,
                    &v_shared,
                    &v_notify,
                );
            }))
        } else {
            None
        };

        let audio_thread =
            if asset.kind == MediaAssetKind::Video || asset.kind == MediaAssetKind::Audio {
                let a_stop = Arc::clone(&stop_flag);
                let a_gate = has_video.then(|| Arc::clone(&start_gate));
                let a_gain = Arc::clone(&audio_gain_bits);
                let a_child = audio_child.clone();
                let a_shared = Arc::clone(&shared);
                let a_path = path;
                let a_notify = notify;
                let mark_eof = asset.kind == MediaAssetKind::Audio;
                Some(std::thread::spawn(move || {
                    run_audio_playback_loop(
                        &a_path,
                        start_secs,
                        started_at,
                        a_gate,
                        mark_eof,
                        &a_stop,
                        &a_gain,
                        &a_child,
                        &a_shared,
                        &a_notify,
                    );
                }))
            } else {
                None
            };

        Self {
            asset_id: asset.id,
            target_w: play_w,
            target_h: play_h,
            stop_flag,
            start_gate,
            audio_gain_bits,
            video_child,
            audio_child,
            shared,
            video_thread,
            audio_thread,
        }
    }

    pub fn set_audio_gain(&self, gain: f32) {
        let clamped = if gain.is_finite() { gain.clamp(0.0, 10.0) } else { 1.0 };
        self.audio_gain_bits.store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn poll(&self) -> PlaybackUpdate {
        let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let raw_frame = guard.latest_frame.take();
        let (current_time_secs, using_bridge) =
            if guard.has_video && !guard.first_video_frame_ready && !guard.finished {
                let bridge = self.start_gate.elapsed_secs();
                ((guard.start_secs + bridge).min(guard.duration_secs), true)
            } else if guard.has_video && !guard.finished {
                let live = (guard.start_secs + self.start_gate.elapsed_secs())
                    .min(guard.duration_secs);
                (live.max(guard.current_time_secs), false)
            } else {
                (guard.current_time_secs, false)
            };
        let audio_levels = guard.audio_levels;
        let finished = guard.finished;
        drop(guard);

        let frame = raw_frame.map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            if let Ok(mut g) = self.shared.lock() {
                g.recycled_frame = Some(rgba);
            }
            img
        });
        PlaybackUpdate {
            frame,
            current_time_secs,
            audio_levels,
            finished,
            using_bridge,
        }
    }

    pub fn stop_nonblocking(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        self.start_gate.cancel();
        self.video_child.kill_now();
        self.audio_child.kill_now();
        let vt = self.video_thread.take();
        let at = self.audio_thread.take();
        if vt.is_some() || at.is_some() {
            std::thread::spawn(move || {
                if let Some(h) = vt {
                    let _ = h.join();
                }
                if let Some(h) = at {
                    let _ = h.join();
                }
            });
        }
    }
}

impl Drop for VideoPlaybackEngine {
    fn drop(&mut self) {
        self.stop_nonblocking();
    }
}

/// Per-layer video frame update polled from `TimelinePlaybackEngine` (bottom-to-top track order).
pub struct TimelineVideoFrameUpdate {
    pub clip_id: u64,
    pub asset_id: u64,
    pub frame: Option<egui::ColorImage>,
    pub using_bridge: bool,
}

/// Snapshot polled once per UI frame from `TimelinePlaybackEngine`.
pub struct TimelinePlaybackUpdate {
    pub current_time_secs: f64,
    pub video_frames: Vec<TimelineVideoFrameUpdate>,
    pub audio_levels: [f32; 2],
    pub finished: bool,
}

/// Compositional multi-track Timeline playback coordinator combining concurrent
/// `media::TimelineVideoSlot` decoders (simultaneous multi-layer playback + pre-warmed lookahead)
/// with `audio::run_timeline_audio_mixer_loop` (multi-track stereo mixing).
pub struct TimelinePlaybackEngine {
    timeline_start_secs: f64,
    total_duration_secs: f64,
    start_gate: Arc<PlaybackStartGate>,
    stop_flag: Arc<AtomicBool>,
    live_gains: Arc<Mutex<HashMap<u64, f32>>>,
    audio_children: Arc<Mutex<Vec<ChildHandle>>>,
    audio_shared: Arc<Mutex<TimelineAudioShared>>,
    audio_thread: Option<std::thread::JoinHandle<()>>,
    active_videos: Vec<TimelineVideoSlot>,
    prewarm_videos: Vec<TimelineVideoSlot>,
}

impl TimelinePlaybackEngine {
    pub fn start(
        start_secs: f64,
        total_duration_secs: f64,
        audio_clips: Vec<TimelineAudioClipSpec>,
        initial_videos: Vec<TimelineVideoClipSpec>,
        upcoming_videos: Vec<(f64, TimelineVideoClipSpec)>,
        ctx: egui::Context,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let started_at = Instant::now();
        let start_gate = Arc::new(PlaybackStartGate::new(initial_videos.len()));
        let mut initial_gains = HashMap::with_capacity(audio_clips.len());
        for c in &audio_clips {
            initial_gains.insert(c.clip_id, c.gain);
        }
        let live_gains = Arc::new(Mutex::new(initial_gains));
        let audio_children = Arc::new(Mutex::new(Vec::new()));
        let audio_shared = Arc::new(Mutex::new(TimelineAudioShared::default()));
        let notify = ctx_notifier(ctx);

        let active_videos: Vec<TimelineVideoSlot> = initial_videos
            .into_iter()
            .map(|spec| {
                TimelineVideoSlot::start(
                    spec,
                    start_secs,
                    start_secs,
                    started_at,
                    Some(Arc::clone(&start_gate)),
                    Arc::clone(&notify),
                )
            })
            .collect();
        let prewarm_videos: Vec<TimelineVideoSlot> = upcoming_videos
            .into_iter()
            .take(2)
            .filter(|(_, spec)| !active_videos.iter().any(|s| s.spec.matches_slot(spec)))
            .map(|(next_t, spec)| {
                TimelineVideoSlot::start(
                    spec,
                    next_t,
                    start_secs,
                    started_at,
                    None,
                    Arc::clone(&notify),
                )
            })
            .collect();

        let audio_thread = if !audio_clips.is_empty() {
            let a_stop = Arc::clone(&stop_flag);
            let a_gate = Arc::clone(&start_gate);
            let a_gains = Arc::clone(&live_gains);
            let a_children = Arc::clone(&audio_children);
            let a_shared = Arc::clone(&audio_shared);
            let a_notify = notify;
            Some(std::thread::spawn(move || {
                run_timeline_audio_mixer_loop(
                    audio_clips,
                    start_secs,
                    total_duration_secs,
                    started_at,
                    Some(a_gate),
                    &a_stop,
                    &a_gains,
                    &a_children,
                    &a_shared,
                    &a_notify,
                );
            }))
        } else {
            None
        };

        Self {
            timeline_start_secs: start_secs,
            total_duration_secs: total_duration_secs.max(0.05),
            start_gate,
            stop_flag,
            live_gains,
            audio_children,
            audio_shared,
            audio_thread,
            active_videos,
            prewarm_videos,
        }
    }

    pub fn current_time_secs(&self) -> f64 {
        (self.timeline_start_secs + self.start_gate.elapsed_secs()).min(self.total_duration_secs)
    }

    pub fn set_clip_gain(&self, clip_id: u64, gain: f32) {
        let clamped = if gain.is_finite() { gain.clamp(0.0, 10.0) } else { 1.0 };
        if let Ok(mut g) = self.live_gains.lock() {
            g.insert(clip_id, clamped);
        }
    }

    pub fn sync_and_poll(
        &mut self,
        desired_active_videos: Vec<TimelineVideoClipSpec>,
        upcoming_videos: Vec<(f64, TimelineVideoClipSpec)>,
        live_gains: &[(u64, f32)],
        ctx: &egui::Context,
    ) -> TimelinePlaybackUpdate {
        if let Ok(mut g) = self.live_gains.lock() {
            for &(clip_id, gain) in live_gains {
                let clamped = if gain.is_finite() { gain.clamp(0.0, 10.0) } else { 1.0 };
                g.insert(clip_id, clamped);
            }
        }

        let now_secs = self.current_time_secs();
        let clock_anchor = self.start_gate.anchor_instant_or_created();
        let notify = ctx_notifier(ctx.clone());

        // Reconcile active video slots (preserving running decoders, promoting prewarmed slots,
        // and stopping slots for clips that left the playhead or were hidden).
        let mut old_active = std::mem::take(&mut self.active_videos);
        let mut new_active = Vec::with_capacity(desired_active_videos.len());
        for spec in desired_active_videos {
            if let Some(idx) = old_active.iter().position(|s| s.spec.matches_slot(&spec)) {
                new_active.push(old_active.swap_remove(idx));
            } else if let Some(idx) = self
                .prewarm_videos
                .iter()
                .position(|s| s.spec.matches_slot(&spec))
            {
                new_active.push(self.prewarm_videos.swap_remove(idx));
            } else {
                new_active.push(TimelineVideoSlot::start(
                    spec,
                    now_secs,
                    self.timeline_start_secs,
                    clock_anchor,
                    None,
                    Arc::clone(&notify),
                ));
            }
        }
        for mut stale in old_active {
            stale.stop_nonblocking();
        }
        self.active_videos = new_active;

        // Reconcile up to 2 lookahead pre-warm video slots.
        let mut old_prewarm = std::mem::take(&mut self.prewarm_videos);
        let mut new_prewarm = Vec::new();
        for (next_t, spec) in upcoming_videos {
            if new_prewarm.len() >= 2 {
                break;
            }
            if self.active_videos.iter().any(|s| s.spec.matches_slot(&spec))
                || new_prewarm.iter().any(|s: &TimelineVideoSlot| s.spec.matches_slot(&spec))
            {
                continue;
            }
            if let Some(idx) = old_prewarm.iter().position(|s| s.spec.matches_slot(&spec)) {
                new_prewarm.push(old_prewarm.swap_remove(idx));
            } else {
                new_prewarm.push(TimelineVideoSlot::start(
                    spec,
                    next_t,
                    self.timeline_start_secs,
                    clock_anchor,
                    None,
                    Arc::clone(&notify),
                ));
            }
        }
        for mut stale in old_prewarm {
            stale.stop_nonblocking();
        }
        self.prewarm_videos = new_prewarm;

        let video_frames: Vec<TimelineVideoFrameUpdate> = self
            .active_videos
            .iter()
            .map(|slot| {
                let (img, ready) = slot.poll_frame();
                let frame = img.map(|rgba_frame| {
                    let ci = egui::ColorImage::from_rgba_unmultiplied(
                        rgba_frame.dimensions(),
                        &rgba_frame.rgba,
                    );
                    slot.recycle_frame_buf(rgba_frame.rgba);
                    ci
                });
                TimelineVideoFrameUpdate {
                    clip_id: slot.spec.clip_id,
                    asset_id: slot.spec.asset_id,
                    frame,
                    using_bridge: !ready,
                }
            })
            .collect();

        let audio_levels = self
            .audio_shared
            .lock()
            .map_or([0.0, 0.0], |g| g.audio_levels);

        TimelinePlaybackUpdate {
            current_time_secs: now_secs,
            video_frames,
            audio_levels,
            finished: now_secs >= self.total_duration_secs - 0.005,
        }
    }

    pub fn stop_nonblocking(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        self.start_gate.cancel();
        for mut slot in self.active_videos.drain(..) {
            slot.stop_nonblocking();
        }
        for mut slot in self.prewarm_videos.drain(..) {
            slot.stop_nonblocking();
        }
        if let Ok(children) = self.audio_children.lock() {
            for c in children.iter() {
                c.kill_now();
            }
        }
        if let Some(h) = self.audio_thread.take() {
            std::thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}

impl Drop for TimelinePlaybackEngine {
    fn drop(&mut self) {
        self.stop_nonblocking();
    }
}
