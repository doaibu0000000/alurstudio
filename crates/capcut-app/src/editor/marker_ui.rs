//! CapCut Desktop `10.1.0.4336` Timeline & Clip Marker UI (`TimelineTimeMarkItem.qml`,
//! `TimeMarkEditDialog.qml`, `TimelineTimeMarkItemViewModel`, `TimelineTimeMarkEditViewModel`
//! from `VECreator.dll` + `FusionUI.dll`, pixel-verified against live CapCut `10.1` recording).
//!
//! Super-Extreme Rust engineering:
//! - Viewport-culled **O(log N + K_visible)** marker rendering & hit-testing via sorted slices
//!   (`visible_ruler_markers_in_range` + `clip_markers_slice`).
//! - Dragging a marker scrubs Player live via CapCut's golden `#D4A500` Preview Axis at 60+ FPS
//!   **without moving the white playhead**, committing ONE clean atomic Undo snapshot on release.
//! - Pixel-exact `8×11` (`1.25×` hover) downward-shield marker pins rendered in front of the
//!   playhead stem, below-pin left-aligned `%1\n%2` tooltip, right-click `LVMenu`, and
//!   `350×(150+6)` `TimeMarkEditDialog` popover with white selection block, draggable SMPTE
//!   timecode, 5 exact CapCut color swatches, and crisp white-on-cyan `Done` / `Delete` buttons.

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
    current_tl_secs: f64,
    over_threshold: bool,
    undo_snapshot: Vec<TimelineMarker>,
}

#[derive(Debug, Clone, Copy)]
pub struct MarkerContextMenuState {
    pub marker_id: u64,
    pub clip_id: Option<u64>,
    pub menu_pos: Pos2,
    pub anchor_pin: Pos2,
    pub just_opened: bool,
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
    pub time_drag: Option<(f32, f64, f64)>,
    pub undo_snapshot: Vec<TimelineMarker>,
    pub just_opened: bool,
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
}

impl TimelineMarkerUiState {
    /// Returns `true` when any marker popup or context menu is open.
    #[must_use]
    pub fn is_modal_open(&self) -> bool {
        self.edit_dialog.is_some() || self.context_menu.is_some()
    }

    /// Returns the live preview-axis timestamp (`#D4A500`) driven by an active marker drag so
    /// CapCut scrubs the Player live WITHOUT moving the committed white playhead (`f10_drag_preview.png`).
    #[must_use]
    pub fn active_drag_preview_secs(&self) -> Option<f64> {
        if let Some(ref d) = self.drag
            && d.over_threshold
        {
            return Some(d.current_tl_secs);
        }
        if let Some(ref e) = self.edit_dialog
            && let Some((_, _, cur_t)) = e.time_drag
        {
            return Some(cur_t);
        }
        None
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
            just_opened: true,
        });
    }
}

/// Exact hit box for a CapCut `TimelineTimeMarkItem.qml` marker pin anchored at its bottom tip.
#[inline]
fn marker_pin_hit_rect(tip: Pos2) -> Rect {
    Rect::from_min_max(
        Pos2::new(tip.x - 7.0, tip.y - 14.0),
        Pos2::new(tip.x + 7.0, tip.y + 2.0),
    )
}

