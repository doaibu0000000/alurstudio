//! CapCut Desktop `10.1.0.4336` Unified 2-Step Cover Editor (`CoverEditorView.qml` =
//! Step 1 `CoverSelectorView.qml` + Step 2 `CoverDesignerView.qml` + `CoverMaterialPanel.qml` +
//! `CoverTextEditPanel.qml` + `CoverEditorPanel.qml`), `"Delete current cover?"` confirmation
//! modal (`VECreator.dll @ 0x182919d87`), and high-resolution pure-Rust/Win32 Cover PNG baker.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use capcut_core::editor::{EditorPalette, MediaAssetKind};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use media::RgbaFrame;
use ::timeline::{
    COVER_COMPLETE_LABEL, COVER_DELETE_BODY, COVER_DELETE_CONFIRM, COVER_DELETE_TITLE,
    COVER_FINISHED_CROP_LABEL, COVER_FONT_FAMILIES, COVER_RESELECT_TOOLTIP,
    COVER_TEMPLATE_PRESETS, COVER_TEXT_EFFECT_PRESETS, COVER_TITLE_DESIGN, CoverCropRect,
    CoverSourceKind, CoverTextAlign, CoverTextLayer, EditorWorkspaceState,
    ProjectCoverConfig, apply_text_effect_preset, draft_cover_path_for, sanitize_cover_text_input,
    save_project_atomic, write_file_atomic_with_bak,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::cover_selector::{
    CoverSelectionResult, CoverSelectorState, LocalCropDragState, decode_single_frame_png,
    fit_centered, generate_blank_cover_canvas, paint_and_interact_locked_crop_box,
    resolve_visual_clip_at, show_cover_selector_dialog,
};
use crate::editor::{paint_instant_lv_tooltip, paint_lv_menu_surface};
use crate::editor_icons::EditorIconTextures;
use crate::project_persistence::{center_crop_resize_rgba_to_rgb, encode_rgb_png_bytes};

const DESIGNER_MODAL_MAX_W: f32 = 1140.0;
const DESIGNER_MODAL_MAX_H: f32 = 640.0;
const DESIGNER_TITLE_H: f32 = 36.0;
const DESIGNER_FOOTER_H: f32 = 54.0;
const DELETE_MODAL_W: f32 = 280.0;
const DELETE_MODAL_H: f32 = 216.0;

const COLOR_SWATCHES: [[u8; 4]; 12] = [
    [255, 255, 255, 255],
    [16, 16, 18, 255],
    [255, 224, 46, 255],
    [0, 193, 205, 255],
    [232, 56, 66, 255],
    [255, 146, 43, 255],
    [184, 255, 76, 255],
    [94, 156, 255, 255],
    [192, 114, 255, 255],
    [255, 128, 178, 255],
    [255, 212, 128, 255],
    [248, 244, 234, 255],
];

/// Active step inside CapCut `10.1.0.4336`'s `CoverEditorView.qml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverEditorStage {
    #[default]
    Closed,
    SelectCover,
    DesignCover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverDesignerLeftTab {
    Templates,
    #[default]
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverDesignerTextSubTab {
    #[default]
    NewText,
    TextEffects,
    TextTemplates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoverTextPopup {
    Font,
    Color,
    Shadow,
    Stroke,
    Background,
    Spacing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoverLayerDragKind {
    Move,
    ScaleBottomRight,
}

#[derive(Debug, Clone, Copy)]
struct CoverLayerDragState {
    layer_id: u64,
    kind: CoverLayerDragKind,
    start_pos: Pos2,
    start_norm_x: f32,
    start_norm_y: f32,
    start_scale: f32,
}

#[derive(Debug, Default, Clone, Copy)]
struct SnapGuides {
    v_center: bool,
    h_center: bool,
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

/// Outcome emitted when the user commits or deletes a project cover.
#[derive(Debug, Clone)]
pub enum CoverEditorOutcome {
    Committed {
        image: egui::ColorImage,
    },
    Deleted,
}

/// Unified controller for CapCut `10.1.0.4336`'s Timeline Cover tile thumbnail, live Player hover
/// preview (`showCoverPreview`), 2-step `Select a cover` -> `Cover design` modal, and
/// `"Delete current cover?"` confirmation modal.
pub struct CoverEditorController {
    pub stage: CoverEditorStage,
    pub selector: CoverSelectorState,
    pub draft_config: ProjectCoverConfig,
    pub undo_stack: Vec<ProjectCoverConfig>,
    pub redo_stack: Vec<ProjectCoverConfig>,
    pub aspect_ratio: f32,
    pub project_fps: f64,
    pub left_tab: CoverDesignerLeftTab,
    pub text_subtab: CoverDesignerTextSubTab,
    pub selected_layer_id: Option<u64>,
    pub is_cropping: bool,
    pub crop_draft: CoverCropRect,
    crop_drag: Option<LocalCropDragState>,
    text_popup: Option<CoverTextPopup>,
    text_popup_anchor: Option<Rect>,
    text_input_focus_req: bool,
    layer_drag: Option<CoverLayerDragState>,
    snap_guides: SnapGuides,
    pub source_image: Option<egui::ColorImage>,
    source_tex: Option<egui::TextureHandle>,
    cropped_tex: Option<egui::TextureHandle>,
    cropped_tex_crop: Option<CoverCropRect>,
    source_decode_rx: Option<mpsc::Receiver<egui::ColorImage>>,
    /// When `true`, CapCut's `"Delete current cover?"` confirmation modal is open.
    pub delete_confirm_open: bool,
    /// When `true`, pointer is hovering the Timeline `Cover` tile (or its `×` button) while a
    /// custom cover is active -> drives live Cover preview in the Player (`showCoverPreview`).
    pub hover_preview_active: bool,
    /// Cached GPU texture of the active timeline's committed custom cover (used by the `38×38`
    /// Timeline Cover tile, live Player hover preview, and Export `ExportCoverPreview`).
    pub committed_cover_tex: Option<egui::TextureHandle>,
    committed_cover_key: Option<String>,
    committed_load_rx: Option<mpsc::Receiver<(String, egui::ColorImage)>>,
    reselect_preserved_layers: Option<Vec<CoverTextLayer>>,
}

impl Default for CoverEditorController {
    fn default() -> Self {
        Self {
            stage: CoverEditorStage::Closed,
            selector: CoverSelectorState::default(),
            draft_config: ProjectCoverConfig::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            aspect_ratio: 16.0 / 9.0,
            project_fps: 30.0,
            left_tab: CoverDesignerLeftTab::Text,
            text_subtab: CoverDesignerTextSubTab::NewText,
            selected_layer_id: None,
            is_cropping: false,
            crop_draft: CoverCropRect::full(),
            crop_drag: None,
            text_popup: None,
            text_popup_anchor: None,
            text_input_focus_req: false,
            layer_drag: None,
            snap_guides: SnapGuides::default(),
            source_image: None,
            source_tex: None,
            cropped_tex: None,
            cropped_tex_crop: None,
            source_decode_rx: None,
            delete_confirm_open: false,
            hover_preview_active: false,
            committed_cover_tex: None,
            committed_cover_key: None,
            committed_load_rx: None,
            reselect_preserved_layers: None,
        }
    }
}

impl CoverEditorController {
    /// Returns `true` when any Cover modal (`Select a cover`, `Cover design`, or `Delete current cover?`)
    /// is open and should block underlying timeline/media clicks & single-key shortcuts.
    #[must_use]
    pub fn is_modal_open(&self) -> bool {
        self.stage != CoverEditorStage::Closed || self.delete_confirm_open
    }

    /// Invalidates cached cover preview texture when switching timelines in Multi-Timeline.
    pub fn invalidate_committed_cache(&mut self) {
        self.hover_preview_active = false;
        self.committed_cover_tex = None;
        self.committed_cover_key = None;
        self.committed_load_rx = None;
    }

    /// Opens CapCut `10.1.0.4336`'s Cover workflow from either the Timeline `Cover` button or
    /// Export's `[✎ Edit cover]` button:
    /// - If no custom cover exists yet (or `force_selector == true`), starts at Step 1 (`Select a cover`).
    /// - If a custom cover already exists, opens straight into Step 2 (`Cover design`) so the user
    ///   can refine text/crop immediately or click `Reselect cover` to return to Step 1.
    pub fn open_from_workspace(
        &mut self,
        state: &EditorWorkspaceState,
        force_selector: bool,
        ctx: Option<&egui::Context>,
    ) {
        self.delete_confirm_open = false;
        self.hover_preview_active = false;
        self.text_popup = None;
        self.is_cropping = false;
        self.crop_drag = None;
        self.layer_drag = None;
        self.reselect_preserved_layers = None;
        self.aspect_ratio = resolve_workspace_aspect_ratio(state);
        self.project_fps = resolve_workspace_fps(state);

        if !force_selector {
            if let Some(existing) = state.project_cover.clone() {
                self.enter_designer_with_config(state, existing, None, ctx);
                return;
            }
        }

        let (init_time, init_local) = match state.project_cover.as_ref().map(|c| &c.source) {
            Some(CoverSourceKind::VideoFrame { time_secs }) => (*time_secs, None),
            Some(CoverSourceKind::LocalImage { path }) => (
                state.timeline_playhead_secs.clamp(0.0, state.timeline_duration_secs()),
                Some(path.as_str()),
            ),
            _ => (
                state.timeline_playhead_secs.clamp(0.0, state.timeline_duration_secs()),
                None,
            ),
        };
        self.stage = CoverEditorStage::SelectCover;
        self.selector.open_for_timeline(
            state,
            init_time,
            self.aspect_ratio,
            self.project_fps,
            init_local,
            ctx,
        );
    }

    /// Opens Step 2 (`Cover design`) directly with `config` and an optional pre-decoded `source_img`.
    pub fn enter_designer_with_config(
        &mut self,
        state: &EditorWorkspaceState,
        mut config: ProjectCoverConfig,
        source_img: Option<egui::ColorImage>,
        ctx: Option<&egui::Context>,
    ) {
        if let Some(preserved) = self.reselect_preserved_layers.take() {
            if config.text_layers.is_empty() && !preserved.is_empty() {
                let max_id = preserved.iter().map(|l| l.id).max().unwrap_or(0);
                config.text_layers = preserved;
                config.next_layer_id = config.next_layer_id.max(max_id + 1);
            }
        }
        self.selector.close();
        self.stage = CoverEditorStage::DesignCover;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selected_layer_id = config.text_layers.first().map(|l| l.id);
        self.is_cropping = false;
        self.crop_draft = config.crop.clamped();
        self.crop_drag = None;
        self.text_popup = None;
        self.layer_drag = None;
        self.source_decode_rx = None;
        self.source_tex = None;
        self.cropped_tex = None;
        self.cropped_tex_crop = None;
        self.draft_config = config;
        if let Some(c) = ctx {
            c.request_repaint();
        }

        if let Some(img) = source_img {
            self.set_source_image(img, ctx);
        } else if let Some(c) = ctx {
            self.spawn_source_image_decode(state, c.clone());
        }
    }

    fn set_source_image(&mut self, img: egui::ColorImage, ctx: Option<&egui::Context>) {
        if let Some(c) = ctx {
            self.source_tex = Some(c.load_texture(
                "ed_cover_design_source",
                img.clone(),
                egui::TextureOptions::LINEAR,
            ));
        }
        self.source_image = Some(img);
        self.cropped_tex = None;
        self.cropped_tex_crop = None;
    }

    fn spawn_source_image_decode(&mut self, state: &EditorWorkspaceState, ctx: egui::Context) {
        match &self.draft_config.source {
            CoverSourceKind::BlankCanvas => {
                let blank = generate_blank_cover_canvas(self.aspect_ratio);
                self.set_source_image(blank, Some(&ctx));
            }
            CoverSourceKind::LocalImage { path } => {
                let p = PathBuf::from(path);
                let (tx, rx) = mpsc::channel();
                self.source_decode_rx = Some(rx);
                std::thread::spawn(move || {
                    if let Some(img) = decode_single_frame_png(&p, 0.0, MediaAssetKind::Photo, 1280) {
                        let _ = tx.send(img);
                        ctx.request_repaint();
                    }
                });
            }
            CoverSourceKind::VideoFrame { time_secs } => {
                let Some((p, src_t, kind)) = resolve_visual_clip_at(state, *time_secs) else {
                    let blank = generate_blank_cover_canvas(self.aspect_ratio);
                    self.set_source_image(blank, Some(&ctx));
                    return;
                };
                let (tx, rx) = mpsc::channel();
                self.source_decode_rx = Some(rx);
                std::thread::spawn(move || {
                    if let Some(img) = decode_single_frame_png(&p, src_t, kind, 1280) {
                        let _ = tx.send(img);
                        ctx.request_repaint();
                    }
                });
            }
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 48 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.draft_config.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.draft_config.clone());
        self.draft_config = prev;
        self.cropped_tex_crop = None;
        self.keep_selection_valid();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.draft_config.clone());
        self.draft_config = next;
        self.cropped_tex_crop = None;
        self.keep_selection_valid();
        true
    }

    fn keep_selection_valid(&mut self) {
        if let Some(sid) = self.selected_layer_id {
            if !self.draft_config.text_layers.iter().any(|l| l.id == sid) {
                self.selected_layer_id = self.draft_config.text_layers.last().map(|l| l.id);
            }
        }
    }

    /// Ensures `committed_cover_tex` matches `state.project_cover` (async reload from disk after
    /// reopening a saved draft or switching timelines in Multi-Timeline).
    pub fn sync_committed_cover_texture(
        &mut self,
        state: &EditorWorkspaceState,
        ctx: &egui::Context,
    ) {
        // Poll pending async decode first.
        if let Some(ref rx) = self.committed_load_rx {
            match rx.try_recv() {
                Ok((key, img)) => {
                    self.committed_cover_tex = Some(ctx.load_texture(
                        "ed_tl_committed_cover",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.committed_cover_key = Some(key);
                    self.committed_load_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.committed_load_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        let Some(ref cov) = state.project_cover else {
            if self.committed_cover_tex.is_some() || self.committed_cover_key.is_some() {
                self.committed_cover_tex = None;
                self.committed_cover_key = None;
                self.committed_load_rx = None;
            }
            return;
        };

        let key = format!(
            "{}:{}@{}",
            state.timelines.active_timeline_id,
            cov.rendered_cover_path.as_deref().unwrap_or(""),
            cov.updated_at_ms
        );
        if self.committed_cover_key.as_deref() == Some(key.as_str()) {
            return;
        }
        if self.committed_load_rx.is_some() {
            return;
        }
        self.committed_cover_key = Some(key.clone());

        // Prefer already-baked PNG on disk; otherwise re-decode source frame and bake off-thread.
        if let Some(ref rp) = cov.rendered_cover_path {
            let p = PathBuf::from(rp);
            if p.is_file() {
                let (tx, rx) = mpsc::channel();
                self.committed_load_rx = Some(rx);
                let ctx_c = ctx.clone();
                std::thread::spawn(move || {
                    if let Ok(bytes) = std::fs::read(&p) {
                        if let Ok(icon) = eframe::icon_data::from_png_bytes(&bytes) {
                            let img = egui::ColorImage::from_rgba_unmultiplied(
                                [icon.width as usize, icon.height as usize],
                                &icon.rgba,
                            );
                            let _ = tx.send((key, img));
                            ctx_c.request_repaint();
                            return;
                        }
                    }
                    if let Some(img) = decode_single_frame_png(&p, 0.0, MediaAssetKind::Photo, 720) {
                        let _ = tx.send((key, img));
                        ctx_c.request_repaint();
                    }
                });
                return;
            }
        }

        let aspect = resolve_workspace_aspect_ratio(state);
        let cfg_clone = cov.clone();
        let resolved_clip = match &cov.source {
            CoverSourceKind::VideoFrame { time_secs } => resolve_visual_clip_at(state, *time_secs),
            CoverSourceKind::LocalImage { path } => {
                Some((PathBuf::from(path), 0.0, MediaAssetKind::Photo))
            }
            CoverSourceKind::BlankCanvas => None,
        };
        let (tx, rx) = mpsc::channel();
        self.committed_load_rx = Some(rx);
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let base = match resolved_clip {
                Some((p, t, k)) => decode_single_frame_png(&p, t, k, 960)
                    .unwrap_or_else(|| generate_blank_cover_canvas(aspect)),
                None => generate_blank_cover_canvas(aspect),
            };
            let baked = bake_cover_image(&base, &cfg_clone, aspect);
            let _ = tx.send((key, baked));
            ctx_c.request_repaint();
        });
    }

    /// Commits `self.draft_config` + `self.source_image` into `state.project_cover`, bakes the
    /// high-res cover PNG to disk, updates `committed_cover_tex`, and closes the Cover modal.
    pub fn commit_cover_design(
        &mut self,
        state: &mut EditorWorkspaceState,
        fallback_image: Option<egui::ColorImage>,
        ctx: &egui::Context,
    ) -> egui::ColorImage {
        let base = self
            .source_image
            .clone()
            .or(fallback_image)
            .unwrap_or_else(|| generate_blank_cover_canvas(self.aspect_ratio));
        let baked = bake_cover_image(&base, &self.draft_config, self.aspect_ratio);

        // Stamp monotonic update counter for cache invalidation.
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u64)
            .max(self.draft_config.updated_at_ms.saturating_add(1));
        self.draft_config.updated_at_ms = now_ms;

        // Ensure draft folder exists when persistable content is present so `draft_custom_cover.png`
        // + `draft_cover.png` persist cleanly across restarts & on Home.
        if state.draft_folder_name.is_none() && state.has_persistable_content() {
            let _ = save_project_atomic(state);
        }
        if let Some(dst_custom) = state.custom_cover_file_path() {
            if write_color_image_png(&baked, &dst_custom) {
                self.draft_config.rendered_cover_path =
                    Some(dst_custom.to_string_lossy().replace('\\', "/"));
            }
            // Keep Home square `draft_cover.png` synchronized when editing Timeline 01 (main draft cover).
            if state.timelines.active_timeline_id <= 1 {
                if let Some(home_cover) = draft_cover_path_for(state) {
                    let [bw, bh] = baked.resolution();
                    let rgba = color_image_to_rgba_bytes(&baked);
                    let frame = RgbaFrame::from_rgba(bw as u32, bh as u32, rgba);
                    let (cw, ch, rgb) = center_crop_resize_rgba_to_rgb(&frame, 248);
                    let png = encode_rgb_png_bytes(cw, ch, &rgb);
                    let _ = write_file_atomic_with_bak(&home_cover, &png);
                }
            }
        }

        let key = format!(
            "{}:{}@{}",
            state.timelines.active_timeline_id,
            self.draft_config.rendered_cover_path.as_deref().unwrap_or(""),
            self.draft_config.updated_at_ms
        );
        self.committed_cover_tex = Some(ctx.load_texture(
            "ed_tl_committed_cover",
            baked.clone(),
            egui::TextureOptions::LINEAR,
        ));
        self.committed_cover_key = Some(key);
        self.committed_load_rx = None;

        state.set_project_cover(self.draft_config.clone());
        self.stage = CoverEditorStage::Closed;
        self.is_cropping = false;
        self.text_popup = None;
        self.layer_drag = None;
        baked
    }
}

/// Renders all foreground overlays owned by CapCut `10.1.0.4336`'s Cover system:
/// - Step 1: `"Select a cover"` (`CoverSelectorView.qml`)
/// - Step 2: `"Cover design"` (`CoverDesignerView.qml`)
/// - `"Delete current cover?"` confirmation modal (`VECreator.dll @ 0x182919d87`)
#[allow(clippy::too_many_arguments)]
pub fn show_cover_editor_overlays(
    ui: &egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ctrl: &mut CoverEditorController,
    fallback_video_tex: Option<&egui::TextureHandle>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<CoverEditorOutcome> {
    ctrl.sync_committed_cover_texture(state, ui.ctx());

    if ctrl.delete_confirm_open {
        if let Some(outcome) = show_cover_delete_confirm_modal(
            ui,
            parent_rect,
            state,
            ctrl,
            editor_icons,
            cleartype_text,
        ) {
            return Some(outcome);
        }
    }

    match ctrl.stage {
        CoverEditorStage::Closed => None,
        CoverEditorStage::SelectCover => {
            if let Some(sel) = show_cover_selector_dialog(
                ui,
                parent_rect,
                state,
                &mut ctrl.selector,
                fallback_video_tex,
                editor_icons,
                cleartype_text,
            ) {
                match sel {
                    CoverSelectionResult::VideoFrame {
                        time_secs,
                        preview_image,
                    } => {
                        let cfg = ProjectCoverConfig::from_video_frame(time_secs);
                        ctrl.enter_designer_with_config(state, cfg, preview_image, Some(ui.ctx()));
                    }
                    CoverSelectionResult::LocalImage { path, crop, image } => {
                        let cfg = ProjectCoverConfig::from_local_image(
                            path.unwrap_or_default(),
                            crop,
                        );
                        ctrl.enter_designer_with_config(state, cfg, Some(image), Some(ui.ctx()));
                    }
                    CoverSelectionResult::BlankCanvas { image } => {
                        let mut cfg = ProjectCoverConfig::blank_canvas();
                        if ctrl.reselect_preserved_layers.is_none() {
                            cfg.add_default_text_layer();
                        }
                        ctrl.enter_designer_with_config(state, cfg, Some(image), Some(ui.ctx()));
                    }
                }
            } else if !ctrl.selector.open {
                // User cancelled or pressed Escape in Step 1.
                ctrl.stage = CoverEditorStage::Closed;
                ctrl.reselect_preserved_layers = None;
            }
            None
        }
        CoverEditorStage::DesignCover => show_cover_designer_modal(
            ui,
            parent_rect,
            state,
            ctrl,
            fallback_video_tex,
            editor_icons,
            cleartype_text,
        ),
    }
}

/// CapCut `10.1.0.4336` `"Delete current cover?"` confirmation modal (`VECreator.dll @ 0x182919d87`
/// & `0x184824267`: `pc_sure_delete_the_current_cover`, `pc_current_cover_deleted_content_retained`,
/// `sure` = `"Confirm"`, `cancel` = `"Cancel"`).
#[allow(clippy::too_many_arguments)]
fn show_cover_delete_confirm_modal(
    ui: &egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ctrl: &mut CoverEditorController,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<CoverEditorOutcome> {
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctrl.delete_confirm_open = false;
        return None;
    }

    egui::Area::new(egui::Id::NULL.with("ed_cover_del_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_pos = Pos2::new(
        (parent_rect.center().x - DELETE_MODAL_W * 0.5).round(),
        (parent_rect.center().y - DELETE_MODAL_H * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x35, 0x35, 0x35);
    let sub_color = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_cover_del_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(DELETE_MODAL_W, DELETE_MODAL_H),
                Sense::hover(),
            );
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 14.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter()
                .image(editor_icons.export_warning_badge.id(), icon_rect, uv, Color32::WHITE);

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 18.0).round()),
                COVER_DELETE_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );
            debug_assert!(COVER_DELETE_BODY.contains("Current cover will be deleted"));
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 42.0).round()),
                "Current cover will be deleted.",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 57.0).round()),
                "Project being edited will not be retained.",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );

            let btn_y = (rect.max.y - 16.0 - 24.0).round();
            let btn_w = ((DELETE_MODAL_W - 32.0 - 8.0) * 0.5).floor();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_cover_del_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter()
                .rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                COVER_DELETE_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_cover_del_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter()
                .rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                "Cancel",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        ctrl.delete_confirm_open = false;
        ctrl.hover_preview_active = false;
        if let Some(old_path) = state.clear_project_cover() {
            let _ = std::fs::remove_file(&old_path);
            let _ = std::fs::remove_file(format!("{old_path}.bak"));
        }
        ctrl.invalidate_committed_cache();
        return Some(CoverEditorOutcome::Deleted);
    }
    if cancel {
        ctrl.delete_confirm_open = false;
    }
    None
}

