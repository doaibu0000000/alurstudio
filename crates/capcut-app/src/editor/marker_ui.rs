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
    CAPCUT_MARKER_COLORS_RGB, CAPCUT_MARKER_TITLE_MAX_LEN, TimelineMarker, format_marker_smpte,
    parse_marker_smpte,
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
    pub focus_time_once: bool,
    pub select_all_time_once: bool,
    /// Active Row 2 horizontal drag scrub `(press_x, press_orig_tl_secs, moved_over_thresh)`.
    pub time_drag: Option<(f32, f64, bool)>,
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

    /// Returns the live preview-axis timestamp (`#D4A500`) driven by an active ruler/clip marker
    /// drag so CapCut scrubs the Player live WITHOUT moving the committed white playhead (`f10_drag_preview.png`).
    #[must_use]
    pub fn active_drag_preview_secs(&self) -> Option<f64> {
        if let Some(ref d) = self.drag
            && d.over_threshold
        {
            return Some(d.current_tl_secs);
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
            focus_time_once: false,
            select_all_time_once: false,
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

    // Live CapCut `f10_drag_preview.png`: while dragging past threshold, the golden `#D4A500`
    // Preview Axis represents the dragged position cleanly without drawing a double pin on top.
    // Note (`v2_21` -> `v2_22`): do NOT overwrite `edit_dialog.anchor_pin` per frame so the open
    // `TimeMarkEditDialog` stays rock-steady while scrubbing Row 2 timecode!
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
#[allow(clippy::too_many_arguments)]
pub(super) fn show_marker_floating_overlays(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    px_per_sec: f32,
    fps: f64,
    split_h_cursor: Option<&egui::CustomCursorImage>,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    show_marker_hover_tooltip(ui, parent_rect, ui_state, cleartype_text);
    show_marker_context_menu(ui, parent_rect, fps, state, ui_state, cleartype_text);
    show_marker_edit_dialog(
        ui,
        parent_rect,
        px_per_sec,
        fps,
        split_h_cursor,
        state,
        ui_state,
        cleartype_text,
    );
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
    let bg = Color32::from_rgb(0x18, 0x18, 0x1A);
    // Exact CapCut `v2_26_long_tooltip.png`: measure actual ClearType advance width so even a
    // full 40-character marker title fits on ONE crisp unwrapped line with exact 8px L/R padding.
    let mut max_text_w: f32 = 0.0;
    for (idx, line) in lines.iter().enumerate() {
        let fg = if idx == 0 {
            Color32::from_rgb(0xD8, 0xD8, 0xDE)
        } else {
            Color32::from_rgb(0xC2, 0xC2, 0xCA)
        };
        let lw = cleartype_text.measure_width(ui, line, 11.0, CtWeight::Regular, fg, bg);
        max_text_w = max_text_w.max(lw);
    }
    let w = (max_text_w + 16.0).clamp(84.0, 420.0).ceil();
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

/// Strict CapCut `TimeMarkEditDialog.qml:146,161` `egui::TextBuffer` enforcing `maximumLength: 40`
/// and `/^[^/:*?<>|\\]*$/` BEFORE insertion so holding down keys at 40 chars (or pressing forbidden
/// symbols) returns `0` — keeping the cursor & text box 100% frozen with zero blink/scroll jitter.
pub(super) struct MarkerTitleBuffer<'a>(pub(super) &'a mut String);

impl egui::TextBuffer for MarkerTitleBuffer<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.0.as_str()
    }

    fn insert_text(&mut self, text: &str, char_index: egui::text::CharIndex) -> usize {
        let cur_chars = self.0.chars().count();
        let remaining = CAPCUT_MARKER_TITLE_MAX_LEN.saturating_sub(cur_chars);
        if remaining == 0 {
            return 0;
        }
        let filtered: String = text
            .chars()
            .filter(|c| !matches!(c, '/' | ':' | '*' | '?' | '<' | '>' | '|' | '\\' | '\r' | '\n'))
            .take(remaining)
            .collect();
        if filtered.is_empty() {
            return 0;
        }
        let inserted = filtered.chars().count();
        let byte_idx: usize = self.byte_index_from_char_index(char_index).into();
        self.0.insert_str(byte_idx, &filtered);
        inserted
    }

    fn delete_char_range(&mut self, char_range: std::ops::Range<egui::text::CharIndex>) {
        self.0.delete_char_range(char_range);
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<MarkerTitleBuffer<'static>>()
    }
}

/// Strict CapCut `TimeMarkEditDialog.qml:198` `egui::TextBuffer` enforcing `/^[0-9:]*$/` and
/// `HH:MM:SS:FF` (`11` chars max) BEFORE insertion with zero blink/scroll jitter.
struct MarkerTimeBuffer<'a>(&'a mut String);