/// Zero-allocation **O(log N)** pre-scrub check returning `true` when `pointer_pos` is over ANY
/// visible Timeline Ruler or Clip Marker pin (or while dragging a marker). Called BEFORE
/// `resolve_playhead_scrub_step` so clicking/right-clicking/dragging a marker pin NEVER triggers
/// playhead scrubbing or the playhead `←|→` cursor — even when the playhead sits directly on it.
#[must_use]
pub(super) fn is_pointer_over_visible_marker(
    pointer_pos: Option<Pos2>,
    ruler_marker_clip: Option<Rect>,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
) -> bool {
    if ui_state.marker_ui.drag.is_some() {
        return true;
    }
    let Some(p) = pointer_pos else {
        return false;
    };
    let pps = px_per_sec.max(1e-3);
    if let Some(rc) = ruler_marker_clip {
        let bottom_y = rc.max.y.round();
        if p.y >= bottom_y - 14.0
            && p.y <= bottom_y + 2.0
            && p.x >= rc.min.x - 8.0
            && p.x <= rc.max.x + 8.0
        {
            let dt = f64::from(9.0 / pps);
            let pt_t = f64::from(p.x - origin_x) / f64::from(pps);
            let t0 = (pt_t - dt).max(0.0);
            let t1 = (pt_t + dt).max(t0);
            for m in state.visible_ruler_markers_in_range(t0, t1) {
                let mx = (origin_x + (m.time_secs as f32) * px_per_sec).round();
                if marker_pin_hit_rect(Pos2::new(mx, bottom_y)).contains(p) {
                    return true;
                }
            }
        }
    }
    for &(clip_id, clip_rect, _) in &ui_state.marker_ui.visible_clip_anchors {
        let tip_y = (clip_rect.min.y + 4.0).round();
        if p.y < tip_y - 14.0
            || p.y > tip_y + 2.0
            || p.x < clip_rect.min.x - 8.0
            || p.x > clip_rect.max.x + 8.0
        {
            continue;
        }
        for m in state.clip_markers_slice(clip_id) {
            if let Some(tl_t) = state.marker_timeline_secs(m) {
                let mx = (origin_x + (tl_t as f32) * px_per_sec).round();
                if mx >= clip_rect.min.x - 5.0
                    && mx <= clip_rect.max.x + 5.0
                    && marker_pin_hit_rect(Pos2::new(mx, tip_y)).contains(p)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Resets per-frame transient marker hover state right before the top-Z (`z = 21`) marker passes.
pub(super) fn begin_marker_frame(ui_state: &mut EditorUiState) {
    ui_state.marker_ui.hovered_tooltip = None;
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

/// Paints & handles all interactions for viewport-visible Timeline Ruler markers (`fromSegment: false`,
/// **O(log N + K_visible)**). Runs AFTER `ed_tl_ruler`, clips, and `ed_tl_playhead`/`ed_tl_playhead_stem`
/// so Ruler Marker pins hold CapCut's exact top Z-order (`TimelineTimeMarkItem.qml` `segmentMarkZ = 21`)
/// for BOTH painting (in front of white playhead stem) AND pointer hit-testing!
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_and_interact_ruler_markers(
    ui: &mut egui::Ui,
    ruler_clip: Rect,
    origin_x: f32,
    px_per_sec: f32,
    fps: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let pps = px_per_sec.max(1e-3);
    let view_t0 = (f64::from(ruler_clip.min.x - origin_x) / f64::from(pps) - 0.5).max(0.0);
    let view_t1 = (f64::from(ruler_clip.max.x - origin_x) / f64::from(pps) + 0.5).max(view_t0);
    let visible: Vec<(u64, f64, u8, String)> = state
        .visible_ruler_markers_in_range(view_t0, view_t1)
        .iter()
        .map(|m| (m.id, m.time_secs, m.color_idx, m.title.clone()))
        .collect();
    if visible.is_empty() {
        return;
    }

    let painter = ui
        .painter()
        .with_clip_rect(ruler_clip.expand2(Vec2::new(8.0, 4.0)));
    let bottom_y = ruler_clip.max.y.round();

    for (mid, mt, color_idx, title) in visible {
        let mx = (origin_x + (mt as f32) * px_per_sec).round();
        let tip = Pos2::new(mx, bottom_y);
        paint_and_interact_single_marker(
            ui,
            &painter,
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
}

/// Paints & handles all interactions for Clip-Attached Markers (`fromSegment: true`, anchored on
/// top edge of each visible clip `bottom = clip_rect.min.y + 4.0`, exact `TimelineTimeMarkItem.qml:40-44`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_and_interact_clip_markers(
    ui: &mut egui::Ui,
    tracks_clip: Rect,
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
        if state.clip_markers_slice(clip_id).is_empty() {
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
            let tip = Pos2::new(mx, (clip_rect.min.y + 4.0).round());
            paint_and_interact_single_marker(
                ui,
                &painter,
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
fn paint_and_interact_single_marker(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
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
    let dragging_over_thresh = ui_state
        .marker_ui
        .drag
        .as_ref()
        .is_some_and(|d| d.marker_id == marker_id && d.over_threshold);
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

    let hit_r = marker_pin_hit_rect(tip);
    let resp = ui.interact(
        hit_r,
        egui::Id::NULL.with(("ed_tl_mark_pin", marker_id)),
        Sense::click_and_drag(),
    );

    let hovered = resp.hovered() || is_dragging_this || is_editing_this || is_menu_this;
    // Live CapCut `10.1` (`f00`, `f03`, `f10`, `f26`): marker pins always keep standard arrow cursor.

    // Exact CapCut `TimelineTimeMarkItem.qml:20-21,49-50`: `8×11` normal -> `1.25×` (`10×13.75`) on hover/active.
    let (pin_w, pin_h) = if hovered { (10.0, 13.75) } else { (8.0, 11.0) };
    let mut fill = marker_color32(color_idx);
    if is_dimmed {
        fill = Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 64);
    }
    let stroke = Stroke::new(0.6, Color32::from_black_alpha(52));

    // Exact CapCut `f00_tooltip.png`, `f13_after_add.png`, `f26_marker10.png`:
    // Instant tooltip appears BELOW the pin (`top = tip.y + 16.0`), left-aligned 2-line `%1\n%2`.
    if resp.hovered() && !is_dragging_this && !is_editing_this && !is_menu_this {
        let msg = format!("{title}\n{}", format_marker_smpte(tl_secs, fps));
        ui_state.marker_ui.hovered_tooltip = Some((Pos2::new(tip.x, tip.y + 16.0), msg));
    }

    let secondary_pressed_on_pin = resp.hovered()
        && ui.input(|i| i.pointer.secondary_pressed())
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| hit_r.contains(p));

    let primary_pressed_on_pin = resp.hovered()
        && ui.input(|i| i.pointer.primary_pressed())
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| hit_r.contains(p));

    // Right-click -> CapCut `TimelineTimeMarkItem.qml:107-111,168-203` `LVMenu` opens immediately on
    // right-button press (0ms latency, immune to 1px right-click jitter), anchored below-right of pin.
    if secondary_pressed_on_pin || resp.secondary_clicked() {
        ui_state.marker_ui.drag = None;
        ui_state.marker_ui.edit_dialog = None;
        ui_state.marker_ui.context_menu = Some(MarkerContextMenuState {
            marker_id,
            clip_id,
            menu_pos: Pos2::new(tip.x + 2.0, tip.y + 2.0),
            anchor_pin: Pos2::new(tip.x, tip.y - pin_h),
            just_opened: true,
        });
    } else if resp.double_clicked_by(egui::PointerButton::Primary) {
        // Double-click -> CapCut `TimeMarkEditDialog.qml` floating popover above the pin.
        ui_state.marker_ui.drag = None;
        ui_state.marker_ui.open_edit_dialog(
            state,
            marker_id,
            Pos2::new(tip.x, tip.y - pin_h),
            fps,
        );
    } else if (primary_pressed_on_pin || resp.drag_started_by(egui::PointerButton::Primary))
        && ui_state.marker_ui.drag.is_none()
        && let Some(p) = ui.input(|i| i.pointer.press_origin().or_else(|| i.pointer.interact_pos()))
    {
        // CapCut `TimelineTimeMarkItem.qml:106,122`: capture exact press origin on Primary press
        // so the very first motion frame > 3px scrubs Preview Axis with 0 lost pixels & 0 frame lag.
        ui_state.marker_ui.context_menu = None;
        ui_state.marker_ui.drag = Some(ActiveMarkerDrag {
            marker_id,
            press_x: p.x,
            orig_tl_secs: tl_secs,
            current_tl_secs: tl_secs,
            over_threshold: false,
            undo_snapshot: state.timeline_markers.clone(),
        });
    } else if resp.clicked_by(egui::PointerButton::Primary) {
        // Single-click (`TimelineTimeMarkItemViewModel::clicked`): jump white playhead to marker!
        ui_state.marker_ui.context_menu = None;
        state.clear_media_selection();
        ui_state.shuttle_speed = 0.0;
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
        state.timeline_playhead_secs = tl_secs.max(0.0);
        ui_state.timeline_seek_dirty = true;
        ui.ctx().request_repaint();
    }

    // Keep open edit dialog anchored to the pin's live screen position when scrolling/zooming.
    if let Some(ref mut dlg) = ui_state.marker_ui.edit_dialog
        && dlg.marker_id == marker_id
    {
        dlg.anchor_pin = Pos2::new(tip.x, tip.y - pin_h);
    }

    // Live CapCut `f10_drag_preview.png`: while dragging past threshold, the golden `#D4A500`
    // Preview Axis represents the dragged position cleanly without drawing a double pin on top.
    if !dragging_over_thresh {
        paint_capcut_marker_pin(painter, tip, pin_w, pin_h, fill, stroke);
    }
}

pub(super) fn update_active_marker_drag(
    ui: &egui::Ui,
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
        ui_state.preview_axis_hover_secs = None;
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
    if let Some(p) = ptr_pos {
        let dx = p.x - drag.press_x;
        if dx.abs() > 3.0 {
            drag.over_threshold = true;
        }
        if drag.over_threshold {
            let new_t =
                (drag.orig_tl_secs + f64::from(dx) / f64::from(px_per_sec.max(1.0))).max(0.0);
            if let Some(clamped) = state.move_marker_to_timeline_secs(drag.marker_id, new_t, false)
            {
                drag.current_tl_secs = clamped;
                // Exact CapCut `f10_drag_preview.png`: scrub Player live via Preview Axis
                // WITHOUT moving the committed white playhead!
                state.clear_media_selection();
                if state.is_playing {
                    state.is_playing = false;
                    ui_state.stop_playback();
                }
                ui_state.preview_axis_hover_secs = Some(clamped);
                ui.ctx().request_repaint();
            }
        }
    }
    ui_state.marker_ui.drag = Some(drag);
}

/// Renders all floating CapCut `10.1.0.4336` Marker overlays (below-pin hover tooltip,
/// right-click `LVMenu`, and `350×(150+6)` `TimeMarkEditDialog.qml` popover).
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
    let Some((anchor_below, ref msg)) = ui_state.marker_ui.hovered_tooltip else {
        return;
    };
    let lines: Vec<&str> = msg.lines().collect();
    if lines.is_empty() {
        return;
    }
    let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(10);
    let w = ((max_chars as f32) * 6.5 + 18.0).clamp(84.0, 260.0).round();
    let h = (lines.len() as f32 * 15.0 + 10.0).round();
    let pos = Pos2::new(
        (anchor_below.x - w * 0.5)
            .clamp(parent_rect.min.x + 6.0, (parent_rect.max.x - w - 6.0).max(parent_rect.min.x))
            .round(),
        anchor_below
            .y
            .clamp(parent_rect.min.y + 6.0, (parent_rect.max.y - h - 6.0).max(parent_rect.min.y))
            .round(),
    );
    let bg = Color32::from_rgb(0x18, 0x18, 0x1A);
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
                Stroke::new(1.0, Color32::from_rgb(0x2C, 0x2C, 0x30)),
                StrokeKind::Inside,
            );
            // Exact `f00_tooltip.png`, `f13_after_add.png`, `f26_marker10.png`: left-aligned 11px Regular.
            for (idx, line) in lines.iter().enumerate() {
                let fg = if idx == 0 {
                    Color32::from_rgb(0xD8, 0xD8, 0xDE)
                } else {
                    Color32::from_rgb(0xC2, 0xC2, 0xCA)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(r.min.x + 8.0, r.min.y + 12.0 + (idx as f32) * 15.0),
                    line,
                    11.0,
                    CtWeight::Regular,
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
    const MENU_W: f32 = 198.0;
    const ROW_H: f32 = 30.0;
    let menu_h = (rows.len() as f32) * ROW_H + 10.0;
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
                Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3E)),
                StrokeKind::Inside,
            );
            for (idx, lbl) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(r.min.x + 5.0, r.min.y + 5.0 + (idx as f32) * ROW_H),
                    Vec2::new(MENU_W - 10.0, ROW_H),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_tl_mark_ctx_row", idx)),
                    Sense::click(),
                );
                // Live CapCut `b_28_1.png`: standard arrow cursor + `#3D3D42` rounded hover pill.
                let row_bg = if resp.hovered() {
                    Color32::from_rgb(0x3D, 0x3D, 0x42)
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

    match action {
        Some(0) => {
            ui_state.marker_ui.context_menu = None;
            let _ = state.delete_marker_by_id(menu.marker_id);
        }
        Some(1) => {
            ui_state.marker_ui.context_menu = None;
            if let Some(cid) = menu.clip_id {
                let _ = state.delete_all_markers_in_clip(cid);
            } else {
                let _ = state.delete_all_ruler_markers();
            }
        }
        Some(2) => {
            ui_state.marker_ui.open_edit_dialog(state, menu.marker_id, menu.anchor_pin, fps);
        }
        _ => {
            if menu.just_opened {
                if let Some(ref mut cur) = ui_state.marker_ui.context_menu {
                    cur.just_opened = false;
                }
            } else if ui.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed())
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
/// verified against `f05_dialog_cyan.png`, `f07_dialog_orange.png`, `b_09_2.png`).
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

    let (esc_pressed, enter_pressed) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Enter),
        )
    });
    if esc_pressed {
        state.timeline_markers = dlg.undo_snapshot;
        ui_state.preview_axis_hover_secs = None;
        ui.ctx().request_repaint();
        return;
    }

    // Exact `TimeMarkEditDialog.qml` geometry (`width: 350, height: 150 + triangleHeight(6)`).
    const W: f32 = 350.0;
    const CARD_H: f32 = 150.0;
    const TRI_H: f32 = 6.0;
    const TRI_W: f32 = 13.0;
    const COL_BG: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1C);
    const COL_BORDER: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x32);
    const COL_INPUT: Color32 = Color32::from_rgb(0x32, 0x32, 0x36);
    const COL_TEXT: Color32 = Color32::from_rgb(0xEA, 0xEA, 0xEF);
    const COL_CYAN: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
    const COL_CYAN_HOVER: Color32 = Color32::from_rgb(0x22, 0xCE, 0xD8);

    let min_x = parent_rect.min.x + 8.0;
    let max_x = (parent_rect.max.x - W - 8.0).max(min_x);
    let dlg_x = (dlg.anchor_pin.x - W * 0.5).clamp(min_x, max_x).round();
    let dlg_y = (dlg.anchor_pin.y - CARD_H - TRI_H - 4.0)
        .clamp(
            parent_rect.min.y + 8.0,
            (parent_rect.max.y - CARD_H - TRI_H - 8.0).max(parent_rect.min.y + 8.0),
        )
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
                Stroke::new(1.0, COL_BORDER),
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
            ui.painter()
                .add(Shape::convex_polygon(tri_pts, COL_BG, Stroke::NONE));
            ui.painter().line_segment(
                [Pos2::new(tx - TRI_W * 0.5, ty + 0.5), Pos2::new(tx, ty + TRI_H)],
                Stroke::new(1.0, COL_BORDER),
            );
            ui.painter().line_segment(
                [Pos2::new(tx + TRI_W * 0.5, ty + 0.5), Pos2::new(tx, ty + TRI_H)],
                Stroke::new(1.0, COL_BORDER),
            );

            // --- Row 1: Marker Title Input (`24px` height, `#323236`, white selection highlight `f05`) ---
            let r1 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, card_r.min.y + 15.0),
                Vec2::new(W - 32.0, 24.0),
            );
            ui.painter()
                .rect_filled(r1, CornerRadius::same(4), COL_INPUT);
            let title_id = egui::Id::NULL.with(("ed_mark_title_edit", dlg.marker_id));
            let mut title_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(r1.shrink2(Vec2::new(6.0, 3.0))));
            // Exact `TimeMarkEditDialog.qml:148-149`: white selection fill + dark selected text (`f05`).
            title_ui.visuals_mut().selection.bg_fill = Color32::from_rgb(0xEA, 0xEA, 0xEF);
            title_ui.visuals_mut().selection.stroke =
                Stroke::new(1.0, Color32::from_rgb(0x18, 0x18, 0x1A));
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

            // --- Row 2: Draggable & Editable SMPTE Timecode (`8px` gap, `24px` height) ---
            let r2 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, r1.max.y + 8.0),
                Vec2::new(W - 32.0, 24.0),
            );
            ui.painter()
                .rect_filled(r2, CornerRadius::same(4), COL_INPUT);
            let time_id = egui::Id::NULL.with(("ed_mark_time_edit", dlg.marker_id));

            if dlg.editing_time {
                let mut time_ui =
                    ui.new_child(egui::UiBuilder::new().max_rect(r2.shrink2(Vec2::new(6.0, 3.0))));
                time_ui.visuals_mut().selection.bg_fill = Color32::from_rgb(0xEA, 0xEA, 0xEF);
                time_ui.visuals_mut().selection.stroke =
                    Stroke::new(1.0, Color32::from_rgb(0x18, 0x18, 0x1A));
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
                        ui_state.preview_axis_hover_secs = Some(clamped);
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
                    dlg.time_drag = Some((p.x, cur_t, cur_t));
                }
                if let Some((start_x, start_t, _)) = dlg.time_drag {
                    if ui.input(|i| i.pointer.primary_down()) {
                        if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                            let new_t = (start_t
                                + f64::from(p.x - start_x) / f64::from(px_per_sec.max(10.0)))
                            .max(0.0);
                            if let Some(clamped) =
                                state.move_marker_to_timeline_secs(dlg.marker_id, new_t, false)
                            {
                                dlg.time_buf = format_marker_smpte(clamped, fps);
                                dlg.time_drag = Some((start_x, start_t, clamped));
                                ui_state.preview_axis_hover_secs = Some(clamped);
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
                    CtWeight::Regular,
                    COL_TEXT,
                    COL_INPUT,
                );
            }

            // --- Row 3: 5 Exact CapCut Shield Color Swatches (`f05`, `f07`, `TimeMarkEditDialog.qml:264`) ---
            let r3_y = r2.max.y + 8.0;
            let swatch_start_x = card_r.min.x + 16.0 + 104.0;
            for idx in 0..CAPCUT_MARKER_COLORS_RGB.len() {
                let sr = Rect::from_min_size(
                    Pos2::new(swatch_start_x + (idx as f32) * 22.0, r3_y + 3.0),
                    Vec2::splat(22.0),
                );
                let sresp = ui.interact(
                    sr,
                    egui::Id::NULL.with(("ed_mark_swatch", idx)),
                    Sense::click(),
                );
                let selected = (dlg.color_idx as usize) == idx;
                let (sw, sh) = if selected || sresp.hovered() {
                    (10.0, 12.0)
                } else {
                    (8.0, 10.0)
                };
                let tip = Pos2::new(sr.center().x, sr.center().y + sh * 0.5);
                let st = if selected {
                    Stroke::new(1.5, Color32::WHITE)
                } else {
                    Stroke::NONE
                };
                paint_capcut_marker_pin(ui.painter(), tip, sw, sh, marker_color32(idx as u8), st);
                if sresp.clicked() {
                    dlg.color_idx = idx as u8;
                    let _ = state.update_marker_color(dlg.marker_id, idx as u8, false);
                }
            }

            // --- Row 4: Right-Aligned `Done` & `Delete` (`72×24`, `radius: 5`, `f05`/`f07`/`b_09_2`) ---
            let btn_y = card_r.max.y - 16.0 - 24.0;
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
                .rect_filled(done_r, CornerRadius::same(5), done_bg);
            cleartype_text.paint_center_w(
                ui,
                done_r.center(),
                "Done",
                11.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                done_bg,
            );
            if done_resp.clicked() {
                do_save = true;
            }

            let del_resp =
                ui.interact(del_r, egui::Id::NULL.with("ed_mark_del_btn"), Sense::click());
            let del_bg = if del_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x29, 0x29, 0x2D)
            } else if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x52, 0x52, 0x5A)
            } else {
                Color32::from_rgb(0x46, 0x46, 0x4C)
            };
            ui.painter()
                .rect_filled(del_r, CornerRadius::same(5), del_bg);
            cleartype_text.paint_center_w(
                ui,
                del_r.center(),
                "Delete",
                11.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                del_bg,
            );
            if del_resp.clicked() {
                do_delete = true;
            }
        });

    // Clicking outside auto-saves & closes (`TimeMarkEditDialog.qml:67-71`).
    if dlg.just_opened {
        dlg.just_opened = false;
    } else if !do_save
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
        ui_state.preview_axis_hover_secs = None;
    } else if do_save {
        if let Some(parsed) = parse_marker_smpte(&dlg.time_buf, fps) {
            let _ = state.move_marker_to_timeline_secs(dlg.marker_id, parsed, false);
        }
        let _ = state.update_marker_title(dlg.marker_id, &dlg.title_buf, false);
        let _ = state.update_marker_color(dlg.marker_id, dlg.color_idx, false);
        state.push_marker_undo_snapshot(dlg.undo_snapshot);
        ui_state.preview_axis_hover_secs = None;
        ui.ctx().request_repaint();
    } else {
        ui_state.marker_ui.edit_dialog = Some(dlg);
    }
}