/// CapCut `10.1.0.4336` Step 2 `"Cover design"` modal (`CoverDesignerView.qml` +
/// `CoverMaterialPanel.qml` + `CoverTextEditPanel.qml` + `CoverEditorPanel.qml`).
#[allow(clippy::too_many_arguments)]
fn show_cover_designer_modal(
    ui: &egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ctrl: &mut CoverEditorController,
    fallback_video_tex: Option<&egui::TextureHandle>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<CoverEditorOutcome> {
    // Poll async source frame decode if still pending.
    if let Some(ref rx) = ctrl.source_decode_rx {
        match rx.try_recv() {
            Ok(img) => {
                ctrl.source_decode_rx = None;
                ctrl.set_source_image(img, Some(ui.ctx()));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                ctrl.source_decode_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    // Refresh cropped preview texture whenever `draft_config.crop` changes.
    if let Some(ref src) = ctrl.source_image {
        let cur_crop = ctrl.draft_config.crop.clamped();
        if ctrl.cropped_tex.is_none() || ctrl.cropped_tex_crop != Some(cur_crop) {
            let cropped = crop_color_image_bilinear(src, cur_crop, ctrl.aspect_ratio, 960);
            ctrl.cropped_tex = Some(ui.ctx().load_texture(
                "ed_cover_design_cropped",
                cropped,
                egui::TextureOptions::LINEAR,
            ));
            ctrl.cropped_tex_crop = Some(cur_crop);
        }
    }

    // Keyboard shortcuts matching `CoverDesignerView.qml:260-310` & `CoverEditorPanel.qml:22-72`.
    let text_focused = ui
        .ctx()
        .memory(|m| m.has_focus(egui::Id::NULL.with("ed_cover_design_text_input")));
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if ctrl.text_popup.is_some() {
            ctrl.text_popup = None;
        } else if ctrl.is_cropping {
            ctrl.is_cropping = false;
            ctrl.crop_drag = None;
        } else {
            ctrl.stage = CoverEditorStage::Closed;
            return None;
        }
    }
    if !text_focused && !ctrl.is_cropping {
        let (undo_k, redo_k, del_k) = ui.input(|i| {
            let ctrl_k = i.modifiers.ctrl || i.modifiers.command;
            let undo = ctrl_k && !i.modifiers.shift && i.key_pressed(egui::Key::Z);
            let redo = (ctrl_k && i.key_pressed(egui::Key::Y))
                || (ctrl_k && i.modifiers.shift && i.key_pressed(egui::Key::Z));
            let del = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
            (undo, redo, del)
        });
        if undo_k {
            ctrl.undo();
        } else if redo_k {
            ctrl.redo();
        } else if del_k {
            if let Some(sid) = ctrl.selected_layer_id {
                ctrl.push_undo();
                ctrl.draft_config.delete_layer(sid);
                ctrl.keep_selection_valid();
            }
        }
    }

    // Dimmed backdrop covering Editor/Export below.
    egui::Area::new(egui::Id::NULL.with("ed_cover_design_backdrop"))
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
                Color32::from_rgba_unmultiplied(0, 0, 0, 155),
            );
        });

    let modal_w = DESIGNER_MODAL_MAX_W.min((parent_rect.width() - 28.0).max(740.0));
    let modal_h = DESIGNER_MODAL_MAX_H.min((parent_rect.height() - 24.0).max(500.0));
    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );

    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let mat_bg = Color32::from_rgb(0x14, 0x14, 0x14);
    let divider_c = Color32::from_rgb(0x36, 0x36, 0x36);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let mut do_complete = false;
    let mut do_cancel = false;
    let mut do_reselect = false;
    let mut hovered_tip: Option<(Pos2, &'static str)> = None;

    egui::Area::new(egui::Id::NULL.with("ed_cover_design_modal"))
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

            // 1. Title bar (`36px`, `"Cover design"`).
            let title_rect = Rect::from_min_size(rect.min, Vec2::new(modal_w, DESIGNER_TITLE_H));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, title_rect.center().y.round()),
                COVER_TITLE_DESIGN,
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

            let body_top = title_rect.max.y;
            let footer_top = rect.max.y - DESIGNER_FOOTER_H;

            // Left `materialPanelRoot` (`CoverDesignerView.qml:26-44`: `#141414`, `r=8`, margins 16/12/16).
            let left_w = (modal_w * 0.34).clamp(270.0, 392.0).round();
            let left_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + 16.0, body_top + 12.0),
                Pos2::new(rect.min.x + 16.0 + left_w, rect.max.y - 16.0),
            );
            paint_cover_material_panel(ui, left_rect, ctrl, cleartype_text);
            if ctrl.is_cropping {
                ui.painter().rect_filled(
                    left_rect,
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 178),
                );
            }

            // Right working column (`text_panel_setting` + `playerPanel` + `doButtonsContainer`).
            let right_x = left_rect.max.x + 16.0;
            let right_max_x = rect.max.x - 16.0;
            let right_w = (right_max_x - right_x).max(320.0);

            // Top `CoverTextEditPanel` (`height: 62 = 32 textArea + 8 gap + 22 toolbar`).
            let text_bar_rect = Rect::from_min_size(
                Pos2::new(right_x, body_top + 12.0),
                Vec2::new(right_w, 62.0),
            );
            if !ctrl.is_cropping && ctrl.selected_layer_id.is_some() {
                paint_cover_text_edit_panel(
                    ui,
                    text_bar_rect,
                    ctrl,
                    editor_icons,
                    cleartype_text,
                    modal_bg,
                );
            } else if !ctrl.is_cropping {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(text_bar_rect.min.x, text_bar_rect.center().y.round()),
                    "Add text or pick a template from the left panel to customize your cover",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x8A, 0x8A, 0x92),
                    modal_bg,
                );
            }

            // Player canvas area (`playerPanel`, sits between text bar and `doButtonsContainer`).
            let do_bar_h = 24.0;
            let do_bar_top_margin = 12.0;
            let player_top = text_bar_rect.max.y + 8.0;
            let player_bottom = (footer_top - 12.0 - do_bar_h - do_bar_top_margin).max(player_top + 160.0);
            let player_rect = Rect::from_min_max(
                Pos2::new(right_x, player_top),
                Pos2::new(right_max_x, player_bottom),
            );
            ui.painter()
                .rect_filled(player_rect, CornerRadius::same(4), mat_bg);

            if ctrl.is_cropping {
                let src_tex = ctrl.source_tex.as_ref().or(fallback_video_tex);
                let src_ar = src_tex
                    .map(|t| {
                        let s = t.resolution_vec2();
                        if s.y > 0.0 { s.x / s.y } else { ctrl.aspect_ratio }
                    })
                    .unwrap_or(ctrl.aspect_ratio);
                let fit = fit_centered(player_rect.shrink(8.0), src_ar);
                if let Some(tex) = src_tex {
                    ui.painter().image(tex.id(), fit, uv, Color32::WHITE);
                }
                let crop_px = paint_and_interact_locked_crop_box(
                    ui,
                    fit,
                    ctrl.aspect_ratio,
                    &mut ctrl.crop_draft,
                    &mut ctrl.crop_drag,
                    "ed_cover_design_crop",
                );
                // Exact CapCut `CoverDesignerView.qml:204-209` `"Cropped"` button (`72×24`).
                let finish_rect = Rect::from_min_size(
                    Pos2::new(
                        (crop_px.max.x - 72.0).clamp(player_rect.min.x + 4.0, player_rect.max.x - 76.0),
                        (crop_px.max.y + 8.0).min(player_rect.max.y - 28.0),
                    ),
                    Vec2::new(72.0, 24.0),
                );
                let fresp = ui.interact(
                    finish_rect,
                    egui::Id::NULL.with("ed_cover_finish_crop_btn"),
                    Sense::click(),
                );
                let fbg = if fresp.is_pointer_button_down_on() {
                    Color32::from_rgb(0x3D, 0x3D, 0x3D)
                } else if fresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x5E, 0x5E, 0x5E)
                } else {
                    Color32::from_rgb(0x4F, 0x4F, 0x4F)
                };
                ui.painter().rect_filled(finish_rect, CornerRadius::same(4), fbg);
                cleartype_text.paint_center_w(
                    ui,
                    finish_rect.center(),
                    COVER_FINISHED_CROP_LABEL,
                    11.0,
                    CtWeight::Medium,
                    Color32::WHITE,
                    fbg,
                );
                if fresp.clicked() {
                    ctrl.push_undo();
                    ctrl.draft_config.crop = ctrl.crop_draft.clamped();
                    ctrl.cropped_tex_crop = None;
                    ctrl.is_cropping = false;
                    ctrl.crop_drag = None;
                }
            } else {
                let render_rect = fit_centered(player_rect.shrink(8.0), ctrl.aspect_ratio);
                let active_tex = ctrl.cropped_tex.as_ref().or(fallback_video_tex);
                if let Some(tex) = active_tex {
                    ui.painter().image(tex.id(), render_rect, uv, Color32::WHITE);
                } else {
                    ui.painter().rect_filled(
                        render_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgb(0x1C, 0x1C, 0x20),
                    );
                }
                paint_and_interact_cover_canvas_layers(
                    ui,
                    render_rect,
                    ctrl,
                    editor_icons,
                );
            }

            // Operation buttons below player (`doButtonsContainer`: Undo, Redo, Crop, Reselect cover).
            let do_y = (player_rect.max.y + do_bar_top_margin).round();
            let can_undo = !ctrl.undo_stack.is_empty() && !ctrl.is_cropping;
            let can_redo = !ctrl.redo_stack.is_empty() && !ctrl.is_cropping;
            let op_buttons: [(&str, &egui::TextureHandle, bool, &'static str); 4] = [
                ("ed_cover_op_undo", &editor_icons.tl_undo, can_undo, "Undo(Ctrl+Z)"),
                ("ed_cover_op_redo", &editor_icons.tl_redo, can_redo, "Redo(Ctrl+Y)"),
                ("ed_cover_op_crop", &editor_icons.cover_crop, !ctrl.is_cropping, "Crop"),
                (
                    "ed_cover_op_reselect",
                    &editor_icons.cover_replace,
                    !ctrl.is_cropping,
                    COVER_RESELECT_TOOLTIP,
                ),
            ];
            for (idx, (id_str, tex, enabled, tip)) in op_buttons.iter().enumerate() {
                let brect = Rect::from_min_size(
                    Pos2::new(right_x + (idx as f32) * 26.0, do_y),
                    Vec2::splat(24.0),
                );
                let resp = ui.interact(
                    brect,
                    egui::Id::NULL.with(*id_str),
                    if *enabled { Sense::click() } else { Sense::hover() },
                );
                if *enabled && resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        brect,
                        CornerRadius::same(4),
                        Color32::from_rgb(0x3B, 0x3B, 0x3E),
                    );
                }
                let tint = if *enabled {
                    Color32::WHITE
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 51)
                };
                ui.painter().image(tex.id(), brect, uv, tint);
                if resp.hovered() {
                    hovered_tip = Some((Pos2::new(brect.center().x, brect.max.y + 4.0), *tip));
                }
                if *enabled && resp.clicked() {
                    match idx {
                        0 => {
                            ctrl.undo();
                        }
                        1 => {
                            ctrl.redo();
                        }
                        2 => {
                            ctrl.is_cropping = true;
                            ctrl.crop_draft = ctrl.draft_config.crop.clamped();
                            ctrl.crop_drag = None;
                            ctrl.text_popup = None;
                            ctrl.selected_layer_id = None;
                        }
                        3 => {
                            do_reselect = true;
                        }
                        _ => {}
                    }
                }
            }

            // Right-side bottom footer (`controlItem`: `h=54`, `1px #363636` top divider, `Complete` + `Cancel`).
            ui.painter().hline(
                right_x..=right_max_x,
                footer_top,
                Stroke::new(1.0, divider_c),
            );
            let foot_cy = (footer_top + DESIGNER_FOOTER_H * 0.5).round();
            let cancel_rect = Rect::from_min_size(
                Pos2::new(right_max_x - 72.0, (foot_cy - 12.0).round()),
                Vec2::new(72.0, 24.0),
            );
            let complete_rect = Rect::from_min_size(
                Pos2::new(cancel_rect.min.x - 8.0 - 72.0, (foot_cy - 12.0).round()),
                Vec2::new(72.0, 24.0),
            );

            let comp_resp = ui.interact(
                complete_rect,
                egui::Id::NULL.with("ed_cover_design_complete_btn"),
                Sense::click(),
            );
            let comp_bg = if comp_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if comp_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter()
                .rect_filled(complete_rect, CornerRadius::same(4), comp_bg);
            cleartype_text.paint_center_w(
                ui,
                complete_rect.center(),
                COVER_COMPLETE_LABEL,
                11.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                comp_bg,
            );
            if comp_resp.clicked() {
                do_complete = true;
            }

            let cancel_resp = ui.interact(
                cancel_rect,
                egui::Id::NULL.with("ed_cover_design_cancel_btn"),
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
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                cancel_bg,
            );
            if cancel_resp.clicked() {
                do_cancel = true;
            }
        });

    // Paint active text toolbar popover above the designer modal if open.
    if ctrl.text_popup.is_some() && !ctrl.is_cropping {
        paint_cover_text_toolbar_popover(ui, parent_rect, ctrl, editor_icons, cleartype_text);
    }

    if let Some((pos, tip)) = hovered_tip {
        paint_instant_lv_tooltip(ui, pos, parent_rect, tip, cleartype_text);
    }

    if do_reselect {
        ctrl.reselect_preserved_layers = Some(ctrl.draft_config.text_layers.clone());
        ctrl.open_from_workspace(state, true, Some(ui.ctx()));
        return None;
    }
    if do_cancel {
        ctrl.stage = CoverEditorStage::Closed;
        ctrl.is_cropping = false;
        ctrl.text_popup = None;
        ctrl.reselect_preserved_layers = None;
        return None;
    }
    if do_complete {
        if ctrl.is_cropping {
            ctrl.draft_config.crop = ctrl.crop_draft.clamped();
            ctrl.is_cropping = false;
        }
        let img = ctrl.commit_cover_design(state, None, ui.ctx());
        return Some(CoverEditorOutcome::Committed { image: img });
    }
    None
}

