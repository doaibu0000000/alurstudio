//! CapCut Desktop 10.0 `Select a cover` modal (`CoverSelectorView.qml` / `cover_a15be66_root.qml`
//! + `CoverSelectorViewModel`).
//!
//! Opened from the Export modal's top-left `[✎ Edit cover]` pill (`ExportCoverPreview.qml`).
//! Supports:
//! - **Select from video**: real 14-tile horizontal video filmstrip (`676×46`, `r=4`) with CapCut's
//!   `header_normal.svg` (`14×14`) playhead handle, `2px` white cursor line, hover preview line,
//!   real-time click/drag scrubbing, and `←`/`→` frame stepping.
//! - **Local**: CapCut's `330×220` dashed image dropzone + native Windows Vista+ COM `IFileOpenDialog`
//!   image picker (`Select a cover image`) + bottom `From` path bar with folder button.
//! - **Footer**: `Create new cover` (`144×22`), `Edit cover` (`72×22` `#00C1CD`), `Cancel` (`72×22` `#4F4F4F`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use capcut_core::editor::{EditorPalette, MediaAssetKind};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use media::hidden_command;
use ::timeline::{CoverCropRect, EditorWorkspaceState};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

/// CapCut 10.0 `CoverSelectorView.qml` exact layout metrics (`cover_a15be66_root.qml` + pixel audit).
pub const COVER_MODAL_WIDTH: f32 = 724.0;
pub const COVER_TITLE_BAR_HEIGHT: f32 = 36.0;
pub const COVER_BODY_HEIGHT: f32 = 620.0;
pub const COVER_MODAL_HEIGHT: f32 = COVER_TITLE_BAR_HEIGHT + COVER_BODY_HEIGHT;
pub const COVER_UPPER_TOP_MARGIN: f32 = 24.0;
pub const COVER_UPPER_HEIGHT: f32 = 414.0;
pub const COVER_TAB_TOP_MARGIN: f32 = 16.0;
pub const COVER_TAB_HEIGHT: f32 = 24.0;
pub const COVER_STRIP_HEADER_HEIGHT: f32 = 16.0;
pub const COVER_STRIP_HEIGHT: f32 = 46.0;
pub const COVER_STRIP_H_MARGIN: f32 = 24.0;
pub const COVER_FOOTER_HEIGHT: f32 = 54.0;
pub const COVER_FILMSTRIP_TILES: usize = 14;

/// Active tab inside CapCut's `Select a cover` modal (`Select from video` | `Local`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverSourceTab {
    SelectFromVideo,
    Local,
}

