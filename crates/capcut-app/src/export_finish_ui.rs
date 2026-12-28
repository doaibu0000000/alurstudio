//! CapCut Desktop 10.0 Export Compiling & Export Finish UI (`ExportCompileRightPanel.qml`,
//! `ExportRunningAdCardView.qml`, `ExportCompileBottom.qml`, `ExportAICropPlayer.qml`,
//! `VideoSharePrepareView.qml`, `TikTokVideoSharePrepareView.qml`, `YouTubeVideoSharePrepareView.qml`,
//! `ExportFinishBottom.qml`) plus real background 9:16 Smart-Crop preview generation.

use super::*;
use capcut_core::editor::ImportedMediaAsset;
use crate::media_playback::{SeekFrameWorker, SeekMode, VideoPlaybackEngine};

/// Share platform tab inside CapCut 10.0 Export Finish right panel (`VideoSharePrepareView.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportSharePlatform {
    #[default]
    TikTok,
    YouTube,
}

/// TikTok privacy visibility levels (`TikTokVideoSharePrepareView.qml:830-887`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TikTokVisibility {
    #[default]
    Private,
    Friends,
    Everyone,
}

impl TikTokVisibility {
    pub const ALL: [Self; 3] = [Self::Private, Self::Friends, Self::Everyone];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Private => "Private",
            Self::Friends => "Friends",
            Self::Everyone => "Everyone",
        }
    }
}

/// YouTube privacy visibility levels (`YouTubeVideoSharePrepareView.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YouTubeVisibility {
    #[default]
    Private,
    Unlisted,
    Public,
}

impl YouTubeVisibility {
    pub const ALL: [Self; 3] = [Self::Private, Self::Unlisted, Self::Public];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Private => "Private",
            Self::Unlisted => "Unlisted",
            Self::Public => "Public",
        }
    }
}

/// Background messages streamed by the 9:16 Smart-Crop preview generator (`ExportAICropPlayer.qml`).
pub(super) enum SmartCropEvent {
    Progress(u8),
    Finished {
        preview_path: Option<PathBuf>,
        preview_image: Option<egui::ColorImage>,
        focus_x_norm: f32,
        focus_y_norm: f32,
    },
}

/// Persistent interactive state for CapCut 10.0 Export Finish page (left live preview + 9:16
/// Smart-Crop player with real FFmpeg video + Win32 `waveOut` audio playback, and right TikTok /
/// YouTube Share panel).
pub struct ExportFinishShareState {
    pub platform: ExportSharePlatform,
    pub select_original: bool,
    pub original_collapsed: bool,
    pub ratio_9_16_collapsed: bool,
    pub original_playing: bool,
    pub original_time_secs: f64,
    pub original_scrubbing: bool,
    pub original_playback_started: bool,
    pub original_video_path: Option<PathBuf>,
    pub original_video_dims: (u32, u32),
    pub video_duration_secs: f64,
    pub video_fps: f32,
    pub smart_crop_playing: bool,
    pub smart_crop_time_secs: f64,
    pub smart_crop_scrubbing: bool,
    pub smart_crop_playback_started: bool,
    pub prefer_9_16_audio: bool,
    pub last_tick_time: Option<f64>,
    pub smart_crop_started: bool,
    pub smart_crop_progress_pct: u8,
    pub smart_crop_finished: bool,
    pub smart_crop_path: Option<PathBuf>,
    pub smart_crop_texture: Option<egui::TextureHandle>,
    pub smart_crop_focus_norm: (f32, f32),
    smart_crop_synced_to_original: bool,
    original_live_texture: Option<egui::TextureHandle>,
    smart_crop_live_texture: Option<egui::TextureHandle>,
    original_player: Option<VideoPlaybackEngine>,
    smart_crop_player: Option<VideoPlaybackEngine>,
    seek_worker: SeekFrameWorker,
    smart_crop_rx: Option<mpsc::Receiver<SmartCropEvent>>,
    smart_crop_cancel: Option<Arc<AtomicBool>>,
    pub tiktok_caption: String,
    pub tiktok_visibility: TikTokVisibility,
    pub tiktok_allow_comment: bool,
    pub tiktok_allow_duet: bool,
    pub tiktok_allow_stitch: bool,
    pub tiktok_copyright_check: bool,
    pub youtube_title: String,
    pub youtube_description: String,
    pub youtube_visibility: YouTubeVisibility,
}

impl Default for ExportFinishShareState {
    fn default() -> Self {
        Self {
            platform: ExportSharePlatform::TikTok,
            select_original: true,
            original_collapsed: false,
            ratio_9_16_collapsed: false,
            original_playing: true,
            original_time_secs: 0.0,
            original_scrubbing: false,
            original_playback_started: false,
            original_video_path: None,
            original_video_dims: (1080, 1080),
            video_duration_secs: 0.0,
            video_fps: 30.0,
            smart_crop_playing: true,
            smart_crop_time_secs: 0.0,
            smart_crop_scrubbing: false,
            smart_crop_playback_started: false,
            prefer_9_16_audio: false,
            last_tick_time: None,
            smart_crop_started: false,
            smart_crop_progress_pct: 0,
            smart_crop_finished: false,
            smart_crop_path: None,
            smart_crop_texture: None,
            smart_crop_focus_norm: (0.5, 0.5),
            smart_crop_synced_to_original: false,
            original_live_texture: None,
            smart_crop_live_texture: None,
            original_player: None,
            smart_crop_player: None,
            seek_worker: SeekFrameWorker::default(),
            smart_crop_rx: None,
            smart_crop_cancel: None,
            tiktok_caption: String::new(),
            tiktok_visibility: TikTokVisibility::Private,
            tiktok_allow_comment: false,
            tiktok_allow_duet: false,
            tiktok_allow_stitch: false,
            tiktok_copyright_check: false,
            youtube_title: String::new(),
            youtube_description: String::new(),
            youtube_visibility: YouTubeVisibility::Private,
        }
    }
}

impl ExportFinishShareState {
    pub fn reset_for_new_export(&mut self, default_title: &str) {
        self.stop_all_playback();
        self.cancel_smart_crop();
        self.platform = ExportSharePlatform::TikTok;
        self.select_original = true;
        self.original_collapsed = false;
        self.ratio_9_16_collapsed = false;
        self.original_playing = true;
        self.original_time_secs = 0.0;
        self.original_scrubbing = false;
        self.original_playback_started = false;
        self.original_video_path = None;
        self.video_duration_secs = 0.0;
        self.smart_crop_playing = true;
        self.smart_crop_time_secs = 0.0;
        self.smart_crop_scrubbing = false;
        self.smart_crop_playback_started = false;
        self.prefer_9_16_audio = false;
        self.last_tick_time = None;
        self.smart_crop_started = false;
        self.smart_crop_progress_pct = 0;
        self.smart_crop_finished = false;
        self.smart_crop_path = None;
        self.smart_crop_texture = None;
        self.smart_crop_focus_norm = (0.5, 0.5);
        self.smart_crop_synced_to_original = false;
        self.original_live_texture = None;
        self.smart_crop_live_texture = None;
        self.tiktok_caption.clear();
        self.tiktok_visibility = TikTokVisibility::Private;
        self.tiktok_allow_comment = false;
        self.tiktok_allow_duet = false;
        self.tiktok_allow_stitch = false;
        self.tiktok_copyright_check = false;
        self.youtube_title = default_title.chars().take(100).collect();
        self.youtube_description.clear();
        self.youtube_visibility = YouTubeVisibility::Private;
    }

