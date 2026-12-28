//! CapCut Desktop `10.1.0.4336` Timeline & Clip Marker UI (`TimelineTimeMarkItem.qml`,
//! `TimeMarkEditDialog.qml`, `TimelineTimeMarkItemViewModel`, `TimelineTimeMarkEditViewModel`
//! from `VECreator.dll` + `FusionUI.dll`).
//!
//! Super-Extreme Rust engineering:
//! - Viewport-culled **O(log N + K_visible)** marker rendering & hit-testing via sorted slices
//!   (`visible_ruler_markers_in_range` + `clip_markers_slice`).
//! - Zero-allocation drag scrubbing directly updating the playhead + RAM `scrub_cache` at 60+ FPS,
//!   committing ONE clean atomic Undo snapshot on release.
//! - Pixel-exact CapCut `8×11` (`1.25×` hover) downward-shield marker pins, instant `%1\n%2`
//!   tooltip, right-click `LVMenu`, and `350×(150+6)` `TimeMarkEditDialog` popover with draggable
//!   SMPTE timecode & 5 exact CapCut color swatches (`#00C1CD`, `#FC7265`, `#F09B43`, `#A2C15E`, `#A475D2`).

use ::timeline::{
    CAPCUT_MARKER_COLORS_RGB, TimelineMarker, format_marker_smpte, parse_marker_smpte,
    sanitize_marker_title,
};

use super::*;

#[derive(Debug, Clone)]
struct ActiveMarkerDrag {
    marker_id: u64,
    press_x: f32,
    orig_tl_secs: f64,
    over_threshold: bool,
    undo_snapshot: Vec<TimelineMarker>,
}

#[derive(Debug, Clone, Copy)]
pub struct MarkerContextMenuState {
    pub marker_id: u64,
    pub clip_id: Option<u64>,
    pub menu_pos: Pos2,
    pub anchor_pin: Pos2,
}

#[derive(Debug, Clone)]
pub struct MarkerEditDialogState {
    pub marker_id: u64,
    pub anchor_pin: Pos2,
    pub title_buf: String,
    pub time_buf: String,
    pub color_idx: u8,
    pub select_all_title_once: bool,
    pub focus_title_once: bool,
    pub editing_time: bool,
    pub time_drag: Option<(f32, f64)>,
    pub undo_snapshot: Vec<TimelineMarker>,
}

/// Interactive state for CapCut `10.1.0.4336` Timeline Ruler & Clip Markers.
#[derive(Debug, Default)]
pub struct TimelineMarkerUiState {
    drag: Option<ActiveMarkerDrag>,
    pub context_menu: Option<MarkerContextMenuState>,
    pub edit_dialog: Option<MarkerEditDialogState>,
    pub hovered_tooltip: Option<(Pos2, String)>,
    /// Per-frame visible clip anchor rectangles `(clip_id, clip_rect, is_dimmed)` collected during
    /// clip rendering so Clip Markers (`fromSegment: true`) render cleanly on top of clip borders.
    pub visible_clip_anchors: Vec<(u64, Rect, bool)>,
    /// Set to `true` whenever the pointer interacts with a marker pin this frame so the underlying
    /// ruler/clip doesn't also hijack the click/drag.
    pub consumed_pointer_this_frame: bool,
}

impl TimelineMarkerUiState {
    /// Returns `true` when any marker popup, context menu, or drag gesture is active.
    #[must_use]
    pub fn is_modal_open(&self) -> bool {
        self.edit_dialog.is_some() || self.context_menu.is_some()
    }

    /// Closes marker popups and clears transient hover state.
    pub fn close_popups(&mut self) {
        self.context_menu = None;
        self.edit_dialog = None;
    }

    /// Opens CapCut's `TimeMarkEditDialog.qml` (`350×150+6`) anchored directly above `anchor_pin`.
    pub fn open_edit_dialog(
        &mut self,
        state: &EditorWorkspaceState,
        marker_id: u64,
        anchor_pin: Pos2,
        fps: f64,
    ) {
        let Some(m) = state.timeline_markers.iter().find(|m| m.id == marker_id) else {
            return;
        };
        let tl_secs = state.marker_timeline_secs(m).unwrap_or(m.time_secs);
        self.context_menu = None;
        self.edit_dialog = Some(MarkerEditDialogState {
            marker_id: m.id,
            anchor_pin,
            title_buf: m.title.clone(),
            time_buf: format_marker_smpte(tl_secs, fps),
            color_idx: m.color_idx,
            select_all_title_once: !m.edited_title,
            focus_title_once: true,
            editing_time: false,
            time_drag: None,
            undo_snapshot: state.timeline_markers.clone(),
        });
    }
}