/// Outcome returned by `show_cover_selector_dialog` when the user commits a cover.
#[derive(Debug, Clone)]
pub enum CoverSelectionResult {
    /// Selected a timestamp frame from the project timeline (`Edit cover`).
    VideoFrame {
        time_secs: f64,
        preview_image: Option<egui::ColorImage>,
    },
    /// Selected a local image file with CapCut's locked-aspect `VEBoxFrame` crop rect.
    LocalImage {
        path: Option<String>,
        crop: CoverCropRect,
        image: egui::ColorImage,
    },
    /// Clicked `"Create new cover"` (`make_cover_without_photo`) to enter Cover Designer on a blank canvas.
    BlankCanvas {
        image: egui::ColorImage,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalCropDragKind {
    Move,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LocalCropDragState {
    pub kind: LocalCropDragKind,
    pub start_pos: Pos2,
    pub start_crop: CoverCropRect,
}

/// Persistent state for CapCut 10.0's `Select a cover` modal.
pub struct CoverSelectorState {
    pub open: bool,
    pub tab: CoverSourceTab,
    pub selected_time_secs: f64,
    pub hovered_time_secs: Option<f64>,
    pub dragging_cursor: bool,
    pub duration_secs: f64,
    pub project_fps: f64,
    pub aspect_ratio: f32,
    pub recommended_ratio_label: String,
    pub local_image_path: Option<String>,
    pub local_crop: CoverCropRect,
    local_crop_drag: Option<LocalCropDragState>,
    pub video_preview_image: Option<egui::ColorImage>,
    pub video_preview_tex: Option<egui::TextureHandle>,
    pub local_preview_image: Option<egui::ColorImage>,
    pub local_preview_tex: Option<egui::TextureHandle>,
    pub filmstrip_tex: Option<egui::TextureHandle>,
    last_decoded_secs: Option<f64>,
    decode_in_flight: bool,
    pending_decode_secs: Option<f64>,
    preview_rx: Option<mpsc::Receiver<(f64, egui::ColorImage)>>,
    filmstrip_rx: Option<mpsc::Receiver<egui::ColorImage>>,
    local_picker_rx: Option<mpsc::Receiver<String>>,
    local_load_rx: Option<mpsc::Receiver<(String, egui::ColorImage)>>,
}

impl Default for CoverSelectorState {
    fn default() -> Self {
        Self {
            open: false,
            tab: CoverSourceTab::SelectFromVideo,
            selected_time_secs: 0.0,
            hovered_time_secs: None,
            dragging_cursor: false,
            duration_secs: 0.0,
            project_fps: 30.0,
            aspect_ratio: 16.0 / 9.0,
            recommended_ratio_label: "16:9".to_owned(),
            local_image_path: None,
            local_crop: CoverCropRect::full(),
            local_crop_drag: None,
            video_preview_image: None,
            video_preview_tex: None,
            local_preview_image: None,
            local_preview_tex: None,
            filmstrip_tex: None,
            last_decoded_secs: None,
            decode_in_flight: false,
            pending_decode_secs: None,
            preview_rx: None,
            filmstrip_rx: None,
            local_picker_rx: None,
            local_load_rx: None,
        }
    }
}

impl CoverSelectorState {
    /// Opens CapCut's `Select a cover` modal initialized to the active timeline cover timestamp.
    pub fn open_for_timeline(
        &mut self,
        state: &EditorWorkspaceState,
        initial_time_secs: f64,
        aspect_ratio: f32,
        project_fps: f64,
        existing_local_path: Option<&str>,
        ctx: Option<&egui::Context>,
    ) {
        let dur = state.timeline_duration_secs().max(0.0);
        self.open = true;
        self.tab = if existing_local_path.is_some() {
            CoverSourceTab::Local
        } else {
            CoverSourceTab::SelectFromVideo
        };
        self.duration_secs = dur;
        self.project_fps = if project_fps.is_finite() && project_fps > 1.0 {
            project_fps
        } else {
            30.0
        };
        self.aspect_ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.05 {
            aspect_ratio
        } else {
            16.0 / 9.0
        };
        self.recommended_ratio_label = format_recommended_ratio(self.aspect_ratio);
        self.selected_time_secs = if dur > 0.0 {
            initial_time_secs.clamp(0.0, dur)
        } else {
            0.0
        };
        self.hovered_time_secs = None;
        self.dragging_cursor = false;
        self.local_crop_drag = None;
        self.last_decoded_secs = None;
        self.decode_in_flight = false;
        self.pending_decode_secs = None;
        self.preview_rx = None;
        self.filmstrip_rx = None;
        self.filmstrip_tex = None;
        self.video_preview_image = None;
        self.video_preview_tex = None;
        self.local_picker_rx = None;
        self.local_load_rx = None;

        if let Some(lp) = existing_local_path {
            if self.local_image_path.as_deref() != Some(lp) {
                self.local_image_path = Some(lp.to_owned());
                self.local_preview_image = None;
                self.local_preview_tex = None;
                if let Some(c) = ctx {
                    self.spawn_local_image_load(lp.to_owned(), c.clone());
                }
            }
        }

        if let Some(c) = ctx {
            self.request_video_frame(state, self.selected_time_secs, c.clone());
            self.spawn_filmstrip_decode(state, c.clone());
        }
    }

    /// Closes the modal and releases background worker receivers.
    pub fn close(&mut self) {
        self.open = false;
        self.hovered_time_secs = None;
        self.dragging_cursor = false;
        self.local_crop_drag = None;
        self.decode_in_flight = false;
        self.pending_decode_secs = None;
        self.preview_rx = None;
        self.filmstrip_rx = None;
        self.local_picker_rx = None;
        self.local_load_rx = None;
    }

    /// Normalized `[0.0, 1.0]` playhead position along the cover filmstrip.
    #[must_use]
    pub fn cursor_progress(&self) -> f32 {
        if self.duration_secs <= 1e-4 {
            0.0
        } else {
            (self.selected_time_secs / self.duration_secs).clamp(0.0, 1.0) as f32
        }
    }

    /// Steps the selected cover timestamp by `delta_frames` (`-1` or `+1`), matching
    /// `VEShortcut.prevFrame` / `VEShortcut.nextFrame` in `CoverSelectorView.qml:524-543`.
    pub fn step_frame(&mut self, delta_frames: i32) {
        if self.duration_secs <= 0.0 {
            return;
        }
        let step = 1.0 / self.project_fps.max(1.0);
        self.selected_time_secs =
            (self.selected_time_secs + f64::from(delta_frames) * step).clamp(0.0, self.duration_secs);
    }

    fn request_video_frame(
        &mut self,
        state: &EditorWorkspaceState,
        secs: f64,
        ctx: egui::Context,
    ) {
        let clamped = if self.duration_secs > 0.0 {
            secs.clamp(0.0, self.duration_secs)
        } else {
            0.0
        };
        if let Some(last) = self.last_decoded_secs {
            if (last - clamped).abs() < 0.02 {
                return;
            }
        }
        if self.decode_in_flight {
            self.pending_decode_secs = Some(clamped);
            return;
        }
        let Some((path, src_t, kind)) = resolve_visual_clip_at(state, clamped) else {
            return;
        };
        self.decode_in_flight = true;
        self.pending_decode_secs = None;
        let (tx, rx) = mpsc::channel();
        self.preview_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(img) = decode_single_frame_png(&path, src_t, kind, 720) {
                let _ = tx.send((clamped, img));
                ctx.request_repaint();
            }
        });
    }

    fn spawn_filmstrip_decode(&mut self, state: &EditorWorkspaceState, ctx: egui::Context) {
        let dur = state.timeline_duration_secs();
        if dur <= 1e-4 {
            return;
        }
        // Snapshot per-tile `(path, src_t, kind)` samples across all `COVER_FILMSTRIP_TILES` slots.
        let mut samples = Vec::with_capacity(COVER_FILMSTRIP_TILES);
        for i in 0..COVER_FILMSTRIP_TILES {
            let frac = (i as f64 + 0.5) / (COVER_FILMSTRIP_TILES as f64);
            let t = (frac * dur).clamp(0.0, (dur - 0.01).max(0.0));
            samples.push(resolve_visual_clip_at(state, t));
        }
        if samples.iter().all(Option::is_none) {
            return;
        }

        // Fast-path check: all 14 samples come from one contiguous video segment.
        let single_video = samples.first().and_then(|s| s.as_ref()).and_then(|(p0, t0, k0)| {
            if *k0 != MediaAssetKind::Video {
                return None;
            }
            let all_same = samples.iter().all(|s| {
                matches!(s, Some((p, _, k)) if p == p0 && *k == MediaAssetKind::Video)
            });
            if all_same {
                let t_end = samples.last().and_then(|s| s.as_ref()).map(|(_, t, _)| *t).unwrap_or(*t0);
                let span = (t_end - *t0).max(0.1);
                // Fast single-pass FFmpeg tile filter when span <= 90s; otherwise direct sparse seeks.
                if span <= 90.0 {
                    Some((p0.clone(), (*t0 - span / (2.0 * COVER_FILMSTRIP_TILES as f64)).max(0.0), span))
                } else {
                    None
                }
            } else {
                None
            }
        });

        let (tx, rx) = mpsc::channel();
        self.filmstrip_rx = Some(rx);
        std::thread::spawn(move || {
            let tile_w = 96_usize;
            let tile_h = 92_usize;
            if let Some((path, start_t, span)) = single_video {
                if let Some(sheet) =
                    decode_fast_filmstrip_sheet(&path, start_t, span, COVER_FILMSTRIP_TILES, tile_w, tile_h)
                {
                    let _ = tx.send(sheet);
                    ctx.request_repaint();
                    return;
                }
            }
            if let Some(sheet) = decode_sparse_filmstrip_sheet(&samples, tile_w, tile_h) {
                let _ = tx.send(sheet);
                ctx.request_repaint();
            }
        });
    }

    fn open_local_image_picker(&mut self, ctx: egui::Context) {
        if self.local_picker_rx.is_some() {
            return;
        }
        let initial_dir = self
            .local_image_path
            .as_deref()
            .and_then(|p| Path::new(p).parent())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                std::env::var("USERPROFILE")
                    .map(|p| PathBuf::from(p).join("Pictures").to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
        let (tx, rx) = mpsc::channel();
        self.local_picker_rx = Some(rx);
        #[cfg(target_os = "windows")]
        let owner_hwnd = current_active_hwnd_win32();
        std::thread::spawn(move || {
            #[cfg(target_os = "windows")]
            let picked = pick_cover_image_vista_win32(owner_hwnd, &initial_dir);
            #[cfg(not(target_os = "windows"))]
            let picked: Option<String> = {
                let _ = initial_dir;
                None
            };
            if let Some(p) = picked {
                let _ = tx.send(p);
                ctx.request_repaint();
            }
        });
    }

    fn spawn_local_image_load(&mut self, path: String, ctx: egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.local_load_rx = Some(rx);
        std::thread::spawn(move || {
            let p = PathBuf::from(&path);
            if let Some(img) = decode_single_frame_png(&p, 0.0, MediaAssetKind::Photo, 1080) {
                let _ = tx.send((path, img));
                ctx.request_repaint();
            }
        });
    }

    fn poll_async(&mut self, state: &EditorWorkspaceState, ctx: &egui::Context) {
        if let Some(ref rx) = self.preview_rx {
            match rx.try_recv() {
                Ok((t, img)) => {
                    self.last_decoded_secs = Some(t);
                    self.video_preview_tex = Some(ctx.load_texture(
                        "ed_cover_sel_video_preview",
                        img.clone(),
                        egui::TextureOptions::LINEAR,
                    ));
                    self.video_preview_image = Some(img);
                    self.decode_in_flight = false;
                    self.preview_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.decode_in_flight = false;
                    self.preview_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if !self.decode_in_flight {
            if let Some(pending) = self.pending_decode_secs.take() {
                self.request_video_frame(state, pending, ctx.clone());
            }
        }

        if let Some(ref rx) = self.filmstrip_rx {
            match rx.try_recv() {
                Ok(sheet) => {
                    self.filmstrip_tex = Some(ctx.load_texture(
                        "ed_cover_sel_filmstrip",
                        sheet,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.filmstrip_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.filmstrip_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        if let Some(ref rx) = self.local_picker_rx {
            match rx.try_recv() {
                Ok(picked) => {
                    self.local_picker_rx = None;
                    if !picked.trim().is_empty() {
                        let norm = picked.replace('\\', "/");
                        self.local_image_path = Some(norm.clone());
                        self.spawn_local_image_load(norm, ctx.clone());
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.local_picker_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        if let Some(ref rx) = self.local_load_rx {
            match rx.try_recv() {
                Ok((path, img)) => {
                    self.local_image_path = Some(path);
                    let [iw, ih] = img.resolution();
                    self.local_crop = CoverCropRect::fit_aspect_in_source(
                        iw.max(1) as f32,
                        ih.max(1) as f32,
                        self.aspect_ratio,
                    );
                    self.local_crop_drag = None;
                    self.local_preview_tex = Some(ctx.load_texture(
                        "ed_cover_sel_local_preview",
                        img.clone(),
                        egui::TextureOptions::LINEAR,
                    ));
                    self.local_preview_image = Some(img);
                    self.local_load_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.local_load_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}

/// Renders CapCut 10.0's `Select a cover` modal above the Export modal.
/// Returns `Some(CoverSelectionResult)` when the user clicks `Edit cover` to commit.
#[allow(clippy::too_many_arguments)]
pub fn show_cover_selector_dialog(
    ui: &egui::Ui,
    parent_rect: Rect,
    state: &EditorWorkspaceState,
    selector: &mut CoverSelectorState,
    fallback_video_tex: Option<&egui::TextureHandle>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<CoverSelectionResult> {
    if !selector.open {
        return None;
    }

    selector.poll_async(state, ui.ctx());

    // Handle OS file drag-and-drop onto the `Local` tab.
    if selector.tab == CoverSourceTab::Local {
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if let Some(img_path) = dropped.into_iter().find(|p| is_supported_cover_image(p)) {
            let norm = img_path.to_string_lossy().replace('\\', "/");
            selector.local_image_path = Some(norm.clone());
            selector.spawn_local_image_load(norm, ui.ctx().clone());
        }
    }

    // Keyboard shortcuts matching `CoverSelectorView.qml:524-543` (`prevFrame`, `nextFrame`, `Escape`).
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        selector.close();
        return None;
    }
    if selector.tab == CoverSourceTab::SelectFromVideo {
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            selector.step_frame(-1);
            selector.request_video_frame(state, selector.selected_time_secs, ui.ctx().clone());
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            selector.step_frame(1);
            selector.request_video_frame(state, selector.selected_time_secs, ui.ctx().clone());
        }
    }

    // Dimmed backdrop covering the editor/export below.
    egui::Area::new(egui::Id::NULL.with("ed_cover_sel_backdrop"))
        .order(egui::Order::Tooltip)
        .fixed_pos(parent_rect.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (bg_r, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(
                bg_r,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = COVER_MODAL_WIDTH.min((parent_rect.width() - 24.0).max(520.0));
    let modal_h = COVER_MODAL_HEIGHT.min((parent_rect.height() - 20.0).max(460.0));
    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );

    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let divider_c = Color32::from_rgb(0x37, 0x37, 0x37);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut committed: Option<CoverSelectionResult> = None;
    let mut close_now = false;

    egui::Area::new(egui::Id::NULL.with("ed_cover_sel_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 14],
                blur: 36,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 195),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x35, 0x35, 0x35)),
                StrokeKind::Inside,
            );

            // 1. Title bar (`36px`, left-aligned `"Select a cover"`, NO `×` close button).
            let title_rect = Rect::from_min_size(rect.min, Vec2::new(modal_w, COVER_TITLE_BAR_HEIGHT));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, title_rect.center().y.round()),
                "Select a cover",
                12.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                modal_bg,
            );
            ui.painter().hline(
                rect.min.x..=rect.max.x,
                title_rect.max.y,
                Stroke::new(1.0, divider_c),
            );

            // Dynamic scale for compact screens while keeping exact 724×656 proportions on desktop.
            let footer_top = rect.max.y - COVER_FOOTER_HEIGHT;
            let body_top = title_rect.max.y;
            let non_upper_h =
                COVER_UPPER_TOP_MARGIN + COVER_TAB_TOP_MARGIN + COVER_TAB_HEIGHT + COVER_STRIP_HEADER_HEIGHT + COVER_STRIP_HEIGHT + 24.0;
            let upper_h = (footer_top - body_top - non_upper_h)
                .clamp(220.0, COVER_UPPER_HEIGHT);

            // 2. Upper preview area (`upperItem`, `topMargin: 24`, `height: 414`).
            let upper_rect = Rect::from_min_size(
                Pos2::new(rect.min.x, body_top + COVER_UPPER_TOP_MARGIN),
                Vec2::new(modal_w, upper_h),
            );
            let preview_bounds = upper_rect.shrink(8.0);

            match selector.tab {
                CoverSourceTab::SelectFromVideo => {
                    let active_tex = selector.video_preview_tex.as_ref().or(fallback_video_tex);
                    let ar = active_tex
                        .map(|t| {
                            let s = t.resolution_vec2();
                            if s.y > 0.0 { s.x / s.y } else { selector.aspect_ratio }
                        })
                        .unwrap_or(selector.aspect_ratio);
                    let fit = fit_centered(preview_bounds, ar);
                    if let Some(tex) = active_tex {
                        // Sharp rectangular preview matching `PlayerPreviewControl` in `media_1797217500460_d6a0181e.jpg`.
                        ui.painter().image(tex.id(), fit, uv, Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(fit, CornerRadius::ZERO, Color32::from_rgb(0x16, 0x16, 0x18));
                        cleartype_text.paint_center_w(
                            ui,
                            fit.center(),
                            "Loading frame...",
                            11.5,
                            CtWeight::Regular,
                            Color32::from_rgb(0x88, 0x88, 0x90),
                            Color32::from_rgb(0x16, 0x16, 0x18),
                        );
                    }
                }
                CoverSourceTab::Local => {
                    if let Some(ref tex) = selector.local_preview_tex {
                        let s = tex.resolution_vec2();
                        let ar = if s.y > 0.0 { s.x / s.y } else { selector.aspect_ratio };
                        let fit = fit_centered(preview_bounds, ar);
                        ui.painter().image(tex.id(), fit, uv, Color32::WHITE);
                        // Exact CapCut `CoverSelectorView.qml:160-235` (`VEBoxFrame` + 4 `Alpha60B_Black_06` masks).
                        paint_and_interact_locked_crop_box(
                            ui,
                            fit,
                            selector.aspect_ratio,
                            &mut selector.local_crop,
                            &mut selector.local_crop_drag,
                            "ed_cover_sel_local_crop",
                        );
                    } else {
                        // CapCut `CoverSelectorView.qml:250-313` (`importArea`: `330×220`, `r=16`, dashed border).
                        let drop_rect = Rect::from_center_size(
                            upper_rect.center(),
                            Vec2::new(330.0_f32.min(modal_w - 64.0), 220.0_f32.min(upper_h - 16.0)),
                        );
                        let drop_resp = ui.interact(
                            drop_rect,
                            egui::Id::NULL.with("ed_cover_local_dropzone"),
                            Sense::click(),
                        );
                        let is_hover = drop_resp.hovered();
                        if is_hover {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let drop_bg = if is_hover {
                            Color32::from_rgb(0x32, 0x32, 0x35)
                        } else {
                            Color32::from_rgb(0x2B, 0x2B, 0x2D)
                        };
                        ui.painter().rect_filled(drop_rect, CornerRadius::same(16), drop_bg);
                        paint_dashed_rounded_border(
                            ui.painter(),
                            drop_rect,
                            16.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                        );

                        let plus_c = drop_rect.center();
                        ui.painter()
                            .circle_filled(plus_c, 15.0, rgb(EditorPalette::BRAND_CYAN));
                        ui.painter().line_segment(
                            [Pos2::new(plus_c.x - 6.0, plus_c.y), Pos2::new(plus_c.x + 6.0, plus_c.y)],
                            Stroke::new(1.8, Color32::WHITE),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(plus_c.x, plus_c.y - 6.0), Pos2::new(plus_c.x, plus_c.y + 6.0)],
                            Stroke::new(1.8, Color32::WHITE),
                        );
                        cleartype_text.paint_center_w(
                            ui,
                            Pos2::new(plus_c.x, plus_c.y + 54.0),
                            "Click or drag image to this area",
                            13.0,
                            CtWeight::Medium,
                            Color32::from_rgb(0xD4, 0xD4, 0xDA),
                            drop_bg,
                        );
                        let ratio_hint = format!("(recommended ratio {})", selector.recommended_ratio_label);
                        cleartype_text.paint_center_w(
                            ui,
                            Pos2::new(plus_c.x, plus_c.y + 78.0),
                            &ratio_hint,
                            11.5,
                            CtWeight::Regular,
                            Color32::from_rgb(0x82, 0x82, 0x8A),
                            drop_bg,
                        );
                        if drop_resp.clicked() {
                            selector.open_local_image_picker(ui.ctx().clone());
                        }
                    }
                }
            }

            // 3. Segmented Tab Switcher (`LVSettingTabView`: `Select from video` | `Local`).
            // Exact measurement from `media_1797217500460_d6a0181e.jpg`: `110 + 46 = 156px`, `h=24px`,
            // track `#1C1C1C`, active pill `#3B3B3B`, horizontal center offset `-28px`.
            let tab_w0 = 110.0;
            let tab_w1 = 46.0;
            let tabs_total_w = tab_w0 + tab_w1;
            let tab_y = (upper_rect.max.y + COVER_TAB_TOP_MARGIN).round();
            let tab_x = (rect.center().x - 28.0 - tabs_total_w * 0.5).round();
            let tabs_rect = Rect::from_min_size(Pos2::new(tab_x, tab_y), Vec2::new(tabs_total_w, COVER_TAB_HEIGHT));
            let tab_track_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
            let tab_active_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
            ui.painter()
                .rect_filled(tabs_rect, CornerRadius::same(4), tab_track_bg);

            let tab0_rect = Rect::from_min_size(tabs_rect.min, Vec2::new(tab_w0, COVER_TAB_HEIGHT));
            let tab1_rect = Rect::from_min_size(
                Pos2::new(tab0_rect.max.x, tabs_rect.min.y),
                Vec2::new(tab_w1, COVER_TAB_HEIGHT),
            );
            for (tab_kind, tr, label, id_tag) in [
                (CoverSourceTab::SelectFromVideo, tab0_rect, "Select from video", "ed_cover_tab_video"),
                (CoverSourceTab::Local, tab1_rect, "Local", "ed_cover_tab_local"),
            ] {
                let active = selector.tab == tab_kind;
                let resp = ui.interact(tr, egui::Id::NULL.with(id_tag), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let bg = if active { tab_active_bg } else { tab_track_bg };
                if active {
                    ui.painter().rect_filled(tr, CornerRadius::same(4), tab_active_bg);
                }
                cleartype_text.paint_center_w(
                    ui,
                    tr.center(),
                    label,
                    11.0,
                    if active { CtWeight::Medium } else { CtWeight::Regular },
                    if active {
                        Color32::from_rgb(0xEA, 0xEA, 0xEF)
                    } else if resp.hovered() {
                        Color32::from_rgb(0xD4, 0xD4, 0xDA)
                    } else {
                        Color32::from_rgb(0xA6, 0xA6, 0xAC)
                    },
                    bg,
                );
                if resp.clicked() {
                    selector.tab = tab_kind;
                    selector.hovered_time_secs = None;
                }
            }

            // 4. Lower Stack Area (`lowerStackLayout`: `left: 24`, `right: 24`, `height: 62 = 16 + 46`).
            let lower_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + COVER_STRIP_H_MARGIN, tabs_rect.max.y),
                Vec2::new(
                    modal_w - COVER_STRIP_H_MARGIN * 2.0,
                    COVER_STRIP_HEADER_HEIGHT + COVER_STRIP_HEIGHT,
                ),
            );

            match selector.tab {
                CoverSourceTab::SelectFromVideo => {
                    let strip_rect = Rect::from_min_size(
                        Pos2::new(lower_rect.min.x, lower_rect.min.y + COVER_STRIP_HEADER_HEIGHT),
                        Vec2::new(lower_rect.width(), COVER_STRIP_HEIGHT),
                    );
                    if let Some(ref strip_tex) = selector.filmstrip_tex {
                        ui.painter().add(egui::Shape::Rect(
                            egui::epaint::RectShape::filled(
                                strip_rect,
                                CornerRadius::same(4),
                                Color32::WHITE,
                            )
                            .with_texture(strip_tex.id(), uv),
                        ));
                    } else {
                        ui.painter().rect_filled(
                            strip_rect,
                            CornerRadius::same(4),
                            Color32::from_rgb(0x18, 0x18, 0x1B),
                        );
                        if let Some(fallback) = fallback_video_tex {
                            let tw = strip_rect.width() / (COVER_FILMSTRIP_TILES as f32);
                            for i in 0..COVER_FILMSTRIP_TILES {
                                let tile_r = Rect::from_min_size(
                                    Pos2::new(strip_rect.min.x + (i as f32) * tw, strip_rect.min.y),
                                    Vec2::new(tw, strip_rect.height()),
                                );
                                ui.painter().image(fallback.id(), tile_r, uv, Color32::from_white_alpha(150));
                            }
                        }
                    }

                    // Interactive area spans both the `16px` header handle strip and the `46px` filmstrip.
                    let interact_rect = lower_rect.expand2(Vec2::new(6.0, 2.0));
                    let strip_resp = ui.interact(
                        interact_rect,
                        egui::Id::NULL.with("ed_cover_filmstrip_scrub"),
                        Sense::click_and_drag(),
                    );
                    if strip_resp.hovered() || strip_resp.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }

                    let total_dur = selector.duration_secs;
                    let progress_from_x = |px: f32| -> f64 {
                        let p = ((px - strip_rect.min.x) / strip_rect.width().max(1.0)).clamp(0.0, 1.0);
                        f64::from(p) * total_dur
                    };

                    if strip_resp.is_pointer_button_down_on() || strip_resp.dragged() || strip_resp.clicked() {
                        selector.dragging_cursor = strip_resp.is_pointer_button_down_on() || strip_resp.dragged();
                        selector.hovered_time_secs = None;
                        if let Some(ptr) = strip_resp.interact_pointer_pos() {
                            let t = progress_from_x(ptr.x);
                            selector.selected_time_secs = t;
                            selector.request_video_frame(state, t, ui.ctx().clone());
                        }
                    } else {
                        if selector.dragging_cursor {
                            selector.dragging_cursor = false;
                            selector.request_video_frame(state, selector.selected_time_secs, ui.ctx().clone());
                        }
                        if strip_resp.hovered() {
                            if let Some(ptr) = ui.ctx().pointer_hover_pos() {
                                if ptr.x >= strip_rect.min.x && ptr.x <= strip_rect.max.x {
                                    let ht = progress_from_x(ptr.x);
                                    selector.hovered_time_secs = Some(ht);
                                    selector.request_video_frame(state, ht, ui.ctx().clone());
                                }
                            }
                        } else if selector.hovered_time_secs.take().is_some() {
                            // CapCut `CoverSelectorView.qml:502-505`: onExited restores committed frame.
                            selector.request_video_frame(state, selector.selected_time_secs, ui.ctx().clone());
                        }
                    }

                    // Hover cursor (`2px` `#F5A623` vertical bar matching `CoverSelectorView.qml:473-482`).
                    if let Some(ht) = selector.hovered_time_secs {
                        if !selector.dragging_cursor && selector.duration_secs > 1e-4 {
                            let hfrac = (ht / selector.duration_secs).clamp(0.0, 1.0) as f32;
                            let hx = (strip_rect.min.x + hfrac * strip_rect.width()).round();
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(hx - 1.0, strip_rect.min.y),
                                    Vec2::new(2.0, strip_rect.height()),
                                ),
                                CornerRadius::ZERO,
                                Color32::from_rgb(0xF5, 0xA6, 0x23),
                            );
                        }
                    }

                    // Active white cursor stem (`2px` `#FFFFFF`) + `14×14` `header_normal.svg` handle.
                    let cur_x = (strip_rect.min.x + selector.cursor_progress() * strip_rect.width()).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(cur_x - 1.0, strip_rect.min.y),
                            Vec2::new(2.0, strip_rect.height()),
                        ),
                        CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                    let handle_tex = if selector.dragging_cursor {
                        &editor_icons.tl_playhead_pressed
                    } else {
                        &editor_icons.tl_playhead
                    };
                    let handle_rect = Rect::from_min_size(
                        Pos2::new((cur_x - 7.0).round(), (strip_rect.min.y - 14.0).round()),
                        Vec2::splat(14.0),
                    );
                    ui.painter().image(handle_tex.id(), handle_rect, uv, Color32::WHITE);
                }
                CoverSourceTab::Local => {
                    // CapCut `CoverSelectorView.qml:546-602` (`fileSelectArea`: `From` + dark path box + `22×22` folder btn).
                    let row_h = 22.0;
                    let row_y = (lower_rect.center().y - row_h * 0.5).round();
                    let label_w = 48.0;
                    let btn_w = 22.0;
                    let gap = 8.0;
                    let path_x = lower_rect.min.x + label_w + gap;
                    let path_w = (lower_rect.width() - label_w - btn_w - gap * 2.0).max(80.0);
                    let path_rect = Rect::from_min_size(Pos2::new(path_x, row_y), Vec2::new(path_w, row_h));
                    let btn_rect = Rect::from_min_size(
                        Pos2::new(path_rect.max.x + gap, row_y),
                        Vec2::new(btn_w, row_h),
                    );

                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(lower_rect.min.x, row_y + row_h * 0.5),
                        "From",
                        11.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xE8, 0xE8, 0xEC),
                        modal_bg,
                    );
                    let field_bg = Color32::from_rgb(0x34, 0x33, 0x37);
                    ui.painter()
                        .rect_filled(path_rect, CornerRadius::same(4), field_bg);
                    let display_path = selector
                        .local_image_path
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("...");
                    let elided = elide_right_simple(
                        ui,
                        cleartype_text,
                        display_path,
                        11.0,
                        (path_w - 16.0).max(32.0),
                        Color32::from_rgb(0xE8, 0xE8, 0xEC),
                        field_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(path_rect.min.x + 8.0, path_rect.center().y),
                        &elided,
                        11.0,
                        CtWeight::Medium,
                        Color32::from_rgb(0xE8, 0xE8, 0xEC),
                        field_bg,
                    );
                    let path_resp = ui.interact(
                        path_rect,
                        egui::Id::NULL.with("ed_cover_local_path"),
                        Sense::click(),
                    );
                    let folder_resp = ui.interact(
                        btn_rect,
                        egui::Id::NULL.with("ed_cover_local_folder_btn"),
                        Sense::click(),
                    );
                    let folder_bg = if folder_resp.is_pointer_button_down_on() {
                        Color32::from_rgb(0x42, 0x42, 0x42)
                    } else if folder_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x5E, 0x5E, 0x5E)
                    } else {
                        Color32::from_rgb(0x4F, 0x4F, 0x4F)
                    };
                    if path_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter()
                        .rect_filled(btn_rect, CornerRadius::same(4), folder_bg);
                    ui.painter().image(
                        editor_icons.export_edit_path.id(),
                        Rect::from_center_size(btn_rect.center(), Vec2::splat(16.0)),
                        uv,
                        Color32::WHITE,
                    );
                    if folder_resp.clicked() || path_resp.clicked() {
                        selector.open_local_image_picker(ui.ctx().clone());
                    }
                }
            }

            // 5. Footer (`controlItem`: `h=54px`, top `1px #363636` divider).
            ui.painter().hline(
                rect.min.x..=rect.max.x,
                footer_top,
                Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x36)),
            );
            let foot_cy = (footer_top + COVER_FOOTER_HEIGHT * 0.5).round();
            let btn_h = 22.0;

            // Left button: `Create new cover` (`144×22`, `r=4`, `#4F4F4F`).
            let create_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 16.0, (foot_cy - btn_h * 0.5).round()),
                Vec2::new(144.0, btn_h),
            );
            let create_resp = ui.interact(
                create_rect,
                egui::Id::NULL.with("ed_cover_create_new_btn"),
                Sense::click(),
            );
            let create_bg = if create_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x42, 0x42, 0x42)
            } else if create_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x5E, 0x5E, 0x5E)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter()
                .rect_filled(create_rect, CornerRadius::same(4), create_bg);
            cleartype_text.paint_center_w(
                ui,
                create_rect.center(),
                "Create new cover",
                11.0,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                create_bg,
            );
            if create_resp.clicked() {
                // Exact CapCut `CoverSelectorView.qml:646-662`: advances directly to Cover Designer
                // with a fresh blank cover canvas matching the project aspect ratio.
                let blank = generate_blank_cover_canvas(selector.aspect_ratio);
                committed = Some(CoverSelectionResult::BlankCanvas { image: blank });
                close_now = true;
            }