    /// Resolves `(original_gain, smart_crop_9_16_gain)` so only one Export Finish player emits
    /// live audio at a time while both can render smooth video frames (`ExportAICropPlayer.qml`).
    #[must_use]
    pub fn resolve_audio_gains(&self) -> (f32, f32) {
        let orig_audible =
            self.original_playing && !self.original_collapsed && !self.original_scrubbing;
        let sc_audible = self.smart_crop_finished
            && self.smart_crop_playing
            && !self.ratio_9_16_collapsed
            && !self.smart_crop_scrubbing;
        match (orig_audible, sc_audible) {
            (true, true) => {
                if self.prefer_9_16_audio {
                    (0.0, 1.0)
                } else {
                    (1.0, 0.0)
                }
            }
            (true, false) => (1.0, 0.0),
            (false, true) => (0.0, 1.0),
            (false, false) => (0.0, 0.0),
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_original_audio_engine_running(&self) -> bool {
        self.original_player.is_some()
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_smart_crop_audio_engine_running(&self) -> bool {
        self.smart_crop_player.is_some()
    }

    fn sync_audio_gains(&self) {
        let (orig_g, sc_g) = self.resolve_audio_gains();
        if let Some(ref p) = self.original_player {
            p.set_audio_gain(orig_g);
        }
        if let Some(ref p) = self.smart_crop_player {
            p.set_audio_gain(sc_g);
        }
    }

    /// Stops the `Original` player engine (video + audio) immediately.
    pub fn stop_original_playback(&mut self) {
        if let Some(mut eng) = self.original_player.take() {
            eng.stop_nonblocking();
        }
        self.original_playing = false;
        self.original_scrubbing = false;
        self.smart_crop_synced_to_original = false;
        self.sync_audio_gains();
    }

    /// Stops the `9:16` Smart-Crop player engine (video + audio) immediately.
    pub fn stop_smart_crop_playback(&mut self) {
        if let Some(mut eng) = self.smart_crop_player.take() {
            eng.stop_nonblocking();
        }
        self.smart_crop_playing = false;
        self.smart_crop_scrubbing = false;
        self.smart_crop_synced_to_original = false;
        self.sync_audio_gains();
    }

    /// Stops all Export Finish video + audio playback engines immediately (modal close / `Escape` /
    /// `Back to home` / new export).
    pub fn stop_all_playback(&mut self) {
        if let Some(mut eng) = self.original_player.take() {
            eng.stop_nonblocking();
        }
        if let Some(mut eng) = self.smart_crop_player.take() {
            eng.stop_nonblocking();
        }
        self.seek_worker.flush_and_cancel();
        self.original_scrubbing = false;
        self.smart_crop_scrubbing = false;
        self.smart_crop_synced_to_original = false;
    }

    /// Starts real FFmpeg video + Win32 `waveOut` audio playback on the `Original` exported file
    /// (`ExportAICropPlayer.qml:121-122` `originalPlayer.uri = finalExportVideoPath; play()`).
    pub fn start_original_playback(&mut self, start_secs: f64, ctx: egui::Context) {
        if let Some(mut old) = self.original_player.take() {
            old.stop_nonblocking();
        }
        let dur = self.video_duration_secs.max(0.5);
        let pos = if start_secs >= dur - 0.08 {
            0.0
        } else {
            start_secs.clamp(0.0, dur)
        };
        self.original_time_secs = pos;
        self.original_playing = true;
        self.original_scrubbing = false;
        self.original_playback_started = true;
        self.prefer_9_16_audio = false;

        if let Some(ref path) = self.original_video_path {
            if path.is_file() {
                let (w, h) = self.original_video_dims;
                let asset = make_export_preview_asset(1, path, dur, w, h, self.video_fps);
                // `960×640` bounding box yields `960×540` for 16:9 -> crisp `304×540` 9:16 GPU UV slice.
                let eng = VideoPlaybackEngine::start(&asset, pos, (960, 640), ctx);
                self.original_player = Some(eng);
            }
        }
        self.sync_audio_gains();
    }

    /// Starts real FFmpeg video + Win32 `waveOut` audio playback directly on the exported video
    /// using zero-encode GPU `9:16` UV framing (`ExportAICropPlayer.qml:573-577`).
    pub fn start_smart_crop_playback(
        &mut self,
        start_secs: f64,
        ctx: egui::Context,
        take_audio_focus: bool,
    ) {
        if let Some(mut old) = self.smart_crop_player.take() {
            old.stop_nonblocking();
        }
        let dur = self.video_duration_secs.max(0.5);
        let pos = if start_secs >= dur - 0.08 {
            0.0
        } else {
            start_secs.clamp(0.0, dur)
        };
        self.smart_crop_time_secs = pos;
        self.smart_crop_playing = true;
        self.smart_crop_scrubbing = false;
        self.smart_crop_playback_started = true;
        self.smart_crop_synced_to_original = false;
        if take_audio_focus {
            self.prefer_9_16_audio = true;
        }

        if let Some(ref path) = self.smart_crop_path {
            if path.is_file() {
                let (w, h) = self.original_video_dims;
                let asset = make_export_preview_asset(2, path, dur, w, h, self.video_fps);
                let eng = VideoPlaybackEngine::start(&asset, pos, (960, 640), ctx);
                self.smart_crop_player = Some(eng);
            }
        }
        self.sync_audio_gains();
    }

    /// Initializes the Export Finish players upon export completion:
    /// - Starts background `9:16` Smart-Crop generation if canvas ratio ≠ `9:16`.
    /// - Immediately auto-plays `Original` WITH real audio (`waveOut`) when the modal is open
    ///   (`ExportAICropPlayer.qml:121-138`; skipped when `inHomePageWindow()` / hidden).
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_finish_media_initialized(
        &mut self,
        exported_video_path: &Path,
        dims: (u32, u32),
        fps: f32,
        canvas_aspect_ratio: f32,
        duration_secs: f64,
        modal_open: bool,
        ctx: egui::Context,
    ) {
        self.original_video_path = Some(exported_video_path.to_path_buf());
        self.original_video_dims = (dims.0.max(2), dims.1.max(2));
        self.video_fps = fps.clamp(15.0, 60.0);
        self.video_duration_secs = duration_secs.max(0.5);

        self.ensure_smart_crop_started(
            exported_video_path,
            canvas_aspect_ratio,
            duration_secs,
            ctx.clone(),
        );

        if modal_open && !self.original_playback_started && !self.original_collapsed {
            self.start_original_playback(0.0, ctx);
        }
    }

    /// Polls active Finish-page `VideoPlaybackEngine`s and paused-seek frames, updating live
    /// textures, synchronized timestamps, and `repeat: false` EOF handling.
    pub fn poll_playback(&mut self, ctx: &egui::Context) {
        for res in self.seek_worker.poll_results() {
            if res.slot_key == 1 {
                self.original_live_texture = Some(ctx.load_texture(
                    "ed_exp_orig_live",
                    res.image,
                    egui::TextureOptions::LINEAR,
                ));
            } else if res.slot_key == 2 {
                self.smart_crop_live_texture = Some(ctx.load_texture(
                    "ed_exp_916_live",
                    res.image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }

        let dur = self.video_duration_secs.max(0.5);

        let mut orig_eof = false;
        if let Some(ref eng) = self.original_player {
            let upd = eng.poll();
            if let Some(img) = upd.frame {
                self.original_live_texture = Some(ctx.load_texture(
                    "ed_exp_orig_live",
                    img,
                    egui::TextureOptions::LINEAR,
                ));
            }
            if !self.original_scrubbing {
                self.original_time_secs = upd.current_time_secs.clamp(0.0, dur);
                if self.smart_crop_synced_to_original && !self.smart_crop_scrubbing {
                    self.smart_crop_time_secs = self.original_time_secs;
                }
            }
            if upd.finished {
                orig_eof = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
        if orig_eof {
            if let Some(mut eng) = self.original_player.take() {
                eng.stop_nonblocking();
            }
            self.original_playing = false;
            self.original_time_secs = dur;
            if self.smart_crop_synced_to_original {
                self.smart_crop_playing = false;
                self.smart_crop_time_secs = dur;
                self.smart_crop_synced_to_original = false;
            }
            self.sync_audio_gains();
        }

        let mut sc_eof = false;
        if let Some(ref eng) = self.smart_crop_player {
            let upd = eng.poll();
            if let Some(img) = upd.frame {
                self.smart_crop_live_texture = Some(ctx.load_texture(
                    "ed_exp_916_live",
                    img,
                    egui::TextureOptions::LINEAR,
                ));
            }
            if !self.smart_crop_scrubbing {
                self.smart_crop_time_secs = upd.current_time_secs.clamp(0.0, dur);
            }
            if upd.finished {
                sc_eof = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
        if sc_eof {
            if let Some(mut eng) = self.smart_crop_player.take() {
                eng.stop_nonblocking();
            }
            self.smart_crop_playing = false;
            self.smart_crop_time_secs = dur;
            self.sync_audio_gains();
        }
    }

    fn request_paused_seek(&mut self, slot_key: u64, time_secs: f64, mode: SeekMode, ctx: egui::Context) {
        let (path_opt, dims) = if slot_key == 1 {
            (&self.original_video_path, (480, 480))
        } else {
            (&self.smart_crop_path, (720, 720))
        };
        if let Some(path) = path_opt {
            if path.is_file() {
                self.seek_worker.request_for_slot(
                    slot_key,
                    slot_key,
                    path.to_string_lossy().into_owned(),
                    time_secs,
                    dims,
                    mode,
                    ctx,
                );
            }
        }
    }

    pub fn cancel_smart_crop(&mut self) {
        if let Some(flag) = self.smart_crop_cancel.take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.smart_crop_rx = None;
    }

    /// Starts ultra-fast zero-encode 9:16 Smart-Crop framing when the exported video is not
    /// already `9:16` (`ExportAICropPlayer.qml:35` `canvasRatio !== 0.5625`):
    /// - Grabs 1 lightweight sample frame (`O(1)` ~35–65ms even on 1-hour 4K/8K videos, zero temp
    ///   MP4 written to disk, zero full-video CPU re-encode!).
    /// - Runs a pure-Rust edge + skin-tone saliency analyzer (`< 0.5ms`) to find the optimal `9:16`
    ///   focal crop window (`smart_crop_focus_norm`), then renders live video via zero-cost GPU UV!
    pub fn ensure_smart_crop_started(
        &mut self,
        exported_video_path: &Path,
        canvas_aspect_ratio: f32,
        _duration_secs: f64,
        ctx: egui::Context,
    ) {
        if self.smart_crop_started || !needs_smart_crop_9_16(canvas_aspect_ratio) {
            return;
        }
        self.smart_crop_started = true;
        self.smart_crop_progress_pct = 0;
        self.smart_crop_finished = false;
        self.smart_crop_focus_norm = (0.5, 0.5);
        self.smart_crop_synced_to_original = false;

        if !exported_video_path.is_file() {
            return;
        }

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = Arc::clone(&cancel);
        let src_path = exported_video_path.to_path_buf();
        let ar = canvas_aspect_ratio.clamp(0.25, 4.0);
        self.smart_crop_rx = Some(rx);
        self.smart_crop_cancel = Some(cancel);

        std::thread::Builder::new()
            .name("alur-smartcrop-916".to_owned())
            .spawn(move || {
                if cancel_bg.load(Ordering::Relaxed) {
                    return;
                }
                let _ = tx.send(SmartCropEvent::Progress(25));
                ctx.request_repaint();

                let (sw, sh) = smart_crop_sample_dimensions(ar);
                let sample = grab_smart_crop_sample_rgba(&src_path, sw, sh);
                if cancel_bg.load(Ordering::Relaxed) {
                    return;
                }
                let (focus_x, focus_y, preview_image) = if let Some(rgba) = sample {
                    let (fx, fy) = analyze_smart_crop_focus_norm(&rgba, sw, sh, ar);
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [sw as usize, sh as usize],
                        &rgba,
                    );
                    (fx, fy, Some(img))
                } else {
                    (0.5, 0.5, None)
                };

                let _ = tx.send(SmartCropEvent::Progress(100));
                let _ = tx.send(SmartCropEvent::Finished {
                    preview_path: Some(src_path),
                    preview_image,
                    focus_x_norm: focus_x,
                    focus_y_norm: focus_y,
                });
                ctx.request_repaint();
            })
            .ok();
    }

    pub fn poll_smart_crop(&mut self, ctx: &egui::Context) {
        let mut done = false;
        if let Some(ref rx) = self.smart_crop_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    SmartCropEvent::Progress(pct) => {
                        self.smart_crop_progress_pct = pct.min(100);
                    }
                    SmartCropEvent::Finished {
                        preview_path,
                        preview_image,
                        focus_x_norm,
                        focus_y_norm,
                    } => {
                        self.smart_crop_progress_pct = 100;
                        self.smart_crop_finished = true;
                        self.smart_crop_path = preview_path;
                        self.smart_crop_focus_norm = (focus_x_norm, focus_y_norm);
                        if let Some(img) = preview_image {
                            self.smart_crop_texture = Some(ctx.load_texture(
                                "ed_export_smartcrop_9x16",
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                        done = true;
                    }
                }
            }
        }
        if done {
            self.smart_crop_rx = None;
            self.smart_crop_cancel = None;
        }
    }
}

fn smart_crop_sample_dimensions(aspect_ratio: f32) -> (u32, u32) {
    let ar = aspect_ratio.clamp(0.25, 4.0);
    let even = |v: u32| (v.max(16) + 1) & !1;
    if ar >= 1.0 {
        (320, even((320.0 / ar).round() as u32))
    } else {
        (even((320.0 * ar).round() as u32), 320)
    }
}

fn grab_smart_crop_sample_rgba(path: &Path, w: u32, h: u32) -> Option<Vec<u8>> {
    let vf = format!("scale={w}:{h}:flags=fast_bilinear");
    let out = hidden_command("ffmpeg")
        .args([
            "-v",
            "error",
            "-threads",
            "1",
            "-an",
            "-sn",
            "-dn",
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let expected = (w as usize) * (h as usize) * 4;
    if out.status.success() && out.stdout.len() >= expected {
        let mut buf = out.stdout;
        buf.truncate(expected);
        Some(buf)
    } else {
        None
    }
}

/// Computes the optimal normalized focal center `(focus_x, focus_y)` in `[0.0..=1.0]` for `9:16`
/// Smart-Crop framing directly in pure Rust (`< 0.5 ms` on `320×180`):
/// combines edge gradient energy, warm human skin-tone salience, and a gentle center-composition
/// prior so balanced scenes stay dead-center while off-center subjects/speakers pull the `9:16`
/// viewport cleanly onto them with zero video re-encoding.
#[must_use]
pub fn analyze_smart_crop_focus_norm(rgba: &[u8], w: u32, h: u32, aspect_ratio: f32) -> (f32, f32) {
    let wi = w as usize;
    let hi = h as usize;
    if wi < 8 || hi < 8 || rgba.len() < wi * hi * 4 {
        return (0.5, 0.5);
    }
    let mut luma = vec![0_u8; wi * hi];
    let mut luma_sum: u64 = 0;
    for (i, px) in rgba[..(wi * hi * 4)].chunks_exact(4).enumerate() {
        let y = ((77 * u32::from(px[0]) + 150 * u32::from(px[1]) + 29 * u32::from(px[2])) >> 8) as u8;
        luma[i] = y;
        luma_sum += u64::from(y);
    }
    // Nearly pure-black fade-in frames default cleanly to dead center.
    if (luma_sum / ((wi * hi) as u64)) < 6 {
        return (0.5, 0.5);
    }

    let target_ar = 9.0 / 16.0;
    if aspect_ratio >= target_ar {
        let mut col_score = vec![0.0_f32; wi];
        for y in 1..(hi - 1) {
            let yn = (y as f32) / (hi as f32);
            // Favor upper-middle subject band (faces/torsos/titles).
            let y_weight = 1.0 - 0.35 * (yn - 0.42).abs();
            let row_off = y * wi;
            for x in 1..(wi - 1) {
                let idx = row_off + x;
                let gx = (i32::from(luma[idx + 1]) - i32::from(luma[idx - 1])).abs();
                let gy = (i32::from(luma[idx + wi]) - i32::from(luma[idx - wi])).abs();
                let mut s = (gx + gy) as f32;
                let p = idx * 4;
                let (r, g, b) = (rgba[p], rgba[p + 1], rgba[p + 2]);
                let cmax = r.max(g).max(b);
                let cmin = r.min(g).min(b);
                if r > 95
                    && g > 40
                    && b > 20
                    && r > g
                    && r > b
                    && (r - g) > 15
                    && (cmax - cmin) > 15
                {
                    s += 42.0;
                }
                col_score[x] += s * y_weight;
            }
        }
        let frac_w = (target_ar / aspect_ratio.max(0.1)).clamp(0.1, 1.0);
        let win_w = ((wi as f32) * frac_w).round().clamp(2.0, wi as f32) as usize;
        let mut prefix = vec![0.0_f32; wi + 1];
        for x in 0..wi {
            prefix[x + 1] = prefix[x] + col_score[x];
        }
        let total = prefix[wi];
        if total <= 1e-3 || win_w >= wi {
            return (0.5, 0.5);
        }
        let mut best_score = -1.0_f32;
        let mut best_cx = 0.5_f32;
        for x0 in 0..=(wi - win_w) {
            let win_sum = prefix[x0 + win_w] - prefix[x0];
            let cx = ((x0 as f32) + (win_w as f32) * 0.5) / (wi as f32);
            let prior = 1.0 - 0.22 * (cx - 0.5).abs() * 2.0;
            let score = win_sum * prior;
            if score > best_score {
                best_score = score;
                best_cx = cx;
            }
        }
        (best_cx.clamp(0.0, 1.0), 0.5)
    } else {
        let mut row_score = vec![0.0_f32; hi];
        for y in 1..(hi - 1) {
            let row_off = y * wi;
            let mut acc = 0.0_f32;
            for x in 1..(wi - 1) {
                let idx = row_off + x;
                let gx = (i32::from(luma[idx + 1]) - i32::from(luma[idx - 1])).abs();
                let gy = (i32::from(luma[idx + wi]) - i32::from(luma[idx - wi])).abs();
                acc += (gx + gy) as f32;
            }
            row_score[y] = acc;
        }
        let frac_h = (aspect_ratio.max(0.05) / target_ar).clamp(0.1, 1.0);
        let win_h = ((hi as f32) * frac_h).round().clamp(2.0, hi as f32) as usize;
        let mut prefix = vec![0.0_f32; hi + 1];
        for y in 0..hi {
            prefix[y + 1] = prefix[y] + row_score[y];
        }
        let total = prefix[hi];
        if total <= 1e-3 || win_h >= hi {
            return (0.5, 0.5);
        }
        let mut best_score = -1.0_f32;
        let mut best_cy = 0.5_f32;
        for y0 in 0..=(hi - win_h) {
            let win_sum = prefix[y0 + win_h] - prefix[y0];
            let cy = ((y0 as f32) + (win_h as f32) * 0.5) / (hi as f32);
            let prior = 1.0 - 0.22 * (cy - 0.5).abs() * 2.0;
            let score = win_sum * prior;
            if score > best_score {
                best_score = score;
                best_cy = cy;
            }
        }
        (0.5, best_cy.clamp(0.0, 1.0))
    }
}

/// Computes the exact GPU texture UV crop rectangle framing a video of `aspect_ratio` into `9:16`
/// centered around `(focus_x_norm, focus_y_norm)` without re-encoding a single pixel.
#[must_use]
pub fn compute_smart_crop_9_16_uv(
    aspect_ratio: f32,
    focus_x_norm: f32,
    focus_y_norm: f32,
) -> Rect {
    let ar = aspect_ratio.clamp(0.1, 10.0);
    let target_ar = 9.0 / 16.0;
    if ar > target_ar {
        let frac_w = (target_ar / ar).clamp(0.1, 1.0);
        let max_x0 = (1.0 - frac_w).max(0.0);
        let x0 = (focus_x_norm - frac_w * 0.5).clamp(0.0, max_x0);
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new((x0 + frac_w).min(1.0), 1.0))
    } else {
        let frac_h = (ar / target_ar).clamp(0.1, 1.0);
        let max_y0 = (1.0 - frac_h).max(0.0);
        let y0 = (focus_y_norm - frac_h * 0.5).clamp(0.0, max_y0);
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, (y0 + frac_h).min(1.0)))
    }
}

fn make_export_preview_asset(
    id: u64,
    path: &Path,
    duration_secs: f64,
    width: u32,
    height: u32,
    fps: f32,
) -> ImportedMediaAsset {
    ImportedMediaAsset {
        id,
        path: path.to_string_lossy().into_owned(),
        file_name: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("export.mp4")
            .to_owned(),
        kind: MediaAssetKind::Video,
        duration_secs: duration_secs.max(0.5),
        width: width.max(2),
        height: height.max(2),
        fps: fps.clamp(15.0, 60.0),
        created_at_unix_ms: 0,
    }
}

/// CapCut 10.0 `ExportAICropPlayer.qml:35`: videos not already `9:16` (`0.5625`) generate a
/// secondary `9:16 (TikTok video size)` preview on the Export Finish page.
#[must_use]
pub fn needs_smart_crop_9_16(canvas_aspect_ratio: f32) -> bool {
    (canvas_aspect_ratio - (9.0 / 16.0)).abs() > 0.03
}

/// Formats CapCut compact duration (`"54s"`, `"1m 20s"`, `"1h 2m 5s"`) matching `Exporting` card (`f_018`).
#[must_use]
pub fn format_capcut_compact_duration(duration_secs: f64) -> String {
    let total = duration_secs.max(0.0).round() as u64;
    if total < 60 {
        format!("{total}s")
    } else if total < 3600 {
        let m = total / 60;
        let s = total % 60;
        if s == 0 {
            format!("{m}m")
        } else {
            format!("{m}m {s}s")
        }
    } else {
        let h = total / 3600;
        let m = (total % 3600) / 60;
        let s = total % 60;
        format!("{h}h {m}m {s}s")
    }
}

/// Builds the exact CapCut 10.0 `ExportCompileRightPanel.qml` metadata rows
/// (`VECreator.dll` `ExportCompileRightPanelModel` `0x1847de601..0x1847dfac1`):
/// - Video mode (`video_enabled`): 9 rows (`Video Name`, `Duration`, `Size`, `Resolution`, `Bitrate`, `Codec`, `Format`, `Color space`, `Frame rate`).
/// - Captions-only mode (`!video_enabled && !audio_enabled && !gif_enabled && captions_enabled`, `type == 1`):
///   exact 4 rows (`Name`, `Duration`, `Size`, `Format` -> `SRT`/`TXT`).
/// - Audio-only mode (`!video_enabled && audio_enabled && !gif_enabled && !captions_enabled`, `type == 2`, `0x1847def91`):
///   exact 4 rows (`Name`, `Duration`, `Size`, `Format` -> `MP3`/`WAV`/`AAC`/`FLAC`).
/// - GIF-only mode (`!video_enabled && !audio_enabled && gif_enabled && !captions_enabled`, `type == 3`, `0x1847def91`):
///   exact 4 rows (`Name`, `Duration`, `Size`, `Format` -> `GIF`).
#[must_use]
pub fn build_compiling_summary_rows(
    settings: &ExportSettings,
    duration_secs: f64,
) -> Vec<(String, String)> {
    let est = estimate_export_size_bytes(settings, duration_secs);
    let audio_only = !settings.video_enabled
        && !settings.gif_enabled
        && settings.audio_enabled
        && !settings.captions_enabled;
    let gif_only = !settings.video_enabled
        && !settings.audio_enabled
        && settings.gif_enabled
        && !settings.captions_enabled;
    let captions_only = !settings.video_enabled
        && !settings.audio_enabled
        && !settings.gif_enabled
        && settings.captions_enabled;
    if audio_only || gif_only || captions_only {
        let fmt_val = if audio_only {
            settings.audio_format.label().to_owned()
        } else if gif_only {
            "GIF".to_owned()
        } else {
            settings.caption_format.label().to_owned()
        };
        return vec![
            ("Name:".to_owned(), settings.title.clone()),
            (
                "Duration:".to_owned(),
                format_capcut_compact_duration(duration_secs),
            ),
            (
                "Size:".to_owned(),
                format!("{}(Estimated)", format_file_size(est)),
            ),
            ("Format:".to_owned(), fmt_val),
        ];
    }
    let name_key = if settings.video_enabled {
        "Video Name:"
    } else {
        "Name:"
    };
    let mut rows = vec![
        (name_key.to_owned(), settings.title.clone()),
        ("Duration:".to_owned(), format_capcut_compact_duration(duration_secs)),
        (
            "Size:".to_owned(),
            format!("{}(Estimated)", format_file_size(est)),
        ),
    ];
    if settings.video_enabled {
        rows.push(("Resolution:".to_owned(), settings.resolution.label().to_owned()));
        rows.push(("Bitrate:".to_owned(), format_capcut_compiling_bitrate(settings)));
        rows.push(("Codec:".to_owned(), settings.codec.label().to_owned()));
        rows.push((
            "Format:".to_owned(),
            settings
                .codec
                .effective_format(settings.format)
                .label()
                .to_owned(),
        ));
        rows.push(("Color space:".to_owned(), settings.color_space.clone()));
        rows.push(("Frame rate:".to_owned(), settings.frame_rate.label().to_owned()));
    }
    if settings.audio_enabled {
        rows.push(("Audio:".to_owned(), settings.audio_format.label().to_owned()));
    }
    if settings.gif_enabled {
        rows.push(("GIF:".to_owned(), settings.gif_resolution.label().to_owned()));
    }
    if settings.captions_enabled {
        rows.push(("Captions:".to_owned(), settings.caption_format.label().to_owned()));
    }
    rows
}

/// Renders CapCut 10.0 `ExportCompileRightPanel.qml` + `ExportRunningAdCardView.qml` (`f_018.png`).
/// Returns `true` if the user clicked the Pro banner `Renew now` CTA.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_export_compiling_right_panel(
    ui: &mut egui::Ui,
    right_rect: Rect,
    stage_label: &str,
    settings: &ExportSettings,
    duration_secs: f64,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let card_bg = Color32::from_rgb(0x1A, 0x1A, 0x1D);
    let rows = build_compiling_summary_rows(settings, duration_secs);
    let row_step = 24.0_f32;
    let info_h = (16.0 + 24.0 + 14.0 + (rows.len() as f32) * row_step + 12.0)
        .max(288.0)
        .min((right_rect.height() - 178.0).max(200.0));
    let card_rect = Rect::from_min_size(right_rect.min, Vec2::new(right_rect.width(), info_h));
    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(8), card_bg);

    let mut cy = card_rect.min.y + 24.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_rect.min.x + 16.0, cy),
        stage_label,
        15.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );
    cy += 28.0;
    for (k, v) in rows {
        if cy + 12.0 <= card_rect.max.y - 8.0 {
            paint_summary_kv_row(ui, card_rect, cy, &k, &v, card_bg, cleartype_text);
            cy += row_step;
        }
    }

    // Bottom Pro card (`ExportRunningAdCardView.qml` `comp_af4a1df.qml`, `f_018.png`).
    let ad_top = card_rect.max.y + 12.0;
    let avail_h = (right_rect.max.y - ad_top).max(0.0);
    if avail_h < 152.0 {
        return false;
    }
    let ad_h = avail_h.min(168.0);
    let ad_rect = Rect::from_min_size(
        Pos2::new(right_rect.min.x, ad_top),
        Vec2::new(right_rect.width(), ad_h),
    );
    paint_pro_export_ad_card(ui, ad_rect, uv, editor_icons, cleartype_text)
}

fn paint_pro_export_ad_card(
    ui: &mut egui::Ui,
    ad_rect: Rect,
    uv: Rect,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let ad_bg = Color32::from_rgb(0x19, 0x14, 0x26);
    ui.painter()
        .rect_filled(ad_rect, CornerRadius::same(8), ad_bg);
    // Subtle violet ambient glow in top-right matching `feature_card_bg_cc.png` (`f_018.png`).
    let glow_painter = ui.painter().with_clip_rect(ad_rect);
    glow_painter.circle_filled(
        Pos2::new(ad_rect.max.x - 30.0, ad_rect.min.y + 14.0),
        96.0,
        Color32::from_rgba_unmultiplied(0x88, 0x54, 0xE6, 36),
    );
    glow_painter.circle_filled(
        Pos2::new(ad_rect.min.x + 28.0, ad_rect.max.y - 16.0),
        74.0,
        Color32::from_rgba_unmultiplied(0x2A, 0x62, 0x7A, 22),
    );
    ui.painter().rect_stroke(
        ad_rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xA6, 0x86, 0xFF, 28)),
        StrokeKind::Inside,
    );

    // Row 1: `[diamond] Pro`
    let tag_y = ad_rect.min.y + 20.0;
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_center_size(Pos2::new(ad_rect.min.x + 22.0, tag_y), Vec2::splat(13.0)),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(ad_rect.min.x + 33.0, tag_y),
        "Pro",
        12.5,
        CtWeight::Bold,
        Color32::WHITE,
        ad_bg,
    );

    // Row 2: `Unlock 80+ premium features with Pro`
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(ad_rect.min.x + 16.0, tag_y + 20.0),
        "Unlock 80+ premium features with Pro",
        13.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        ad_bg,
    );