/// Converts a CapCut 5-color marker palette index (`0..5`) into an `egui::Color32`.
#[must_use]
pub fn marker_color32(color_idx: u8) -> Color32 {
    let [r, g, b] =
        CAPCUT_MARKER_COLORS_RGB[(color_idx as usize) % CAPCUT_MARKER_COLORS_RGB.len()];
    Color32::from_rgb(r, g, b)
}

/// Paints CapCut `TimelineTimeMarkItem.qml:228-239` exact downward-pointing shield pin
/// (`viewBox 0 0 8 11`) anchored at its bottom tip `tip_pos`.
pub fn paint_capcut_marker_pin(
    painter: &egui::Painter,
    tip_pos: Pos2,
    w: f32,
    h: f32,
    fill: Color32,
    stroke: Stroke,
) {
    let hw = w * 0.5;
    let top_y = tip_pos.y - h;
    let shoulder_y = top_y + h * 0.62;
    let r = (w * 0.14).clamp(0.8, 1.5);
    let pts = vec![
        Pos2::new(tip_pos.x - hw + r, top_y),
        Pos2::new(tip_pos.x + hw - r, top_y),
        Pos2::new(tip_pos.x + hw, top_y + r),
        Pos2::new(tip_pos.x + hw, shoulder_y),
        Pos2::new(tip_pos.x, tip_pos.y),
        Pos2::new(tip_pos.x - hw, shoulder_y),
        Pos2::new(tip_pos.x - hw, top_y + r),
    ];
    painter.add(Shape::convex_polygon(pts, fill, stroke));
}

/// Paints & handles all interactions (hover 1.25× + tooltip, click-to-jump, double-click edit,
/// drag-reposition + live scrub, right-click menu) for viewport-visible Timeline Ruler markers
/// (`fromSegment: false`, **O(log N + K_visible)**).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_and_interact_ruler_markers(
    ui: &mut egui::Ui,
    ruler_clip: Rect,
    timeline_panel_rect: Rect,
    origin_x: f32,
    px_per_sec: f32,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    ui_state.marker_ui.hovered_tooltip = None;
    ui_state.marker_ui.consumed_pointer_this_frame = false;

    let pps = px_per_sec.max(1e-3);
    let view_t0 = (f64::from(ruler_clip.min.x - origin_x) / f64::from(pps) - 0.5).max(0.0);
    let view_t1 = (f64::from(ruler_clip.max.x - origin_x) / f64::from(pps) + 0.5).max(view_t0);
    let visible: Vec<(u64, f64, u8, String)> = state
        .visible_ruler_markers_in_range(view_t0, view_t1)
        .iter()
        .map(|m| (m.id, m.time_secs, m.color_idx, m.title.clone()))
        .collect();

    let painter = ui.painter().with_clip_rect(ruler_clip.expand2(Vec2::new(8.0, 4.0)));
    let bottom_y = ruler_clip.max.y.round();

    for (mid, mt, color_idx, title) in visible {
        let mx = (origin_x + (mt as f32) * px_per_sec).round();
        let tip = Pos2::new(mx, bottom_y);
        interact_and_paint_single_marker(
            ui,
            &painter,
            timeline_panel_rect,
            origin_x,
            px_per_sec,
            fps,
            mid,
            None,
            mt,
            color_idx,
            &title,
            tip,
            false,
            state,
            ui_state,
        );
    }

    // Continue active ruler/clip marker drag even if pointer moves outside the pin's hit box.
    update_active_marker_drag(ui, timeline_panel_rect, origin_x, px_per_sec, state, ui_state);
}