            // Right buttons: `Edit cover` (`72×22` `#00C1CD`), `8px` gap, `Cancel` (`72×22` `#4F4F4F`).
            let cancel_rect = Rect::from_min_size(
                Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - btn_h * 0.5).round()),
                Vec2::new(72.0, btn_h),
            );
            let edit_rect = Rect::from_min_size(
                Pos2::new(cancel_rect.min.x - 8.0 - 72.0, (foot_cy - btn_h * 0.5).round()),
                Vec2::new(72.0, btn_h),
            );

            let can_confirm = match selector.tab {
                CoverSourceTab::SelectFromVideo => true,
                CoverSourceTab::Local => selector.local_preview_image.is_some(),
            };
            let edit_resp = ui.interact(
                edit_rect,
                egui::Id::NULL.with("ed_cover_confirm_edit_btn"),
                if can_confirm { Sense::click() } else { Sense::hover() },
            );
            let edit_bg = if !can_confirm {
                Color32::from_rgb(0x28, 0x54, 0x58)
            } else if edit_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if edit_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter()
                .rect_filled(edit_rect, CornerRadius::same(4), edit_bg);
            cleartype_text.paint_center_w(
                ui,
                edit_rect.center(),
                "Edit cover",
                11.0,
                CtWeight::SemiBold,
                if can_confirm {
                    Color32::from_rgb(0xFA, 0xFA, 0xFA)
                } else {
                    Color32::from_rgb(0x90, 0xA8, 0xAA)
                },
                edit_bg,
            );
            if can_confirm && edit_resp.clicked() {
                committed = Some(match selector.tab {
                    CoverSourceTab::SelectFromVideo => CoverSelectionResult::VideoFrame {
                        time_secs: selector.selected_time_secs,
                        preview_image: selector.video_preview_image.clone(),
                    },
                    CoverSourceTab::Local => CoverSelectionResult::LocalImage {
                        path: selector.local_image_path.clone(),
                        crop: selector.local_crop.clamped(),
                        image: selector
                            .local_preview_image
                            .clone()
                            .unwrap_or_else(|| generate_blank_cover_canvas(selector.aspect_ratio)),
                    },
                });
                close_now = true;
            }

            let cancel_resp = ui.interact(
                cancel_rect,
                egui::Id::NULL.with("ed_cover_cancel_btn"),
                Sense::click(),
            );
            let cancel_bg = if cancel_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x42, 0x42, 0x42)
            } else if cancel_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x5E, 0x5E, 0x5E)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter()
                .rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                cancel_rect.center(),
                "Cancel",
                11.0,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                cancel_bg,
            );
            if cancel_resp.clicked() {
                close_now = true;
            }
        });

    if close_now {
        selector.close();
    }
    committed
}