/// Left panel of `CoverDesignerView.qml` (`CoverMaterialPanel.qml` + `MaterialTabView.qml` +
/// `MaterialContentText.qml` + `MaterialContentTemplate.qml`).
fn paint_cover_material_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    ctrl: &mut CoverEditorController,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let panel_bg = Color32::from_rgb(0x14, 0x14, 0x14);
    let tab_inactive_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let tab_active_bg = Color32::from_rgb(0x24, 0x45, 0x49);
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let fg_primary = Color32::from_rgb(0xEB, 0xEB, 0xF0);
    let fg_secondary = Color32::from_rgb(0x9E, 0x9E, 0xA6);

    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), panel_bg);

    // Top tab header (`h=54`, padded 12px horizontally, 15px vertically, 24px segmented buttons).
    let top_h = 54.0;
    let seg_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 12.0, rect.min.y + 15.0),
        Vec2::new((rect.width() - 24.0).max(80.0), 24.0),
    );
    let half_w = (seg_rect.width() * 0.5).floor();
    let tpl_rect = Rect::from_min_size(seg_rect.min, Vec2::new(half_w, 24.0));
    let txt_rect = Rect::from_min_size(
        Pos2::new(tpl_rect.max.x, seg_rect.min.y),
        Vec2::new(seg_rect.width() - half_w, 24.0),
    );

    for (tab, tr, label, id_str, cr) in [
        (
            CoverDesignerLeftTab::Templates,
            tpl_rect,
            "Templates",
            "ed_cover_left_tab_tpl",
            CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
        ),
        (
            CoverDesignerLeftTab::Text,
            txt_rect,
            "Text",
            "ed_cover_left_tab_text",
            CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 },
        ),
    ] {
        let sel = ctrl.left_tab == tab;
        let resp = ui.interact(tr, egui::Id::NULL.with(id_str), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if sel { tab_active_bg } else { tab_inactive_bg };
        ui.painter().rect_filled(tr, cr, bg);
        if sel {
            ui.painter()
                .rect_stroke(tr, cr, Stroke::new(1.0, cyan), StrokeKind::Inside);
        }
        cleartype_text.paint_center_w(
            ui,
            tr.center(),
            label,
            11.0,
            if sel { CtWeight::SemiBold } else { CtWeight::Regular },
            if sel { fg_primary } else { fg_secondary },
            bg,
        );
        if resp.clicked() {
            ctrl.left_tab = tab;
        }
    }

    ui.painter().hline(
        rect.min.x..=rect.max.x,
        rect.min.y + top_h,
        Stroke::new(1.0, Color32::BLACK),
    );

    let content_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, rect.min.y + top_h + 1.0),
        rect.max,
    );

    match ctrl.left_tab {
        CoverDesignerLeftTab::Text => {
            // Left sub-nav (`MaterialContentText.qml`: `New text`, `Text effects`, `Text templates`).
            let rail_w = 88.0;
            let rail_rect = Rect::from_min_max(
                content_rect.min,
                Pos2::new(content_rect.min.x + rail_w, content_rect.max.y),
            );
            ui.painter().vline(
                rail_rect.max.x,
                content_rect.min.y..=content_rect.max.y,
                Stroke::new(1.0, Color32::BLACK),
            );
            for (idx, (sub, lbl)) in [
                (CoverDesignerTextSubTab::NewText, "New text"),
                (CoverDesignerTextSubTab::TextEffects, "Text effects"),
                (CoverDesignerTextSubTab::TextTemplates, "Text templates"),
            ]
            .iter()
            .enumerate()
            {
                let item_r = Rect::from_min_size(
                    Pos2::new(rail_rect.min.x + 6.0, rail_rect.min.y + 10.0 + (idx as f32) * 30.0),
                    Vec2::new(rail_w - 12.0, 26.0),
                );
                let active = ctrl.text_subtab == *sub;
                let resp = ui.interact(
                    item_r,
                    egui::Id::NULL.with(("ed_cover_text_sub", idx)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let bg = if active {
                    Color32::from_rgb(0x26, 0x26, 0x2A)
                } else if resp.hovered() {
                    Color32::from_rgb(0x1E, 0x1E, 0x22)
                } else {
                    panel_bg
                };
                if active || resp.hovered() {
                    ui.painter().rect_filled(item_r, CornerRadius::same(4), bg);
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(item_r.min.x + 6.0, item_r.center().y.round()),
                    lbl,
                    10.5,
                    if active { CtWeight::SemiBold } else { CtWeight::Regular },
                    if active { cyan } else { fg_secondary },
                    bg,
                );
                if resp.clicked() {
                    ctrl.text_subtab = *sub;
                }
            }

            let grid_rect = Rect::from_min_max(
                Pos2::new(rail_rect.max.x + 10.0, content_rect.min.y + 10.0),
                Pos2::new(content_rect.max.x - 10.0, content_rect.max.y - 10.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(grid_rect));
            egui::ScrollArea::vertical()
                .id_salt("ed_cover_text_grid_scroll")
                .max_height(grid_rect.height())
                .show(&mut child, |ui| {
                    let avail_w = grid_rect.width().max(120.0);
                    match ctrl.text_subtab {
                        CoverDesignerTextSubTab::NewText => {
                            let card_w = ((avail_w - 8.0) * 0.5).clamp(76.0, 118.0);
                            let (card_r, resp) =
                                ui.allocate_exact_size(Vec2::new(card_w, 72.0), Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let cbg = if resp.hovered() {
                                Color32::from_rgb(0x2D, 0x2D, 0x32)
                            } else {
                                Color32::from_rgb(0x23, 0x23, 0x27)
                            };
                            ui.painter().rect_filled(card_r, CornerRadius::same(8), cbg);
                            ui.painter().rect_stroke(
                                card_r,
                                CornerRadius::same(8),
                                Stroke::new(
                                    1.2,
                                    if resp.hovered() {
                                        cyan
                                    } else {
                                        Color32::from_rgb(0x36, 0x36, 0x3C)
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            cleartype_text.paint_center_w(
                                ui,
                                card_r.center(),
                                "Default text",
                                12.0,
                                CtWeight::SemiBold,
                                Color32::WHITE,
                                cbg,
                            );
                            if resp.clicked() {
                                ctrl.push_undo();
                                let new_id = ctrl.draft_config.add_default_text_layer();
                                ctrl.selected_layer_id = Some(new_id);
                                ctrl.text_input_focus_req = true;
                            }
                        }
                        CoverDesignerTextSubTab::TextEffects => {
                            let cols = 2_usize;
                            let gap = 8.0;
                            let card_w = ((avail_w - gap) / cols as f32).floor().max(72.0);
                            let card_h = 68.0;
                            for row_chunk in COVER_TEXT_EFFECT_PRESETS.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for preset in row_chunk {
                                        let (cr, resp) = ui.allocate_exact_size(
                                            Vec2::new(card_w, card_h),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        let cbg = Color32::from_rgb(0x23, 0x23, 0x27);
                                        ui.painter().rect_filled(cr, CornerRadius::same(8), cbg);
                                        if resp.hovered() {
                                            ui.painter().rect_stroke(
                                                cr,
                                                CornerRadius::same(8),
                                                Stroke::new(1.2, cyan),
                                                StrokeKind::Inside,
                                            );
                                        }
                                        let preview_center =
                                            Pos2::new(cr.center().x, cr.min.y + 27.0);
                                        if preset.bg_enabled {
                                            let pill = Rect::from_center_size(
                                                preview_center,
                                                Vec2::new(card_w - 22.0, 24.0),
                                            );
                                            ui.painter().rect_filled(
                                                pill,
                                                CornerRadius::same(4),
                                                Color32::from_rgba_unmultiplied(
                                                    preset.bg_color[0],
                                                    preset.bg_color[1],
                                                    preset.bg_color[2],
                                                    preset.bg_color[3],
                                                ),
                                            );
                                        }
                                        let fg = Color32::from_rgba_unmultiplied(
                                            preset.text_color[0],
                                            preset.text_color[1],
                                            preset.text_color[2],
                                            preset.text_color[3],
                                        );
                                        ui.painter().text(
                                            preview_center,
                                            Align2::CENTER_CENTER,
                                            preset.preview_text,
                                            FontId::new(14.0, FontFamily::Proportional),
                                            fg,
                                        );
                                        cleartype_text.paint_center_w(
                                            ui,
                                            Pos2::new(cr.center().x, cr.max.y - 12.0),
                                            preset.name,
                                            10.0,
                                            CtWeight::Regular,
                                            fg_secondary,
                                            cbg,
                                        );
                                        if resp.clicked() {
                                            ctrl.push_undo();
                                            if let Some(sid) = ctrl.selected_layer_id {
                                                if let Some(l) = ctrl
                                                    .draft_config
                                                    .text_layers
                                                    .iter_mut()
                                                    .find(|l| l.id == sid)
                                                {
                                                    apply_text_effect_preset(l, preset);
                                                }
                                            } else {
                                                let nid = ctrl
                                                    .draft_config
                                                    .add_effect_text_layer(preset);
                                                ctrl.selected_layer_id = Some(nid);
                                            }
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }
                        }
                        CoverDesignerTextSubTab::TextTemplates => {
                            paint_template_cards_grid(ui, avail_w, ctrl, cleartype_text, cyan, fg_secondary);
                        }
                    }
                });
        }
        CoverDesignerLeftTab::Templates => {
            let grid_rect = content_rect.shrink(12.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(grid_rect));
            egui::ScrollArea::vertical()
                .id_salt("ed_cover_tpl_grid_scroll")
                .max_height(grid_rect.height())
                .show(&mut child, |ui| {
                    paint_template_cards_grid(
                        ui,
                        grid_rect.width(),
                        ctrl,
                        cleartype_text,
                        cyan,
                        fg_secondary,
                    );
                });
        }
    }
}

fn paint_template_cards_grid(
    ui: &mut egui::Ui,
    avail_w: f32,
    ctrl: &mut CoverEditorController,
    cleartype_text: &mut ClearTypeTextCache,
    cyan: Color32,
    fg_secondary: Color32,
) {
    let cols = 2_usize;
    let gap = 8.0;
    let card_w = ((avail_w - gap) / cols as f32).floor().max(84.0);
    let card_h = 74.0;
    for chunk in COVER_TEMPLATE_PRESETS.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for tpl in chunk {
                let (cr, resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let cbg = Color32::from_rgb(0x23, 0x23, 0x27);
                ui.painter().rect_filled(cr, CornerRadius::same(8), cbg);
                let accent = Color32::from_rgb(
                    tpl.accent_rgb[0],
                    tpl.accent_rgb[1],
                    tpl.accent_rgb[2],
                );
                // Mini thumbnail schematic showing the template's headline/tag rhythm.
                let bar1 = Rect::from_center_size(
                    Pos2::new(cr.center().x, cr.min.y + 18.0),
                    Vec2::new(card_w * 0.42, 8.0),
                );
                let bar2 = Rect::from_center_size(
                    Pos2::new(cr.center().x, cr.min.y + 32.0),
                    Vec2::new(card_w * 0.68, 10.0),
                );
                ui.painter().rect_filled(bar1, CornerRadius::same(3), accent);
                ui.painter().rect_filled(
                    bar2,
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(cr.center().x, cr.max.y - 22.0),
                    tpl.name,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    cbg,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(cr.center().x, cr.max.y - 9.0),
                    tpl.subtitle,
                    9.5,
                    CtWeight::Regular,
                    fg_secondary,
                    cbg,
                );
                if resp.hovered() {
                    ui.painter().rect_stroke(
                        cr,
                        CornerRadius::same(8),
                        Stroke::new(1.2, cyan),
                        StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    ctrl.push_undo();
                    ctrl.selected_layer_id = ctrl.draft_config.apply_template(tpl.id);
                }
            }
        });
        ui.add_space(gap);
    }
}

/// Top text editor bar matching `CoverTextEditPanel.qml`:
/// - Row 1 (`32px`): live text box (`maxLength: 300`).
/// - Row 2 (`22px`): Font family, Size, B/I, Color, Shadow, Stroke, Background, Spacing, Delete.
#[allow(clippy::too_many_arguments)]
fn paint_cover_text_edit_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    ctrl: &mut CoverEditorController,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    modal_bg: Color32,
) {
    let Some(sel_id) = ctrl.selected_layer_id else {
        return;
    };
    let Some(layer_idx) = ctrl.draft_config.text_layers.iter().position(|l| l.id == sel_id) else {
        return;
    };

    // Row 1 (`32px`, `text_content_panel`, `#1A1A1C`, `r=4`).
    let input_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 32.0));
    let input_bg = Color32::from_rgb(0x18, 0x18, 0x1B);
    ui.painter()
        .rect_filled(input_rect, CornerRadius::same(4), input_bg);
    ui.painter().rect_stroke(
        input_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x3A)),
        StrokeKind::Inside,
    );

    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(input_rect.shrink2(Vec2::new(8.0, 5.0))),
    );
    let te_id = egui::Id::NULL.with("ed_cover_design_text_input");
    let before_text = ctrl.draft_config.text_layers[layer_idx].text.clone();
    let te = egui::TextEdit::singleline(&mut ctrl.draft_config.text_layers[layer_idx].text)
        .id(te_id)
        .frame(egui::Frame::NONE)
        .font(FontId::new(12.0, FontFamily::Proportional))
        .text_color(Color32::from_rgb(0xF0, 0xF0, 0xF4));
    let te_resp = child.add_sized(Vec2::new(input_rect.width() - 16.0, 20.0), te);
    if ctrl.text_input_focus_req {
        te_resp.request_focus();
        ctrl.text_input_focus_req = false;
    }
    let sanitized = sanitize_cover_text_input(&ctrl.draft_config.text_layers[layer_idx].text);
    if sanitized != ctrl.draft_config.text_layers[layer_idx].text {
        ctrl.draft_config.text_layers[layer_idx].text = sanitized;
    }
    if ctrl.draft_config.text_layers[layer_idx].text != before_text && te_resp.gained_focus() {
        // Snapshot before editing.
    }

    // Row 2 (`22px`, `text_menu_panel`, `topMargin: 8`, `spacing: 6`).
    let row_y = input_rect.max.y + 8.0;
    let btn_h = 22.0;
    let mut x = rect.min.x;
    let pill_bg = Color32::from_rgb(0x34, 0x34, 0x38);
    let pill_active_bg = Color32::from_rgb(0x46, 0x46, 0x4D);
    let fg = Color32::from_rgb(0xEB, 0xEB, 0xF0);

    let layer_snap = ctrl.draft_config.text_layers[layer_idx].clone();

    // 1. Font dropdown pill (`108×22`).
    let font_r = Rect::from_min_size(Pos2::new(x, row_y), Vec2::new(108.0, btn_h));
    let font_open = ctrl.text_popup == Some(CoverTextPopup::Font);
    let font_resp = ui.interact(font_r, egui::Id::NULL.with("ed_cov_tb_font"), Sense::click());
    if font_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fbg = if font_open || font_resp.hovered() { pill_active_bg } else { pill_bg };
    ui.painter().rect_filled(font_r, CornerRadius::same(4), fbg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(font_r.min.x + 8.0, font_r.center().y.round()),
        &layer_snap.font_family,
        11.0,
        CtWeight::Regular,
        fg,
        fbg,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(font_r.max.x - 10.0, font_r.center().y.round()),
        "v",
        9.5,
        CtWeight::Regular,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
        fbg,
    );
    if font_resp.clicked() {
        ctrl.text_popup = if font_open { None } else { Some(CoverTextPopup::Font) };
        ctrl.text_popup_anchor = Some(font_r);
    }
    x = font_r.max.x + 6.0;

    // 2. Font size `- / size / +` compact stepper (`66×22`).
    let sz_r = Rect::from_min_size(Pos2::new(x, row_y), Vec2::new(66.0, btn_h));
    ui.painter().rect_filled(sz_r, CornerRadius::same(4), pill_bg);
    let dec_r = Rect::from_min_size(sz_r.min, Vec2::new(18.0, btn_h));
    let inc_r = Rect::from_min_size(Pos2::new(sz_r.max.x - 18.0, sz_r.min.y), Vec2::new(18.0, btn_h));
    let dec_resp = ui.interact(dec_r, egui::Id::NULL.with("ed_cov_tb_sz_dec"), Sense::click());
    let inc_resp = ui.interact(inc_r, egui::Id::NULL.with("ed_cov_tb_sz_inc"), Sense::click());
    if dec_resp.hovered() || inc_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_center_w(ui, dec_r.center(), "-", 12.0, CtWeight::SemiBold, fg, pill_bg);
    cleartype_text.paint_center_w(
        ui,
        sz_r.center(),
        &format!("{}", layer_snap.font_size.round() as i32),
        10.5,
        CtWeight::Medium,
        fg,
        pill_bg,
    );
    cleartype_text.paint_center_w(ui, inc_r.center(), "+", 11.5, CtWeight::SemiBold, fg, pill_bg);
    if dec_resp.clicked() {
        ctrl.push_undo();
        let l = &mut ctrl.draft_config.text_layers[layer_idx];
        l.font_size = (l.font_size - 4.0).clamp(12.0, 160.0);
    }
    if inc_resp.clicked() {
        ctrl.push_undo();
        let l = &mut ctrl.draft_config.text_layers[layer_idx];
        l.font_size = (l.font_size + 4.0).clamp(12.0, 160.0);
    }
    x = sz_r.max.x + 6.0;

    // 3. Color swatch (`22×22`).
    let col_r = Rect::from_min_size(Pos2::new(x, row_y), Vec2::splat(btn_h));
    let col_open = ctrl.text_popup == Some(CoverTextPopup::Color);
    let col_resp = ui.interact(col_r, egui::Id::NULL.with("ed_cov_tb_color"), Sense::click());
    if col_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let tc = Color32::from_rgba_unmultiplied(
        layer_snap.text_color[0],
        layer_snap.text_color[1],
        layer_snap.text_color[2],
        layer_snap.text_color[3],
    );
    ui.painter().rect_filled(col_r, CornerRadius::same(4), tc);
    ui.painter().rect_stroke(
        col_r,
        CornerRadius::same(4),
        Stroke::new(
            1.0,
            if col_open {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 55)
            },
        ),
        StrokeKind::Inside,
    );
    if col_resp.clicked() {
        ctrl.text_popup = if col_open { None } else { Some(CoverTextPopup::Color) };
        ctrl.text_popup_anchor = Some(col_r);
    }
    x = col_r.max.x + 6.0;

    // 4. Bold (`B`) & Italic (`I`) quick toggles (`22×22` each).
    for (tag, glyph, active, is_bold) in [
        ("ed_cov_tb_bold", "B", layer_snap.bold, true),
        ("ed_cov_tb_italic", "I", layer_snap.italic, false),
    ] {
        let br = Rect::from_min_size(Pos2::new(x, row_y), Vec2::splat(btn_h));
        let resp = ui.interact(br, egui::Id::NULL.with(tag), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if active {
            Color32::from_rgb(0x24, 0x4E, 0x52)
        } else if resp.hovered() {
            pill_active_bg
        } else {
            pill_bg
        };
        ui.painter().rect_filled(br, CornerRadius::same(4), bg);
        cleartype_text.paint_center_w(
            ui,
            br.center(),
            glyph,
            11.0,
            CtWeight::SemiBold,
            if active { rgb(EditorPalette::BRAND_CYAN) } else { fg },
            bg,
        );
        if resp.clicked() {
            ctrl.push_undo();
            let l = &mut ctrl.draft_config.text_layers[layer_idx];
            if is_bold {
                l.bold = !l.bold;
            } else {
                l.italic = !l.italic;
            }
        }
        x = br.max.x + 4.0;
    }
    x += 2.0;

    // 5. CapCut style pills: `Shadow`, `Stroke`, `Background`, `Spacing` (`CoverTextEditPanel.qml`).
    let pills: [(&str, &str, CoverTextPopup, Option<Color32>, bool); 4] = [
        (
            "ed_cov_tb_shadow",
            "Shadow",
            CoverTextPopup::Shadow,
            layer_snap.shadow_enabled.then_some(Color32::from_rgba_unmultiplied(
                layer_snap.shadow_color[0],
                layer_snap.shadow_color[1],
                layer_snap.shadow_color[2],
                255,
            )),
            layer_snap.shadow_enabled,
        ),
        (
            "ed_cov_tb_stroke",
            "Stroke",
            CoverTextPopup::Stroke,
            layer_snap.stroke_enabled.then_some(Color32::from_rgba_unmultiplied(
                layer_snap.stroke_color[0],
                layer_snap.stroke_color[1],
                layer_snap.stroke_color[2],
                255,
            )),
            layer_snap.stroke_enabled,
        ),
        (
            "ed_cov_tb_bg",
            "Background",
            CoverTextPopup::Background,
            layer_snap.bg_enabled.then_some(Color32::from_rgba_unmultiplied(
                layer_snap.bg_color[0],
                layer_snap.bg_color[1],
                layer_snap.bg_color[2],
                255,
            )),
            layer_snap.bg_enabled,
        ),
        (
            "ed_cov_tb_spacing",
            "Spacing",
            CoverTextPopup::Spacing,
            None,
            false,
        ),
    ];

    for (tag, label, pop, dot_color, is_on) in pills {
        let lbl_w = cleartype_text.measure_width(ui, label, 10.5, CtWeight::Regular, fg, pill_bg);
        let has_dot = pop != CoverTextPopup::Spacing;
        let pw = (if has_dot { 22.0 } else { 14.0 } + lbl_w.ceil()).round();
        if x + pw + 26.0 > rect.max.x {
            break;
        }
        let pr = Rect::from_min_size(Pos2::new(x, row_y), Vec2::new(pw, btn_h));
        let open = ctrl.text_popup == Some(pop);
        let resp = ui.interact(pr, egui::Id::NULL.with(tag), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if open || resp.hovered() { pill_active_bg } else { pill_bg };
        ui.painter().rect_filled(pr, CornerRadius::same(4), bg);
        if has_dot {
            let dot_c = Pos2::new(pr.min.x + 10.0, pr.center().y);
            if let Some(dc) = dot_color {
                ui.painter().circle_filled(dot_c, 4.5, dc);
                ui.painter().circle_stroke(
                    dot_c,
                    4.5,
                    Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
                );
            } else {
                ui.painter().circle_stroke(
                    dot_c,
                    4.5,
                    Stroke::new(1.0, Color32::from_rgb(0x88, 0x88, 0x92)),
                );
                ui.painter().line_segment(
                    [Pos2::new(dot_c.x - 3.0, dot_c.y + 3.0), Pos2::new(dot_c.x + 3.0, dot_c.y - 3.0)],
                    Stroke::new(1.0, Color32::from_rgb(0x88, 0x88, 0x92)),
                );
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(pr.min.x + 18.0, pr.center().y.round()),
                label,
                10.5,
                if is_on { CtWeight::Medium } else { CtWeight::Regular },
                fg,
                bg,
            );
        } else {
            cleartype_text.paint_center_w(
                ui,
                pr.center(),
                label,
                10.5,
                CtWeight::Regular,
                fg,
                bg,
            );
        }
        if resp.clicked() {
            ctrl.text_popup = if open { None } else { Some(pop) };
            ctrl.text_popup_anchor = Some(pr);
        }
        x = pr.max.x + 5.0;
    }

    // 6. Right-aligned delete selected text layer button (`22×22`).
    let del_r = Rect::from_min_size(Pos2::new(rect.max.x - 22.0, row_y), Vec2::splat(btn_h));
    let del_resp = ui.interact(del_r, egui::Id::NULL.with("ed_cov_tb_del_layer"), Sense::click());
    if del_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(del_r, CornerRadius::same(4), Color32::from_rgb(0x4A, 0x26, 0x28));
    } else {
        ui.painter().rect_filled(del_r, CornerRadius::same(4), modal_bg);
    }
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(
        editor_icons.th_cover_del.id(),
        Rect::from_center_size(del_r.center(), Vec2::splat(13.0)),
        uv,
        Color32::WHITE,
    );
    if del_resp.clicked() {
        ctrl.push_undo();
        ctrl.draft_config.delete_layer(sel_id);
        ctrl.text_popup = None;
        ctrl.keep_selection_valid();
    }
}

/// Interactive floating popover for Font / Color / Shadow / Stroke / Background / Spacing.
fn paint_cover_text_toolbar_popover(
    ui: &egui::Ui,
    parent_rect: Rect,
    ctrl: &mut CoverEditorController,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(pop) = ctrl.text_popup else {
        return;
    };
    let Some(anchor) = ctrl.text_popup_anchor else {
        ctrl.text_popup = None;
        return;
    };
    let Some(sel_id) = ctrl.selected_layer_id else {
        ctrl.text_popup = None;
        return;
    };
    let Some(layer_idx) = ctrl.draft_config.text_layers.iter().position(|l| l.id == sel_id) else {
        ctrl.text_popup = None;
        return;
    };

    let (pw, ph) = match pop {
        CoverTextPopup::Font => (148.0, (COVER_FONT_FAMILIES.len() as f32) * 24.0 + 10.0),
        CoverTextPopup::Color => (188.0, 88.0),
        CoverTextPopup::Shadow => (208.0, 148.0),
        CoverTextPopup::Stroke => (208.0, 128.0),
        CoverTextPopup::Background => (208.0, 148.0),
        CoverTextPopup::Spacing => (224.0, 96.0),
    };
    let px = (anchor.center().x - pw * 0.5)
        .clamp(parent_rect.min.x + 8.0, (parent_rect.max.x - pw - 8.0).max(parent_rect.min.x + 8.0))
        .round();
    let py = (anchor.max.y + 4.0)
        .clamp(parent_rect.min.y + 8.0, (parent_rect.max.y - ph - 8.0).max(parent_rect.min.y + 8.0))
        .round();
    let pop_rect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pw, ph));

    let clicked_outside = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
    });
    if clicked_outside {
        ctrl.text_popup = None;
        return;
    }

    let bg = Color32::from_rgb(0x28, 0x28, 0x2C);
    let fg = Color32::from_rgb(0xEB, 0xEB, 0xF0);
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close_pop = false;

    egui::Area::new(egui::Id::NULL.with("ed_cover_text_popover"))
        .order(egui::Order::Debug)
        .fixed_pos(pop_rect.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(pop_rect.size(), Sense::hover());
            paint_lv_menu_surface(ui.painter(), r, 6);
            match pop {
                CoverTextPopup::Font => {
                    for (i, &ff) in COVER_FONT_FAMILIES.iter().enumerate() {
                        let rr = Rect::from_min_size(
                            Pos2::new(r.min.x + 4.0, r.min.y + 5.0 + (i as f32) * 24.0),
                            Vec2::new(r.width() - 8.0, 24.0),
                        );
                        let resp = ui.interact(rr, egui::Id::NULL.with(("ed_cov_ff", i)), Sense::click());
                        let is_cur = ctrl.draft_config.text_layers[layer_idx].font_family == ff;
                        let rbg = if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            Color32::from_rgb(0x3B, 0x3B, 0x42)
                        } else {
                            bg
                        };
                        if resp.hovered() {
                            ui.painter().rect_filled(rr, CornerRadius::same(4), rbg);
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rr.min.x + 8.0, rr.center().y.round()),
                            ff,
                            11.0,
                            if is_cur { CtWeight::SemiBold } else { CtWeight::Regular },
                            if is_cur { cyan } else { fg },
                            rbg,
                        );
                        if resp.clicked() {
                            ctrl.push_undo();
                            ctrl.draft_config.text_layers[layer_idx].font_family = ff.to_owned();
                            close_pop = true;
                        }
                    }
                }
                CoverTextPopup::Color => {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.min.y + 14.0),
                        "Text color",
                        10.5,
                        CtWeight::Medium,
                        fg,
                        bg,
                    );
                    if let Some(col) = paint_color_swatch_grid(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.min.y + 28.0),
                        ctrl.draft_config.text_layers[layer_idx].text_color,
                        "ed_cov_txt_col",
                    ) {
                        ctrl.push_undo();
                        ctrl.draft_config.text_layers[layer_idx].text_color = col;
                    }
                }
                CoverTextPopup::Shadow => {
                    let en = ctrl.draft_config.text_layers[layer_idx].shadow_enabled;
                    if paint_popover_enable_row(
                        ui,
                        r,
                        "Enable shadow",
                        en,
                        "ed_cov_sh_en",
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.push_undo();
                        ctrl.draft_config.text_layers[layer_idx].shadow_enabled = !en;
                    }
                    if let Some(col) = paint_color_swatch_grid(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.min.y + 34.0),
                        ctrl.draft_config.text_layers[layer_idx].shadow_color,
                        "ed_cov_sh_col",
                    ) {
                        ctrl.push_undo();
                        let l = &mut ctrl.draft_config.text_layers[layer_idx];
                        l.shadow_enabled = true;
                        l.shadow_color = [col[0], col[1], col[2], 210];
                    }
                    let mut dist = ctrl.draft_config.text_layers[layer_idx].shadow_distance;
                    if paint_popover_slider(
                        ui,
                        Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.min.y + 98.0), Vec2::new(r.width() - 20.0, 20.0)),
                        "Distance",
                        &mut dist,
                        0.0..=100.0,
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.draft_config.text_layers[layer_idx].shadow_distance = dist;
                    }
                }
                CoverTextPopup::Stroke => {
                    let en = ctrl.draft_config.text_layers[layer_idx].stroke_enabled;
                    if paint_popover_enable_row(
                        ui,
                        r,
                        "Enable stroke",
                        en,
                        "ed_cov_st_en",
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.push_undo();
                        ctrl.draft_config.text_layers[layer_idx].stroke_enabled = !en;
                    }
                    if let Some(col) = paint_color_swatch_grid(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.min.y + 34.0),
                        ctrl.draft_config.text_layers[layer_idx].stroke_color,
                        "ed_cov_st_col",
                    ) {
                        ctrl.push_undo();
                        let l = &mut ctrl.draft_config.text_layers[layer_idx];
                        l.stroke_enabled = true;
                        l.stroke_color = col;
                    }
                    let mut thick = ctrl.draft_config.text_layers[layer_idx].stroke_width;
                    if paint_popover_slider(
                        ui,
                        Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.min.y + 94.0), Vec2::new(r.width() - 20.0, 20.0)),
                        "Thickness",
                        &mut thick,
                        0.0..=100.0,
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.draft_config.text_layers[layer_idx].stroke_width = thick;
                    }
                }
                CoverTextPopup::Background => {
                    let en = ctrl.draft_config.text_layers[layer_idx].bg_enabled;
                    if paint_popover_enable_row(
                        ui,
                        r,
                        "Enable background",
                        en,
                        "ed_cov_bg_en",
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.push_undo();
                        ctrl.draft_config.text_layers[layer_idx].bg_enabled = !en;
                    }
                    if let Some(col) = paint_color_swatch_grid(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.min.y + 34.0),
                        ctrl.draft_config.text_layers[layer_idx].bg_color,
                        "ed_cov_bg_col",
                    ) {
                        ctrl.push_undo();
                        let l = &mut ctrl.draft_config.text_layers[layer_idx];
                        l.bg_enabled = true;
                        l.bg_color = [col[0], col[1], col[2], 228];
                    }
                    let mut rad = ctrl.draft_config.text_layers[layer_idx].bg_radius;
                    if paint_popover_slider(
                        ui,
                        Rect::from_min_size(Pos2::new(r.min.x + 10.0, r.min.y + 98.0), Vec2::new(r.width() - 20.0, 20.0)),
                        "Radius",
                        &mut rad,
                        0.0..=100.0,
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.draft_config.text_layers[layer_idx].bg_radius = rad;
                    }
                }
                CoverTextPopup::Spacing => {
                    let y0 = r.min.y + 10.0;
                    ui.painter().image(
                        editor_icons.cover_letter_spacing.id(),
                        Rect::from_min_size(Pos2::new(r.min.x + 8.0, y0), Vec2::splat(20.0)),
                        uv,
                        Color32::WHITE,
                    );
                    let mut ls = ctrl.draft_config.text_layers[layer_idx].letter_spacing;
                    if paint_popover_slider(
                        ui,
                        Rect::from_min_size(Pos2::new(r.min.x + 32.0, y0), Vec2::new(r.width() - 42.0, 20.0)),
                        "",
                        &mut ls,
                        -10.0..=60.0,
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.draft_config.text_layers[layer_idx].letter_spacing = ls;
                    }
                    let y1 = y0 + 26.0;
                    ui.painter().image(
                        editor_icons.cover_line_spacing.id(),
                        Rect::from_min_size(Pos2::new(r.min.x + 8.0, y1), Vec2::splat(20.0)),
                        uv,
                        Color32::WHITE,
                    );
                    let mut lns = ctrl.draft_config.text_layers[layer_idx].line_spacing;
                    if paint_popover_slider(
                        ui,
                        Rect::from_min_size(Pos2::new(r.min.x + 32.0, y1), Vec2::new(r.width() - 42.0, 20.0)),
                        "",
                        &mut lns,
                        -10.0..=60.0,
                        cleartype_text,
                        bg,
                    ) {
                        ctrl.draft_config.text_layers[layer_idx].line_spacing = lns;
                    }
                    // Alignment segmented buttons (`Left`, `Center`, `Right`).
                    let ay = y1 + 28.0;
                    let aw = ((r.width() - 24.0) / 3.0).floor();
                    for (idx, (al, lbl)) in [
                        (CoverTextAlign::Left, "Left"),
                        (CoverTextAlign::Center, "Center"),
                        (CoverTextAlign::Right, "Right"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let ar = Rect::from_min_size(
                            Pos2::new(r.min.x + 10.0 + (idx as f32) * (aw + 2.0), ay),
                            Vec2::new(aw, 22.0),
                        );
                        let is_a = ctrl.draft_config.text_layers[layer_idx].align == *al;
                        let resp = ui.interact(ar, egui::Id::NULL.with(("ed_cov_al", idx)), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let abg = if is_a {
                            Color32::from_rgb(0x24, 0x4E, 0x52)
                        } else {
                            Color32::from_rgb(0x36, 0x36, 0x3C)
                        };
                        ui.painter().rect_filled(ar, CornerRadius::same(4), abg);
                        cleartype_text.paint_center_w(
                            ui,
                            ar.center(),
                            lbl,
                            10.0,
                            if is_a { CtWeight::SemiBold } else { CtWeight::Regular },
                            if is_a { cyan } else { fg },
                            abg,
                        );
                        if resp.clicked() {
                            ctrl.push_undo();
                            ctrl.draft_config.text_layers[layer_idx].align = *al;
                        }
                    }
                }
            }
        });

    if close_pop {
        ctrl.text_popup = None;
    }
}