/// Paints & handles all interactions for Clip-Attached Markers (`fromSegment: true`, anchored on
/// top edge of each visible clip `bottom = clip_rect.min.y + 4.0`, exact `TimelineTimeMarkItem.qml:40-44`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_and_interact_clip_markers(
    ui: &mut egui::Ui,
    tracks_clip: Rect,
    timeline_panel_rect: Rect,
    origin_x: f32,
    px_per_sec: f32,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let anchors = std::mem::take(&mut ui_state.marker_ui.visible_clip_anchors);
    if anchors.is_empty() {
        return;
    }
    let painter = ui
        .painter()
        .with_clip_rect(tracks_clip.expand2(Vec2::new(8.0, 10.0)));

    for (clip_id, clip_rect, is_dimmed) in anchors {
        // O(log N) contiguous lookup for this clip's markers.
        let slice_len = state.clip_markers_slice(clip_id).len();
        if slice_len == 0 {
            continue;
        }
        let markers_for_clip: Vec<(u64, f64, u8, String)> = state
            .clip_markers_slice(clip_id)
            .iter()
            .filter_map(|m| {
                let tl_t = state.marker_timeline_secs(m)?;
                Some((m.id, tl_t, m.color_idx, m.title.clone()))
            })
            .collect();

        for (mid, mt, color_idx, title) in markers_for_clip {
            let mx = (origin_x + (mt as f32) * px_per_sec).round();
            if mx < clip_rect.min.x - 5.0 || mx > clip_rect.max.x + 5.0 {
                continue;
            }
            // Exact `TimelineTimeMarkItem.qml:40-41`: bottom dips 4px onto top border of clip!
            let tip = Pos2::new(mx, (clip_rect.min.y + 4.0).round());
            interact_and_paint_single_marker(
                ui,
                &painter,
                timeline_panel_rect,
                origin_x,
                px_per_sec,
                fps,
                mid,
                Some(clip_id),
                mt,
                color_idx,
                &title,
                tip,
                is_dimmed,
                state,
                ui_state,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn interact_and_paint_single_marker(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    timeline_panel_rect: Rect,
    origin_x: f32,
    px_per_sec: f32,
    fps: f64,
    marker_id: u64,
    clip_id: Option<u64>,
    tl_secs: f64,
    color_idx: u8,
    title: &str,
    tip: Pos2,
    is_dimmed: bool,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let is_dragging_this = ui_state
        .marker_ui
        .drag
        .as_ref()
        .is_some_and(|d| d.marker_id == marker_id);
    let is_editing_this = ui_state
        .marker_ui
        .edit_dialog
        .as_ref()
        .is_some_and(|e| e.marker_id == marker_id);
    let is_menu_this = ui_state
        .marker_ui
        .context_menu
        .as_ref()
        .is_some_and(|m| m.marker_id == marker_id);

    let hit_r = Rect::from_min_max(
        Pos2::new(tip.x - 7.0, tip.y - 14.0),
        Pos2::new(tip.x + 7.0, tip.y + 2.0),
    );
    let resp = ui.interact(
        hit_r,
        egui::Id::NULL.with(("ed_tl_mark_pin", marker_id)),
        Sense::click_and_drag(),
    );

    let hovered = resp.hovered() || is_dragging_this || is_editing_this || is_menu_this;
    if resp.hovered() || is_dragging_this {
        ui.ctx().set_cursor_icon(if is_dragging_this {
            CursorIcon::Grabbing
        } else {
            CursorIcon::PointingHand
        });
    }
    if resp.hovered() || resp.is_pointer_button_down_on() || resp.secondary_clicked() {
        ui_state.marker_ui.consumed_pointer_this_frame = true;
    }

    // Exact CapCut `TimelineTimeMarkItem.qml:20-21,49-50`: `8×11` normal -> `1.25×` (`10×13.75`) on hover/active!
    let (pin_w, pin_h) = if hovered { (10.0, 13.75) } else { (8.0, 11.0) };
    let mut fill = marker_color32(color_idx);
    if is_dimmed {
        fill = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 64);
    }
    let stroke = if is_editing_this || is_dragging_this {
        Stroke::new(1.2, Color32::WHITE)
    } else {
        Stroke::new(0.7, Color32::from_black_alpha(64))
    };
    paint_capcut_marker_pin(painter, tip, pin_w, pin_h, fill, stroke);

    // Subtle vertical alignment guide line while actively dragging a marker (`> 3px` threshold).
    if is_dragging_this
        && ui_state
            .marker_ui
            .drag
            .as_ref()
            .is_some_and(|d| d.over_threshold)
    {
        ui.painter().line_segment(
            [
                Pos2::new(tip.x, timeline_panel_rect.min.y + 38.0),
                Pos2::new(tip.x, timeline_panel_rect.max.y - 8.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 150)),
        );
    }

    // Instant CapCut `LVToolTip` (`hoverMessage = "%1\n%2"`, `needDelayShow: false`).
    if resp.hovered() && !is_dragging_this && !is_editing_this && !is_menu_this {
        let msg = format!("{title}\n{}", format_marker_smpte(tl_secs, fps));
        ui_state.marker_ui.hovered_tooltip = Some((Pos2::new(tip.x, tip.y - pin_h - 4.0), msg));
    }

    // Right-click -> CapCut `TimelineTimeMarkItem.qml:168-203` `LVMenu`.
    if resp.secondary_clicked() {
        let mpos = ui
            .input(|i| i.pointer.interact_pos())
            .unwrap_or(Pos2::new(tip.x, tip.y + 4.0));
        ui_state.marker_ui.edit_dialog = None;
        ui_state.marker_ui.context_menu = Some(MarkerContextMenuState {
            marker_id,
            clip_id,
            menu_pos: mpos,
            anchor_pin: Pos2::new(tip.x, tip.y - pin_h),
        });
        ui_state.marker_ui.consumed_pointer_this_frame = true;
        return;
    }

    // Double-click -> CapCut `TimeMarkEditDialog.qml` floating popover above the pin.
    if resp.double_clicked() {
        ui_state.marker_ui.drag = None;
        ui_state.marker_ui.open_edit_dialog(
            state,
            marker_id,
            Pos2::new(tip.x, tip.y - pin_h),
            fps,
        );
        ui_state.marker_ui.consumed_pointer_this_frame = true;
        return;
    }

    // Start drag candidate on primary press (commits jump on clean click, or moves marker after >3px).
    if resp.drag_started()
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        ui_state.marker_ui.context_menu = None;
        ui_state.marker_ui.drag = Some(ActiveMarkerDrag {
            marker_id,
            press_x: p.x,
            orig_tl_secs: tl_secs,
            over_threshold: false,
            undo_snapshot: state.timeline_markers.clone(),
        });
        ui_state.marker_ui.consumed_pointer_this_frame = true;
    } else if resp.clicked() {
        // Single-click (`TimelineTimeMarkItemViewModel::clicked`): jump playhead cleanly to marker!
        ui_state.marker_ui.context_menu = None;
        state.clear_media_selection();
        ui_state.shuttle_speed = 0.0;
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
        state.timeline_playhead_secs = tl_secs.max(0.0);
        ui_state.timeline_seek_dirty = true;
        ui_state.marker_ui.consumed_pointer_this_frame = true;
        ui.ctx().request_repaint();
    }

    // Keep open edit dialog anchored to the pin's live screen position when scrolling/zooming.
    if let Some(ref mut dlg) = ui_state.marker_ui.edit_dialog
        && dlg.marker_id == marker_id
    {
        dlg.anchor_pin = Pos2::new(tip.x, tip.y - pin_h);
    }
    let _ = (origin_x, px_per_sec);
}

fn update_active_marker_drag(
    ui: &egui::Ui,
    _timeline_panel_rect: Rect,
    _origin_x: f32,
    px_per_sec: f32,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let Some(mut drag) = ui_state.marker_ui.drag.take() else {
        return;
    };
    let (primary_down, ptr_pos, esc_pressed) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.latest_pos(),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if esc_pressed {
        state.timeline_markers = drag.undo_snapshot;
        ui.ctx().request_repaint();
        return;
    }
    if !primary_down {
        if drag.over_threshold {
            state.push_marker_undo_snapshot(drag.undo_snapshot);
            ui_state.timeline_seek_dirty = true;
            ui.ctx().request_repaint();
        }
        return;
    }
    ui_state.marker_ui.consumed_pointer_this_frame = true;
    if let Some(p) = ptr_pos {
        let dx = p.x - drag.press_x;
        if dx.abs() > 3.0 {
            drag.over_threshold = true;
        }
        if drag.over_threshold {
            let new_t = (drag.orig_tl_secs + f64::from(dx) / f64::from(px_per_sec.max(1.0))).max(0.0);
            if let Some(clamped) = state.move_marker_to_timeline_secs(drag.marker_id, new_t, false) {
                state.clear_media_selection();
                if state.is_playing {
                    state.is_playing = false;
                    ui_state.stop_playback();
                }
                state.timeline_playhead_secs = clamped;
                ui_state.timeline_seek_dirty = true;
                ui.ctx().request_repaint();
            }
        }
    }
    ui_state.marker_ui.drag = Some(drag);
}

/// Renders all floating CapCut `10.1.0.4336` Marker overlays (hover tooltip, right-click `LVMenu`,
/// and `350×(150+6)` `TimeMarkEditDialog.qml` popover).
pub(super) fn show_marker_floating_overlays(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    px_per_sec: f32,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    show_marker_hover_tooltip(ui, parent_rect, ui_state, cleartype_text);
    show_marker_context_menu(ui, parent_rect, fps, state, ui_state, cleartype_text);
    show_marker_edit_dialog(ui, parent_rect, px_per_sec, fps, state, ui_state, cleartype_text);
}

fn show_marker_hover_tooltip(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    ui_state: &EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some((anchor, ref msg)) = ui_state.marker_ui.hovered_tooltip else {
        return;
    };
    let lines: Vec<&str> = msg.lines().collect();
    if lines.is_empty() {
        return;
    }
    let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(8);
    let w = ((max_chars as f32) * 6.8 + 18.0).clamp(84.0, 260.0).round();
    let h = (lines.len() as f32 * 16.0 + 10.0).round();
    let pos = Pos2::new(
        (anchor.x - w * 0.5).clamp(parent_rect.min.x + 6.0, (parent_rect.max.x - w - 6.0).max(parent_rect.min.x)),
        (anchor.y - h - 4.0).clamp(parent_rect.min.y + 6.0, (parent_rect.max.y - h - 6.0).max(parent_rect.min.y)),
    );
    let bg = Color32::from_rgb(0x1B, 0x1B, 0x1C);
    egui::Area::new(egui::Id::NULL.with("ed_tl_marker_tooltip"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(4), bg);
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3E)),
                StrokeKind::Inside,
            );
            for (idx, line) in lines.iter().enumerate() {
                let fg = if idx == 0 {
                    Color32::from_rgb(0xEA, 0xEA, 0xEF)
                } else {
                    Color32::from_rgb(0x9E, 0x9E, 0xA8)
                };
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(r.center().x, r.min.y + 12.0 + (idx as f32) * 16.0),
                    line,
                    11.0,
                    if idx == 0 { CtWeight::SemiBold } else { CtWeight::Regular },
                    fg,
                    bg,
                );
            }
        });
}