pub(crate) fn resolve_visual_clip_at(
    state: &EditorWorkspaceState,
    secs: f64,
) -> Option<(PathBuf, f64, MediaAssetKind)> {
    for clip in state.timeline_clips.iter().rev() {
        if clip.disabled || state.is_track_hidden(clip.track_index) {
            continue;
        }
        if secs >= clip.start_secs && secs <= clip.end_secs() + 1e-4 {
            if let Some(asset) = state.media_by_id(clip.media_id) {
                if matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo) {
                    let src_t = (clip.trim_in_secs + (secs - clip.start_secs)).max(0.0);
                    return Some((PathBuf::from(&asset.path), src_t, asset.kind));
                }
            }
        }
    }
    // Fallback to first visual clip on timeline if timestamp falls on a gap.
    for clip in &state.timeline_clips {
        if clip.disabled || state.is_track_hidden(clip.track_index) {
            continue;
        }
        if let Some(asset) = state.media_by_id(clip.media_id) {
            if matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo) {
                return Some((PathBuf::from(&asset.path), clip.trim_in_secs.max(0.0), asset.kind));
            }
        }
    }
    None
}

pub(crate) fn decode_single_frame_png(
    path: &Path,
    src_t: f64,
    kind: MediaAssetKind,
    max_edge: u32,
) -> Option<egui::ColorImage> {
    let mut cmd = hidden_command("ffmpeg");
    cmd.arg("-v").arg("error");
    if kind == MediaAssetKind::Video {
        cmd.arg("-ss").arg(format!("{src_t:.3}"));
    }
    let vf = format!("scale='min({max_edge},iw)':'min({max_edge},ih)':force_original_aspect_ratio=decrease");
    cmd.arg("-i").arg(path).args([
        "-frames:v",
        "1",
        "-vf",
        &vf,
        "-f",
        "image2pipe",
        "-vcodec",
        "png",
        "-",
    ]);
    let out = cmd.output().ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    let icon = eframe::icon_data::from_png_bytes(&out.stdout).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

fn decode_fast_filmstrip_sheet(
    path: &Path,
    start_t: f64,
    span_secs: f64,
    tiles: usize,
    tile_w: usize,
    tile_h: usize,
) -> Option<egui::ColorImage> {
    let fps = (tiles as f64) / span_secs.max(0.1);
    let vf = format!(
        "fps={fps:.4},scale={tile_w}:{tile_h}:force_original_aspect_ratio=increase,crop={tile_w}:{tile_h},tile={tiles}x1"
    );
    let mut cmd = hidden_command("ffmpeg");
    cmd.arg("-v")
        .arg("error")
        .arg("-ss")
        .arg(format!("{start_t:.3}"))
        .arg("-t")
        .arg(format!("{:.3}", span_secs + 0.5))
        .arg("-i")
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ]);
    let out = cmd.output().ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    let icon = eframe::icon_data::from_png_bytes(&out.stdout).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