fn paint_popover_enable_row(
    ui: &egui::Ui,
    panel_r: Rect,
    label: &str,
    enabled: bool,
    id_str: &'static str,
    cleartype_text: &mut ClearTypeTextCache,
    bg: Color32,
) -> bool {
    let row = Rect::from_min_size(
        Pos2::new(panel_r.min.x + 10.0, panel_r.min.y + 8.0),
        Vec2::new(panel_r.width() - 20.0, 20.0),
    );
    let resp = ui.interact(row, egui::Id::NULL.with(id_str), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row.min.x, row.center().y),
        label,
        10.5,
        CtWeight::Medium,
        Color32::from_rgb(0xEB, 0xEB, 0xF0),
        bg,
    );
    let pill = Rect::from_min_size(Pos2::new(row.max.x - 28.0, row.min.y + 3.0), Vec2::new(28.0, 14.0));
    ui.painter().rect_filled(
        pill,
        CornerRadius::same(7),
        if enabled {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0x46, 0x46, 0x4E)
        },
    );
    let knob_x = if enabled { pill.max.x - 7.0 } else { pill.min.x + 7.0 };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, pill.center().y), 5.0, Color32::WHITE);
    resp.clicked()
}

fn paint_color_swatch_grid(
    ui: &egui::Ui,
    origin: Pos2,
    current: [u8; 4],
    id_prefix: &'static str,
) -> Option<[u8; 4]> {
    let mut picked = None;
    for (idx, &rgba) in COLOR_SWATCHES.iter().enumerate() {
        let col = idx % 6;
        let row = idx / 6;
        let sr = Rect::from_min_size(
            Pos2::new(origin.x + (col as f32) * 28.0, origin.y + (row as f32) * 26.0),
            Vec2::splat(22.0),
        );
        let resp = ui.interact(sr, egui::Id::NULL.with((id_prefix, idx)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let c = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], 255);
        ui.painter().rect_filled(sr, CornerRadius::same(4), c);
        let selected = current[0] == rgba[0] && current[1] == rgba[1] && current[2] == rgba[2];
        ui.painter().rect_stroke(
            sr,
            CornerRadius::same(4),
            Stroke::new(
                if selected { 1.6 } else { 0.8 },
                if selected {
                    rgb(EditorPalette::BRAND_CYAN)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 45)
                },
            ),
            StrokeKind::Inside,
        );
        if resp.clicked() {
            picked = Some(rgba);
        }
    }
    picked
}