fn show_marker_context_menu(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(menu) = ui_state.marker_ui.context_menu else {
        return;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.marker_ui.context_menu = None;
        return;
    }

    let delete_all_label = if menu.clip_id.is_some() {
        "Delete all markers in clip"
    } else {
        "Delete all markers in timeline"
    };
    let rows = ["Delete marker", delete_all_label, "Edit marker"];
    const MENU_W: f32 = 208.0;
    const ROW_H: f32 = 28.0;
    let menu_h = (rows.len() as f32) * ROW_H + 8.0;
    let pos = Pos2::new(
        menu.menu_pos
            .x
            .clamp(parent_rect.min.x + 6.0, (parent_rect.max.x - MENU_W - 6.0).max(parent_rect.min.x))
            .round(),
        menu.menu_pos
            .y
            .clamp(parent_rect.min.y + 6.0, (parent_rect.max.y - menu_h - 6.0).max(parent_rect.min.y))
            .round(),
    );

    let mut action: Option<usize> = None;
    let mut menu_rect = Rect::NOTHING;

    egui::Area::new(egui::Id::NULL.with("ed_tl_marker_ctx_menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .constrain(true)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(MENU_W, menu_h), Sense::hover());
            menu_rect = r;
            let sh = egui::epaint::Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: Color32::from_black_alpha(165),
            };
            ui.painter().add(sh.as_shape(r, CornerRadius::same(6)));
            let bg = Color32::from_rgb(0x26, 0x26, 0x29);
            ui.painter().rect_filled(r, CornerRadius::same(6), bg);
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(6),
                Stroke::new(1.0, Color32::from_rgb(0x3B, 0x3B, 0x42)),
                StrokeKind::Inside,
            );
            for (idx, lbl) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(r.min.x + 4.0, r.min.y + 4.0 + (idx as f32) * ROW_H),
                    Vec2::new(MENU_W - 8.0, ROW_H),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_tl_mark_ctx_row", idx)),
                    Sense::click(),
                );
                let row_bg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x38, 0x38, 0x40)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(rr, CornerRadius::same(4), row_bg);
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rr.min.x + 10.0, rr.center().y),
                    lbl,
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xEA, 0xEA, 0xEF),
                    row_bg,
                );
                if resp.clicked() {
                    action = Some(idx);
                }
            }
        });

    let now = ui.input(|i| i.time);
    match action {
        Some(0) => {
            ui_state.marker_ui.context_menu = None;
            if state.delete_marker_by_id(menu.marker_id) {
                ui_state.show_toast("Marker deleted", now);
            }
        }
        Some(1) => {
            ui_state.marker_ui.context_menu = None;
            let removed = if let Some(cid) = menu.clip_id {
                state.delete_all_markers_in_clip(cid)
            } else {
                state.delete_all_ruler_markers()
            };
            if removed > 0 {
                ui_state.show_toast("All markers deleted", now);
            }
        }
        Some(2) => {
            ui_state.marker_ui.open_edit_dialog(state, menu.marker_id, menu.anchor_pin, fps);
        }
        _ => {
            // Dismiss menu on outside click.
            if ui.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed())
                && ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| !menu_rect.contains(p))
            {
                ui_state.marker_ui.context_menu = None;
            }
        }
    }
}