fn decode_sparse_filmstrip_sheet(
    samples: &[Option<(PathBuf, f64, MediaAssetKind)>],
    tile_w: usize,
    tile_h: usize,
) -> Option<egui::ColorImage> {
    let n = samples.len();
    if n == 0 {
        return None;
    }
    let total_w = n * tile_w;
    let mut pixels = vec![Color32::from_rgb(0x18, 0x18, 0x1B); total_w * tile_h];
    let mut any_ok = false;

    for (idx, sample) in samples.iter().enumerate() {
        let Some((path, src_t, kind)) = sample else {
            continue;
        };
        let vf = format!(
            "scale={tile_w}:{tile_h}:force_original_aspect_ratio=increase,crop={tile_w}:{tile_h}"
        );
        let mut cmd = hidden_command("ffmpeg");
        cmd.arg("-v").arg("error");
        if *kind == MediaAssetKind::Video {
            cmd.arg("-ss").arg(format!("{src_t:.3}"));
        }
        cmd.arg("-i").arg(path).args([
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ]);
        if let Ok(out) = cmd.output() {
            if out.status.success() && !out.stdout.is_empty() {
                if let Ok(icon) = eframe::icon_data::from_png_bytes(&out.stdout) {
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [icon.width as usize, icon.height as usize],
                        &icon.rgba,
                    );
                    let [iw, ih] = img.resolution();
                    let copy_w = iw.min(tile_w);
                    let copy_h = ih.min(tile_h);
                    let src_px = img.pixels();
                    for y in 0..copy_h {
                        for x in 0..copy_w {
                            pixels[y * total_w + idx * tile_w + x] = src_px[y * iw + x];
                        }
                    }
                    any_ok = true;
                }
            }
        }
    }

    any_ok.then(|| egui::ColorImage::new([total_w, tile_h], pixels))
}