fn paint_popover_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    cleartype_text: &mut ClearTypeTextCache,
    bg: Color32,
) -> bool {
    let label_w = if label.is_empty() { 0.0 } else { 58.0 };
    if !label.is_empty() {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(rect.min.x, rect.center().y),
            label,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0xB4, 0xB4, 0xBC),
            bg,
        );
    }
    let track = Rect::from_min_size(
        Pos2::new(rect.min.x + label_w, rect.center().y - 2.0),
        Vec2::new((rect.width() - label_w - 28.0).max(40.0), 4.0),
    );
    let hit = track.expand2(Vec2::new(4.0, 8.0));
    let resp = ui.interact(
        hit,
        egui::Id::NULL.with(("ed_cov_slider", label, rect.min.y as i32)),
        Sense::click_and_drag(),
    );
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut changed = false;
    let lo = *range.start();
    let hi = *range.end();
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0);
            let nv = lo + t * (hi - lo);
            if (nv - *value).abs() > 0.05 {
                *value = nv;
                changed = true;
            }
        }
    }
    let frac = ((*value - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
    ui.painter()
        .rect_filled(track, CornerRadius::same(2), Color32::from_rgb(0x46, 0x46, 0x4E));
    ui.painter().rect_filled(
        Rect::from_min_size(track.min, Vec2::new(track.width() * frac, track.height())),
        CornerRadius::same(2),
        rgb(EditorPalette::BRAND_CYAN),
    );
    ui.painter().circle_filled(
        Pos2::new(track.min.x + track.width() * frac, track.center().y),
        5.0,
        Color32::WHITE,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(rect.max.x - 12.0, rect.center().y),
        &format!("{}", value.round() as i32),
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0xD4, 0xD4, 0xDC),
        bg,
    );
    changed
}