    // Row 3: 4 benefit icons (`Quality assets`, `Pro features`, `AI tools`, `Retouch`).
    let benefits = ["Quality assets", "Pro features", "AI tools", "Retouch"];
    let inner_x = ad_rect.min.x + 16.0;
    let inner_w = (ad_rect.width() - 32.0).max(120.0);
    let col_w = inner_w / 4.0;
    let icon_cy = tag_y + 54.0;
    let lbl_cy = icon_cy + 20.0;
    let glyph_c = Color32::from_rgb(0xC8, 0xC6, 0xD2);
    for (idx, label) in benefits.iter().enumerate() {
        let cx = inner_x + col_w * (idx as f32 + 0.5);
        paint_pro_benefit_glyph(ui.painter(), idx, Pos2::new(cx, icon_cy), glyph_c);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, lbl_cy),
            label,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x86, 0x94),
            ad_bg,
        );
    }

    // Row 4: Full-width `28px` gradient button (`#A3F0FF` -> `#C480FF`, `comp_af4a1df.qml:98`).
    let btn_rect = Rect::from_min_size(
        Pos2::new(inner_x, (ad_rect.max.y - 14.0 - 28.0).round()),
        Vec2::new(inner_w, 28.0),
    );
    let btn_resp = ui.interact(
        btn_rect,
        egui::Id::NULL.with("ed_export_pro_renew_btn"),
        Sense::click(),
    );
    if btn_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_horizontal_gradient_pill(
        ui.painter(),
        btn_rect,
        6.0,
        Color32::from_rgb(0xA3, 0xF0, 0xFF),
        Color32::from_rgb(0xC4, 0x80, 0xFF),
    );
    cleartype_text.paint_center_w(
        ui,
        btn_rect.center(),
        "Renew now",
        12.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0x10, 0x10, 0x14),
        Color32::from_rgb(0xB4, 0xB8, 0xFF),
    );
    btn_resp.clicked()
}