impl egui::TextBuffer for MarkerTimeBuffer<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.0.as_str()
    }

    fn insert_text(&mut self, text: &str, char_index: egui::text::CharIndex) -> usize {
        const MAX_TIME_CHARS: usize = 11;
        let cur_chars = self.0.chars().count();
        let remaining = MAX_TIME_CHARS.saturating_sub(cur_chars);
        if remaining == 0 {
            return 0;
        }
        let filtered: String = text
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == ':')
            .take(remaining)
            .collect();
        if filtered.is_empty() {
            return 0;
        }
        let inserted = filtered.chars().count();
        let byte_idx: usize = self.byte_index_from_char_index(char_index).into();
        self.0.insert_str(byte_idx, &filtered);
        inserted
    }

    fn delete_char_range(&mut self, char_range: std::ops::Range<egui::text::CharIndex>) {
        self.0.delete_char_range(char_range);
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<MarkerTimeBuffer<'static>>()
    }
}

/// Builds a CapCut `TimeMarkEditDialog.qml:147-149` single-line `LayoutJob` where unselected text
/// renders in `#EAEAEF` (`White0_Text_Primary`) and actively selected text renders in dark `#18181A`
/// (`Indigo0`) on top of an inline `#E2E2E6` highlight painted BEHIND the glyphs (`TextFormat::background`),
/// while `visuals.selection.bg_fill` is `TRANSPARENT` so egui never paints an opaque rect OVER the text!
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_marker_input_text(
    ctx: &egui::Context,
    te_id: egui::Id,
    text: &str,
    font: FontId,
    normal_fg: Color32,
    selected_fg: Color32,
    selected_bg: Color32,
    force_select_all: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let normal_fmt = egui::TextFormat::simple(font.clone(), normal_fg);
    let mut sel_fmt = egui::TextFormat::simple(font, selected_fg);
    sel_fmt.background = selected_bg;

    let sel_range = if force_select_all && !text.is_empty() {
        Some((0, text.chars().count()))
    } else if ctx.memory(|m| m.has_focus(te_id)) {
        egui::TextEdit::load_state(ctx, te_id)
            .and_then(|st| st.cursor.char_range())
            .map(|r| {
                let [a, b] = r.sorted_cursors();
                let lo: usize = a.index.into();
                let hi: usize = b.index.into();
                (lo, hi)
            })
            .filter(|(a, b)| a < b)
    } else {
        None
    };

    if let Some((lo_ch, hi_ch)) = sel_range {
        let mut lo_b = text.len();
        let mut hi_b = text.len();
        for (ci, (bi, _)) in text.char_indices().enumerate() {
            if ci == lo_ch {
                lo_b = bi;
            }
            if ci == hi_ch {
                hi_b = bi;
                break;
            }
        }
        if lo_b > 0 {
            job.append(&text[..lo_b], 0.0, normal_fmt.clone());
        }
        if hi_b > lo_b {
            job.append(&text[lo_b..hi_b], 0.0, sel_fmt);
        }
        if hi_b < text.len() {
            job.append(&text[hi_b..], 0.0, normal_fmt);
        }
    } else {
        job.append(text, 0.0, normal_fmt);
    }
    job
}