/// Interactive Cover canvas (`CoverEditorPanel.qml` + `CoverEditorControl.qml`):
/// paints all `CoverTextLayer` items live on `render_rect`, supports click-to-select, drag-to-move
/// with CapCut cyan `#00C1CD` center/edge snap guides (`lineV/H/L/R/T/B`), corner scaling, and
/// top-right `btnSegmentDel.svg` layer deletion.
fn paint_and_interact_cover_canvas_layers(
    ui: &egui::Ui,
    render_rect: Rect,
    ctrl: &mut CoverEditorController,
    editor_icons: &EditorIconTextures,
) {
    let p = ui.painter().with_clip_rect(render_rect);
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let scale_ref = (render_rect.height() / 420.0).clamp(0.45, 2.0);

    // Background click clears selection (`CoverDesignerView.qml`).
    let bg_resp = ui.interact(
        render_rect,
        egui::Id::NULL.with("ed_cover_canvas_bg"),
        Sense::click(),
    );

    let mut layer_rects: Vec<(u64, Rect)> = Vec::with_capacity(ctrl.draft_config.text_layers.len());
    for layer in &ctrl.draft_config.text_layers {
        let px_size = (layer.font_size * layer.scale * scale_ref).clamp(10.0, 180.0);
        let font_id = FontId::new(px_size, FontFamily::Proportional);
        let lines: Vec<&str> = if layer.text.is_empty() {
            vec![" "]
        } else {
            layer.text.split('\n').collect()
        };
        let line_h = px_size * (1.18 + layer.line_spacing * 0.012).clamp(0.9, 2.5);
        let mut max_w = 24.0_f32;
        for line in &lines {
            let galley = ui.fonts_mut(|f| {
                f.layout_no_wrap((*line).to_owned(), font_id.clone(), Color32::WHITE)
            });
            let extra = (line.chars().count().saturating_sub(1) as f32)
                * (layer.letter_spacing * 0.16 * scale_ref);
            max_w = max_w.max(galley.size().x + extra.max(0.0));
        }
        let total_h = (lines.len() as f32) * line_h;
        let pad_x = if layer.bg_enabled {
            (8.0 + layer.bg_pad_x * 0.28) * scale_ref
        } else {
            10.0 * scale_ref
        };
        let pad_y = if layer.bg_enabled {
            (4.0 + layer.bg_pad_y * 0.20) * scale_ref
        } else {
            6.0 * scale_ref
        };
        let cx = render_rect.min.x + layer.norm_x * render_rect.width();
        let cy = render_rect.min.y + layer.norm_y * render_rect.height();
        let box_rect = Rect::from_center_size(
            Pos2::new(cx, cy),
            Vec2::new((max_w + pad_x * 2.0).max(36.0), (total_h + pad_y * 2.0).max(24.0)),
        );
        layer_rects.push((layer.id, box_rect));

        // 1. Optional Background box.
        if layer.bg_enabled {
            let r_px = (layer.bg_radius * 0.28 * scale_ref).clamp(0.0, box_rect.height() * 0.5);
            p.rect_filled(
                box_rect,
                CornerRadius::same(r_px.round() as u8),
                Color32::from_rgba_unmultiplied(
                    layer.bg_color[0],
                    layer.bg_color[1],
                    layer.bg_color[2],
                    layer.bg_color[3],
                ),
            );
        }

        // 2. Paint lines (shadow -> stroke -> fill).
        let text_c = Color32::from_rgba_unmultiplied(
            layer.text_color[0],
            layer.text_color[1],
            layer.text_color[2],
            layer.text_color[3],
        );
        let top_y = cy - total_h * 0.5 + line_h * 0.5;
        let (align2, anchor_x) = match layer.align {
            CoverTextAlign::Left => (Align2::LEFT_CENTER, box_rect.min.x + pad_x),
            CoverTextAlign::Center => (Align2::CENTER_CENTER, cx),
            CoverTextAlign::Right => (Align2::RIGHT_CENTER, box_rect.max.x - pad_x),
        };
        let sh_rad = layer.shadow_angle_deg.to_radians();
        let sh_dist = layer.shadow_distance * 0.14 * scale_ref;
        let sh_off = Vec2::new(sh_rad.cos() * sh_dist, -sh_rad.sin() * sh_dist);
        let sh_col = Color32::from_rgba_unmultiplied(
            layer.shadow_color[0],
            layer.shadow_color[1],
            layer.shadow_color[2],
            layer.shadow_color[3],
        );
        let st_r = (layer.stroke_width * 0.06 * scale_ref).clamp(1.0, 5.0);
        let st_col = Color32::from_rgba_unmultiplied(
            layer.stroke_color[0],
            layer.stroke_color[1],
            layer.stroke_color[2],
            layer.stroke_color[3],
        );

        for (li, line) in lines.iter().enumerate() {
            let pos = Pos2::new(anchor_x, top_y + (li as f32) * line_h);
            if layer.shadow_enabled {
                p.text(pos + sh_off, align2, *line, font_id.clone(), sh_col);
            }
            if layer.stroke_enabled {
                for &(ox, oy) in &[
                    (-st_r, 0.0),
                    (st_r, 0.0),
                    (0.0, -st_r),
                    (0.0, st_r),
                    (-st_r * 0.7, -st_r * 0.7),
                    (st_r * 0.7, -st_r * 0.7),
                    (-st_r * 0.7, st_r * 0.7),
                    (st_r * 0.7, st_r * 0.7),
                ] {
                    p.text(pos + Vec2::new(ox, oy), align2, *line, font_id.clone(), st_col);
                }
            }
            p.text(pos, align2, *line, font_id.clone(), text_c);
        }
    }

    // Interact layers from top-most to bottom-most.
    let mut clicked_any_layer = false;
    let mut delete_layer_req: Option<u64> = None;
    for &(lid, box_rect) in layer_rects.iter().rev() {
        let selected = ctrl.selected_layer_id == Some(lid);
        let hit_r = box_rect.intersect(render_rect);
        if !hit_r.is_positive() {
            continue;
        }
        let lresp = ui.interact(
            hit_r,
            egui::Id::NULL.with(("ed_cover_layer", lid)),
            Sense::click_and_drag(),
        );
        if lresp.hovered() && ctrl.layer_drag.is_none() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if lresp.clicked() {
            clicked_any_layer = true;
            ctrl.selected_layer_id = Some(lid);
        }
        if lresp.double_clicked() {
            clicked_any_layer = true;
            ctrl.selected_layer_id = Some(lid);
            ctrl.text_input_focus_req = true;
        }
        if lresp.drag_started() {
            clicked_any_layer = true;
            ctrl.selected_layer_id = Some(lid);
            let start_vals = ctrl
                .draft_config
                .text_layers
                .iter()
                .find(|l| l.id == lid)
                .map(|l| (l.norm_x, l.norm_y, l.scale));
            if let (Some(pos), Some((sx, sy, ss))) = (lresp.interact_pointer_pos(), start_vals) {
                ctrl.push_undo();
                ctrl.layer_drag = Some(CoverLayerDragState {
                    layer_id: lid,
                    kind: CoverLayerDragKind::Move,
                    start_pos: pos,
                    start_norm_x: sx,
                    start_norm_y: sy,
                    start_scale: ss,
                });
            }
        }

        if selected {
            p.rect_stroke(box_rect, CornerRadius::same(2), Stroke::new(1.2, cyan), StrokeKind::Outside);
            // Bottom-right scale handle.
            let scale_pt = box_rect.right_bottom();
            p.circle_filled(scale_pt, 5.0, Color32::WHITE);
            p.circle_stroke(scale_pt, 5.0, Stroke::new(1.0, cyan));
            let sc_resp = ui.interact(
                Rect::from_center_size(scale_pt, Vec2::splat(16.0)),
                egui::Id::NULL.with(("ed_cover_layer_scale", lid)),
                Sense::drag(),
            );
            if sc_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
            }
            if sc_resp.drag_started() {
                clicked_any_layer = true;
                let start_vals = ctrl
                    .draft_config
                    .text_layers
                    .iter()
                    .find(|l| l.id == lid)
                    .map(|l| (l.norm_x, l.norm_y, l.scale));
                if let (Some(pos), Some((sx, sy, ss))) = (sc_resp.interact_pointer_pos(), start_vals) {
                    ctrl.push_undo();
                    ctrl.layer_drag = Some(CoverLayerDragState {
                        layer_id: lid,
                        kind: CoverLayerDragKind::ScaleBottomRight,
                        start_pos: pos,
                        start_norm_x: sx,
                        start_norm_y: sy,
                        start_scale: ss,
                    });
                }
            }
            // Top-right `btnSegmentDel.svg` (`12×12`) quick delete handle.
            let del_r = Rect::from_center_size(box_rect.right_top(), Vec2::splat(14.0));
            ui.painter()
                .image(editor_icons.th_cover_del.id(), del_r, uv, Color32::WHITE);
            let del_resp = ui.interact(
                del_r,
                egui::Id::NULL.with(("ed_cover_layer_del", lid)),
                Sense::click(),
            );
            if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if del_resp.clicked() {
                clicked_any_layer = true;
                delete_layer_req = Some(lid);
            }
        }
    }

    if let Some(dlid) = delete_layer_req {
        ctrl.push_undo();
        ctrl.draft_config.delete_layer(dlid);
        ctrl.keep_selection_valid();
    } else if bg_resp.clicked() && !clicked_any_layer {
        ctrl.selected_layer_id = None;
        ctrl.text_popup = None;
    }

    // Active drag update + CapCut `CoverEditorPanel.qml:120-198` cyan snap guidelines!
    ctrl.snap_guides = SnapGuides::default();
    if let Some(dg) = ctrl.layer_drag {
        let down = ui.input(|i| i.pointer.primary_down());
        if !down {
            ctrl.layer_drag = None;
        } else if let Some(ptr) =
            ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()))
        {
            if let Some(layer) = ctrl
                .draft_config
                .text_layers
                .iter_mut()
                .find(|l| l.id == dg.layer_id)
            {
                match dg.kind {
                    CoverLayerDragKind::Move => {
                        let mut nx = (dg.start_norm_x
                            + (ptr.x - dg.start_pos.x) / render_rect.width().max(1.0))
                        .clamp(0.05, 0.95);
                        let mut ny = (dg.start_norm_y
                            + (ptr.y - dg.start_pos.y) / render_rect.height().max(1.0))
                        .clamp(0.05, 0.95);
                        if (nx - 0.5).abs() < 0.018 {
                            nx = 0.5;
                            ctrl.snap_guides.v_center = true;
                        } else if (nx - 0.08).abs() < 0.015 {
                            ctrl.snap_guides.left = true;
                        } else if (nx - 0.92).abs() < 0.015 {
                            ctrl.snap_guides.right = true;
                        }
                        if (ny - 0.5).abs() < 0.018 {
                            ny = 0.5;
                            ctrl.snap_guides.h_center = true;
                        } else if (ny - 0.08).abs() < 0.015 {
                            ctrl.snap_guides.top = true;
                        } else if (ny - 0.92).abs() < 0.015 {
                            ctrl.snap_guides.bottom = true;
                        }
                        layer.norm_x = nx;
                        layer.norm_y = ny;
                    }
                    CoverLayerDragKind::ScaleBottomRight => {
                        let delta = ((ptr.x - dg.start_pos.x) + (ptr.y - dg.start_pos.y)) / 180.0;
                        layer.scale = (dg.start_scale + delta).clamp(0.25, 3.5);
                    }
                }
            }
        }
    }

    // Paint active cyan snap guidelines (`CoverEditorPanel.qml:138-198`).
    if ctrl.snap_guides.v_center {
        p.vline(render_rect.center().x.round(), render_rect.y_range(), Stroke::new(1.0, cyan));
    }
    if ctrl.snap_guides.h_center {
        p.hline(render_rect.x_range(), render_rect.center().y.round(), Stroke::new(1.0, cyan));
    }
    if ctrl.snap_guides.left {
        p.vline(render_rect.min.x + 1.0, render_rect.y_range(), Stroke::new(1.0, cyan));
    }
    if ctrl.snap_guides.right {
        p.vline(render_rect.max.x - 1.0, render_rect.y_range(), Stroke::new(1.0, cyan));
    }
    if ctrl.snap_guides.top {
        p.hline(render_rect.x_range(), render_rect.min.y + 1.0, Stroke::new(1.0, cyan));
    }
    if ctrl.snap_guides.bottom {
        p.hline(render_rect.x_range(), render_rect.max.y - 1.0, Stroke::new(1.0, cyan));
    }
}

