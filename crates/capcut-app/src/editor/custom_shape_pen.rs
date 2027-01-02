//! CapCut `10.2.0.4372` `Stickers > Shapes > Custom` interactive Vector Bezier Pen tool
//! (`ContourVectorView`, `VectorToastCom`, and `ShapeEditSettingSubView.qml` `isDrawing` overlay).
//!
//! Handles:
//! - `"Shape to draw"` awaiting-draw state (`0` or `1` node placed): 30% Player dim + top-center
//!   `"Click to start drawing"` capsule pill + Inspector `isDrawing` pen-nib placeholder.
//! - Live cubic Bezier pen drawing & editing (`>= 2` nodes): click sharp vertices, click+drag to
//!   pull symmetric cubic tangent handles (`◆` diamonds), drag existing anchors/handles, click
//!   node `0` (`>= 3` nodes) to close loop (`Fill` enabled), double-click / `Enter` / `Esc` to
//!   finish open path, `Backspace` / `Delete` to remove active node, and double-click finished
//!   Custom Shape on Player to re-enter Bezier edit mode.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Key, Pos2, Rect, Stroke, Vec2,
};
use timeline::{ClipShapeSpec, CustomBezierNode, EditorWorkspaceState, TimelineClip};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::EditorUiState;
use super::player::resolve_clip_edit_layout;

fn pause_playback(state: &mut EditorWorkspaceState, ui_state: &mut EditorUiState) {
    if state.is_playing {
        state.is_playing = false;
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
    }
}

const PEN_CYAN: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
const DOUBLE_CLICK_MAX_SECS: f64 = 0.38;
const DOUBLE_CLICK_MAX_DIST_PX: f32 = 8.0;
const HANDLE_HIT_RADIUS_PX: f32 = 9.5;
const ANCHOR_HIT_RADIUS_PX: f32 = 8.5;
const CLOSE_LOOP_HIT_RADIUS_PX: f32 = 10.0;

/// Active pointer drag mode inside CapCut's Custom Vector Bezier Pen tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CustomPenDragMode {
    /// Placed a fresh anchor at `node_idx`; dragging pulls symmetric cubic tangent arms.
    PullNewNodeHandle { node_idx: usize },
    /// Repositioning an existing anchor at `node_idx` (preserving its tangent offsets).
    MoveAnchor { node_idx: usize },
    /// Dragging the incoming tangent diamond (`handle_in`) of `node_idx`.
    MoveHandleIn { node_idx: usize },
    /// Dragging the outgoing tangent diamond (`handle_out`) of `node_idx`.
    MoveHandleOut { node_idx: usize },
}

/// Ephemeral Player-stage state for interactive `Stickers > Shapes > Custom` Bezier pen drawing.
#[derive(Debug, Clone)]
pub(crate) struct CustomShapePenState {
    pub clip_id: u64,
    /// Bezier vertices in raw project-canvas pixels (`canvas_w × canvas_h`).
    pub canvas_nodes: Vec<CustomBezierNode>,
    pub active_node: Option<usize>,
    pub drag: Option<CustomPenDragMode>,
    pub press_screen_pos: Option<Pos2>,
    pub drag_moved: bool,
    pub undo_snapshot: Option<Vec<TimelineClip>>,
    pub last_click_at: f64,
    pub last_click_pos: Option<Pos2>,
    /// Combined hash of `(shape.content_hash(), transform)` at last sync so external Inspector or
    /// Undo/Redo edits automatically re-hydrate `canvas_nodes` without losing live edits.
    pub last_synced_hash: u64,
}

impl CustomShapePenState {
    #[must_use]
    pub fn new(clip_id: u64, canvas_nodes: Vec<CustomBezierNode>, sync_hash: u64) -> Self {
        let active_node = canvas_nodes.len().checked_sub(1);
        Self {
            clip_id,
            canvas_nodes,
            active_node,
            drag: None,
            press_screen_pos: None,
            drag_moved: false,
            undo_snapshot: None,
            last_click_at: -10.0,
            last_click_pos: None,
            last_synced_hash: sync_hash,
        }
    }
}

/// Computes a fast fingerprint of a Custom Shape clip's geometry + transform to detect external edits.
fn clip_pen_sync_hash(clip: &TimelineClip, shape: &ClipShapeSpec) -> u64 {
    let mut h = DefaultHasher::new();
    shape.content_hash().hash(&mut h);
    clip.transform.pos_x.to_bits().hash(&mut h);
    clip.transform.pos_y.to_bits().hash(&mut h);
    clip.transform.scale_x.to_bits().hash(&mut h);
    clip.transform.scale_y.to_bits().hash(&mut h);
    clip.transform.uniform_scale.hash(&mut h);
    clip.transform.rotate_deg.to_bits().hash(&mut h);
    h.finish()
}

