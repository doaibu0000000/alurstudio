//! Single-step Timeline Cover controller: manages `"Select a cover"` (`Select from video` | `Local`
//! -> direct `Save`), Timeline `Cover` tile thumbnail cache, live Player hover preview
//! (`showCoverPreview`), `"Delete current cover?"` confirmation modal, and cover PNG persistence
//! synced to Home `draft_cover.png` and Export.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use capcut_core::editor::{EditorPalette, MediaAssetKind};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use media::RgbaFrame;
use ::timeline::{
    COVER_DELETE_BODY, COVER_DELETE_CONFIRM, COVER_DELETE_TITLE, CoverCropRect, CoverSourceKind,
    EditorWorkspaceState, ProjectCoverConfig, draft_cover_path_for, save_project_atomic,
    write_file_atomic_with_bak,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::cover_selector::{
    CoverSelectionResult, CoverSelectorState, decode_single_frame_png,
    generate_blank_cover_canvas, resolve_visual_clip_at, show_cover_selector_dialog,
};
use crate::editor_icons::EditorIconTextures;
use crate::project_persistence::{center_crop_resize_rgba_to_rgb, encode_rgb_png_bytes};

const DELETE_MODAL_W: f32 = 280.0;
const DELETE_MODAL_H: f32 = 216.0;

/// Active modal state of the Timeline Cover controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverEditorStage {
    #[default]
    Closed,
    SelectCover,
}

/// Outcome emitted when the user saves or deletes a project cover.
#[derive(Debug, Clone)]
pub enum CoverEditorOutcome {
    Committed {
        image: egui::ColorImage,
    },
    Deleted,
}

/// Controller for the Timeline `Cover` tile thumbnail, live Player hover preview,
/// single-step `"Select a cover"` -> `Save` modal, and `"Delete current cover?"` modal.
pub struct CoverEditorController {
    pub stage: CoverEditorStage,
    pub selector: CoverSelectorState,
    pub aspect_ratio: f32,
    pub project_fps: f64,
    /// When `true`, the `"Delete current cover?"` confirmation modal is open.
    pub delete_confirm_open: bool,
    /// When `true`, pointer is hovering the Timeline `Cover` tile (or its `×` button) while a
    /// custom cover is active -> drives live Cover preview in the Player (`showCoverPreview`).
    pub hover_preview_active: bool,
    /// Cached GPU texture of the active timeline's saved cover (used by the `38×38`
    /// Timeline Cover tile and live Player hover preview).
    pub committed_cover_tex: Option<egui::TextureHandle>,
    committed_cover_key: Option<String>,
    committed_load_rx: Option<mpsc::Receiver<(String, egui::ColorImage)>>,
}

impl Default for CoverEditorController {
    fn default() -> Self {
        Self {
            stage: CoverEditorStage::Closed,
            selector: CoverSelectorState::default(),
            aspect_ratio: 16.0 / 9.0,
            project_fps: 30.0,
            delete_confirm_open: false,
            hover_preview_active: false,
            committed_cover_tex: None,
            committed_cover_key: None,
            committed_load_rx: None,
        }
    }
}

impl CoverEditorController {
    /// Returns `true` when any Cover modal (`Select a cover` or `Delete current cover?`)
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

    /// Opens `"Select a cover"` directly from the Timeline `Cover` tile, pre-populated with
    /// the saved cover timestamp or local image & crop when a custom cover is already set.
    pub fn open_from_workspace(
        &mut self,
        state: &EditorWorkspaceState,
        ctx: Option<&egui::Context>,
    ) {
        self.delete_confirm_open = false;
        self.hover_preview_active = false;
        self.aspect_ratio = resolve_workspace_aspect_ratio(state);
        self.project_fps = resolve_workspace_fps(state);

        let (init_time, init_local, init_crop) = match state.project_cover.as_ref() {
            Some(cov) => match &cov.source {
                CoverSourceKind::VideoFrame { time_secs } => (*time_secs, None, None),
                CoverSourceKind::LocalImage { path } => (
                    state.timeline_playhead_secs.clamp(0.0, state.timeline_duration_secs()),
                    Some(path.as_str()),
                    Some(cov.crop),
                ),
            },
            None => (
                state.timeline_playhead_secs.clamp(0.0, state.timeline_duration_secs()),
                None,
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
            init_crop,
            ctx,
        );
    }

    /// Ensures `committed_cover_tex` matches `state.project_cover` (async reload from disk after
    /// reopening a saved draft or switching timelines in Multi-Timeline).
    pub fn sync_committed_cover_texture(
        &mut self,
        state: &EditorWorkspaceState,
        ctx: &egui::Context,
    ) {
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
        let crop = cov.crop;
        let is_video_full = matches!(cov.source, CoverSourceKind::VideoFrame { .. }) && crop.is_full();
        let resolved_clip = match &cov.source {
            CoverSourceKind::VideoFrame { time_secs } => resolve_visual_clip_at(state, *time_secs),
            CoverSourceKind::LocalImage { path } => {
                Some((PathBuf::from(path), 0.0, MediaAssetKind::Photo))
            }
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
            let final_img = if is_video_full {
                base
            } else {
                crop_color_image_bilinear(&base, crop, aspect, 1280)
            };
            let _ = tx.send((key, final_img));
            ctx_c.request_repaint();
        });
    }