/// Renders CapCut `10.1.0.4336` `TimeMarkEditDialog.qml` (`350 × 150 + 6px` downward triangle,
/// verified pixel-for-pixel against `v2_04..v2_22` & `TimeMarkEditDialog.qml`).
#[allow(clippy::too_many_arguments)]
fn show_marker_edit_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    px_per_sec: f32,
    fps: f64,
    split_h_cursor: Option<&egui::CustomCursorImage>,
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

    // Exact `TimeMarkEditDialog.qml` + `v2_04_dialog_open.png` measured pixel tokens.
    const W: f32 = 350.0;
    const CARD_H: f32 = 150.0;
    const TRI_H: f32 = 6.0;
    const TRI_W: f32 = 13.0;
    const COL_BG: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
    const COL_BORDER: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2D);
    const COL_INPUT: Color32 = Color32::from_rgb(0x32, 0x32, 0x36);
    const COL_TEXT: Color32 = Color32::from_rgb(0xEA, 0xEA, 0xEF);
    const COL_SEL_BG: Color32 = Color32::from_rgb(0xE2, 0xE2, 0xE6);
    const COL_SEL_FG: Color32 = Color32::from_rgb(0x18, 0x18, 0x1A);
    const COL_CYAN: Color32 = Color32::from_rgb(0x00, 0xC0, 0xCD);
    const COL_CYAN_HOVER: Color32 = Color32::from_rgb(0x22, 0xCE, 0xD8);
    const COL_DELETE: Color32 = Color32::from_rgb(0x4F, 0x4F, 0x4F);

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

            // --- Row 1: Marker Title Input (`columnRect1`: `topMargin: 16`, `height: 22`, `v2_04`/`v2_16`) ---
            let r1 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, card_r.min.y + 16.0),
                Vec2::new(W - 32.0, 22.0),
            );
            ui.painter()
                .rect_filled(r1, CornerRadius::same(4), COL_INPUT);
            let title_id = egui::Id::NULL.with(("ed_mark_title_edit", dlg.marker_id));
            let title_font = FontId::new(11.0, FontFamily::Proportional);
            let mut title_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(r1.shrink2(Vec2::new(6.0, 2.0))));
            // Keep `selection.bg_fill` TRANSPARENT so egui never paints an opaque rect OVER glyphs;
            // `layout_marker_input_text` paints `#E2E2E6` BEHIND dark `#18181A` selected glyphs!
            title_ui.visuals_mut().selection.bg_fill = Color32::TRANSPARENT;
            title_ui.visuals_mut().selection.stroke = Stroke::NONE;
            title_ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, COL_CYAN);
            let title_ctx = ui.ctx().clone();
            let title_force_sel = dlg.focus_title_once && dlg.select_all_title_once;
            let mut title_layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
                let job = layout_marker_input_text(
                    &title_ctx,
                    title_id,
                    buf.as_str(),
                    title_font.clone(),
                    COL_TEXT,
                    COL_SEL_FG,
                    COL_SEL_BG,
                    title_force_sel,
                );
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let mut title_buf_guard = MarkerTitleBuffer(&mut dlg.title_buf);
            let title_resp = title_ui.add(
                egui::TextEdit::singleline(&mut title_buf_guard)
                    .id(title_id)
                    .frame(egui::Frame::NONE)
                    .char_limit(CAPCUT_MARKER_TITLE_MAX_LEN)
                    .layouter(&mut title_layouter)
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
                ui.ctx().request_repaint();
            }
            if title_resp.changed() {
                let _ = state.update_marker_title(dlg.marker_id, &dlg.title_buf, false);
            }

            // --- Row 2: Unified Draggable & Editable SMPTE Timecode (`columnRect2`: `height: 22`, `v2_18..v2_22`) ---
            // Matches `TimeMarkEditDialog.qml:168-246`: ALWAYS editable with bright cyan caret `|`
            // when focused, ALWAYS shows CapCut's `Qt.SplitHCursor` (`←||→`) on hover/drag, dragging
            // horizontally anywhere on Row 2 scrubs timecode & marker pin live while keeping dialog steady!
            let r2 = Rect::from_min_size(
                Pos2::new(card_r.min.x + 16.0, r1.max.y + 8.0),
                Vec2::new(W - 32.0, 22.0),
            );
            ui.painter()
                .rect_filled(r2, CornerRadius::same(4), COL_INPUT);
            let time_id = egui::Id::NULL.with(("ed_mark_time_edit", dlg.marker_id));
            let time_font = FontId::new(11.0, FontFamily::Proportional);

            let (ptr_pos, primary_pressed, primary_down) = ui.input(|i| {
                (
                    i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()),
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                )
            });
            let ptr_in_r2 = ptr_pos.is_some_and(|p| r2.contains(p));

            // Start horizontal scrub tracking immediately on primary press inside Row 2 (`onPressed`).
            if primary_pressed && ptr_in_r2 && dlg.time_drag.is_none() {
                let cur_t = state
                    .timeline_markers
                    .iter()
                    .find(|m| m.id == dlg.marker_id)
                    .and_then(|m| state.marker_timeline_secs(m))
                    .unwrap_or(0.0);
                if let Some(p) = ptr_pos {
                    dlg.time_drag = Some((p.x, cur_t, false));
                }
            }

            // Process active Row 2 horizontal drag scrub (`onPositionChanged` / `onReleased`).
            if let Some((start_x, start_t, mut moved)) = dlg.time_drag {
                if primary_down {
                    if let Some(p) = ptr_pos {
                        let dx = p.x - start_x;
                        if dx.abs() > 2.0 {
                            moved = true;
                        }
                        if moved {
                            // Unfocus during active drag (`pathEdit2.focus = false`) so TextEdit
                            // does not paint a text drag-selection box while scrubbing!
                            ui.memory_mut(|m| {
                                m.surrender_focus(time_id);
                                m.surrender_focus(title_id);
                            });
                            let new_t = (start_t
                                + f64::from(dx) / f64::from(px_per_sec.max(10.0)))
                            .max(0.0);
                            if let Some(clamped) =
                                state.move_marker_to_timeline_secs(dlg.marker_id, new_t, false)
                            {
                                dlg.time_buf = format_marker_smpte(clamped, fps);
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                    dlg.time_drag = Some((start_x, start_t, moved));
                } else {
                    // `onReleased`: after a horizontal drag scrub, focus `pathEdit2` ONCE so
                    // cyan caret `|` sits cleanly at end (`v2_19`). Normal clicks already let
                    // `TextEdit` place the caret right where clicked!
                    dlg.time_drag = None;
                    if moved {
                        dlg.focus_time_once = true;
                    }
                }
            }

            let scrubbing_time = dlg.time_drag.is_some_and(|(_, _, moved)| moved);
            let mut time_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(r2.shrink2(Vec2::new(6.0, 2.0))));
            time_ui.visuals_mut().selection.bg_fill = Color32::TRANSPARENT;
            time_ui.visuals_mut().selection.stroke = Stroke::NONE;
            time_ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, COL_CYAN);
            let time_ctx = ui.ctx().clone();
            let time_force_sel = dlg.focus_time_once && dlg.select_all_time_once;
            let mut time_layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
                let job = layout_marker_input_text(
                    &time_ctx,
                    time_id,
                    buf.as_str(),
                    time_font.clone(),
                    COL_TEXT,
                    COL_SEL_FG,
                    COL_SEL_BG,
                    time_force_sel,
                );
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let mut time_buf_guard = MarkerTimeBuffer(&mut dlg.time_buf);
            let tr = time_ui.add(
                egui::TextEdit::singleline(&mut time_buf_guard)
                    .id(time_id)
                    .frame(egui::Frame::NONE)
                    .char_limit(11)
                    .interactive(!scrubbing_time)
                    .layouter(&mut time_layouter)
                    .desired_width(r2.width() - 12.0),
            );
            if tr.double_clicked() {
                dlg.select_all_time_once = true;
                dlg.focus_time_once = true;
            }
            if dlg.focus_time_once {
                dlg.focus_time_once = false;
                tr.request_focus();
                if let Some(mut st_te) = egui::TextEdit::load_state(ui.ctx(), time_id) {
                    let len = dlg.time_buf.chars().count();
                    let range = if dlg.select_all_time_once {
                        dlg.select_all_time_once = false;
                        egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(len),
                        )
                    } else {
                        egui::text::CCursorRange::one(egui::text::CCursor::new(len))
                    };
                    st_te.cursor.set_char_range(Some(range));
                    st_te.store(ui.ctx(), time_id);
                }
                ui.ctx().request_repaint();
            }
            if tr.lost_focus() && dlg.time_drag.is_none() {
                if let Some(parsed) = parse_marker_smpte(&dlg.time_buf, fps)
                    && let Some(clamped) =
                        state.move_marker_to_timeline_secs(dlg.marker_id, parsed, false)
                {
                    dlg.time_buf = format_marker_smpte(clamped, fps);
                }
            }
            // Override TextEdit's I-beam with exact CapCut `Qt.SplitHCursor` (`←||→`, `v2_16..v2_22`).
            if ptr_in_r2 || dlg.time_drag.is_some() {
                if let Some(cur) = split_h_cursor {
                    ui.ctx().set_cursor_image(Some(cur.clone()));
                } else {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeColumn);
                }
            }

            // --- Row 3: 5 Exact CapCut Shield Color Swatches (`TimeMarkEditDialog.qml:260-264`, `v2_04`/`v2_05`) ---
            let r3_y = r2.max.y + 8.0;
            let swatch_start_x = card_r.min.x + 16.0 + 115.0;
            for idx in 0..CAPCUT_MARKER_COLORS_RGB.len() {
                let sr = Rect::from_min_size(
                    Pos2::new(swatch_start_x + (idx as f32) * 22.0, r3_y + 6.0),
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
                    Stroke::new(1.25, Color32::WHITE)
                } else {
                    Stroke::NONE
                };
                paint_capcut_marker_pin(ui.painter(), tip, sw, sh, marker_color32(idx as u8), st);
                if sresp.clicked() {
                    dlg.color_idx = idx as u8;
                    let _ = state.update_marker_color(dlg.marker_id, idx as u8, false);
                }
            }

            // --- Row 4: Right-Aligned `Done` & `Delete` (`72×24`, `radius: 5`, `y = +114`, `v2_04`/`v2_05`) ---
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
                Color32::from_rgb(0x2D, 0x2D, 0x31)
            } else if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x5C, 0x5C, 0x62)
            } else {
                COL_DELETE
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