fn paint_pro_benefit_glyph(painter: &egui::Painter, idx: usize, c: Pos2, col: Color32) {
    let st = Stroke::new(1.3, col);
    match idx {
        0 => {
            // Quality assets: framed photo + tiny plus
            let r = Rect::from_center_size(c, Vec2::new(15.0, 13.0));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(r.min.x + 2.5, r.max.y - 3.0), Pos2::new(r.center().x - 1.0, r.center().y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(r.center().x - 1.0, r.center().y), Pos2::new(r.max.x - 2.5, r.max.y - 3.0)],
                st,
            );
            painter.circle_filled(Pos2::new(r.min.x + 4.5, r.min.y + 4.0), 1.2, col);
        }
        1 => {
            // Pro features: 4-tile grid
            for dx in [-3.8_f32, 3.8] {
                for dy in [-3.8_f32, 3.8] {
                    let tile = Rect::from_center_size(
                        Pos2::new(c.x + dx, c.y + dy),
                        Vec2::splat(5.6),
                    );
                    painter.rect_stroke(tile, CornerRadius::same(1), st, StrokeKind::Inside);
                }
            }
        }
        2 => {
            // AI tools: magic wand / sparkle
            painter.line_segment(
                [Pos2::new(c.x - 6.0, c.y + 6.0), Pos2::new(c.x + 4.0, c.y - 4.0)],
                Stroke::new(1.5, col),
            );
            for (dx, dy, r) in [(4.0, -5.0, 2.2), (-4.0, -3.5, 1.5), (5.5, 2.5, 1.4)] {
                painter.line_segment(
                    [Pos2::new(c.x + dx - r, c.y + dy), Pos2::new(c.x + dx + r, c.y + dy)],
                    Stroke::new(1.1, col),
                );
                painter.line_segment(
                    [Pos2::new(c.x + dx, c.y + dy - r), Pos2::new(c.x + dx, c.y + dy + r)],
                    Stroke::new(1.1, col),
                );
            }
        }
        _ => {
            // Retouch: face outline + sparkle
            painter.circle_stroke(Pos2::new(c.x, c.y + 0.5), 6.5, st);
            painter.circle_filled(Pos2::new(c.x - 2.2, c.y - 0.5), 0.9, col);
            painter.circle_filled(Pos2::new(c.x + 2.2, c.y - 0.5), 0.9, col);
            painter.line_segment(
                [Pos2::new(c.x - 2.0, c.y + 3.0), Pos2::new(c.x + 2.0, c.y + 3.0)],
                Stroke::new(1.1, col),
            );
        }
    }
}

fn paint_horizontal_gradient_pill(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    left_col: Color32,
    right_col: Color32,
) {
    let steps = 28_usize;
    let slice_w = rect.width() / (steps as f32);
    let r_u8 = radius.round() as u8;
    for i in 0..steps {
        let t = (i as f32) / ((steps - 1) as f32);
        let lerp = |a: u8, b: u8| ((a as f32) + ((b as f32) - (a as f32)) * t).round() as u8;
        let col = Color32::from_rgb(
            lerp(left_col.r(), right_col.r()),
            lerp(left_col.g(), right_col.g()),
            lerp(left_col.b(), right_col.b()),
        );
        let x0 = rect.min.x + (i as f32) * slice_w;
        let x1 = if i + 1 == steps {
            rect.max.x
        } else {
            x0 + slice_w + 0.6
        };
        let cr = if i == 0 {
            CornerRadius {
                nw: r_u8,
                sw: r_u8,
                ne: 0,
                se: 0,
            }
        } else if i + 1 == steps {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: r_u8,
                se: r_u8,
            }
        } else {
            CornerRadius::ZERO
        };
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, rect.min.y), Pos2::new(x1, rect.max.y)),
            cr,
            col,
        );
    }
}

/// Actions emitted by `ExportCompileBottom.qml` (`Back to home` vs `Cancel`).
pub(super) enum CompileFooterAction {
    None,
    BackToHome,
    Cancel,
}

/// Renders CapCut 10.0 `ExportCompileBottom.qml` (`f_018.png`): `{pct:.1}%` + full-width `2px`
/// cyan progress bar + bottom-right `[Back to home]` (cyan) & `[Cancel]` (dark gray).
pub(super) fn paint_export_compiling_footer(
    ui: &mut egui::Ui,
    rect: Rect,
    footer_top: f32,
    progress: f32,
    modal_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> CompileFooterAction {
    let pct = progress.clamp(0.0, 1.0);
    let bar_cy = (footer_top + 22.0).round();
    let pct_str = format!("{:.1}%", pct * 100.0);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(rect.min.x + 16.0, bar_cy),
        &pct_str,
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0xE8, 0xE8, 0xEC),
        modal_bg,
    );
    let bar_l = rect.min.x + 62.0;
    let bar_r = rect.max.x - 16.0;
    let bar_w = (bar_r - bar_l).max(60.0);
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(bar_l, bar_cy - 1.0), Vec2::new(bar_w, 2.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x3A, 0x3A, 0x3E),
    );
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(bar_l, bar_cy - 1.0),
            Vec2::new(bar_w * pct, 2.0),
        ),
        CornerRadius::same(1),
        rgb(EditorPalette::BRAND_CYAN),
    );

    let btn_y = (footer_top + 40.0).round();
    let cancel_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - 16.0 - 72.0, btn_y),
        Vec2::new(72.0, 26.0),
    );
    let back_rect = Rect::from_min_size(
        Pos2::new(cancel_rect.min.x - 8.0 - 94.0, btn_y),
        Vec2::new(94.0, 26.0),
    );

    let back_resp = ui.interact(
        back_rect,
        egui::Id::NULL.with("ed_export_back_to_home"),
        Sense::click(),
    );
    let back_bg = if back_resp.is_pointer_button_down_on() {
        rgb(EditorPalette::BRAND_CYAN_PRESSED)
    } else if back_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter()
        .rect_filled(back_rect, CornerRadius::same(4), back_bg);
    cleartype_text.paint_center_w(
        ui,
        back_rect.center(),
        "Back to home",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        back_bg,
    );

    let cancel_resp = ui.interact(
        cancel_rect,
        egui::Id::NULL.with("ed_export_cancel_run"),
        Sense::click(),
    );
    let cbg = if cancel_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x42, 0x42, 0x45)
    } else if cancel_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x5E, 0x5E, 0x62)
    } else {
        Color32::from_rgb(0x4F, 0x4F, 0x52)
    };
    ui.painter()
        .rect_filled(cancel_rect, CornerRadius::same(4), cbg);
    cleartype_text.paint_center_w(
        ui,
        cancel_rect.center(),
        "Cancel",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        cbg,
    );

    if cancel_resp.clicked() {
        CompileFooterAction::Cancel
    } else if back_resp.clicked() {
        CompileFooterAction::BackToHome
    } else {
        CompileFooterAction::None
    }
}