#[inline]
pub(crate) fn canvas_to_screen(pt: [f32; 2], base_rect: Rect, canvas_w: f32, canvas_h: f32) -> Pos2 {
    Pos2::new(
        base_rect.min.x + (pt[0] / canvas_w.max(1.0)) * base_rect.width(),
        base_rect.min.y + (pt[1] / canvas_h.max(1.0)) * base_rect.height(),
    )
}

#[inline]
pub(crate) fn screen_to_canvas(p: Pos2, base_rect: Rect, canvas_w: f32, canvas_h: f32) -> [f32; 2] {
    [
        ((p.x - base_rect.min.x) / base_rect.width().max(1.0)) * canvas_w,
        ((p.y - base_rect.min.y) / base_rect.height().max(1.0)) * canvas_h,
    ]
}

/// Paints CapCut `10.2.0.4372`'s tilted fountain-pen nib vector icon (`isDrawing.svg` in Inspector
/// and Custom Pen Player cursor), oriented top-left at 45°.
pub(crate) fn paint_pen_nib_icon(
    painter: &egui::Painter,
    tip: Pos2,
    size: f32,
    fill: Color32,
    stroke_col: Color32,
    stroke_w: f32,
) {
    // Nib points at `tip` (top-left) and extends diagonally down-right by `size`.
    let s = size.max(8.0);
    let shoulder_r = Pos2::new(tip.x + s * 0.66, tip.y + s * 0.24);
    let base_r = Pos2::new(tip.x + s * 0.78, tip.y + s * 0.56);
    let base_l = Pos2::new(tip.x + s * 0.56, tip.y + s * 0.78);
    let shoulder_l = Pos2::new(tip.x + s * 0.24, tip.y + s * 0.66);

    let st = Stroke::new(stroke_w, stroke_col);
    painter.add(egui::Shape::convex_polygon(
        vec![tip, shoulder_r, base_r, base_l, shoulder_l],
        fill,
        st,
    ));
    let eye = Pos2::new(tip.x + s * 0.42, tip.y + s * 0.42);
    painter.line_segment([tip, eye], Stroke::new((stroke_w * 0.9).max(1.0), stroke_col));
    painter.circle_filled(eye, (s * 0.085).clamp(1.3, 3.0), stroke_col);

    // Collar / handle cuff behind the nib base.
    let cuff_r0 = Pos2::new(tip.x + s * 0.82, tip.y + s * 0.60);
    let cuff_l0 = Pos2::new(tip.x + s * 0.60, tip.y + s * 0.82);
    let cuff_r1 = Pos2::new(tip.x + s * 0.95, tip.y + s * 0.73);
    let cuff_l1 = Pos2::new(tip.x + s * 0.73, tip.y + s * 0.95);
    painter.add(egui::Shape::convex_polygon(
        vec![cuff_r0, cuff_r1, cuff_l1, cuff_l0],
        fill,
        Stroke::new((stroke_w * 0.95).max(1.0), stroke_col),
    ));
}

/// Paints CapCut `10.2.0.4372` `ShapeEditSettingSubView.qml:4273` (`overLayBackground` when
/// `isDrawing == true`) across all 3 Inspector tabs (`Vector image`, `Animation`, `Tracking`).
pub(crate) fn paint_is_drawing_inspector_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, panel_bg);
    let cx = rect.center().x.round();
    let cy = rect.center().y.round();

    // Centered `40×40` pen-nib icon (`isDrawing.svg`), matching `frame_006.png` & `frame_010.png`.
    let icon_size = 24.0;
    let tip = Pos2::new(cx - icon_size * 0.48, cy - 38.0);
    paint_pen_nib_icon(
        ui.painter(),
        tip,
        icon_size,
        Color32::TRANSPARENT,
        Color32::from_rgb(0x8A, 0x8A, 0x8E),
        1.5,
    );

    let muted = Color32::from_rgb(0x7A, 0x7A, 0x7E);
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(cx, cy + 4.0),
        "You can edit the shape here later.",
        11.0,
        CtWeight::Regular,
        muted,
        panel_bg,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(cx, cy + 24.0),
        "Double-click the preview area to finish drawing.",
        11.0,
        CtWeight::Regular,
        muted,
        panel_bg,
    );
}

/// Paints CapCut `10.2.0.4372` `VectorToastCom` (`qml_d29ef9b_pc_shape_.qml:862-894`):
/// optional 30% black dim backdrop + top-center white capsule pill (`topMargin: 40`).
pub(crate) fn paint_vector_drawing_toast(
    ui: &egui::Ui,
    painter: &egui::Painter,
    stage_rect: Rect,
    text: &str,
    dim_backdrop: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if dim_backdrop {
        painter.rect_filled(
            stage_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0, 0, 0, 76),
        );
    }
    let text_col = Color32::from_rgb(0x14, 0x14, 0x14);
    let tw = cleartype_text.measure_width(ui, text, 11.0, CtWeight::Medium, text_col, Color32::WHITE);
    let pill_w = (tw + 26.0).ceil();
    let pill_h = 28.0_f32;
    let pill_r = Rect::from_min_size(
        Pos2::new(
            (stage_rect.center().x - pill_w * 0.5).round(),
            (stage_rect.min.y + 40.0).round(),
        ),
        Vec2::new(pill_w, pill_h),
    );
    painter.rect_filled(pill_r, CornerRadius::same(14), Color32::WHITE);
    cleartype_text.paint_center_w(
        ui,
        pill_r.center(),
        text,
        11.0,
        CtWeight::Medium,
        text_col,
        Color32::WHITE,
    );
}