/// Exact CapCut `VEBoxFrame` + 4 `Alpha60B_Black_06` masks (`CoverSelectorView.qml:160-235` and
/// `CoverDesignerView.qml:135-215`): locked-aspect crop box with draggable body and 4 corner handles.
/// Returns the rendered pixel `Rect` of the active crop box.
pub(crate) fn paint_and_interact_locked_crop_box(
    ui: &egui::Ui,
    image_rect: Rect,
    target_aspect: f32,
    crop: &mut CoverCropRect,
    drag: &mut Option<LocalCropDragState>,
    id_prefix: &'static str,
) -> Rect {
    *crop = crop.clamped();
    let iw = image_rect.width().max(1.0);
    let ih = image_rect.height().max(1.0);
    let crop_rect = Rect::from_min_max(
        Pos2::new(image_rect.min.x + crop.left * iw, image_rect.min.y + crop.top * ih),
        Pos2::new(image_rect.min.x + crop.right * iw, image_rect.min.y + crop.bottom * ih),
    );

    // 4 dark outer masks (`LVColor.Alpha60B_Black_06` = `rgba(0, 0, 0, 153)`).
    let mask = Color32::from_rgba_unmultiplied(0, 0, 0, 153);
    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_max(image_rect.min, Pos2::new(crop_rect.min.x, image_rect.max.y)),
        CornerRadius::ZERO,
        mask,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(crop_rect.min.x, image_rect.min.y),
            Pos2::new(crop_rect.max.x, crop_rect.min.y),
        ),
        CornerRadius::ZERO,
        mask,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(crop_rect.max.x, image_rect.min.y), image_rect.max),
        CornerRadius::ZERO,
        mask,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(crop_rect.min.x, crop_rect.max.y),
            Pos2::new(crop_rect.max.x, image_rect.max.y),
        ),
        CornerRadius::ZERO,
        mask,
    );

    // Crisp `1px` solid white box border + 4 corner dot handles (`VEBoxFrame`).
    p.rect_stroke(
        crop_rect,
        CornerRadius::ZERO,
        Stroke::new(1.2, Color32::WHITE),
        StrokeKind::Inside,
    );
    let corners = [
        (LocalCropDragKind::TopLeft, crop_rect.left_top(), CursorIcon::ResizeNwSe),
        (LocalCropDragKind::TopRight, crop_rect.right_top(), CursorIcon::ResizeNeSw),
        (LocalCropDragKind::BottomLeft, crop_rect.left_bottom(), CursorIcon::ResizeNeSw),
        (LocalCropDragKind::BottomRight, crop_rect.right_bottom(), CursorIcon::ResizeNwSe),
    ];
    for (_, pt, _) in corners {
        p.circle_filled(pt, 4.0, Color32::WHITE);
        p.circle_stroke(pt, 4.0, Stroke::new(1.0, Color32::from_rgb(0x18, 0x18, 0x1B)));
    }

    // Body drag + corner hit-testing.
    let body_hit = if crop_rect.width() > 16.0 && crop_rect.height() > 16.0 {
        crop_rect.shrink(6.0)
    } else {
        Rect::from_center_size(crop_rect.center(), Vec2::splat(8.0))
    };
    let body_resp = ui.interact(
        body_hit,
        egui::Id::NULL.with((id_prefix, "body")),
        Sense::drag(),
    );
    if body_resp.hovered() && drag.is_none() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if body_resp.drag_started() {
        if let Some(pos) = body_resp.interact_pointer_pos() {
            *drag = Some(LocalCropDragState {
                kind: LocalCropDragKind::Move,
                start_pos: pos,
                start_crop: *crop,
            });
        }
    }
    for (idx, (kind, pt, cur_icon)) in corners.iter().enumerate() {
        let hrect = Rect::from_center_size(*pt, Vec2::splat(14.0));
        let hresp = ui.interact(hrect, egui::Id::NULL.with((id_prefix, "corner", idx)), Sense::drag());
        if hresp.hovered() && drag.is_none() {
            ui.ctx().set_cursor_icon(*cur_icon);
        }
        if hresp.drag_started() {
            if let Some(pos) = hresp.interact_pointer_pos() {
                *drag = Some(LocalCropDragState {
                    kind: *kind,
                    start_pos: pos,
                    start_crop: *crop,
                });
            }
        }
    }

    if let Some(st) = *drag {
        let down = ui.input(|i| i.pointer.primary_down());
        if !down {
            *drag = None;
        } else if let Some(ptr) = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos())) {
            let dx = (ptr.x - st.start_pos.x) / iw;
            let dy = (ptr.y - st.start_pos.y) / ih;
            let lock_ar = if target_aspect.is_finite() && target_aspect > 0.05 {
                target_aspect
            } else {
                (st.start_crop.width() * iw) / (st.start_crop.height() * ih).max(1.0)
            };
            let min_norm_w = (30.0 / iw).clamp(0.05, 0.5);
            let min_norm_h = (30.0 / ih).clamp(0.05, 0.5);
            match st.kind {
                LocalCropDragKind::Move => {
                    let w = st.start_crop.width();
                    let h = st.start_crop.height();
                    let nl = (st.start_crop.left + dx).clamp(0.0, (1.0 - w).max(0.0));
                    let nt = (st.start_crop.top + dy).clamp(0.0, (1.0 - h).max(0.0));
                    *crop = CoverCropRect {
                        left: nl,
                        top: nt,
                        right: nl + w,
                        bottom: nt + h,
                    }
                    .clamped();
                }
                LocalCropDragKind::BottomRight => {
                    let avail_w = (1.0 - st.start_crop.left).max(min_norm_w);
                    let avail_h = (1.0 - st.start_crop.top).max(min_norm_h);
                    let max_w = avail_w.min((avail_h * ih * lock_ar) / iw);
                    let req_w = (st.start_crop.width() + dx).clamp(min_norm_w, max_w.max(min_norm_w));
                    let req_h = ((req_w * iw) / lock_ar / ih).clamp(min_norm_h, avail_h);
                    let final_w = ((req_h * ih) * lock_ar / iw).clamp(min_norm_w, avail_w);
                    *crop = CoverCropRect {
                        left: st.start_crop.left,
                        top: st.start_crop.top,
                        right: st.start_crop.left + final_w,
                        bottom: st.start_crop.top + req_h,
                    }
                    .clamped();
                }
                LocalCropDragKind::TopLeft => {
                    let avail_w = st.start_crop.right.max(min_norm_w);
                    let avail_h = st.start_crop.bottom.max(min_norm_h);
                    let max_w = avail_w.min((avail_h * ih * lock_ar) / iw);
                    let req_w = (st.start_crop.width() - dx).clamp(min_norm_w, max_w.max(min_norm_w));
                    let req_h = ((req_w * iw) / lock_ar / ih).clamp(min_norm_h, avail_h);
                    let final_w = ((req_h * ih) * lock_ar / iw).clamp(min_norm_w, avail_w);
                    *crop = CoverCropRect {
                        left: st.start_crop.right - final_w,
                        top: st.start_crop.bottom - req_h,
                        right: st.start_crop.right,
                        bottom: st.start_crop.bottom,
                    }
                    .clamped();
                }
                LocalCropDragKind::TopRight => {
                    let avail_w = (1.0 - st.start_crop.left).max(min_norm_w);
                    let avail_h = st.start_crop.bottom.max(min_norm_h);
                    let max_w = avail_w.min((avail_h * ih * lock_ar) / iw);
                    let req_w = (st.start_crop.width() + dx).clamp(min_norm_w, max_w.max(min_norm_w));
                    let req_h = ((req_w * iw) / lock_ar / ih).clamp(min_norm_h, avail_h);
                    let final_w = ((req_h * ih) * lock_ar / iw).clamp(min_norm_w, avail_w);
                    *crop = CoverCropRect {
                        left: st.start_crop.left,
                        top: st.start_crop.bottom - req_h,
                        right: st.start_crop.left + final_w,
                        bottom: st.start_crop.bottom,
                    }
                    .clamped();
                }
                LocalCropDragKind::BottomLeft => {
                    let avail_w = st.start_crop.right.max(min_norm_w);
                    let avail_h = (1.0 - st.start_crop.top).max(min_norm_h);
                    let max_w = avail_w.min((avail_h * ih * lock_ar) / iw);
                    let req_w = (st.start_crop.width() - dx).clamp(min_norm_w, max_w.max(min_norm_w));
                    let req_h = ((req_w * iw) / lock_ar / ih).clamp(min_norm_h, avail_h);
                    let final_w = ((req_h * ih) * lock_ar / iw).clamp(min_norm_w, avail_w);
                    *crop = CoverCropRect {
                        left: st.start_crop.right - final_w,
                        top: st.start_crop.top,
                        right: st.start_crop.right,
                        bottom: st.start_crop.top + req_h,
                    }
                    .clamped();
                }
            }
        }
    }

    Rect::from_min_max(
        Pos2::new(image_rect.min.x + crop.left * iw, image_rect.min.y + crop.top * ih),
        Pos2::new(image_rect.min.x + crop.right * iw, image_rect.min.y + crop.bottom * ih),
    )
}