/// Renders CapCut 10.0 `ExportAICropPlayer.qml` (`res_a05b520.qml`, `f_019..f_044`):
/// - `(•) Original ▲` + live auto-playing Original preview WITH real video & audio playback
///   (`Edit cover` + click-to-pause + `[||]` + cyan scrubber + floating time tooltip)
/// - `1px` divider + `( ) 9:16 (TikTok video size) [Pro] ▲` + `"Generating... XX %"` -> live `9:16` player!
/// Returns `true` if the user clicked `Edit cover` on the Original player.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_export_finish_left_ai_crop_panel(
    ui: &mut egui::Ui,
    left_rect: Rect,
    dialog: &mut ExportDialogState,
    duration_secs: f64,
    cover_tex: Option<&egui::TextureHandle>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let dur = duration_secs.max(0.5);
    dialog.finish_share.video_duration_secs = dur;

    // Fallback software clock when no real file-backed `VideoPlaybackEngine` is attached (e.g.
    // headless tests with synthetic paths). When a real engine runs, `poll_playback()` drives
    // `original_time_secs` / `smart_crop_time_secs` in exact sync with audio + video frames!
    let now = ui.input(|i| i.time);
    let dt = dialog
        .finish_share
        .last_tick_time
        .map_or(0.0, |prev| (now - prev).clamp(0.0, 0.25));
    dialog.finish_share.last_tick_time = Some(now);
    if dialog.finish_share.original_playing
        && !dialog.finish_share.original_scrubbing
        && dialog.finish_share.original_player.is_none()
    {
        dialog.finish_share.original_time_secs += dt;
        if dialog.finish_share.original_time_secs >= dur {
            dialog.finish_share.original_time_secs = dur;
            dialog.finish_share.original_playing = false;
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
    if dialog.finish_share.smart_crop_finished
        && dialog.finish_share.smart_crop_playing
        && !dialog.finish_share.smart_crop_scrubbing
        && !dialog.finish_share.smart_crop_synced_to_original
        && dialog.finish_share.smart_crop_player.is_none()
    {
        if dialog.finish_share.smart_crop_path.as_ref().is_some_and(|p| p.is_file()) {
            // Seamless handoff if Original paused/collapsed while 9:16 stayed playing.
            let t = dialog.finish_share.smart_crop_time_secs;
            let take_focus = !dialog.finish_share.original_playing
                || dialog.finish_share.original_collapsed
                || !dialog.finish_share.select_original;
            dialog
                .finish_share
                .start_smart_crop_playback(t, ui.ctx().clone(), take_focus);
        } else {
            dialog.finish_share.smart_crop_time_secs += dt;
            if dialog.finish_share.smart_crop_time_secs >= dur {
                dialog.finish_share.smart_crop_time_secs = dur;
                dialog.finish_share.smart_crop_playing = false;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
    }

    // CapCut `ExportAICropPlayer.qml:573-577`: once 9:16 Smart-Crop finishes and is expanded,
    // immediately mirror `Original`'s live decode stream at zero extra CPU/RAM cost when both are
    // playing in tandem, or start dedicated playback if Original is paused/collapsed.
    if dialog.finish_share.smart_crop_finished
        && !dialog.finish_share.smart_crop_playback_started
        && !dialog.finish_share.ratio_9_16_collapsed
    {
        if dialog.finish_share.original_player.is_some()
            && dialog.finish_share.original_playing
            && !dialog.finish_share.original_collapsed
            && !dialog.finish_share.original_scrubbing
        {
            dialog.finish_share.smart_crop_playback_started = true;
            dialog.finish_share.smart_crop_playing = true;
            dialog.finish_share.smart_crop_synced_to_original = true;
            dialog.finish_share.smart_crop_time_secs = dialog.finish_share.original_time_secs;
        } else {
            let take_focus = !dialog.finish_share.original_playing
                || dialog.finish_share.original_collapsed
                || !dialog.finish_share.select_original;
            dialog
                .finish_share
                .start_smart_crop_playback(0.0, ui.ctx().clone(), take_focus);
        }
    }

    // CapCut `PlayerToolbarItem.qml:118-130`: `Space` toggles play/pause on the active player
    // when no text field or popup is focused.
    if !dialog.cover_selector.open
        && dialog.open_combo.is_none()
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::Space))
    {
        if dialog.finish_share.select_original || !dialog.finish_share.smart_crop_finished {
            if dialog.finish_share.original_playing {
                dialog.finish_share.stop_original_playback();
            } else {
                let t = dialog.finish_share.original_time_secs;
                dialog
                    .finish_share
                    .start_original_playback(t, ui.ctx().clone());
            }
        } else if dialog.finish_share.smart_crop_playing {
            dialog.finish_share.stop_smart_crop_playback();
        } else {
            let t = dialog.finish_share.smart_crop_time_secs;
            dialog
                .finish_share
                .start_smart_crop_playback(t, ui.ctx().clone(), true);
        }
    }

    let ar = dialog.settings.canvas_aspect_ratio.clamp(0.25, 4.0);
    let ratio_h_over_w = 1.0 / ar;
    let need_9_16 = needs_smart_crop_9_16(ar);
    let mut edit_cover_clicked = false;
    let mut y = left_rect.min.y;

    // 1. `(•) Original ▲` radio header (`ExportAICropPlayer.qml:141-149, 259-271`).
    if need_9_16 {
        let lbl = "Original";
        let lbl_col = Color32::from_rgb(0xE8, 0xE8, 0xEC);
        let tw = cleartype_text.measure_width(ui, lbl, 11.5, CtWeight::SemiBold, lbl_col, modal_bg);
        let caret_cx = left_rect.min.x + 20.0 + tw + 9.0;
        let radio_rect = Rect::from_min_size(
            Pos2::new(left_rect.min.x, y),
            Vec2::new(20.0 + tw + 2.0, 18.0),
        );
        let caret_rect = Rect::from_center_size(
            Pos2::new(caret_cx, y + 9.0),
            Vec2::new(16.0, 18.0),
        );
        let r_resp = ui.interact(
            radio_rect,
            egui::Id::NULL.with("ed_exp_finish_orig_radio"),
            Sense::click(),
        );
        let c_resp = ui.interact(
            caret_rect,
            egui::Id::NULL.with("ed_exp_finish_orig_caret"),
            Sense::click(),
        );
        if r_resp.hovered() || c_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        paint_capcut_radio(
            ui.painter(),
            Pos2::new(radio_rect.min.x + 7.0, radio_rect.center().y),
            dialog.finish_share.select_original,
            true,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(radio_rect.min.x + 20.0, radio_rect.center().y),
            lbl,
            11.5,
            CtWeight::SemiBold,
            lbl_col,
            modal_bg,
        );
        paint_solid_triangle_caret(
            ui.painter(),
            Pos2::new(caret_cx, radio_rect.center().y),
            !dialog.finish_share.original_collapsed,
            Color32::from_rgb(0xB4, 0xB4, 0xBA),
        );
        if c_resp.clicked() {
            dialog.finish_share.original_collapsed = !dialog.finish_share.original_collapsed;
            if dialog.finish_share.original_collapsed {
                dialog.finish_share.stop_original_playback();
            } else {
                dialog.finish_share.sync_audio_gains();
            }
        } else if r_resp.clicked() {
            // Exact `ExportAICropPlayer.qml:141-149` `showOriginalPlayer()`:
            dialog.finish_share.select_original = true;
            dialog.finish_share.original_collapsed = false;
            dialog.finish_share.ratio_9_16_collapsed = true;
            dialog.finish_share.prefer_9_16_audio = false;
            dialog.finish_share.stop_smart_crop_playback();
            if !dialog.finish_share.original_playing {
                let t = dialog.finish_share.original_time_secs;
                dialog
                    .finish_share
                    .start_original_playback(t, ui.ctx().clone());
            } else {
                dialog.finish_share.sync_audio_gains();
            }
        }
        y += 22.0;
    }

    // 2. Original player geometry (`ExportAICropPlayer.qml:428-460`).
    let total_h = left_rect.height();
    let max_players_h = if need_9_16 {
        (total_h - 18.0 - 18.0 - 1.0 - 38.0).max(160.0)
    } else {
        (total_h - 8.0).max(160.0)
    };
    let (orig_w, orig_h) = if !need_9_16 {
        let fit = fit_cover_top_centered(
            Rect::from_min_size(Pos2::new(left_rect.min.x, y), Vec2::new(left_rect.width(), max_players_h)),
            ar,
        );
        (fit.width(), fit.height())
    } else if dialog.finish_share.original_collapsed {
        (0.0, 0.0)
    } else if !dialog.finish_share.ratio_9_16_collapsed {
        // Exact CapCut `ExportAICropPlayer.qml:434`: `width = maxHeight / (1 / 0.5625 + ratio)`
        let w = (max_players_h / ((16.0 / 9.0) + ratio_h_over_w)).min(left_rect.width());
        let h = w * ratio_h_over_w;
        (w.round(), h.round())
    } else {
        let fit = fit_cover_top_centered(
            Rect::from_min_size(Pos2::new(left_rect.min.x, y), Vec2::new(left_rect.width(), max_players_h)),
            ar,
        );
        (fit.width(), fit.height())
    };

    if orig_w > 16.0 && orig_h > 16.0 {
        let orig_rect = Rect::from_min_size(
            Pos2::new((left_rect.center().x - orig_w * 0.5).round(), y.round()),
            Vec2::new(orig_w, orig_h),
        );
        let orig_tex = dialog
            .finish_share
            .original_live_texture
            .as_ref()
            .or(cover_tex);
        if let Some(tex) = orig_tex {
            ui.painter().add(egui::Shape::Rect(
                egui::epaint::RectShape::filled(orig_rect, CornerRadius::same(4), Color32::WHITE)
                    .with_texture(tex.id(), uv),
            ));
        } else {
            ui.painter()
                .rect_filled(orig_rect, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1B));
        }

        // Top-left `[✎ Edit cover]` translucent overlay (`ExportAICropPlayer.qml:466-526`).
        let ec_lbl = "Edit cover";
        let ec_w = cleartype_text.measure_width(
            ui,
            ec_lbl,
            10.5,
            CtWeight::SemiBold,
            Color32::from_rgb(0xEE, 0xEE, 0xF2),
            Color32::from_rgb(0x28, 0x28, 0x2C),
        );
        let pill_w = (3.0 + 13.0 + 3.0 + ec_w + 5.0).max(72.0).min(orig_rect.width() - 12.0);
        let pill_rect = Rect::from_min_size(
            Pos2::new(orig_rect.min.x + 6.0, orig_rect.min.y + 6.0),
            Vec2::new(pill_w, 19.0),
        );
        let ec_resp = ui.interact(
            pill_rect,
            egui::Id::NULL.with("ed_exp_finish_edit_cover"),
            Sense::click(),
        );
        if ec_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0, 0, 0, if ec_resp.hovered() { 130 } else { 85 }),
        );
        ui.painter().image(
            editor_icons.export_cover_pencil.id(),
            Rect::from_min_size(
                Pos2::new(pill_rect.min.x + 3.0, (pill_rect.center().y - 6.5).round()),
                Vec2::splat(13.0),
            ),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(pill_rect.min.x + 19.0, pill_rect.center().y),
            ec_lbl,
            10.5,
            CtWeight::SemiBold,
            Color32::from_rgb(0xF0, 0xF0, 0xF4),
            Color32::from_rgb(0x28, 0x28, 0x2C),
        );
        if ec_resp.clicked() {
            // `ExportAICropPlayer.qml:520`: `originalPlayer.pause()` before opening cover editor.
            dialog.finish_share.stop_original_playback();
            edit_cover_clicked = true;
        }

        // Bottom `PlayerToolbarItem` dark bar (`[||]` + cyan progress scrubber + float time box)
        // plus click-on-video-canvas toggle (`enableClickBlankSpaceToPause: true`).
        let orig_prog = (dialog.finish_share.original_time_secs / dur) as f32;
        let tb_ev = paint_finish_player_toolbar(
            ui,
            orig_rect,
            Some(pill_rect),
            "ed_exp_orig_tb",
            dialog.finish_share.original_playing,
            orig_prog,
            dur,
            cleartype_text,
        );
        if tb_ev.toggle_play {
            if dialog.finish_share.original_playing {
                dialog.finish_share.stop_original_playback();
            } else {
                let t = dialog.finish_share.original_time_secs;
                dialog
                    .finish_share
                    .start_original_playback(t, ui.ctx().clone());
            }
        }
        if let Some(f) = tb_ev.drag_frac {
            let target = f64::from(f) * dur;
            dialog.finish_share.original_scrubbing = true;
            dialog.finish_share.smart_crop_synced_to_original = false;
            dialog.finish_share.original_time_secs = target;
            dialog.finish_share.sync_audio_gains();
            dialog
                .finish_share
                .request_paused_seek(1, target, SeekMode::FastScrub, ui.ctx().clone());
        } else if let Some(f) = tb_ev.commit_frac {
            let target = f64::from(f) * dur;
            let was_playing = dialog.finish_share.original_playing;
            dialog.finish_share.original_scrubbing = false;
            dialog.finish_share.smart_crop_synced_to_original = false;
            dialog.finish_share.original_time_secs = target;
            if was_playing {
                dialog
                    .finish_share
                    .start_original_playback(target, ui.ctx().clone());
            } else {
                dialog
                    .finish_share
                    .request_paused_seek(1, target, SeekMode::Exact, ui.ctx().clone());
                dialog.finish_share.sync_audio_gains();
            }
        }
        y = orig_rect.max.y + 14.0;
    }

    // 3. Divider + `( ) 9:16 (TikTok video size) [Pro] ▲` + Smart-Crop preview (`f_019..f_044`).
    if need_9_16 {
        ui.painter().hline(
            left_rect.min.x..=left_rect.max.x,
            y,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        );
        y += 14.0;

        let enabled_9_16 = dialog.finish_share.smart_crop_finished;
        let lbl2 = "9:16 (TikTok video size)";
        let lbl2_col = if enabled_9_16 {
            Color32::from_rgb(0xE8, 0xE8, 0xEC)
        } else {
            Color32::from_rgb(0x70, 0x70, 0x76)
        };
        let tw2 =
            cleartype_text.measure_width(ui, lbl2, 11.5, CtWeight::SemiBold, lbl2_col, modal_bg);
        let badge_x = left_rect.min.x + 20.0 + tw2 + 10.0;
        let caret2_cx = badge_x + 14.0;
        let radio2_rect = Rect::from_min_size(
            Pos2::new(left_rect.min.x, y),
            Vec2::new((badge_x + 7.0 - left_rect.min.x).max(120.0), 18.0),
        );
        let caret2_rect = Rect::from_center_size(
            Pos2::new(caret2_cx, y + 9.0),
            Vec2::new(16.0, 18.0),
        );
        let r2_resp = ui.interact(
            radio2_rect,
            egui::Id::NULL.with("ed_exp_finish_916_radio"),
            if enabled_9_16 { Sense::click() } else { Sense::hover() },
        );
        let c2_resp = ui.interact(
            caret2_rect,
            egui::Id::NULL.with("ed_exp_finish_916_caret"),
            if enabled_9_16 { Sense::click() } else { Sense::hover() },
        );
        if enabled_9_16 && (r2_resp.hovered() || c2_resp.hovered()) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        paint_capcut_radio(
            ui.painter(),
            Pos2::new(radio2_rect.min.x + 7.0, radio2_rect.center().y),
            !dialog.finish_share.select_original,
            enabled_9_16,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(radio2_rect.min.x + 20.0, radio2_rect.center().y),
            lbl2,
            11.5,
            CtWeight::SemiBold,
            lbl2_col,
            modal_bg,
        );
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_center_size(Pos2::new(badge_x, radio2_rect.center().y), Vec2::splat(13.0)),
            uv,
            if enabled_9_16 {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(105)
            },
        );
        paint_solid_triangle_caret(
            ui.painter(),
            Pos2::new(caret2_cx, radio2_rect.center().y),
            !dialog.finish_share.ratio_9_16_collapsed,
            if enabled_9_16 {
                Color32::from_rgb(0xB4, 0xB4, 0xBA)
            } else {
                Color32::from_rgb(0x62, 0x62, 0x68)
            },
        );
        if enabled_9_16 {
            if c2_resp.clicked() {
                dialog.finish_share.ratio_9_16_collapsed =
                    !dialog.finish_share.ratio_9_16_collapsed;
                if dialog.finish_share.ratio_9_16_collapsed {
                    dialog.finish_share.stop_smart_crop_playback();
                } else {
                    dialog.finish_share.sync_audio_gains();
                }
            } else if r2_resp.clicked() {
                // Exact `ExportAICropPlayer.qml:151-162` `show_9_16Player()`:
                dialog.finish_share.select_original = false;
                dialog.finish_share.original_collapsed = true;
                dialog.finish_share.ratio_9_16_collapsed = false;
                dialog.finish_share.prefer_9_16_audio = true;
                dialog.finish_share.stop_original_playback();
                if !dialog.finish_share.smart_crop_playing {
                    let t = dialog.finish_share.smart_crop_time_secs;
                    dialog
                        .finish_share
                        .start_smart_crop_playback(t, ui.ctx().clone(), true);
                } else {
                    dialog.finish_share.sync_audio_gains();
                }
            }
        }
        y += 22.0;

        if !dialog.finish_share.ratio_9_16_collapsed {
            let rem_h = (left_rect.max.y - y).max(80.0);
            let mut p916_w = if !dialog.finish_share.original_collapsed && orig_w > 16.0 {
                orig_w.min(rem_h * (9.0 / 16.0))
            } else {
                rem_h * (9.0 / 16.0)
            };
            let mut p916_h = (p916_w * (16.0 / 9.0)).min(rem_h);
            if p916_w > left_rect.width() {
                p916_w = left_rect.width();
                p916_h = (p916_w * (16.0 / 9.0)).min(rem_h);
            }
            let p916_rect = Rect::from_min_size(
                Pos2::new((left_rect.center().x - p916_w * 0.5).round(), y.round()),
                Vec2::new(p916_w.round(), p916_h.round()),
            );

            if !dialog.finish_share.smart_crop_finished {
                // CapCut `ExportAICropPlayer.qml:584-613`: `rgba(255,255,255,0.06)` rounded-8 box
                // showing `"Generating... {pct} %"` (`f_019..f_030`).
                let load_bg = Color32::from_rgb(0x33, 0x33, 0x35);
                ui.painter()
                    .rect_filled(p916_rect, CornerRadius::same(8), load_bg);
                let gen_txt = format!(
                    "Generating... {} %",
                    dialog.finish_share.smart_crop_progress_pct
                );
                cleartype_text.paint_center_w(
                    ui,
                    p916_rect.center(),
                    &gen_txt,
                    12.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xEC, 0xEC, 0xF0),
                    load_bg,
                );
            } else {
                // Finished 9:16 Smart-Crop preview player (`f_036..f_044`) powered by zero-encode
                // GPU UV framing centered on the pure-Rust saliency focal point.
                let (fx, fy) = dialog.finish_share.smart_crop_focus_norm;
                let crop_uv = compute_smart_crop_9_16_uv(ar, fx, fy);
                let sc_tex = if dialog.finish_share.smart_crop_synced_to_original {
                    dialog
                        .finish_share
                        .original_live_texture
                        .as_ref()
                        .or(dialog.finish_share.smart_crop_texture.as_ref())
                        .or(cover_tex)
                } else {
                    dialog
                        .finish_share
                        .smart_crop_live_texture
                        .as_ref()
                        .or(dialog.finish_share.smart_crop_texture.as_ref())
                        .or(cover_tex)
                };
                if let Some(tex) = sc_tex {
                    ui.painter().add(egui::Shape::Rect(
                        egui::epaint::RectShape::filled(
                            p916_rect,
                            CornerRadius::same(4),
                            Color32::WHITE,
                        )
                        .with_texture(tex.id(), crop_uv),
                    ));
                } else {
                    ui.painter().rect_filled(
                        p916_rect,
                        CornerRadius::same(4),
                        Color32::from_rgb(0x18, 0x18, 0x1B),
                    );
                }

                let sc_prog = (dialog.finish_share.smart_crop_time_secs / dur) as f32;
                let tb_sc = paint_finish_player_toolbar(
                    ui,
                    p916_rect,
                    None,
                    "ed_exp_916_tb",
                    dialog.finish_share.smart_crop_playing,
                    sc_prog,
                    dur,
                    cleartype_text,
                );
                if tb_sc.toggle_play {
                    if dialog.finish_share.smart_crop_playing {
                        let was_synced = dialog.finish_share.smart_crop_synced_to_original;
                        let pause_t = dialog.finish_share.smart_crop_time_secs;
                        dialog.finish_share.stop_smart_crop_playback();
                        if was_synced {
                            dialog.finish_share.request_paused_seek(
                                2,
                                pause_t,
                                SeekMode::Exact,
                                ui.ctx().clone(),
                            );
                        }
                    } else {
                        let t = dialog.finish_share.smart_crop_time_secs;
                        dialog
                            .finish_share
                            .start_smart_crop_playback(t, ui.ctx().clone(), true);
                    }
                }
                if let Some(f) = tb_sc.drag_frac {
                    let target = f64::from(f) * dur;
                    dialog.finish_share.smart_crop_scrubbing = true;
                    dialog.finish_share.smart_crop_synced_to_original = false;
                    dialog.finish_share.smart_crop_time_secs = target;
                    dialog.finish_share.sync_audio_gains();
                    dialog.finish_share.request_paused_seek(
                        2,
                        target,
                        SeekMode::FastScrub,
                        ui.ctx().clone(),
                    );
                } else if let Some(f) = tb_sc.commit_frac {
                    let target = f64::from(f) * dur;
                    let was_playing = dialog.finish_share.smart_crop_playing;
                    dialog.finish_share.smart_crop_scrubbing = false;
                    dialog.finish_share.smart_crop_synced_to_original = false;
                    dialog.finish_share.smart_crop_time_secs = target;
                    if was_playing {
                        dialog.finish_share.start_smart_crop_playback(
                            target,
                            ui.ctx().clone(),
                            true,
                        );
                    } else {
                        dialog.finish_share.request_paused_seek(
                            2,
                            target,
                            SeekMode::Exact,
                            ui.ctx().clone(),
                        );
                        dialog.finish_share.sync_audio_gains();
                    }
                }
            }
        }
    }

    edit_cover_clicked
}