/// Crops `src` to `crop` and resamples cleanly with bilinear filtering to fit `max_edge` while
/// matching `target_aspect`.
pub(crate) fn crop_color_image_bilinear(
    src: &egui::ColorImage,
    crop: CoverCropRect,
    target_aspect: f32,
    max_edge: usize,
) -> egui::ColorImage {
    let crop = crop.clamped();
    let [sw, sh] = src.resolution();
    let sw_f = sw.max(1) as f32;
    let sh_f = sh.max(1) as f32;
    let ar = if target_aspect.is_finite() && target_aspect > 0.05 {
        target_aspect
    } else {
        (crop.width() * sw_f) / (crop.height() * sh_f).max(1.0)
    };
    let max_e = max_edge.clamp(64, 1920) as f32;
    let (dw, dh) = if ar >= 1.0 {
        (max_e.round() as usize, (max_e / ar).round().max(32.0) as usize)
    } else {
        ((max_e * ar).round().max(32.0) as usize, max_e.round() as usize)
    };

    let src_px = src.pixels();
    let mut out = vec![Color32::BLACK; dw * dh];
    let x_start = crop.left * sw_f;
    let y_start = crop.top * sh_f;
    let x_span = (crop.width() * sw_f).max(1.0);
    let y_span = (crop.height() * sh_f).max(1.0);

    for dy in 0..dh {
        let v = (dy as f32 + 0.5) / (dh as f32);
        let sy_f = (y_start + v * y_span - 0.5).clamp(0.0, (sh.saturating_sub(1)) as f32);
        let y0 = sy_f.floor() as usize;
        let y1 = (y0 + 1).min(sh.saturating_sub(1));
        let fy = sy_f - y0 as f32;
        for dx in 0..dw {
            let u = (dx as f32 + 0.5) / (dw as f32);
            let sx_f = (x_start + u * x_span - 0.5).clamp(0.0, (sw.saturating_sub(1)) as f32);
            let x0 = sx_f.floor() as usize;
            let x1 = (x0 + 1).min(sw.saturating_sub(1));
            let fx = sx_f - x0 as f32;

            let c00 = src_px[y0 * sw + x0];
            let c10 = src_px[y0 * sw + x1];
            let c01 = src_px[y1 * sw + x0];
            let c11 = src_px[y1 * sw + x1];
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;
            let r = (f32::from(c00.r()) * w00
                + f32::from(c10.r()) * w10
                + f32::from(c01.r()) * w01
                + f32::from(c11.r()) * w11)
                .round()
                .clamp(0.0, 255.0) as u8;
            let g = (f32::from(c00.g()) * w00
                + f32::from(c10.g()) * w10
                + f32::from(c01.g()) * w01
                + f32::from(c11.g()) * w11)
                .round()
                .clamp(0.0, 255.0) as u8;
            let b = (f32::from(c00.b()) * w00
                + f32::from(c10.b()) * w10
                + f32::from(c01.b()) * w01
                + f32::from(c11.b()) * w11)
                .round()
                .clamp(0.0, 255.0) as u8;
            out[dy * dw + dx] = Color32::from_rgb(r, g, b);
        }
    }
    egui::ColorImage::new([dw, dh], out)
}

/// Bakes the cropped base image + every `CoverTextLayer` (rounded background box, drop shadow,
/// outline stroke, and crisp antialiased text fill) into one final high-res `egui::ColorImage`.
pub fn bake_cover_image(
    base_source: &egui::ColorImage,
    config: &ProjectCoverConfig,
    aspect_ratio: f32,
) -> egui::ColorImage {
    let mut img = crop_color_image_bilinear(base_source, config.crop, aspect_ratio, 1280);
    let [w, h] = img.resolution();
    let scale_ref = (h as f32 / 420.0).clamp(0.5, 4.0);

    for layer in &config.text_layers {
        if layer.text.trim().is_empty() {
            continue;
        }
        composite_cover_text_layer(&mut img, w, h, layer, scale_ref);
    }
    img
}