pub(crate) fn generate_blank_cover_canvas(aspect_ratio: f32) -> egui::ColorImage {
    let ar = if aspect_ratio.is_finite() && aspect_ratio > 0.05 {
        aspect_ratio
    } else {
        16.0 / 9.0
    };
    let (w, h) = if ar >= 1.0 {
        ((360.0 * ar).round().clamp(160.0, 640.0) as usize, 360_usize)
    } else {
        (360_usize, (360.0 / ar).round().clamp(160.0, 640.0) as usize)
    };
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let t = (y as f32) / (h.max(1) as f32);
        let r = (24.0 + t * 14.0) as u8;
        let g = (25.0 + t * 16.0) as u8;
        let b = (29.0 + t * 20.0) as u8;
        for _ in 0..w {
            pixels.push(Color32::from_rgb(r, g, b));
        }
    }
    egui::ColorImage::new([w, h], pixels)
}

pub(crate) fn fit_centered(bounds: Rect, aspect: f32) -> Rect {
    let ar = if aspect.is_finite() && aspect > 0.05 {
        aspect
    } else {
        16.0 / 9.0
    };
    let bw = bounds.width().max(1.0);
    let bh = bounds.height().max(1.0);
    let (w, h) = if bw / bh >= ar {
        (bh * ar, bh)
    } else {
        (bw, bw / ar)
    };
    Rect::from_center_size(bounds.center(), Vec2::new(w.round(), h.round()))
}

#[must_use]
pub fn format_recommended_ratio(aspect: f32) -> String {
    if !aspect.is_finite() || aspect <= 0.05 {
        return "16:9".to_owned();
    }
    const PRESETS: [(&str, f32); 6] = [
        ("16:9", 16.0 / 9.0),
        ("9:16", 9.0 / 16.0),
        ("4:3", 4.0 / 3.0),
        ("3:4", 3.0 / 4.0),
        ("1:1", 1.0),
        ("21:9", 21.0 / 9.0),
    ];
    for (lbl, r) in PRESETS {
        if (aspect - r).abs() < 0.06 {
            return lbl.to_owned();
        }
    }
    if aspect >= 1.0 {
        format!("{:.1}:1", aspect)
    } else {
        format!("1:{:.1}", 1.0 / aspect)
    }
}

fn is_supported_cover_image(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "bmp" | "webp"
    )
}

fn paint_dashed_rounded_border(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    let dash = 4.0_f32;
    let gap = 4.0_f32;
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    // Top & bottom horizontal dashed edges
    let mut x = rect.min.x + r;
    while x < rect.max.x - r {
        let x2 = (x + dash).min(rect.max.x - r);
        painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x2, rect.min.y)], stroke);
        painter.line_segment([Pos2::new(x, rect.max.y), Pos2::new(x2, rect.max.y)], stroke);
        x += dash + gap;
    }
    // Left & right vertical dashed edges
    let mut y = rect.min.y + r;
    while y < rect.max.y - r {
        let y2 = (y + dash).min(rect.max.y - r);
        painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.min.x, y2)], stroke);
        painter.line_segment([Pos2::new(rect.max.x, y), Pos2::new(rect.max.x, y2)], stroke);
        y += dash + gap;
    }
    // Subtle corner arcs
    for (cx, cy, a0) in [
        (rect.min.x + r, rect.min.y + r, std::f32::consts::PI),
        (rect.max.x - r, rect.min.y + r, -std::f32::consts::FRAC_PI_2),
        (rect.max.x - r, rect.max.y - r, 0.0),
        (rect.min.x + r, rect.max.y - r, std::f32::consts::FRAC_PI_2),
    ] {
        let pts: Vec<Pos2> = (0..=4)
            .map(|k| {
                let a = a0 + (k as f32 / 4.0) * std::f32::consts::FRAC_PI_2;
                Pos2::new(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pts, stroke));
    }
}

fn elide_right_simple(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> String {
    if cleartype_text.measure_width(ui, text, size, CtWeight::Medium, fg, bg) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0_usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand = format!("{}...", chars[..mid].iter().collect::<String>());
        if cleartype_text.measure_width(ui, &cand, size, CtWeight::Medium, fg, bg) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!("{}...", chars[..lo].iter().collect::<String>())
}

#[cfg(target_os = "windows")]
pub(crate) fn current_active_hwnd_win32() -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
    }
    // SAFETY: `GetActiveWindow` takes no arguments and returns HWND or 0.
    unsafe { GetActiveWindow() }
}