fn paint_capcut_radio(painter: &egui::Painter, center: Pos2, checked: bool, enabled: bool) {
    let outer_c = if checked {
        rgb(EditorPalette::BRAND_CYAN)
    } else if enabled {
        Color32::from_rgb(0x78, 0x78, 0x80)
    } else {
        Color32::from_rgb(0x4C, 0x4C, 0x52)
    };
    painter.circle_stroke(center, 6.0, Stroke::new(1.3, outer_c));
    if checked {
        painter.circle_filled(center, 3.0, rgb(EditorPalette::BRAND_CYAN));
    }
}

struct FinishToolbarEvent {
    toggle_play: bool,
    drag_frac: Option<f32>,
    commit_frac: Option<f32>,
}

/// Renders CapCut 10.0 `PlayerToolbarItem.qml` (`comp_9358a0d.qml`, `f_019..f_044`):
/// click-on-video-canvas play/pause, dark bottom overlay pill with `[||]`/`[▶]` play/pause button,
/// cyan scrubber bar & dot, and floating time box (`00:00:12 / 00:00:54`) on scrubber hover/drag.
#[allow(clippy::too_many_arguments)]
fn paint_finish_player_toolbar(
    ui: &mut egui::Ui,
    player_rect: Rect,
    exclude_top_rect: Option<Rect>,
    id_seed: &str,
    playing: bool,
    progress: f32,
    duration_secs: f64,
    cleartype_text: &mut ClearTypeTextCache,
) -> FinishToolbarEvent {
    let tb_h = 34.0_f32.min(player_rect.height() * 0.28).max(24.0);
    let tb_rect = Rect::from_min_max(
        Pos2::new(player_rect.min.x, player_rect.max.y - tb_h),
        player_rect.max,
    );

    // Clickable blank video area above the toolbar (`PlayerToolbarItem.qml:133` `bgMouseArea`).
    let canvas_rect = Rect::from_min_max(
        player_rect.min,
        Pos2::new(player_rect.max.x, tb_rect.min.y),
    );
    let canvas_resp = ui.interact(
        canvas_rect,
        egui::Id::NULL.with((id_seed, "canvas_toggle")),
        Sense::click(),
    );
    let canvas_clicked = canvas_resp.clicked()
        && exclude_top_rect.is_none_or(|ex| {
            canvas_resp
                .interact_pointer_pos()
                .is_none_or(|p| !ex.contains(p))
        });

    ui.painter().rect_filled(
        tb_rect,
        CornerRadius {
            nw: 6,
            ne: 6,
            sw: 4,
            se: 4,
        },
        Color32::from_rgba_unmultiplied(12, 12, 14, 175),
    );

    let btn_rect = Rect::from_min_size(
        Pos2::new(tb_rect.min.x + 6.0, (tb_rect.center().y - 10.0).round()),
        Vec2::splat(20.0),
    );
    let btn_resp = ui.interact(btn_rect, egui::Id::NULL.with((id_seed, "play")), Sense::click());
    if btn_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let c = btn_rect.center();
    if playing {
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(c.x - 2.5, c.y), Vec2::new(2.0, 9.0)),
            CornerRadius::ZERO,
            Color32::WHITE,
        );
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(c.x + 2.5, c.y), Vec2::new(2.0, 9.0)),
            CornerRadius::ZERO,
            Color32::WHITE,
        );
    } else {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 3.5, c.y - 4.5),
                Pos2::new(c.x + 4.5, c.y),
                Pos2::new(c.x - 3.5, c.y + 4.5),
            ],
            Color32::WHITE,
            Stroke::NONE,
        ));
    }

    let bar_l = btn_rect.max.x + 8.0;
    let bar_r = (tb_rect.max.x - 10.0).max(bar_l + 20.0);
    let bar_cy = tb_rect.center().y.round();
    let track_rect = Rect::from_min_max(
        Pos2::new(bar_l, bar_cy - 1.5),
        Pos2::new(bar_r, bar_cy + 1.5),
    );
    let seek_resp = ui.interact(
        track_rect.expand2(Vec2::new(0.0, 7.0)),
        egui::Id::NULL.with((id_seed, "seek")),
        Sense::click_and_drag(),
    );
    if seek_resp.hovered() || seek_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let frac = progress.clamp(0.0, 1.0);
    let fill_x = bar_l + (bar_r - bar_l) * frac;
    ui.painter().rect_filled(
        track_rect,
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, 65),
    );
    ui.painter().rect_filled(
        Rect::from_min_max(track_rect.min, Pos2::new(fill_x, track_rect.max.y)),
        CornerRadius::same(1),
        rgb(EditorPalette::BRAND_CYAN),
    );
    ui.painter()
        .circle_filled(Pos2::new(fill_x, bar_cy), 4.2, Color32::WHITE);
    ui.painter().circle_filled(
        Pos2::new(fill_x, bar_cy),
        2.0,
        rgb(EditorPalette::BRAND_CYAN),
    );

    // CapCut `PlayerToolbarItem.qml:355-391` `floatProgressBox` (`00:00:12 / 00:00:54`) on hover/drag.
    if seek_resp.hovered() || seek_resp.dragged() {
        let cur_s = f64::from(frac) * duration_secs.max(0.0);
        let tip_txt = format!("{} / {}", format_duration_short(cur_s), format_duration_short(duration_secs));
        let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
        let tip_fg = Color32::from_rgb(0xD8, 0xD8, 0xDE);
        let tw = cleartype_text.measure_width(ui, &tip_txt, 10.0, CtWeight::Regular, tip_fg, tip_bg);
        let box_w = (tw + 10.0).ceil();
        let box_h = 18.0;
        let bx = (fill_x - box_w * 0.5)
            .clamp(player_rect.min.x + 2.0, (player_rect.max.x - box_w - 2.0).max(player_rect.min.x + 2.0))
            .round();
        let by = (bar_cy - 10.0 - box_h).round();
        let tip_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(box_w, box_h));
        ui.painter()
            .rect_filled(tip_rect, CornerRadius::same(4), tip_bg);
        cleartype_text.paint_center_w(
            ui,
            tip_rect.center(),
            &tip_txt,
            10.0,
            CtWeight::Regular,
            tip_fg,
            tip_bg,
        );
    }

    let pointer_frac = seek_resp
        .interact_pointer_pos()
        .map(|p| ((p.x - bar_l) / (bar_r - bar_l).max(1.0)).clamp(0.0, 1.0));
    let (drag_frac, commit_frac) = if seek_resp.drag_stopped() || seek_resp.clicked() {
        (None, pointer_frac)
    } else if seek_resp.dragged() {
        (pointer_frac, None)
    } else {
        (None, None)
    };

    FinishToolbarEvent {
        toggle_play: btn_resp.clicked() || canvas_clicked,
        drag_frac,
        commit_frac,
    }
}