fn composite_cover_text_layer(
    dst: &mut egui::ColorImage,
    w: usize,
    h: usize,
    layer: &CoverTextLayer,
    scale_ref: f32,
) {
    let px_size = (layer.font_size * layer.scale * scale_ref).clamp(14.0, 320.0);
    let Some((mw, mh, mask)) = rasterize_text_alpha_mask(layer, px_size) else {
        return;
    };
    if mw == 0 || mh == 0 {
        return;
    }

    let cx = (layer.norm_x * w as f32).round() as i32;
    let cy = (layer.norm_y * h as f32).round() as i32;
    let x0 = cx - (mw as i32) / 2;
    let y0 = cy - (mh as i32) / 2;

    // 1. Optional rounded background box.
    if layer.bg_enabled {
        let pad_x = ((10.0 + layer.bg_pad_x * 0.30) * scale_ref).round() as i32;
        let pad_y = ((6.0 + layer.bg_pad_y * 0.22) * scale_ref).round() as i32;
        let bx0 = x0 - pad_x;
        let by0 = y0 - pad_y;
        let bx1 = x0 + (mw as i32) + pad_x;
        let by1 = y0 + (mh as i32) + pad_y;
        let rad = (layer.bg_radius * 0.30 * scale_ref).clamp(0.0, ((by1 - by0) as f32) * 0.5);
        blend_rounded_rect(dst, w, h, bx0, by0, bx1, by1, rad, layer.bg_color);
    }

    // 2. Optional drop shadow.
    if layer.shadow_enabled {
        let sh_rad = layer.shadow_angle_deg.to_radians();
        let sh_dist = (layer.shadow_distance * 0.16 * scale_ref).round();
        let sx = x0 + (sh_rad.cos() * sh_dist).round() as i32;
        let sy = y0 - (sh_rad.sin() * sh_dist).round() as i32;
        blend_alpha_mask(dst, w, h, sx, sy, mw, mh, &mask, layer.shadow_color);
    }

    // 3. Optional outline stroke via circular dilation of `mask`.
    if layer.stroke_enabled {
        let sr = (layer.stroke_width * 0.08 * scale_ref).round().clamp(1.0, 12.0) as i32;
        let (dw, dh, dilated) = dilate_alpha_mask(mw, mh, &mask, sr);
        blend_alpha_mask(dst, w, h, x0 - sr, y0 - sr, dw, dh, &dilated, layer.stroke_color);
    }

    // 4. Crisp antialiased glyph fill.
    blend_alpha_mask(dst, w, h, x0, y0, mw, mh, &mask, layer.text_color);
}

fn dilate_alpha_mask(w: usize, h: usize, mask: &[u8], radius: i32) -> (usize, usize, Vec<u8>) {
    let r = radius.max(1);
    let pad = r as usize;
    let ow = w + pad * 2;
    let oh = h + pad * 2;
    let mut out = vec![0u8; ow * oh];
    let r2 = r * r;
    let mut offsets = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                offsets.push((dx, dy));
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let a = mask[y * w + x];
            if a == 0 {
                continue;
            }
            let cx = (x + pad) as i32;
            let cy = (y + pad) as i32;
            for &(dx, dy) in &offsets {
                let nx = (cx + dx) as usize;
                let ny = (cy + dy) as usize;
                let idx = ny * ow + nx;
                if a > out[idx] {
                    out[idx] = a;
                }
            }
        }
    }
    (ow, oh, out)
}

fn blend_alpha_mask(
    dst: &mut egui::ColorImage,
    dw: usize,
    dh: usize,
    x0: i32,
    y0: i32,
    mw: usize,
    mh: usize,
    mask: &[u8],
    rgba: [u8; 4],
) {
    let px = dst.pixels_mut();
    let base_a = f32::from(rgba[3]) / 255.0;
    for my in 0..mh {
        let dy = y0 + my as i32;
        if dy < 0 || dy >= dh as i32 {
            continue;
        }
        let row_d = (dy as usize) * dw;
        let row_m = my * mw;
        for mx in 0..mw {
            let dx = x0 + mx as i32;
            if dx < 0 || dx >= dw as i32 {
                continue;
            }
            let ma = mask[row_m + mx];
            if ma == 0 {
                continue;
            }
            let alpha = (f32::from(ma) / 255.0) * base_a;
            let inv = 1.0 - alpha;
            let dst_c = px[row_d + dx as usize];
            let r = (f32::from(rgba[0]) * alpha + f32::from(dst_c.r()) * inv).round() as u8;
            let g = (f32::from(rgba[1]) * alpha + f32::from(dst_c.g()) * inv).round() as u8;
            let b = (f32::from(rgba[2]) * alpha + f32::from(dst_c.b()) * inv).round() as u8;
            px[row_d + dx as usize] = Color32::from_rgb(r, g, b);
        }
    }
}

fn blend_rounded_rect(
    dst: &mut egui::ColorImage,
    dw: usize,
    dh: usize,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: f32,
    rgba: [u8; 4],
) {
    let px = dst.pixels_mut();
    let alpha = f32::from(rgba[3]) / 255.0;
    let inv = 1.0 - alpha;
    let cx0 = x0.max(0);
    let cy0 = y0.max(0);
    let cx1 = x1.min(dw as i32);
    let cy1 = y1.min(dh as i32);
    let rad = radius.max(0.0);
    for y in cy0..cy1 {
        let row = (y as usize) * dw;
        for x in cx0..cx1 {
            let mut inside = true;
            if rad > 0.5 {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                let lx = (x0 as f32 + rad - fx).max(0.0);
                let rx = (fx - (x1 as f32 - rad)).max(0.0);
                let ty = (y0 as f32 + rad - fy).max(0.0);
                let by = (fy - (y1 as f32 - rad)).max(0.0);
                let dx = lx.max(rx);
                let dy = ty.max(by);
                if dx * dx + dy * dy > rad * rad {
                    inside = false;
                }
            }
            if !inside {
                continue;
            }
            let dst_c = px[row + x as usize];
            let r = (f32::from(rgba[0]) * alpha + f32::from(dst_c.r()) * inv).round() as u8;
            let g = (f32::from(rgba[1]) * alpha + f32::from(dst_c.g()) * inv).round() as u8;
            let b = (f32::from(rgba[2]) * alpha + f32::from(dst_c.b()) * inv).round() as u8;
            px[row + x as usize] = Color32::from_rgb(r, g, b);
        }
    }
}

/// Rasterizes `layer.text` at `px_size` into a grayscale `[0..255]` antialiased alpha mask.
/// Uses native Windows GDI `CreateFontW` + `DrawTextW` into a 32-bit top-down DIB on Windows,
/// with a clean pure-Rust fallback on non-Windows targets.
#[cfg(target_os = "windows")]
fn rasterize_text_alpha_mask(layer: &CoverTextLayer, px_size: f32) -> Option<(usize, usize, Vec<u8>)> {
    use core::ffi::c_void;

    #[repr(C)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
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

    const TRANSPARENT: i32 = 1;
    const ANTIALIASED_QUALITY: u32 = 4;
    const DT_CENTER: u32 = 0x0001;
    const DT_RIGHT: u32 = 0x0002;
    const DT_CALCRECT: u32 = 0x0400;
    const DT_NOPREFIX: u32 = 0x0800;

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn DeleteDC(hdc: isize) -> i32;
        fn SelectObject(hdc: isize, h: isize) -> isize;
        fn DeleteObject(obj: isize) -> i32;
        fn SetBkMode(hdc: isize, mode: i32) -> i32;
        fn SetTextColor(hdc: isize, color: u32) -> u32;
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> isize;
        fn CreateDIBSection(
            hdc: isize,
            pbmi: *const BitmapInfo,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: isize,
            offset: u32,
        ) -> isize;
        fn GdiFlush() -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawTextW(
            hdc: isize,
            lpch_text: *const u16,
            cch_text: i32,
            lprc: *mut WinRect,
            format: u32,
        ) -> i32;
    }

    let text_w: Vec<u16> = layer.text.encode_utf16().collect();
    if text_w.is_empty() {
        return None;
    }
    let face_w: Vec<u16> = layer
        .font_family
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let align_flag = match layer.align {
        CoverTextAlign::Left => 0,
        CoverTextAlign::Center => DT_CENTER,
        CoverTextAlign::Right => DT_RIGHT,
    };

    unsafe {
        let hdc = CreateCompatibleDC(0);
        if hdc == 0 {
            return None;
        }
        let hfont = CreateFontW(
            -(px_size.round() as i32).max(12),
            0,
            0,
            0,
            if layer.bold { 700 } else { 400 },
            u32::from(layer.italic),
            u32::from(layer.underline),
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            ANTIALIASED_QUALITY,
            0,
            face_w.as_ptr(),
        );
        if hfont == 0 {
            DeleteDC(hdc);
            return None;
        }
        let old_font = SelectObject(hdc, hfont);
        let mut rc = WinRect {
            left: 0,
            top: 0,
            right: 2048,
            bottom: 2048,
        };
        DrawTextW(
            hdc,
            text_w.as_ptr(),
            text_w.len() as i32,
            &mut rc,
            DT_CALCRECT | DT_NOPREFIX | align_flag,
        );
        let pad = 8_i32;
        let bw = (rc.right - rc.left + pad * 2).clamp(16, 1600) as usize;
        let bh = (rc.bottom - rc.top + pad * 2).clamp(16, 1024) as usize;

        let bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: bw as i32,
                bi_height: -(bh as i32), // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: 0,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let hbmp = CreateDIBSection(hdc, &bmi, 0, &mut bits, 0, 0);
        if hbmp == 0 || bits.is_null() {
            SelectObject(hdc, old_font);
            DeleteObject(hfont);
            DeleteDC(hdc);
            return None;
        }
        let old_bmp = SelectObject(hdc, hbmp);
        std::ptr::write_bytes(bits as *mut u8, 0, bw * bh * 4);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, 0x00FF_FFFF);
        let mut draw_rc = WinRect {
            left: pad,
            top: pad,
            right: bw as i32 - pad,
            bottom: bh as i32 - pad,
        };
        DrawTextW(
            hdc,
            text_w.as_ptr(),
            text_w.len() as i32,
            &mut draw_rc,
            DT_NOPREFIX | align_flag,
        );
        GdiFlush();

        let src_slice = std::slice::from_raw_parts(bits as *const u8, bw * bh * 4);
        let mut mask = vec![0u8; bw * bh];
        for i in 0..(bw * bh) {
            let b = src_slice[i * 4];
            let g = src_slice[i * 4 + 1];
            let r = src_slice[i * 4 + 2];
            mask[i] = r.max(g).max(b);
        }

        SelectObject(hdc, old_bmp);
        DeleteObject(hbmp);
        SelectObject(hdc, old_font);
        DeleteObject(hfont);
        DeleteDC(hdc);
        Some((bw, bh, mask))
    }
}

#[cfg(not(target_os = "windows"))]
fn rasterize_text_alpha_mask(layer: &CoverTextLayer, px_size: f32) -> Option<(usize, usize, Vec<u8>)> {
    let chars = layer.text.chars().count().clamp(1, 48);
    let w = ((chars as f32) * px_size * 0.55).round().clamp(24.0, 1200.0) as usize;
    let h = (px_size * 1.2).round().clamp(18.0, 320.0) as usize;
    Some((w, h, vec![220u8; w * h]))
}

fn color_image_to_rgba_bytes(img: &egui::ColorImage) -> Vec<u8> {
    let px = img.pixels();
    let mut out = Vec::with_capacity(px.len() * 4);
    for c in px {
        out.push(c.r());
        out.push(c.g());
        out.push(c.b());
        out.push(c.a());
    }
    out
}

fn write_color_image_png(img: &egui::ColorImage, dst: &Path) -> bool {
    let [w, h] = img.resolution();
    if w == 0 || h == 0 {
        return false;
    }
    let px = img.pixels();
    let mut rgb = Vec::with_capacity(px.len() * 3);
    for c in px {
        rgb.push(c.r());
        rgb.push(c.g());
        rgb.push(c.b());
    }
    let png = encode_rgb_png_bytes(w as u32, h as u32, &rgb);
    write_file_atomic_with_bak(dst, &png).is_ok()
}

/// Computes the active project canvas aspect ratio (`width / height`) for Cover sizing.
#[must_use]
pub fn resolve_workspace_aspect_ratio(state: &EditorWorkspaceState) -> f32 {
    if let Some((w, h)) = state.timeline_canvas_dimensions() {
        if w > 0 && h > 0 {
            return (w as f32) / (h as f32);
        }
    }
    for clip in &state.timeline_clips {
        if let Some(asset) = state.media_by_id(clip.media_id) {
            if asset.width > 0 && asset.height > 0 {
                return (asset.width as f32) / (asset.height as f32);
            }
        }
    }
    16.0 / 9.0
}

#[must_use]
fn resolve_workspace_fps(state: &EditorWorkspaceState) -> f64 {
    let raw = state.details.frame_rate.trim();
    if let Some(num) = raw.split(|c: char| !c.is_ascii_digit() && c != '.').next() {
        if let Ok(fps) = num.parse::<f64>() {
            if fps.is_finite() && fps >= 1.0 && fps <= 240.0 {
                return fps;
            }
        }
    }
    30.0
}

/// Computes centered `PreserveAspectCrop` UV rect for painting a cover texture inside a square
/// `38×38` Timeline Cover tile without distortion (`MainTimeLineMainTrackInnerHeader.qml:464`).
#[must_use]
pub fn compute_cover_tile_aspect_crop_uv(src_w: f32, src_h: f32, dst_w: f32, dst_h: f32) -> Rect {
    if src_w <= 0.0 || src_h <= 0.0 || dst_w <= 0.0 || dst_h <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let src_ar = src_w / src_h;
    let dst_ar = dst_w / dst_h;
    if (src_ar - dst_ar).abs() < 1e-4 {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
    } else if src_ar > dst_ar {
        let keep = (dst_ar / src_ar).clamp(0.05, 1.0);
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let keep = (src_ar / dst_ar).clamp(0.05, 1.0);
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}