/// Renders CapCut `10.1.0.4336` `TimeMarkEditDialog.qml` (`350 × 150 + 6px` downward triangle,
/// `Black1 #1B1B1C`, title input, draggable SMPTE timecode input, 5 exact CapCut shield color
/// swatches, and right-aligned `Done` + `Delete` buttons).
#[allow(clippy::too_many_arguments)]
fn show_marker_edit_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    px_per_sec: f32,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(mut dlg) = ui_state.marker_ui.edit_dialog.take() else {
        return;
    };
    if !state.timeline_markers.iter().any(|m| m.id == dlg.marker_id) {
        return;
    }

    let (esc_pressed, enter_pressed, now) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Enter),
            i.time,
        )
    });
    if esc_pressed {
        state.timeline_markers = dlg.undo_snapshot;
        ui.ctx().request_repaint();
        return;
    }

    // Exact `TimeMarkEditDialog.qml` geometry (`width: 350, height: 150 + triangleHeight(6)`).
    const W: f32 = 350.0;
    const CARD_H: f32 = 150.0;
    const TRI_H: f32 = 6.0;
    const TRI_W: f32 = 13.0;
    const COL_BG: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1C);
    const COL_INPUT: Color32 = Color32::from_rgb(0x34, 0x33, 0x37);
    const COL_TEXT: Color32 = Color32::from_rgb(0xEA, 0xEA, 0xEF);
    const COL_CYAN: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
    const COL_CYAN_HOVER: Color32 = Color32::from_rgb(0x33, 0xCD, 0xD7);

    let min_x = parent_rect.min.x + 8.0;
    let max_x = (parent_rect.max.x - W - 8.0).max(min_x);
    let dlg_x = (dlg.anchor_pin.x - W * 0.5).clamp(min_x, max_x).round();
    let dlg_y = (dlg.anchor_pin.y - CARD_H - TRI_H - 4.0)
        .clamp(parent_rect.min.y + 8.0, (parent_rect.max.y - CARD_H - TRI_H - 8.0).max(parent_rect.min.y + 8.0))
        .round();
    // Exact `VECreator.dll` `0x28e1ea2..0x28e1f63`: `triangleX` clamped to `[8.0, 342.0]`.
    let tri_x = (dlg.anchor_pin.x - dlg_x).clamp(8.0, W - 8.0);

    let mut do_save = enter_pressed;
    let mut do_delete = false;
    let mut card_rect = Rect::NOTHING;

    egui::Area::new(egui::Id::NULL.with("ed_tl_marker_edit_dialog"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(dlg_x, dlg_y))
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (full_r, _) =
                ui.allocate_exact_size(Vec2::new(W, CARD_H + TRI_H), Sense::hover());
            let card_r = Rect::from_min_size(full_r.min, Vec2::new(W, CARD_H));
            card_rect = card_r;

            let sh = egui::epaint::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_black_alpha(185),
            };
            ui.painter().add(sh.as_shape(card_r, CornerRadius::same(8)));
            ui.painter()
                .rect_filled(card_r, CornerRadius::same(8), COL_BG);
            ui.painter().rect_stroke(
                card_r,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x4A)),
                StrokeKind::Inside,
            );

            // Downward pointer triangle (`TimeMarkEditDialog.qml:76-105`, `13×6`).
            let tx = card_r.min.x + tri_x;
            let ty = card_r.max.y - 1.0;
            let tri_pts = vec![
                Pos2::new(tx - TRI_W * 0.5, ty),
                Pos2::new(tx + TRI_W * 0.5, ty),
                Pos2::new(tx, ty + TRI_H),
            ];
            ui.painter().add(Shape::convex_polygon(tri_pts, COL_BG, Stroke::NONE));
            ui.painter().line_segment(
                [Pos2::new(tx - TRI_W * 0.5, ty + 0.5), Pos2::new(tx, ty + TRI_H)],
                Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x4A)),
            );
            ui.painter().line_segment(
                [Pos2::new(tx + TRI_W * 0.5, ty + 0.5), Pos2::new(tx, ty + TRI_H)],
                Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x4A)),
            );

            // --- Row 1: Marker Title Input (`16px` top, `22px` height, `maxLength: 40`) ---
            let r1 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, card_r.min.y + 16.0),
                Vec2::new(W - 32.0, 22.0),
            );
            ui.painter()
                .rect_filled(r1, CornerRadius::same(4), COL_INPUT);
            let title_id = egui::Id::NULL.with(("ed_mark_title_edit", dlg.marker_id));
            let title_focused = ui.ctx().memory(|m| m.has_focus(title_id));
            ui.painter().rect_stroke(
                r1,
                CornerRadius::same(4),
                Stroke::new(1.0, if title_focused { COL_CYAN } else { COL_INPUT }),
                StrokeKind::Inside,
            );
            let mut title_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(r1.shrink2(Vec2::new(6.0, 2.0))));
            let title_resp = title_ui.add(
                egui::TextEdit::singleline(&mut dlg.title_buf)
                    .id(title_id)
                    .frame(egui::Frame::NONE)
                    .font(FontId::new(11.5, FontFamily::Proportional))
                    .text_color(COL_TEXT)
                    .desired_width(r1.width() - 12.0),
            );
            if dlg.focus_title_once {
                dlg.focus_title_once = false;
                title_resp.request_focus();
                if dlg.select_all_title_once {
                    dlg.select_all_title_once = false;
                    if let Some(mut st_te) = egui::TextEdit::load_state(ui.ctx(), title_id) {
                        st_te.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(dlg.title_buf.chars().count()),
                        )));
                        st_te.store(ui.ctx(), title_id);
                    }
                }
            }
            if title_resp.changed() {
                dlg.title_buf = sanitize_marker_title(&dlg.title_buf);
                let _ = state.update_marker_title(dlg.marker_id, &dlg.title_buf, false);
            }

            // --- Row 2: Draggable & Editable SMPTE Timecode (`8px` gap, `22px` height) ---
            let r2 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, r1.max.y + 8.0),
                Vec2::new(W - 32.0, 22.0),
            );
            ui.painter()
                .rect_filled(r2, CornerRadius::same(4), COL_INPUT);
            let time_id = egui::Id::NULL.with(("ed_mark_time_edit", dlg.marker_id));
            let time_focused = dlg.editing_time || ui.ctx().memory(|m| m.has_focus(time_id));
            ui.painter().rect_stroke(
                r2,
                CornerRadius::same(4),
                Stroke::new(1.0, if time_focused { COL_CYAN } else { COL_INPUT }),
                StrokeKind::Inside,
            );

            if dlg.editing_time {
                let mut time_ui =
                    ui.new_child(egui::UiBuilder::new().max_rect(r2.shrink2(Vec2::new(6.0, 2.0))));
                let tr = time_ui.add(
                    egui::TextEdit::singleline(&mut dlg.time_buf)
                        .id(time_id)
                        .frame(egui::Frame::NONE)
                        .font(FontId::new(11.5, FontFamily::Proportional))
                        .text_color(COL_TEXT)
                        .desired_width(r2.width() - 12.0),
                );
                tr.request_focus();
                if tr.changed() {
                    dlg.time_buf = dlg
                        .time_buf
                        .chars()
                        .filter(|c| c.is_ascii_digit() || *c == ':')
                        .take(12)
                        .collect();
                }
                if enter_pressed || tr.lost_focus() {
                    if let Some(parsed) = parse_marker_smpte(&dlg.time_buf, fps)
                        && let Some(clamped) =
                            state.move_marker_to_timeline_secs(dlg.marker_id, parsed, false)
                    {
                        dlg.time_buf = format_marker_smpte(clamped, fps);
                        state.timeline_playhead_secs = clamped;
                        ui_state.timeline_seek_dirty = true;
                    }
                    dlg.editing_time = false;
                }
            } else {
                let tc_resp = ui.interact(
                    r2,
                    egui::Id::NULL.with(("ed_mark_time_drag", dlg.marker_id)),
                    Sense::click_and_drag(),
                );
                if tc_resp.hovered() || dlg.time_drag.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
                if tc_resp.double_clicked() || tc_resp.clicked() {
                    dlg.editing_time = true;
                    dlg.time_drag = None;
                } else if tc_resp.drag_started()
                    && let Some(p) = ui.input(|i| i.pointer.interact_pos())
                {
                    let cur_t = state
                        .timeline_markers
                        .iter()
                        .find(|m| m.id == dlg.marker_id)
                        .and_then(|m| state.marker_timeline_secs(m))
                        .unwrap_or(0.0);
                    dlg.time_drag = Some((p.x, cur_t));
                }
                if let Some((start_x, start_t)) = dlg.time_drag {
                    if ui.input(|i| i.pointer.primary_down()) {
                        if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                            let new_t = (start_t
                                + f64::from(p.x - start_x) / f64::from(px_per_sec.max(10.0)))
                            .max(0.0);
                            if let Some(clamped) =
                                state.move_marker_to_timeline_secs(dlg.marker_id, new_t, false)
                            {
                                dlg.time_buf = format_marker_smpte(clamped, fps);
                                state.timeline_playhead_secs = clamped;
                                ui_state.timeline_seek_dirty = true;
                                ui.ctx().request_repaint();
                            }
                        }
                    } else {
                        dlg.time_drag = None;
                    }
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(r2.min.x + 8.0, r2.center().y),
                    &dlg.time_buf,
                    11.5,
                    CtWeight::SemiBold,
                    COL_TEXT,
                    COL_INPUT,
                );
            }

            // --- Row 3: 5 Exact CapCut Shield Color Swatches (`TimeMarkEditDialog.qml:264`) ---
            let r3_y = r2.max.y + 8.0;
            let swatch_start_x = card_r.min.x + 16.0 + 104.0;
            for idx in 0..CAPCUT_MARKER_COLORS_RGB.len() {
                let sr = Rect::from_min_size(
                    Pos2::new(swatch_start_x + (idx as f32) * 22.0, r3_y + 4.0),
                    Vec2::splat(22.0),
                );
                let sresp = ui.interact(
                    sr,
                    egui::Id::NULL.with(("ed_mark_swatch", idx)),
                    Sense::click(),
                );
                if sresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let selected = (dlg.color_idx as usize) == idx;
                let (sw, sh) = if selected || sresp.hovered() {
                    (10.0, 12.0)
                } else {
                    (8.0, 10.0)
                };
                let tip = Pos2::new(sr.center().x, sr.center().y + sh * 0.5);
                let st = if selected {
                    Stroke::new(1.2, Color32::WHITE)
                } else {
                    Stroke::NONE
                };
                paint_capcut_marker_pin(ui.painter(), tip, sw, sh, marker_color32(idx as u8), st);
                if sresp.clicked() {
                    dlg.color_idx = idx as u8;
                    let _ = state.update_marker_color(dlg.marker_id, idx as u8, false);
                }
            }

            // --- Row 4: Right-Aligned `Done` (`72×24`) + `Delete` (`72×24`) (`TimeMarkEditDialog.qml:295-350`) ---
            let btn_y = r3_y + 22.0 + 16.0;
            let del_r = Rect::from_min_size(
                Pos2::new(card_r.max.x - 16.0 - 72.0, btn_y),
                Vec2::new(72.0, 24.0),
            );
            let done_r = Rect::from_min_size(
                Pos2::new(del_r.min.x - 8.0 - 72.0, btn_y),
                Vec2::new(72.0, 24.0),
            );

            let done_resp =
                ui.interact(done_r, egui::Id::NULL.with("ed_mark_done_btn"), Sense::click());
            let done_bg = if done_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x00, 0x9B, 0xA5)
            } else if done_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                COL_CYAN_HOVER
            } else {
                COL_CYAN
            };
            ui.painter()
                .rect_filled(done_r, CornerRadius::same(4), done_bg);
            cleartype_text.paint_center_w(
                ui,
                done_r.center(),
                "Done",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0A, 0x10, 0x12),
                done_bg,
            );
            if done_resp.clicked() {
                do_save = true;
            }

            let del_resp =
                ui.interact(del_r, egui::Id::NULL.with("ed_mark_del_btn"), Sense::click());
            let del_bg = if del_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x36, 0x36, 0x3C)
            } else if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x52, 0x52, 0x5A)
            } else {
                Color32::from_rgb(0x42, 0x42, 0x48)
            };
            ui.painter()
                .rect_filled(del_r, CornerRadius::same(4), del_bg);
            cleartype_text.paint_center_w(
                ui,
                del_r.center(),
                "Delete",
                11.5,
                CtWeight::SemiBold,
                COL_TEXT,
                del_bg,
            );
            if del_resp.clicked() {
                do_delete = true;
            }
        });

    // Clicking outside auto-saves & closes (`TimeMarkEditDialog.qml:67-71`).
    if !do_save
        && !do_delete
        && dlg.time_drag.is_none()
        && ui.input(|i| i.pointer.primary_pressed())
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !card_rect.contains(p))
    {
        do_save = true;
    }

    if do_delete {
        state.timeline_markers = dlg.undo_snapshot;
        let _ = state.delete_marker_by_id(dlg.marker_id);
        ui_state.show_toast("Marker deleted", now);
    } else if do_save {
        if let Some(parsed) = parse_marker_smpte(&dlg.time_buf, fps) {
            let _ = state.move_marker_to_timeline_secs(dlg.marker_id, parsed, false);
        }
        let _ = state.update_marker_title(dlg.marker_id, &dlg.title_buf, false);
        let _ = state.update_marker_color(dlg.marker_id, dlg.color_idx, false);
        state.push_marker_undo_snapshot(dlg.undo_snapshot);
        ui.ctx().request_repaint();
    } else {
        ui_state.marker_ui.edit_dialog = Some(dlg);
    }
}