/// Outcomes returned from `paint_export_finish_right_share_panel`.
pub(super) struct FinishSharePanelOutput {
    pub combo_anchor: Option<(ExportOpenCombo, Rect)>,
    pub tooltip: Option<(Pos2, &'static str)>,
    pub toast: Option<String>,
    pub copyright_action: CopyrightSectionAction,
}

/// Renders CapCut 10.0 `VideoSharePrepareView.qml` + `TikTokVideoSharePrepareView.qml` /
/// `YouTubeVideoSharePrepareView.qml` (`f_019..f_044`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_export_finish_right_share_panel(
    ui: &mut egui::Ui,
    right_rect: Rect,
    dialog: &mut ExportDialogState,
    cleartype_text: &mut ClearTypeTextCache,
) -> FinishSharePanelOutput {
    let mut out = FinishSharePanelOutput {
        combo_anchor: None,
        tooltip: None,
        toast: None,
        copyright_action: CopyrightSectionAction::None,
    };
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let card_bg = Color32::from_rgb(0x1C, 0x1C, 0x1E);
    let divider_c = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    let label_c = Color32::from_rgb(0xE0, 0xE0, 0xE6);

    ui.scope_builder(egui::UiBuilder::new().max_rect(right_rect), |ui| {
        ui.set_clip_rect(right_rect);
        egui::ScrollArea::vertical()
            .id_salt("ed_export_finish_share_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = (right_rect.width() - 12.0).max(200.0);
                ui.set_min_width(avail_w);

                // 1. Heading (`video_exported_to_local_publish`, `f_019..f_044`).
                let (h_row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 40.0), Sense::hover());
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(h_row.min.x, h_row.min.y + 10.0),
                    "Video is saved to your desktop or laptop. You can",
                    13.5,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xF2, 0xF2, 0xF6),
                    modal_bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(h_row.min.x, h_row.min.y + 29.0),
                    "share it now.",
                    13.5,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xF2, 0xF2, 0xF6),
                    modal_bg,
                );
                ui.add_space(12.0);

                // 2. Platform tabs (`VideoSharePrepareView.qml:47-202`: `height: 36, spacing: 8`).
                let (tab_row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 36.0), Sense::hover());
                let half_w = ((avail_w - 8.0) * 0.5).floor();
                let tt_rect = Rect::from_min_size(tab_row.min, Vec2::new(half_w, 36.0));
                let yt_rect = Rect::from_min_size(
                    Pos2::new(tt_rect.max.x + 8.0, tab_row.min.y),
                    Vec2::new(avail_w - half_w - 8.0, 36.0),
                );
                let tt_sel = dialog.finish_share.platform == ExportSharePlatform::TikTok;
                let yt_sel = dialog.finish_share.platform == ExportSharePlatform::YouTube;

                let tt_resp = ui.interact(
                    tt_rect,
                    egui::Id::NULL.with("ed_exp_share_tab_tiktok"),
                    Sense::click(),
                );
                let yt_resp = ui.interact(
                    yt_rect,
                    egui::Id::NULL.with("ed_exp_share_tab_youtube"),
                    Sense::click(),
                );
                if tt_resp.hovered() || yt_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                let tab_bg = Color32::from_rgb(0x32, 0x32, 0x36);
                let idle_border = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 26));
                let sel_border = Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN));
                ui.painter()
                    .rect_filled(tt_rect, CornerRadius::same(6), tab_bg);
                ui.painter().rect_stroke(
                    tt_rect,
                    CornerRadius::same(6),
                    if tt_sel { sel_border } else { idle_border },
                    StrokeKind::Inside,
                );
                paint_tiktok_note_glyph(
                    ui.painter(),
                    Pos2::new(tt_rect.min.x + 18.0, tt_rect.center().y),
                    Color32::WHITE,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(tt_rect.min.x + 30.0, tt_rect.center().y),
                    "TikTok",
                    12.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    tab_bg,
                );

                ui.painter()
                    .rect_filled(yt_rect, CornerRadius::same(6), tab_bg);
                ui.painter().rect_stroke(
                    yt_rect,
                    CornerRadius::same(6),
                    if yt_sel { sel_border } else { idle_border },
                    StrokeKind::Inside,
                );
                paint_youtube_play_glyph(
                    ui.painter(),
                    Pos2::new(yt_rect.min.x + 20.0, yt_rect.center().y),
                    Color32::WHITE,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(yt_rect.min.x + 33.0, yt_rect.center().y),
                    "YouTube",
                    12.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    tab_bg,
                );
                if tt_resp.clicked() {
                    dialog.finish_share.platform = ExportSharePlatform::TikTok;
                    dialog.open_combo = None;
                }
                if yt_resp.clicked() {
                    dialog.finish_share.platform = ExportSharePlatform::YouTube;
                    dialog.open_combo = None;
                }
                ui.add_space(12.0);

                match dialog.finish_share.platform {
                    ExportSharePlatform::TikTok => {
                        // 3a. TikTok Studio promo card (`f_019..f_044`).
                        let (studio_rect, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 46.0), Sense::hover());
                        let st_resp = ui.interact(
                            studio_rect,
                            egui::Id::NULL.with("ed_exp_tiktok_studio_card"),
                            Sense::click(),
                        );
                        let st_bg = if st_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            Color32::from_rgb(0x38, 0x38, 0x3C)
                        } else {
                            Color32::from_rgb(0x31, 0x31, 0x35)
                        };
                        ui.painter()
                            .rect_filled(studio_rect, CornerRadius::same(6), st_bg);
                        paint_tiktok_note_glyph(
                            ui.painter(),
                            Pos2::new(studio_rect.min.x + 18.0, studio_rect.center().y),
                            Color32::WHITE,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(studio_rect.min.x + 34.0, studio_rect.min.y + 15.0),
                            "Go to TikTok Studio for full settings",
                            11.5,
                            CtWeight::SemiBold,
                            Color32::from_rgb(0xEC, 0xEC, 0xF0),
                            st_bg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(studio_rect.min.x + 34.0, studio_rect.min.y + 32.0),
                            "Copyright check, scheduling, adding location, and more.",
                            10.0,
                            CtWeight::Regular,
                            Color32::from_rgb(0x96, 0x96, 0x9E),
                            st_bg,
                        );
                        paint_external_arrow_glyph(
                            ui.painter(),
                            Pos2::new(studio_rect.max.x - 16.0, studio_rect.center().y),
                            Color32::from_rgb(0xC8, 0xC8, 0xD0),
                        );
                        if st_resp.clicked() {
                            let _ = open_external_url("https://www.tiktok.com/tiktokstudio/upload");
                            out.toast = Some("Opening TikTok Studio...".to_owned());
                        }
                        ui.add_space(12.0);

                        // 3b. Account -> Sign in (`TikTokVideoSharePrepareView.qml:84-164`).
                        paint_account_signin_row(
                            ui,
                            avail_w,
                            "ed_exp_tt_signin",
                            modal_bg,
                            cleartype_text,
                            &mut out.toast,
                        );
                        ui.add_space(10.0);

                        // 3c. `Name (count/150)` + `#1C1C1C` multi-line area (`TikTokVideoSharePrepareView.qml:167-450`).
                        let invite_text =
                            "Invite friends to download AlurStudio Desktop and get free Pro together.";
                        let char_count = dialog.finish_share.tiktok_caption.chars().count();
                        let (name_hdr, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 20.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(name_hdr.min.x, name_hdr.center().y),
                            "Name",
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        let nw = cleartype_text.measure_width(
                            ui,
                            "Name",
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(name_hdr.min.x + nw + 4.0, name_hdr.center().y),
                            &format!("({char_count}/150)"),
                            11.0,
                            CtWeight::Regular,
                            Color32::from_rgb(0x82, 0x82, 0x8A),
                            modal_bg,
                        );
                        ui.add_space(4.0);

                        let (box_rect, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 76.0), Sense::hover());
                        ui.painter()
                            .rect_filled(box_rect, CornerRadius::same(6), card_bg);
                        let inner_box = box_rect.shrink2(Vec2::new(8.0, 6.0));
                        let te = ui
                            .scope_builder(egui::UiBuilder::new().max_rect(inner_box), |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(
                                        &mut dialog.finish_share.tiktok_caption,
                                    )
                                    .id(egui::Id::NULL.with("ed_exp_tt_caption"))
                                    .frame(egui::Frame::NONE)
                                    .desired_width(inner_box.width())
                                    .desired_rows(3)
                                    .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEC))
                                    .font(FontId::new(11.0, FontFamily::Proportional)),
                                )
                            })
                            .inner;
                        if te.changed()
                            && dialog.finish_share.tiktok_caption.chars().count() > 150
                        {
                            dialog.finish_share.tiktok_caption = dialog
                                .finish_share
                                .tiktok_caption
                                .chars()
                                .take(150)
                                .collect();
                        }
                        if dialog.finish_share.tiktok_caption.is_empty() && !te.has_focus() {
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(inner_box.min.x, inner_box.min.y + 9.0),
                                invite_text,
                                10.5,
                                CtWeight::Regular,
                                Color32::from_rgb(0x5A, 0x5A, 0x62),
                                card_bg,
                            );
                            let link_rect = Rect::from_min_size(
                                Pos2::new(inner_box.min.x, inner_box.min.y + 20.0),
                                Vec2::new(124.0, 18.0),
                            );
                            let l_resp = ui.interact(
                                link_rect,
                                egui::Id::NULL.with("ed_exp_tt_add_invite"),
                                Sense::click(),
                            );
                            if l_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(link_rect.min.x, link_rect.center().y),
                                "Add invitation link",
                                11.0,
                                CtWeight::Regular,
                                rgb(EditorPalette::BRAND_CYAN),
                                card_bg,
                            );
                            if l_resp.clicked() {
                                dialog.finish_share.tiktok_caption =
                                    format!("{invite_text} #AlurStudio");
                            }
                        }
                        ui.add_space(12.0);

                        // 3d. Visibility (`TikTokVideoSharePrepareView.qml:815-887`).
                        let (vis_lbl, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(vis_lbl.min.x, vis_lbl.center().y),
                            "Visibility",
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        ui.add_space(4.0);
                        let (vis_clicked, vis_rect) = paint_full_width_combo_box(
                            ui,
                            avail_w,
                            dialog.finish_share.tiktok_visibility.label(),
                            dialog.open_combo == Some(ExportOpenCombo::TikTokVisibility),
                            "ed_exp_tt_visibility",
                            cleartype_text,
                        );
                        if vis_clicked {
                            dialog.open_combo =
                                toggle_combo(dialog.open_combo, ExportOpenCombo::TikTokVisibility);
                        }
                        if dialog.open_combo == Some(ExportOpenCombo::TikTokVisibility) {
                            out.combo_anchor = Some((ExportOpenCombo::TikTokVisibility, vis_rect));
                        }
                        ui.add_space(12.0);

                        // 3e. Allow (`Comment`, `Duet`, `Stitch`, `TikTokVideoSharePrepareView.qml:890-935`).
                        let (allow_lbl, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(allow_lbl.min.x, allow_lbl.center().y),
                            "Allow",
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        ui.add_space(4.0);
                        let (allow_row, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 22.0), Sense::hover());
                        let mut ax = allow_row.min.x;
                        let cy = allow_row.center().y;
                        for (seed, title, flag) in [
                            (
                                "ed_exp_tt_comment",
                                "Comment",
                                &mut dialog.finish_share.tiktok_allow_comment,
                            ),
                            (
                                "ed_exp_tt_duet",
                                "Duet",
                                &mut dialog.finish_share.tiktok_allow_duet,
                            ),
                            (
                                "ed_exp_tt_stitch",
                                "Stitch",
                                &mut dialog.finish_share.tiktok_allow_stitch,
                            ),
                        ] {
                            let tw = cleartype_text.measure_width(
                                ui,
                                title,
                                11.5,
                                CtWeight::Regular,
                                label_c,
                                modal_bg,
                            );
                            let item_rect = Rect::from_min_size(
                                Pos2::new(ax, allow_row.min.y),
                                Vec2::new(15.0 + 6.0 + tw + 4.0, 22.0),
                            );
                            let resp =
                                ui.interact(item_rect, egui::Id::NULL.with(seed), Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let cb = Rect::from_min_size(
                                Pos2::new(ax, (cy - 7.5).round()),
                                Vec2::splat(15.0),
                            );
                            paint_checkbox_box(ui.painter(), cb, *flag, true);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(cb.max.x + 6.0, cy),
                                title,
                                11.5,
                                CtWeight::Regular,
                                label_c,
                                modal_bg,
                            );
                            if resp.clicked() {
                                *flag = !*flag;
                            }
                            ax = item_rect.max.x + 14.0;
                        }
                        ui.add_space(10.0);

                        // 3f. Divider + `Check copyright? (?)` (`ExportPageTTMusicDetectEntry.qml`).
                        let (div_r, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(div_r, CornerRadius::ZERO, divider_c);
                        ui.add_space(10.0);

                        out.copyright_action = copyright_ui::paint_copyright_check_section(
                            ui,
                            avail_w,
                            "ed_exp_finish_copy",
                            &mut dialog.copyright_check,
                            label_c,
                            modal_bg,
                            true,
                            cleartype_text,
                            &mut out.tooltip,
                        );
                        ui.add_space(8.0);
                    }
                    ExportSharePlatform::YouTube => {
                        paint_account_signin_row(
                            ui,
                            avail_w,
                            "ed_exp_yt_signin",
                            modal_bg,
                            cleartype_text,
                            &mut out.toast,
                        );
                        ui.add_space(12.0);

                        let yt_title_len = dialog.finish_share.youtube_title.chars().count();
                        let (thdr, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(thdr.min.x, thdr.center().y),
                            &format!("Title ({yt_title_len}/100)"),
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        ui.add_space(4.0);
                        let (tbox, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 28.0), Sense::hover());
                        ui.painter()
                            .rect_filled(tbox, CornerRadius::same(6), card_bg);
                        let t_resp = ui
                            .scope_builder(
                                egui::UiBuilder::new().max_rect(tbox.shrink2(Vec2::new(8.0, 4.0))),
                                |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut dialog.finish_share.youtube_title,
                                        )
                                        .id(egui::Id::NULL.with("ed_exp_yt_title"))
                                        .frame(egui::Frame::NONE)
                                        .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEC))
                                        .font(FontId::new(11.5, FontFamily::Proportional)),
                                    )
                                },
                            )
                            .inner;
                        if t_resp.changed()
                            && dialog.finish_share.youtube_title.chars().count() > 100
                        {
                            dialog.finish_share.youtube_title = dialog
                                .finish_share
                                .youtube_title
                                .chars()
                                .take(100)
                                .collect();
                        }
                        ui.add_space(12.0);

                        let yt_desc_len = dialog.finish_share.youtube_description.chars().count();
                        let (dhdr, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(dhdr.min.x, dhdr.center().y),
                            &format!("Description ({yt_desc_len}/5000)"),
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        ui.add_space(4.0);
                        let (dbox, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 72.0), Sense::hover());
                        ui.painter()
                            .rect_filled(dbox, CornerRadius::same(6), card_bg);
                        let d_in = dbox.shrink2(Vec2::new(8.0, 6.0));
                        let _ = ui.scope_builder(egui::UiBuilder::new().max_rect(d_in), |ui| {
                            ui.add(
                                egui::TextEdit::multiline(
                                    &mut dialog.finish_share.youtube_description,
                                )
                                .id(egui::Id::NULL.with("ed_exp_yt_desc"))
                                .frame(egui::Frame::NONE)
                                .desired_width(d_in.width())
                                .desired_rows(3)
                                .hint_text("Describe your video...")
                                .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEC))
                                .font(FontId::new(11.0, FontFamily::Proportional)),
                            )
                        });
                        ui.add_space(12.0);

                        let (vlbl, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, 18.0), Sense::hover());
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(vlbl.min.x, vlbl.center().y),
                            "Visibility",
                            11.5,
                            CtWeight::Regular,
                            label_c,
                            modal_bg,
                        );
                        ui.add_space(4.0);
                        let (v_clicked, v_rect) = paint_full_width_combo_box(
                            ui,
                            avail_w,
                            dialog.finish_share.youtube_visibility.label(),
                            dialog.open_combo == Some(ExportOpenCombo::YouTubeVisibility),
                            "ed_exp_yt_visibility",
                            cleartype_text,
                        );
                        if v_clicked {
                            dialog.open_combo =
                                toggle_combo(dialog.open_combo, ExportOpenCombo::YouTubeVisibility);
                        }
                        if dialog.open_combo == Some(ExportOpenCombo::YouTubeVisibility) {
                            out.combo_anchor = Some((ExportOpenCombo::YouTubeVisibility, v_rect));
                        }
                    }
                }
                ui.add_space(8.0);
            });
    });

    out
}