/// Syncs `pen.canvas_nodes` back into the selected Custom Shape clip's normalized `custom_nodes`,
/// `width_px`, `height_px`, and CapCut `(pos_x, pos_y)` transform with 0-frame lag.
pub(crate) fn sync_pen_nodes_to_clip(
    state: &mut EditorWorkspaceState,
    clip_id: u64,
    canvas_nodes: &[CustomBezierNode],
    canvas_w: f32,
    canvas_h: f32,
) -> Option<u64> {
    let clip = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)?;
    let shape = clip.shape_spec_mut()?;
    if canvas_nodes.len() < 2 {
        shape.custom_nodes.clear();
        shape.width_px = 0.0;
        shape.height_px = 0.0;
    } else if let Some((pos_x, pos_y)) =
        shape.set_custom_nodes_from_canvas(canvas_nodes, canvas_w, canvas_h)
    {
        clip.transform.pos_x = pos_x;
        clip.transform.pos_y = pos_y;
        clip.transform.scale_x = 100.0;
        clip.transform.scale_y = 100.0;
        clip.transform.uniform_scale = true;
        clip.transform.rotate_deg = 0.0;
    }
    let sh_clone = clip.shape_spec()?.clone();
    Some(clip_pen_sync_hash(clip, &sh_clone))
}

/// Returns `true` when the currently selected clip at `sample_secs` is an active Custom Shape Pen target.
#[must_use]
pub(crate) fn active_custom_pen_clip_id(
    state: &EditorWorkspaceState,
    sample_secs: f64,
) -> Option<u64> {
    let sel = state.selected_timeline_clip()?;
    let shape = sel.shape_spec()?;
    if !shape.is_custom_shape() || !shape.custom_drawing_active {
        return None;
    }
    if sample_secs < sel.start_secs - 1e-4 || sample_secs > sel.end_secs() + 1e-4 {
        return None;
    }
    if state.is_track_hidden(sel.track_index) {
        return None;
    }
    Some(sel.id)
}