/// Modern Windows Vista+ COM `IFileOpenDialog` for CapCut's `"Select a cover image"` picker.
#[cfg(target_os = "windows")]
pub(crate) fn pick_cover_image_vista_win32(owner_hwnd: isize, initial_dir: &str) -> Option<String> {
    use core::ffi::c_void;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct ComDlgFilterSpec {
        psz_name: *const u16,
        psz_spec: *const u16,
    }

    const CLSID_FILE_OPEN_DIALOG: Guid = Guid {
        data1: 0xDC1C5A9C,
        data2: 0xE88A,
        data3: 0x4DDE,
        data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
    };
    const IID_IFILE_OPEN_DIALOG: Guid = Guid {
        data1: 0xD57C7288,
        data2: 0xD4AD,
        data3: 0x4768,
        data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
    };
    const IID_ISHELL_ITEM: Guid = Guid {
        data1: 0x43826D1E,
        data2: 0xE718,
        data3: 0x42EE,
        data4: [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE],
    };
    const CLSCTX_INPROC_SERVER: u32 = 1;
    const COINIT_APARTMENTTHREADED: u32 = 2;
    const FOS_FORCEFILESYSTEM: u32 = 0x0000_0040;
    const FOS_FILEMUSTEXIST: u32 = 0x0000_1000;
    const SIGDN_FILESYSPATH: u32 = 0x8005_8000;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            outer: *mut c_void,
            clsctx: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(pv: *mut c_void);
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            path: *const u16,
            pbc: *mut c_void,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };

    unsafe {
        let hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let need_uninit = hr_init >= 0;

        let mut dlg_ptr: *mut c_void = std::ptr::null_mut();
        let hr_create = CoCreateInstance(
            &CLSID_FILE_OPEN_DIALOG,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IFILE_OPEN_DIALOG,
            &mut dlg_ptr,
        );
        if hr_create < 0 || dlg_ptr.is_null() {
            if need_uninit {
                CoUninitialize();
            }
            return None;
        }

        let vtbl = *(dlg_ptr as *const *const *const c_void);
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
        let show: unsafe extern "system" fn(*mut c_void, isize) -> i32 = std::mem::transmute(*vtbl.add(3));
        let set_file_types: unsafe extern "system" fn(*mut c_void, u32, *const ComDlgFilterSpec) -> i32 =
            std::mem::transmute(*vtbl.add(4));
        let set_options: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
            std::mem::transmute(*vtbl.add(9));
        let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
            std::mem::transmute(*vtbl.add(10));
        let set_folder: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
            std::mem::transmute(*vtbl.add(12));
        let set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
            std::mem::transmute(*vtbl.add(17));
        let get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(*vtbl.add(20));

        let mut opts: u32 = 0;
        let _ = get_options(dlg_ptr, &mut opts);
        let _ = set_options(dlg_ptr, opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);

        let title_w = to_wide("Select a cover image");
        let _ = set_title(dlg_ptr, title_w.as_ptr());

        let filter_name = to_wide("Image Files (*.png;*.jpg;*.jpeg;*.bmp;*.webp)");
        let filter_spec = to_wide("*.png;*.jpg;*.jpeg;*.bmp;*.webp");
        let spec = ComDlgFilterSpec {
            psz_name: filter_name.as_ptr(),
            psz_spec: filter_spec.as_ptr(),
        };
        let _ = set_file_types(dlg_ptr, 1, &spec);

        let win_dir = initial_dir.replace('/', "\\");
        if !win_dir.is_empty() && Path::new(&win_dir).is_dir() {
            let dir_w = to_wide(&win_dir);
            let mut folder_item: *mut c_void = std::ptr::null_mut();
            if SHCreateItemFromParsingName(
                dir_w.as_ptr(),
                std::ptr::null_mut(),
                &IID_ISHELL_ITEM,
                &mut folder_item,
            ) >= 0
                && !folder_item.is_null()
            {
                let _ = set_folder(dlg_ptr, folder_item);
                let item_vtbl = *(folder_item as *const *const *const c_void);
                let item_rel: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*item_vtbl.add(2));
                item_rel(folder_item);
            }
        }

        let mut out_path: Option<String> = None;
        if show(dlg_ptr, owner_hwnd) >= 0 {
            let mut res_item: *mut c_void = std::ptr::null_mut();
            if get_result(dlg_ptr, &mut res_item) >= 0 && !res_item.is_null() {
                let item_vtbl = *(res_item as *const *const *const c_void);
                let item_rel: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*item_vtbl.add(2));
                let get_display_name: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u16) -> i32 =
                    std::mem::transmute(*item_vtbl.add(5));
                let mut name_ptr: *mut u16 = std::ptr::null_mut();
                if get_display_name(res_item, SIGDN_FILESYSPATH, &mut name_ptr) >= 0 && !name_ptr.is_null() {
                    let mut len = 0usize;
                    while *name_ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(name_ptr, len);
                    let s = OsString::from_wide(slice).to_string_lossy().into_owned();
                    if !s.is_empty() {
                        out_path = Some(s);
                    }
                    CoTaskMemFree(name_ptr as *mut c_void);
                }
                item_rel(res_item);
            }
        }

        release(dlg_ptr);
        if need_uninit {
            CoUninitialize();
        }
        out_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_cover_modal_metrics_ratio_and_stepping_match_capcut_10_rea() {
        assert_eq!(COVER_MODAL_WIDTH, 724.0);
        assert_eq!(COVER_TITLE_BAR_HEIGHT, 36.0);
        assert_eq!(COVER_BODY_HEIGHT, 620.0);
        assert_eq!(COVER_MODAL_HEIGHT, 656.0);
        assert_eq!(COVER_UPPER_HEIGHT, 414.0);
        assert_eq!(COVER_STRIP_HEIGHT, 46.0);
        assert_eq!(COVER_FOOTER_HEIGHT, 54.0);
        assert_eq!(COVER_FILMSTRIP_TILES, 14);

        assert_eq!(format_recommended_ratio(9.0 / 16.0), "9:16");
        assert_eq!(format_recommended_ratio(16.0 / 9.0), "16:9");
        assert_eq!(format_recommended_ratio(1.0), "1:1");

        let mut ws = EditorWorkspaceState::new_project("1214", "C:/Projects");
        let (mid, _) = ws.upsert_imported_media(
            "C:/Videos/sample.mp4".to_owned(),
            "sample.mp4".to_owned(),
            MediaAssetKind::Video,
            21.0,
            1080,
            1920,
            30.0,
            "10:00:00".to_owned(),
        );
        ws.add_media_to_timeline(mid, 0.0, 1.0, "10:00:01".to_owned());

        let mut sel = CoverSelectorState::default();
        sel.open_for_timeline(&ws, 0.0, 9.0 / 16.0, 30.0, None, None);
        assert!(sel.open);
        assert_eq!(sel.tab, CoverSourceTab::SelectFromVideo);
        assert_eq!(sel.recommended_ratio_label, "9:16");
        assert!((sel.cursor_progress() - 0.0).abs() < 1e-4);

        sel.step_frame(30);
        assert!((sel.selected_time_secs - 1.0).abs() < 1e-3);
        sel.step_frame(-15);
        assert!((sel.selected_time_secs - 0.5).abs() < 1e-3);

        // Render both tabs headless via egui without panics.
        let ctx = egui::Context::default();
        let mut ct = ClearTypeTextCache::default();
        let icons = EditorIconTextures::load(&ctx);
        let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(1.0),
            ..Default::default()
        };
        for tab in [CoverSourceTab::SelectFromVideo, CoverSourceTab::Local] {
            sel.tab = tab;
            let mut out = ctx.run_ui(raw.clone(), |ui| {
                let _ = show_cover_selector_dialog(ui, win, &ws, &mut sel, None, &icons, &mut ct);
            });
            out.textures_delta.clear();
        }
        sel.close();
        assert!(!sel.open);
    }
}