fn paint_account_signin_row(
    ui: &mut egui::Ui,
    avail_w: f32,
    id_seed: &str,
    modal_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    toast: &mut Option<String>,
) {
    let (acc_row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 38.0), Sense::hover());
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(acc_row.min.x, acc_row.min.y + 8.0),
        "Account",
        11.5,
        CtWeight::Regular,
        Color32::from_rgb(0xE0, 0xE0, 0xE6),
        modal_bg,
    );
    let sign_rect = Rect::from_min_size(
        Pos2::new(acc_row.min.x, acc_row.min.y + 20.0),
        Vec2::new(56.0, 18.0),
    );
    let resp = ui.interact(sign_rect, egui::Id::NULL.with(id_seed), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(sign_rect.min.x, sign_rect.center().y),
        "Sign in",
        11.5,
        CtWeight::SemiBold,
        rgb(EditorPalette::BRAND_CYAN),
        modal_bg,
    );
    if resp.clicked() {
        *toast = Some("Sign in to share directly from AlurStudio".to_owned());
    }
}

fn paint_full_width_combo_box(
    ui: &mut egui::Ui,
    avail_w: f32,
    value: &str,
    open: bool,
    id_seed: &str,
    cleartype_text: &mut ClearTypeTextCache,
) -> (bool, Rect) {
    let (box_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, 26.0), Sense::hover());
    let resp = ui.interact(box_rect, egui::Id::NULL.with(id_seed), Sense::click());
    let fbg = if resp.hovered() || open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x3D, 0x3C, 0x41)
    } else {
        Color32::from_rgb(0x34, 0x33, 0x37)
    };
    ui.painter()
        .rect_filled(box_rect, CornerRadius::same(4), fbg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(box_rect.min.x + 8.0, box_rect.center().y),
        value,
        11.5,
        CtWeight::SemiBold,
        Color32::from_rgb(0xEC, 0xEC, 0xF0),
        fbg,
    );
    paint_chevron_small(
        ui.painter(),
        Pos2::new(box_rect.max.x - 10.0, box_rect.center().y),
        open,
        Color32::from_rgb(0xBC, 0xBC, 0xC2),
    );
    (resp.clicked(), box_rect)
}

fn paint_tiktok_note_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.7, col);
    painter.line_segment([Pos2::new(c.x + 1.0, c.y - 6.0), Pos2::new(c.x + 1.0, c.y + 3.5)], st);
    painter.line_segment([Pos2::new(c.x + 1.0, c.y - 5.5), Pos2::new(c.x + 5.0, c.y - 3.2)], st);
    painter.circle_stroke(Pos2::new(c.x - 1.8, c.y + 3.2), 2.7, st);
}

fn paint_youtube_play_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let pill = Rect::from_center_size(c, Vec2::new(15.0, 10.5));
    painter.rect_filled(pill, CornerRadius::same(3), col);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x - 2.0, c.y - 2.6),
            Pos2::new(c.x + 3.0, c.y),
            Pos2::new(c.x - 2.0, c.y + 2.6),
        ],
        Color32::from_rgb(0x26, 0x26, 0x26),
        Stroke::NONE,
    ));
}

fn paint_external_arrow_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.3, col);
    painter.line_segment([Pos2::new(c.x - 3.5, c.y + 3.5), Pos2::new(c.x + 3.5, c.y - 3.5)], st);
    painter.line_segment([Pos2::new(c.x - 1.0, c.y - 3.5), Pos2::new(c.x + 3.5, c.y - 3.5)], st);
    painter.line_segment([Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x + 3.5, c.y + 1.0)], st);
}

/// Actions emitted by `ExportFinishBottom.qml` (`Open folder`, `Share`, `Retry`, `Close`).
pub(super) enum FinishFooterAction {
    None,
    OpenFolder,
    Share,
    Retry,
    Close,
}

/// Renders CapCut 10.0 `ExportFinishBottom.qml` (`res_a068005.qml`, `f_019..f_044`):
/// Left `[📁 Open folder]` + `[!]` info icon; Right `[Share]` (cyan) + `[Close]` (dark gray).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_export_finish_footer(
    ui: &mut egui::Ui,
    rect: Rect,
    foot_cy: f32,
    has_error: bool,
    video_exported: bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    pending_tooltip: &mut Option<(Pos2, &'static str)>,
) -> FinishFooterAction {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    // Left: `[📁 Open folder]` button + `[!]` icon (`f_019..f_044`).
    let open_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 16.0, (foot_cy - 14.0).round()),
        Vec2::new(98.0, 28.0),
    );
    let open_resp = ui.interact(
        open_rect,
        egui::Id::NULL.with("ed_export_open_folder"),
        Sense::click(),
    );
    let open_bg = if open_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x2A, 0x2A, 0x2E)
    } else if open_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x38, 0x38, 0x3C)
    } else {
        Color32::from_rgb(0x2E, 0x2E, 0x32)
    };
    ui.painter()
        .rect_filled(open_rect, CornerRadius::same(4), open_bg);
    ui.painter().rect_stroke(
        open_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, Color32::from_rgb(0x4A, 0x4A, 0x4E)),
        StrokeKind::Inside,
    );
    ui.painter().image(
        editor_icons.export_edit_path.id(),
        Rect::from_center_size(
            Pos2::new(open_rect.min.x + 15.0, open_rect.center().y),
            Vec2::splat(14.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(open_rect.min.x + 26.0, open_rect.center().y),
        "Open folder",
        11.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xEA, 0xEA, 0xEE),
        open_bg,
    );

    let bang_rect = Rect::from_min_size(
        Pos2::new(open_rect.max.x + 10.0, (foot_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    let bresp = ui.interact(
        bang_rect.expand(3.0),
        egui::Id::NULL.with("ed_exp_finish_info_bang"),
        Sense::hover(),
    );
    ui.painter().image(
        editor_icons.export_info_bang.id(),
        bang_rect,
        uv,
        Color32::WHITE,
    );
    if bresp.hovered() {
        *pending_tooltip = Some((
            Pos2::new(bang_rect.center().x, bang_rect.min.y - 22.0),
            "Video is saved locally. Open folder to view the exported file.",
        ));
    }

    // Right: `[Share]` (or `[Retry]` on error) + `[Close]`.
    let close_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - 14.0).round()),
        Vec2::new(72.0, 28.0),
    );
    let primary_rect = Rect::from_min_size(
        Pos2::new(close_rect.min.x - 8.0 - 72.0, (foot_cy - 14.0).round()),
        Vec2::new(72.0, 28.0),
    );

    let mut action = FinishFooterAction::None;
    if has_error || video_exported {
        let primary_label = if has_error { "Retry" } else { "Share" };
        let p_resp = ui.interact(
            primary_rect,
            egui::Id::NULL.with("ed_export_finish_primary"),
            Sense::click(),
        );
        let p_bg = if p_resp.is_pointer_button_down_on() {
            rgb(EditorPalette::BRAND_CYAN_PRESSED)
        } else if p_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            rgb(EditorPalette::BRAND_CYAN_HOVER)
        } else {
            rgb(EditorPalette::BRAND_CYAN)
        };
        ui.painter()
            .rect_filled(primary_rect, CornerRadius::same(4), p_bg);
        cleartype_text.paint_center_w(
            ui,
            primary_rect.center(),
            primary_label,
            11.5,
            CtWeight::SemiBold,
            Color32::WHITE,
            p_bg,
        );
        if p_resp.clicked() {
            action = if has_error {
                FinishFooterAction::Retry
            } else {
                FinishFooterAction::Share
            };
        }
    }

    let close_resp = ui.interact(
        close_rect,
        egui::Id::NULL.with("ed_export_finish_ok"),
        Sense::click(),
    );
    let close_bg = if close_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x42, 0x42, 0x45)
    } else if close_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x5E, 0x5E, 0x62)
    } else {
        Color32::from_rgb(0x4F, 0x4F, 0x52)
    };
    ui.painter()
        .rect_filled(close_rect, CornerRadius::same(4), close_bg);
    cleartype_text.paint_center_w(
        ui,
        close_rect.center(),
        "Close",
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        close_bg,
    );

    if open_resp.clicked() {
        FinishFooterAction::OpenFolder
    } else if close_resp.clicked() {
        FinishFooterAction::Close
    } else {
        action
    }
}

pub(super) fn open_external_url(url: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        hidden_command("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
        false
    }
}