/// Processes all pointer and keyboard interactions for CapCut `10.2.0.4372`'s Custom Vector Bezier
/// Pen tool. Returns `true` when the Pen tool is active or consumed input (suppressing normal
/// `EditControl` selection box drag & gizmo).
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_custom_shape_pen_interaction(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    sample_secs: f64,
    minimap_rect: Option<Rect>,
    marquee_dragging: bool,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> bool {
    // 1. Check if user double-clicked an already-finished Custom Shape on the Player to re-enter
    //    Bezier node-editing mode.
    let sel_finished_custom = state.selected_timeline_clip().and_then(|c| {
        let sh = c.shape_spec()?;
        (sh.is_custom_shape()
            && !sh.custom_drawing_active
            && sh.custom_nodes.len() >= 2
            && !state.is_track_locked(c.track_index)
            && !state.is_track_hidden(c.track_index)
            && sample_secs >= c.start_secs - 1e-4
            && sample_secs <= c.end_secs() + 1e-4)
            .then_some(c.id)
    });
    if let Some(cid) = sel_finished_custom {
        let dbl_pos = ui.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let Some(pos) = dbl_pos
            && canvas_rect.contains(pos)
            && !minimap_rect.is_some_and(|mr| mr.contains(pos))
        {
            let hit = state
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_some_and(|clip| {
                    let (_, _, _, geom) = resolve_clip_edit_layout(
                        state,
                        clip,
                        sample_secs,
                        base_rect,
                        canvas_w,
                        canvas_h,
                    );
                    let pad_size = Vec2::new(geom.size.x.max(24.0) + 12.0, geom.size.y.max(24.0) + 12.0);
                    let d = pos - geom.center;
                    let rad = -geom.rotation_deg.to_radians();
                    let lx = d.x * rad.cos() - d.y * rad.sin();
                    let ly = d.x * rad.sin() + d.y * rad.cos();
                    lx.abs() <= pad_size.x * 0.5 && ly.abs() <= pad_size.y * 0.5
                });
            if hit {
                if let Some(clip) = state.timeline_clips.iter_mut().find(|c| c.id == cid) {
                    let eff_tf = clip.effective_transform_at(sample_secs);
                    let reenter = if let Some(sh) = clip.shape_spec_mut() {
                        sh.custom_drawing_active = true;
                        let nodes = sh.custom_nodes_in_canvas(&eff_tf, canvas_w, canvas_h);
                        Some((nodes, sh.clone()))
                    } else {
                        None
                    };
                    if let Some((nodes, sh_clone)) = reenter {
                        let hash = clip_pen_sync_hash(clip, &sh_clone);
                        ui_state.custom_shape_pen = Some(CustomShapePenState::new(cid, nodes, hash));
                        ui_state.player_edit_drag = None;
                        ui.ctx().request_repaint();
                        return true;
                    }
                }
            }
        }
    }

    // 2. Sync active Custom Shape Pen session with the currently selected clip.
    let Some(clip_id) = active_custom_pen_clip_id(state, sample_secs) else {
        if let Some(prev_pen) = ui_state.custom_shape_pen.take()
            && prev_pen.canvas_nodes.len() >= 2
            && let Some(prev_clip) = state
                .timeline_clips
                .iter_mut()
                .find(|c| c.id == prev_pen.clip_id)
            && let Some(prev_sh) = prev_clip.shape_spec_mut()
            && prev_sh.custom_nodes.len() >= 2
        {
            prev_sh.custom_drawing_active = false;
        }
        return false;
    };

    let (track_locked, shape_snapshot, eff_tf, cur_hash) = {
        let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id) else {
            ui_state.custom_shape_pen = None;
            return false;
        };
        let Some(sh) = clip.shape_spec() else {
            ui_state.custom_shape_pen = None;
            return false;
        };
        (
            state.is_track_locked(clip.track_index),
            sh.clone(),
            clip.effective_transform_at(sample_secs),
            clip_pen_sync_hash(clip, sh),
        )
    };

    let needs_init = ui_state
        .custom_shape_pen
        .as_ref()
        .is_none_or(|p| p.clip_id != clip_id);
    if needs_init {
        let nodes = shape_snapshot.custom_nodes_in_canvas(&eff_tf, canvas_w, canvas_h);
        ui_state.custom_shape_pen = Some(CustomShapePenState::new(clip_id, nodes, cur_hash));
    } else if let Some(pen) = ui_state.custom_shape_pen.as_mut()
        && pen.drag.is_none()
        && pen.last_synced_hash != cur_hash
    {
        // External Inspector / Undo / Redo mutation: re-hydrate canvas nodes while keeping a lone
        // uncommitted first anchor point intact if `shape.custom_nodes` is still empty.
        let keep_lone_point = shape_snapshot.custom_nodes.is_empty() && pen.canvas_nodes.len() == 1;
        if !keep_lone_point {
            pen.canvas_nodes = shape_snapshot.custom_nodes_in_canvas(&eff_tf, canvas_w, canvas_h);
            pen.active_node = pen.canvas_nodes.len().checked_sub(1);
        }
        pen.last_synced_hash = cur_hash;
    }

    if track_locked || marquee_dragging || ui_state.playhead_scrubbing {
        return true;
    }

    let now = ui.input(|i| i.time);
    let wants_kb = ui.ctx().egui_wants_keyboard_input();

    // 3. Keyboard controls while drawing (`Enter`/`Escape` finish, `Backspace`/`Delete` undo last node).
    if !wants_kb {
        let finish_key = ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape));
        if finish_key {
            let node_count = ui_state
                .custom_shape_pen
                .as_ref()
                .map_or(0, |p| p.canvas_nodes.len());
            if node_count >= 2 {
                if let Some(clip) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)
                    && let Some(sh) = clip.shape_spec_mut()
                {
                    sh.custom_drawing_active = false;
                }
                ui_state.custom_shape_pen = None;
                ui.ctx().request_repaint();
                return true;
            } else if node_count == 1 && ui.input(|i| i.key_pressed(Key::Escape)) {
                if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                    pen.canvas_nodes.clear();
                    pen.active_node = None;
                }
                ui.ctx().request_repaint();
                return true;
            }
        }

        let del_key = ui.input(|i| i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete));
        if del_key
            && let Some(pen) = ui_state.custom_shape_pen.as_mut()
            && !pen.canvas_nodes.is_empty()
        {
            let prev_clips = state.timeline_clips.clone();
            let remove_idx = pen
                .active_node
                .filter(|&i| i < pen.canvas_nodes.len())
                .unwrap_or(pen.canvas_nodes.len() - 1);
            pen.canvas_nodes.remove(remove_idx);
            pen.active_node = if pen.canvas_nodes.is_empty() {
                None
            } else {
                Some(remove_idx.saturating_sub(1).min(pen.canvas_nodes.len() - 1))
            };
            let nodes_clone = pen.canvas_nodes.clone();
            if let Some(new_hash) =
                sync_pen_nodes_to_clip(state, clip_id, &nodes_clone, canvas_w, canvas_h)
            {
                pen.last_synced_hash = new_hash;
            }
            if nodes_clone.len() < 3
                && let Some(clip) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)
                && let Some(sh) = clip.shape_spec_mut()
            {
                sh.custom_closed = false;
                sh.fill_enabled = false;
            }
            state.record_timeline_undo_snapshot(prev_clips);
            ui.ctx().request_repaint();
            return true;
        }
    }

    // 4. Active pointer drag continuation (`PullNewNodeHandle`, `MoveAnchor`, `MoveHandleIn/Out`).
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
    let alt_held = ui.input(|i| i.modifiers.alt);
    let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));

    if let Some(drag_mode) = ui_state.custom_shape_pen.as_ref().and_then(|p| p.drag) {
        if primary_down {
            if let Some(pos) = pointer_pos {
                let cur_c = screen_to_canvas(pos, base_rect, canvas_w, canvas_h);
                let mut mutated = false;
                if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                    let press_p = pen.press_screen_pos.unwrap_or(pos);
                    match drag_mode {
                        CustomPenDragMode::PullNewNodeHandle { node_idx } => {
                            if node_idx < pen.canvas_nodes.len()
                                && (pen.drag_moved || pos.distance(press_p) >= 3.0)
                            {
                                pen.drag_moved = true;
                                let anchor = pen.canvas_nodes[node_idx].anchor;
                                let dx = cur_c[0] - anchor[0];
                                let dy = cur_c[1] - anchor[1];
                                pen.canvas_nodes[node_idx].handle_out = [dx, dy];
                                pen.canvas_nodes[node_idx].handle_in = [-dx, -dy];
                                mutated = true;
                            }
                        }
                        CustomPenDragMode::MoveAnchor { node_idx } => {
                            if node_idx < pen.canvas_nodes.len()
                                && (pen.drag_moved || pos.distance(press_p) >= 2.0)
                            {
                                pen.drag_moved = true;
                                pen.canvas_nodes[node_idx].anchor = cur_c;
                                mutated = true;
                            }
                        }
                        CustomPenDragMode::MoveHandleOut { node_idx } => {
                            if node_idx < pen.canvas_nodes.len() {
                                pen.drag_moved = true;
                                let anchor = pen.canvas_nodes[node_idx].anchor;
                                let dx = cur_c[0] - anchor[0];
                                let dy = cur_c[1] - anchor[1];
                                pen.canvas_nodes[node_idx].handle_out = [dx, dy];
                                if !alt_held {
                                    pen.canvas_nodes[node_idx].handle_in = [-dx, -dy];
                                }
                                mutated = true;
                            }
                        }
                        CustomPenDragMode::MoveHandleIn { node_idx } => {
                            if node_idx < pen.canvas_nodes.len() {
                                pen.drag_moved = true;
                                let anchor = pen.canvas_nodes[node_idx].anchor;
                                let dx = cur_c[0] - anchor[0];
                                let dy = cur_c[1] - anchor[1];
                                pen.canvas_nodes[node_idx].handle_in = [dx, dy];
                                if !alt_held {
                                    pen.canvas_nodes[node_idx].handle_out = [-dx, -dy];
                                }
                                mutated = true;
                            }
                        }
                    }
                    if mutated {
                        let nodes_clone = pen.canvas_nodes.clone();
                        if let Some(new_hash) =
                            sync_pen_nodes_to_clip(state, clip_id, &nodes_clone, canvas_w, canvas_h)
                        {
                            pen.last_synced_hash = new_hash;
                        }
                        ui.ctx().request_repaint();
                    }
                }
            }
            return true;
        } else {
            // Commit drag on pointer release.
            if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                let should_record = match drag_mode {
                    CustomPenDragMode::PullNewNodeHandle { .. } => pen.canvas_nodes.len() >= 2,
                    _ => pen.drag_moved,
                };
                if should_record && let Some(prev) = pen.undo_snapshot.take() {
                    state.record_timeline_undo_snapshot(prev);
                } else {
                    pen.undo_snapshot = None;
                }
                pen.drag = None;
                pen.press_screen_pos = None;
                pen.drag_moved = false;
            }
            ui.ctx().request_repaint();
            return true;
        }
    }

    // 5. New pointer press inside Player stage (`canvas_rect`).
    if primary_pressed
        && let Some(pos) = pointer_pos
        && canvas_rect.contains(pos)
        && !minimap_rect.is_some_and(|mr| mr.contains(pos))
    {
        pause_playback(state, ui_state);

        // 5a. Double-click finish (`ShapeEditSettingSubView.qml`: "Double-click the preview area to finish drawing.").
        let is_double_click_finish = ui_state.custom_shape_pen.as_ref().is_some_and(|pen| {
            pen.canvas_nodes.len() >= 2
                && pen
                    .last_click_pos
                    .is_some_and(|lp| lp.distance(pos) <= DOUBLE_CLICK_MAX_DIST_PX)
                && (now - pen.last_click_at) <= DOUBLE_CLICK_MAX_SECS
        });
        if is_double_click_finish {
            if let Some(clip) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)
                && let Some(sh) = clip.shape_spec_mut()
            {
                sh.custom_drawing_active = false;
            }
            ui_state.custom_shape_pen = None;
            ui.ctx().request_repaint();
            return true;
        }

        // Hit-test existing handles, close-loop node 0, and existing anchors.
        let mut hit_handle: Option<(usize, bool)> = None; // (node_idx, is_out)
        let mut hit_close_loop = false;
        let mut hit_anchor: Option<usize> = None;

        if let Some(pen) = ui_state.custom_shape_pen.as_ref() {
            // Priority 1: Active node's Bezier tangent diamonds (`◆`).
            if let Some(ai) = pen.active_node
                && let Some(node) = pen.canvas_nodes.get(ai)
                && node.has_handles()
            {
                let h_out = canvas_to_screen(
                    [
                        node.anchor[0] + node.handle_out[0],
                        node.anchor[1] + node.handle_out[1],
                    ],
                    base_rect,
                    canvas_w,
                    canvas_h,
                );
                let h_in = canvas_to_screen(
                    [
                        node.anchor[0] + node.handle_in[0],
                        node.anchor[1] + node.handle_in[1],
                    ],
                    base_rect,
                    canvas_w,
                    canvas_h,
                );
                if pos.distance(h_out) <= HANDLE_HIT_RADIUS_PX {
                    hit_handle = Some((ai, true));
                } else if pos.distance(h_in) <= HANDLE_HIT_RADIUS_PX {
                    hit_handle = Some((ai, false));
                }
            }

            // Priority 2: Click node `0` when `>= 3` nodes and path is open -> close loop.
            if hit_handle.is_none()
                && !shape_snapshot.custom_closed
                && pen.canvas_nodes.len() >= 3
            {
                let p0 = canvas_to_screen(pen.canvas_nodes[0].anchor, base_rect, canvas_w, canvas_h);
                if pos.distance(p0) <= CLOSE_LOOP_HIT_RADIUS_PX {
                    hit_close_loop = true;
                }
            }

            // Priority 3: Click any existing anchor node to select & move it.
            if hit_handle.is_none() && !hit_close_loop {
                for (i, n) in pen.canvas_nodes.iter().enumerate().rev() {
                    let sp = canvas_to_screen(n.anchor, base_rect, canvas_w, canvas_h);
                    if pos.distance(sp) <= ANCHOR_HIT_RADIUS_PX {
                        hit_anchor = Some(i);
                        break;
                    }
                }
            }
        }

        if let Some((node_idx, is_out)) = hit_handle {
            if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                pen.last_click_at = now;
                pen.last_click_pos = Some(pos);
                pen.active_node = Some(node_idx);
                pen.press_screen_pos = Some(pos);
                pen.drag_moved = false;
                pen.undo_snapshot = Some(state.timeline_clips.clone());
                pen.drag = Some(if is_out {
                    CustomPenDragMode::MoveHandleOut { node_idx }
                } else {
                    CustomPenDragMode::MoveHandleIn { node_idx }
                });
            }
            ui.ctx().request_repaint();
            return true;
        }

        if hit_close_loop {
            let prev = state.timeline_clips.clone();
            let nodes_clone = ui_state
                .custom_shape_pen
                .as_ref()
                .map(|p| p.canvas_nodes.clone())
                .unwrap_or_default();
            if let Some(clip) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)
                && let Some(sh) = clip.shape_spec_mut()
            {
                sh.custom_closed = true;
                sh.fill_enabled = true;
                sh.custom_drawing_active = false;
            }
            let _ = sync_pen_nodes_to_clip(state, clip_id, &nodes_clone, canvas_w, canvas_h);
            state.record_timeline_undo_snapshot(prev);
            ui_state.custom_shape_pen = None;
            ui.ctx().request_repaint();
            return true;
        }

        if let Some(node_idx) = hit_anchor {
            if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                pen.last_click_at = now;
                pen.last_click_pos = Some(pos);
                pen.active_node = Some(node_idx);
                pen.press_screen_pos = Some(pos);
                pen.drag_moved = false;
                pen.undo_snapshot = Some(state.timeline_clips.clone());
                pen.drag = Some(CustomPenDragMode::MoveAnchor { node_idx });
            }
            ui.ctx().request_repaint();
            return true;
        }

        // Priority 4: Append a new anchor node on empty canvas (when open).
        if !shape_snapshot.custom_closed {
            let prev = state.timeline_clips.clone();
            let cur_c = screen_to_canvas(pos, base_rect, canvas_w, canvas_h);
            if let Some(pen) = ui_state.custom_shape_pen.as_mut() {
                pen.last_click_at = now;
                pen.last_click_pos = Some(pos);
                let new_idx = pen.canvas_nodes.len();
                pen.canvas_nodes.push(CustomBezierNode::sharp(cur_c[0], cur_c[1]));
                pen.active_node = Some(new_idx);
                pen.press_screen_pos = Some(pos);
                pen.drag_moved = false;
                pen.undo_snapshot = Some(prev);
                pen.drag = Some(CustomPenDragMode::PullNewNodeHandle { node_idx: new_idx });
                let nodes_clone = pen.canvas_nodes.clone();
                if let Some(new_hash) =
                    sync_pen_nodes_to_clip(state, clip_id, &nodes_clone, canvas_w, canvas_h)
                {
                    pen.last_synced_hash = new_hash;
                }
            }
            ui.ctx().request_repaint();
            return true;
        }
    }

    true
}