    /// Immediately saves `config` + `source_img` into `state.project_cover`, writes the cover PNG
    /// to disk (plus Home's `draft_cover.png` on Timeline 01), updates `committed_cover_tex`, and
    /// closes the `"Select a cover"` modal.
    pub fn commit_selected_cover(
        &mut self,
        state: &mut EditorWorkspaceState,
        mut config: ProjectCoverConfig,
        source_img: egui::ColorImage,
        ctx: &egui::Context,
    ) -> egui::ColorImage {
        let final_img = if matches!(config.source, CoverSourceKind::VideoFrame { .. })
            && config.crop.is_full()
        {
            source_img
        } else {
            crop_color_image_bilinear(&source_img, config.crop, self.aspect_ratio, 1280)
        };

        let prev_ms = state.project_cover.as_ref().map_or(0, |c| c.updated_at_ms);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u64)
            .max(prev_ms.saturating_add(1));
        config.updated_at_ms = now_ms;

        if state.draft_folder_name.is_none() && state.has_persistable_content() {
            let _ = save_project_atomic(state);
        }
        if let Some(dst_custom) = state.custom_cover_file_path() {
            if write_color_image_png(&final_img, &dst_custom) {
                config.rendered_cover_path =
                    Some(dst_custom.to_string_lossy().replace('\\', "/"));
            }
            if state.timelines.active_timeline_id <= 1 {
                if let Some(home_cover) = draft_cover_path_for(state) {
                    let [bw, bh] = final_img.resolution();
                    let rgba = color_image_to_rgba_bytes(&final_img);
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
            config.rendered_cover_path.as_deref().unwrap_or(""),
            config.updated_at_ms
        );
        self.committed_cover_tex = Some(ctx.load_texture(
            "ed_tl_committed_cover",
            final_img.clone(),
            egui::TextureOptions::LINEAR,
        ));
        self.committed_cover_key = Some(key);
        self.committed_load_rx = None;

        state.set_project_cover(config);
        self.stage = CoverEditorStage::Closed;
        self.selector.close();
        ctx.request_repaint();
        final_img
    }
}

/// Renders foreground overlays owned by the Timeline Cover workflow:
/// - `"Select a cover"` modal (clicking `Save` applies immediately)
/// - `"Delete current cover?"` confirmation modal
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
                let (cfg, src_img) = match sel {
                    CoverSelectionResult::VideoFrame {
                        time_secs,
                        preview_image,
                    } => {
                        let img = preview_image
                            .or_else(|| {
                                resolve_visual_clip_at(state, time_secs).and_then(|(p, t, k)| {
                                    decode_single_frame_png(&p, t, k, 1280)
                                })
                            })
                            .unwrap_or_else(|| generate_blank_cover_canvas(ctrl.aspect_ratio));
                        (ProjectCoverConfig::from_video_frame(time_secs), img)
                    }
                    CoverSelectionResult::LocalImage { path, crop, image } => (
                        ProjectCoverConfig::from_local_image(path.unwrap_or_default(), crop),
                        image,
                    ),
                };
                let saved = ctrl.commit_selected_cover(state, cfg, src_img, ui.ctx());
                return Some(CoverEditorOutcome::Committed { image: saved });
            } else if !ctrl.selector.open {
                ctrl.stage = CoverEditorStage::Closed;
                ui.ctx().request_repaint();
            }
            None
        }
    }
}

/// `"Delete current cover?"` confirmation modal (`Confirm` / `Cancel`).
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