/// Paints a 45°-rotated CapCut Bezier tangent diamond handle (`◆`) matching shipped
/// `contour_control_normal.svg` (`5.16×5.16` -> `half_diag = 3.65`, white fill + `#00C1CD` border)
/// and `contour_control_select.svg` (`4.46×4.46` -> `half_diag = 3.4`, `#00C1CD` fill + white border).
fn paint_bezier_diamond(painter: &egui::Painter, center: Pos2, active: bool) {
    let half_diag = if active { 3.4 } else { 3.65 };
    let pts = vec![
        Pos2::new(center.x, center.y - half_diag),
        Pos2::new(center.x + half_diag, center.y),
        Pos2::new(center.x, center.y + half_diag),
        Pos2::new(center.x - half_diag, center.y),
    ];
    let (fill, stroke) = if active {
        (PEN_CYAN, Stroke::new(1.2, Color32::WHITE))
    } else {
        (Color32::WHITE, Stroke::new(0.9, PEN_CYAN))
    };
    painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
}

/// Paints CapCut `10.2.0.4372`'s live Custom Vector Bezier Pen overlay on the Player stage:
/// - `"Click to start drawing"` capsule pill + 30% dim while `< 2` nodes placed (`frame_006`, `frame_010`)
/// - Crisp cyan guide curve over the live SDF stroke, white tangent lines + white/cyan diamonds (`◆`)
/// - Anchor dots (inactive: white fill + `#00C1CD` border; active: `#00C1CD` fill + white border)
/// - Tactile close-loop ring on node `0` when hovered with `>= 3` nodes
/// - Custom tilted fountain-pen nib cursor (or white Hand cursor over handles/anchors).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_custom_shape_pen_overlay(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    sample_secs: f64,
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(clip_id) = active_custom_pen_clip_id(state, sample_secs) else {
        return;
    };
    let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id) else {
        return;
    };
    let Some(shape) = clip.shape_spec() else {
        return;
    };
    let Some(pen) = ui_state
        .custom_shape_pen
        .as_ref()
        .filter(|p| p.clip_id == clip_id)
    else {
        return;
    };

    let painter = ui.painter().with_clip_rect(canvas_rect);

    // 1. `"Shape to draw"` state (`0` or `1` node placed): 30% black dim + top-center white pill.
    if pen.canvas_nodes.len() < 2 {
        paint_vector_drawing_toast(
            ui,
            &painter,
            canvas_rect,
            "Click to start drawing",
            true,
            cleartype_text,
        );
    }

    // 2. Exact CapCut `VECreator.dll` `0x187ec04db` `ContourPath::m_pathPen`: razor-sharp `1.0px`
    //    pure white vector centerline (NEVER a fat cyan ribbon) over the live `#CCCCCC` SDF stroke.
    if pen.canvas_nodes.len() >= 2 {
        let sampled = ClipShapeSpec::sample_bezier_nodes(&pen.canvas_nodes, shape.custom_closed, 24);
        let screen_pts: Vec<Pos2> = sampled
            .iter()
            .map(|&pt| canvas_to_screen(pt, base_rect, canvas_w, canvas_h))
            .collect();
        if screen_pts.len() >= 2 {
            painter.add(egui::Shape::line(
                screen_pts,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 200)),
            ));
        }
    }

    let hover_pos = ui.input(|i| i.pointer.hover_pos());

    // 3. Active node's cubic Bezier tangent lines (`VECreator.dll` `0x187ec0560`: `1.0px #FFFFFF`)
    //    + 45°-rotated diamonds (`contour_control_normal.svg` / `contour_control_select.svg`).
    let mut active_handle_screens: Option<(Pos2, Pos2)> = None;
    if let Some(ai) = pen.active_node
        && let Some(node) = pen.canvas_nodes.get(ai)
        && node.has_handles()
    {
        let a_scr = canvas_to_screen(node.anchor, base_rect, canvas_w, canvas_h);
        let in_scr = canvas_to_screen(
            [
                node.anchor[0] + node.handle_in[0],
                node.anchor[1] + node.handle_in[1],
            ],
            base_rect,
            canvas_w,
            canvas_h,
        );
        let out_scr = canvas_to_screen(
            [
                node.anchor[0] + node.handle_out[0],
                node.anchor[1] + node.handle_out[1],
            ],
            base_rect,
            canvas_w,
            canvas_h,
        );
        let tangent_st = Stroke::new(1.0, Color32::WHITE);
        painter.line_segment([in_scr, a_scr], tangent_st);
        painter.line_segment([a_scr, out_scr], tangent_st);
        let in_active = matches!(pen.drag, Some(CustomPenDragMode::MoveHandleIn { .. }))
            || hover_pos.is_some_and(|hp| hp.distance(in_scr) <= HANDLE_HIT_RADIUS_PX);
        let out_active = matches!(
            pen.drag,
            Some(CustomPenDragMode::MoveHandleOut { .. } | CustomPenDragMode::PullNewNodeHandle { .. })
        ) || hover_pos.is_some_and(|hp| hp.distance(out_scr) <= HANDLE_HIT_RADIUS_PX);
        paint_bezier_diamond(&painter, in_scr, in_active);
        paint_bezier_diamond(&painter, out_scr, out_active);
        active_handle_screens = Some((in_scr, out_scr));
    }

    let mut hover_handle = false;
    let mut hover_anchor = false;
    let mut hover_close_loop = false;

    if let Some(hp) = hover_pos
        && canvas_rect.contains(hp)
    {
        if let Some((in_s, out_s)) = active_handle_screens
            && (hp.distance(in_s) <= HANDLE_HIT_RADIUS_PX
                || hp.distance(out_s) <= HANDLE_HIT_RADIUS_PX)
        {
            hover_handle = true;
        }
        if !hover_handle && !shape.custom_closed && pen.canvas_nodes.len() >= 3 {
            let p0 = canvas_to_screen(pen.canvas_nodes[0].anchor, base_rect, canvas_w, canvas_h);
            if hp.distance(p0) <= CLOSE_LOOP_HIT_RADIUS_PX {
                hover_close_loop = true;
            }
        }
        if !hover_handle && !hover_close_loop {
            for n in &pen.canvas_nodes {
                let sp = canvas_to_screen(n.anchor, base_rect, canvas_w, canvas_h);
                if hp.distance(sp) <= ANCHOR_HIT_RADIUS_PX {
                    hover_anchor = true;
                    break;
                }
            }
        }
    }

    // 4. Anchor vertex dots (`contour_point_select.svg` `r=3.4` + `1.2px white`;
    //    `contour_point_normal.svg` `r=2.6` + `1.1px #00C1CD`, 1:1 with CapCut `10.2.0.4372`).
    for (i, n) in pen.canvas_nodes.iter().enumerate() {
        let sp = canvas_to_screen(n.anchor, base_rect, canvas_w, canvas_h);
        if i == 0 && hover_close_loop {
            painter.circle_stroke(sp, 6.2, Stroke::new(1.3, PEN_CYAN));
        }
        if Some(i) == pen.active_node {
            painter.circle(sp, 3.4, PEN_CYAN, Stroke::new(1.2, Color32::WHITE));
        } else {
            painter.circle(sp, 2.6, Color32::WHITE, Stroke::new(1.1, PEN_CYAN));
        }
    }

    // 5. Cursor styling: white Hand (`Grab`/`Grabbing`) over handles/anchors; crisp vector
    //    fountain-pen nib cursor everywhere else inside `canvas_rect` (`frame_010..022`).
    if let Some(hp) = hover_pos
        && canvas_rect.contains(hp)
    {
        if pen.drag.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if hover_handle || hover_anchor {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::None);
            let cursor_painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::NULL.with("ed_custom_shape_pen_cursor"),
            ));
            paint_pen_nib_icon(
                &cursor_painter,
                hp,
                16.0,
                Color32::from_rgb(0x16, 0x16, 0x1A),
                Color32::WHITE,
                1.2,
            );
            // Small status badge bottom-right of nib: `○` close loop, `*` first node, `+` next node.
            let badge = Pos2::new(hp.x + 15.5, hp.y + 15.5);
            if hover_close_loop {
                cursor_painter.circle_stroke(badge, 3.0, Stroke::new(1.3, PEN_CYAN));
            } else if pen.canvas_nodes.is_empty() {
                let st = Stroke::new(1.1, rgb(EditorPalette::TEXT_PRIMARY));
                cursor_painter.line_segment(
                    [Pos2::new(badge.x - 2.3, badge.y - 2.3), Pos2::new(badge.x + 2.3, badge.y + 2.3)],
                    st,
                );
                cursor_painter.line_segment(
                    [Pos2::new(badge.x + 2.3, badge.y - 2.3), Pos2::new(badge.x - 2.3, badge.y + 2.3)],
                    st,
                );
            } else if !shape.custom_closed {
                let st = Stroke::new(1.2, Color32::WHITE);
                cursor_painter.line_segment(
                    [Pos2::new(badge.x - 2.5, badge.y), Pos2::new(badge.x + 2.5, badge.y)],
                    st,
                );
                cursor_painter.line_segment(
                    [Pos2::new(badge.x, badge.y - 2.5), Pos2::new(badge.x, badge.y + 2.5)],
                    st,
                );
            }
        }
    }
}
