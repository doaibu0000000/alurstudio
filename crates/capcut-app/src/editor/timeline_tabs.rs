//! CapCut Desktop `10.1.0.4336` Multi-Timeline tab bar (`MainTimelineDocker.qml` +
//! `MainTimelineTabItem.qml` + `MainTimelineDraggableListView.qml`), exact 5-item tab context menu
//! (`MainTimelineDockerViewModel::rightClickTab`, `VECreator.dll @ 0x1829ad300..0x1829adc50`),
//! overflow tab selector (`timelineCbx`), `"Rename"` modal (`showRenameDialog`), and
//! `"Delete timeline?"` confirmation modal (`NoMoreConfirmForDeleteTimeline`).

use ::timeline::{
    TIMELINE_CREATE_LABEL, TIMELINE_DELETE_BODY, TIMELINE_DELETE_DONT_ASK_LABEL,
    TIMELINE_DELETE_LABEL, TIMELINE_DELETE_TITLE, TIMELINE_PIN_HELP_TIP, TIMELINE_PIN_LABEL,
    TIMELINE_RENAME_DUPLICATE_ERR, TIMELINE_RENAME_LABEL, TIMELINE_SETTINGS_LABEL,
    sanitize_timeline_name_input,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};

use super::*;

/// Exact CapCut `10.1.0.4336` `MainTimelineDocker.qml` `tabCtrl.height: 24` + `separateLine.height: 1`.
pub(super) const TIMELINE_TAB_BAR_HEIGHT: f32 = 24.0;
pub(super) const TIMELINE_TAB_SEPARATOR_HEIGHT: f32 = 1.0;
pub(super) const TIMELINE_TAB_TOTAL_HEIGHT: f32 =
    TIMELINE_TAB_BAR_HEIGHT + TIMELINE_TAB_SEPARATOR_HEIGHT;

const TAB_MAX_TEXT_WIDTH: f32 = 180.0;
const TAB_CTX_MENU_W: f32 = 170.0;
const TAB_CTX_ITEM_H: f32 = 28.0;
const TAB_RENAME_MODAL_W: f32 = 232.0;
const TAB_RENAME_MODAL_H: f32 = 148.0;
const TAB_DELETE_MODAL_W: f32 = 280.0;
const TAB_DELETE_MODAL_H: f32 = 244.0;

/// UI state for CapCut `10.1.0.4336` Multi-Timeline tabs, context menu, overflow selector,
/// drag-reorder indicator, `"Rename"` modal, and `"Delete timeline?"` confirmation modal.
#[derive(Debug, Clone, Default)]
pub struct TimelineTabUiState {
    pub scroll_x: f32,
    pub pending_scroll_into_view: Option<u64>,
    pub context_menu_timeline_id: Option<u64>,
    pub context_menu_pos: Pos2,
    pub overflow_dropdown_open: bool,
    pub overflow_anchor: Option<Rect>,
    pub drag_source_idx: Option<usize>,
    pub drag_start_x: f32,
    pub drag_active: bool,
    pub drag_insert_idx: Option<usize>,
    pub rename_dialog_timeline_id: Option<u64>,
    pub rename_draft: String,
    pub rename_needs_focus: bool,
    pub delete_confirm_timeline_id: Option<u64>,
    pub delete_dont_ask_checked: bool,
    /// `NoMoreConfirmForDeleteTimeline`: skips future delete confirmation dialogs once confirmed.
    pub suppress_delete_confirm: bool,
}

impl TimelineTabUiState {
    /// Returns `true` when any tab menu, overflow selector, rename modal, or delete modal is open.
    #[must_use]
    pub fn has_open_popup_or_modal(&self) -> bool {
        self.context_menu_timeline_id.is_some()
            || self.overflow_dropdown_open
            || self.rename_dialog_timeline_id.is_some()
            || self.delete_confirm_timeline_id.is_some()
    }

    /// Returns `true` when a modal dialog owns keyboard focus (blocking single-key shortcuts).
    #[must_use]
    pub fn is_modal_open(&self) -> bool {
        self.rename_dialog_timeline_id.is_some() || self.delete_confirm_timeline_id.is_some()
    }

    pub fn close_popups(&mut self) {
        self.context_menu_timeline_id = None;
        self.overflow_dropdown_open = false;
    }

    pub fn open_rename_modal(&mut self, timeline_id: u64, current_name: &str) {
        self.close_popups();
        self.delete_confirm_timeline_id = None;
        self.rename_dialog_timeline_id = Some(timeline_id);
        self.rename_draft = current_name.to_owned();
        self.rename_needs_focus = true;
    }

    pub fn open_delete_confirm(&mut self, timeline_id: u64) {
        self.close_popups();
        self.rename_dialog_timeline_id = None;
        self.delete_confirm_timeline_id = Some(timeline_id);
        self.delete_dont_ask_checked = false;
    }
}

/// Resets transient playback, scrub, drag, and inline-edit UI state whenever switching between
/// timelines or creating/deleting the active timeline so the Player and Timeline repaint cleanly.
pub(super) fn cleanup_ui_state_for_timeline_switch(
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    ui_state.reset_player_cache();
    ui_state.timeline_seek_dirty = true;
    ui_state.playhead_scrubbing = false;
    ui_state.playhead_scrub_last_x = None;
    ui_state.trimming_clip = None;
    ui_state.trimming_caption = None;
    ui_state.editing_caption_clip = None;
    ui_state.player_caption_edit_drag = None;
    ui_state.tl_clip_ctx_menu.open = false;
    ui_state.left_tb_popup_item = None;
    ui_state.left_tb_popup_anchor = None;
    ui_state.select_tool_menu_open = false;
    ui_state.marker_ui.close_popups();
    ui_state.cover_editor.invalidate_committed_cache();
    ui_state.timeline_scroll_x = 0.0;
    ui_state.timeline_scroll_y = 0.0;
    ctx.request_repaint();
}

/// Executes CapCut `10.1.0.4336` `MainTimelineManagerModel::addEmptyTimelineAndFocus`
/// (triggered by both the `+` toolbar button and the tab menu `"New timeline"` action).
pub(super) fn trigger_add_new_timeline(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    ui_state.timeline_tabs.close_popups();
    match state.add_new_timeline() {
        Ok(new_id) => {
            cleanup_ui_state_for_timeline_switch(ui_state, ctx);
            ui_state.timeline_tabs.pending_scroll_into_view = Some(new_id);
        }
        Err(err_msg) => {
            ui_state.show_toast(err_msg, now);
        }
    }
}

/// Switches to `timeline_id` and flushes Player/Timeline UI caches cleanly.
pub(super) fn trigger_switch_timeline(
    timeline_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    if state.switch_to_timeline(timeline_id) {
        cleanup_ui_state_for_timeline_switch(ui_state, ctx);
    }
}

fn execute_delete_timeline_now(
    timeline_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    match state.delete_timeline(timeline_id) {
        Ok(switched_active) => {
            if switched_active {
                cleanup_ui_state_for_timeline_switch(ui_state, ctx);
            } else {
                ctx.request_repaint();
            }
        }
        Err(msg) => {
            ui_state.show_toast(msg, now);
        }
    }
}

fn elide_middle(
    ui: &egui::Ui,
    text: &str,
    max_width: f32,
    fg: Color32,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (String, f32, bool) {
    let full_w = cleartype_text.measure_width(ui, text, 11.0, CtWeight::SemiBold, fg, bg);
    if full_w <= max_width {
        return (text.to_owned(), full_w, false);
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 4 {
        return (text.to_owned(), full_w.min(max_width), true);
    }
    let mut best = "...".to_owned();
    let mut best_w = cleartype_text.measure_width(ui, &best, 11.0, CtWeight::SemiBold, fg, bg);
    for keep in 2..chars.len() {
        let head = keep.div_ceil(2);
        let tail = keep / 2;
        if head + tail >= chars.len() {
            break;
        }
        let mut cand = String::with_capacity(text.len());
        for &c in &chars[..head] {
            cand.push(c);
        }
        cand.push_str("...");
        for &c in &chars[chars.len() - tail..] {
            cand.push(c);
        }
        let w = cleartype_text.measure_width(ui, &cand, 11.0, CtWeight::SemiBold, fg, bg);
        if w <= max_width {
            best = cand;
            best_w = w;
        } else {
            break;
        }
    }
    (best, best_w, true)
}

/// Renders CapCut `10.1.0.4336`'s `MainTimelineDocker.qml` `tabCtrl` (`24px` + `1px #070709`
/// `separateLine`) at the top of `panel_rect` when 2+ timelines exist.
/// Returns the vertical height consumed (`25.0` when visible, `0.0` when hidden).
pub(super) fn show_timeline_tab_bar(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> f32 {
    if !state.is_timeline_tab_bar_visible() {
        ui_state.timeline_tabs.drag_source_idx = None;
        ui_state.timeline_tabs.drag_active = false;
        ui_state.timeline_tabs.drag_insert_idx = None;
        ui_state.timeline_tabs.scroll_x = 0.0;
        return 0.0;
    }

    let r = EditorLayoutMetrics::PANEL_RADIUS;
    let strip_bg = rgb(EditorPalette::PANEL_HEADER_BG); // `LVColor.Fill_Background_Level4` (`#303030`)
    let active_bg = rgb(EditorPalette::PANEL_BG); // `LVColor.Fill_Background_Level3` (`#262626`)
    let sep_color = Color32::from_rgb(0x07, 0x07, 0x09); // `LVColor.Black0` (`#070709`)
    let gap_color = Color32::from_rgba_unmultiplied(255, 255, 255, 26); // `LVColor.Transparency_White_010`
    let active_fg = rgb(EditorPalette::TEXT_PRIMARY);
    let inactive_fg = rgb(EditorPalette::TEXT_MUTED);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let strip_rect = Rect::from_min_size(
        panel_rect.min,
        Vec2::new(panel_rect.width(), TIMELINE_TAB_BAR_HEIGHT),
    );
    ui.painter().rect_filled(
        strip_rect,
        CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
        strip_bg,
    );

    // Measure every tab width using exact `MainTimelineTabItem.qml` formula:
    // `leftMargin: 12` + `(10 + 4 if isMainTimeline)` + `text_w` + `4` + `16 (more)` + `6 (right)`.
    let active_id = state.timelines.active_timeline_id;
    let active_idx = state.timelines.active_index();
    let count = state.timelines.entries.len();

    struct MeasuredTab {
        id: u64,
        is_main: bool,
        is_current: bool,
        full_name: String,
        display_name: String,
        truncated: bool,
        width: f32,
    }

    let mut tabs = Vec::with_capacity(count);
    let mut total_content_w = 0.0_f32;
    for entry in &state.timelines.entries {
        let is_current = entry.id == active_id;
        let fg = if is_current { active_fg } else { inactive_fg };
        let bg = if is_current { active_bg } else { strip_bg };
        let (display_name, text_w, truncated) =
            elide_middle(ui, &entry.name, TAB_MAX_TEXT_WIDTH, fg, bg, cleartype_text);
        let pin_w = if entry.is_main { 10.0 + 4.0 } else { 0.0 };
        let w = (12.0 + pin_w + text_w.ceil() + 4.0 + 16.0 + 6.0).round();
        total_content_w += w;
        tabs.push(MeasuredTab {
            id: entry.id,
            is_main: entry.is_main,
            is_current,
            full_name: entry.name.clone(),
            display_name,
            truncated,
            width: w,
        });
    }

    // Reserve right-aligned `20×20` `timelineCbx` overflow dropdown (`rightMargin: 7`) when overflowing.
    let show_overflow = total_content_w > strip_rect.width() + 0.5 && count > 1;
    let list_max_x = if show_overflow {
        (strip_rect.max.x - 27.0).max(strip_rect.min.x + 60.0)
    } else {
        strip_rect.max.x
    };
    let list_rect = Rect::from_min_max(strip_rect.min, Pos2::new(list_max_x, strip_rect.max.y));

    let max_scroll = (total_content_w - list_rect.width()).max(0.0);
    if let Some(target_tid) = ui_state.timeline_tabs.pending_scroll_into_view.take() {
        let mut x_acc = 0.0_f32;
        for tab in &tabs {
            if tab.id == target_tid {
                let tab_min = x_acc;
                let tab_max = x_acc + tab.width;
                if tab_min < ui_state.timeline_tabs.scroll_x {
                    ui_state.timeline_tabs.scroll_x = tab_min;
                } else if tab_max > ui_state.timeline_tabs.scroll_x + list_rect.width() {
                    ui_state.timeline_tabs.scroll_x = tab_max - list_rect.width();
                }
                break;
            }
            x_acc += tab.width;
        }
    }
    if max_scroll <= 0.5 {
        ui_state.timeline_tabs.scroll_x = 0.0;
    } else {
        ui_state.timeline_tabs.scroll_x = ui_state.timeline_tabs.scroll_x.clamp(0.0, max_scroll);
        // Mouse-wheel horizontal scroll matching `MainTimelineTabItem.qml:76-95`.
        let hovered_list = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| list_rect.contains(p));
        if hovered_list {
            let delta = ui.input(|i| {
                if i.smooth_scroll_delta.x.abs() > i.smooth_scroll_delta.y.abs() {
                    i.smooth_scroll_delta.x
                } else {
                    i.smooth_scroll_delta.y
                }
            });
            if delta.abs() > 0.5 {
                ui_state.timeline_tabs.scroll_x =
                    (ui_state.timeline_tabs.scroll_x - delta).clamp(0.0, max_scroll);
            }
        }
    }

    let scroll_x = ui_state.timeline_tabs.scroll_x.round();
    let clip_painter = ui.painter().with_clip_rect(list_rect);

    let mut switch_target: Option<u64> = None;
    let mut open_menu_req: Option<(u64, Pos2)> = None;
    let mut hovered_truncated_tip: Option<(Pos2, String)> = None;
    let mut tab_rects: Vec<Rect> = Vec::with_capacity(count);
    let mut cursor_x = list_rect.min.x - scroll_x;

    for (idx, tab) in tabs.iter().enumerate() {
        let tab_rect = Rect::from_min_size(
            Pos2::new(cursor_x.round(), list_rect.min.y),
            Vec2::new(tab.width, TIMELINE_TAB_BAR_HEIGHT),
        );
        cursor_x += tab.width;
        tab_rects.push(tab_rect);

        if tab_rect.max.x < list_rect.min.x || tab_rect.min.x > list_rect.max.x {
            continue;
        }
        let clipped_hit = tab_rect.intersect(list_rect);
        let more_rect = Rect::from_min_size(
            Pos2::new((tab_rect.max.x - 6.0 - 16.0).round(), (tab_rect.min.y + 4.0).round()),
            Vec2::splat(16.0),
        );
        let more_hit = more_rect.intersect(list_rect);

        // Register tab body FIRST and the `16×16` `≡` menu trigger SECOND so clicking `≡`
        // takes hit-test priority over switching/dragging the tab.
        let tab_resp = ui.interact(
            clipped_hit,
            egui::Id::NULL.with(("tl_tab_item", tab.id)),
            Sense::click_and_drag(),
        );
        let more_resp = if more_hit.width() > 2.0 {
            Some(ui.interact(
                more_hit,
                egui::Id::NULL.with(("tl_tab_more", tab.id)),
                Sense::click(),
            ))
        } else {
            None
        };
        let more_hovered = more_resp.as_ref().is_some_and(egui::Response::hovered);
        let tab_hovered = tab_resp.hovered() || more_hovered;
        let menu_open_for_tab = ui_state.timeline_tabs.context_menu_timeline_id == Some(tab.id);

        if tab_hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        // Paint tab background (`MainTimelineTabItem.qml:22-24`).
        let bg = if tab.is_current { active_bg } else { strip_bg };
        if tab.is_current {
            clip_painter.rect_filled(
                tab_rect,
                CornerRadius {
                    nw: if idx == 0 { r } else { 4 },
                    ne: 4,
                    sw: 0,
                    se: 0,
                },
                bg,
            );
        } else if tab_hovered {
            clip_painter.rect_filled(
                tab_rect,
                CornerRadius {
                    nw: if idx == 0 { r } else { 4 },
                    ne: 4,
                    sw: 0,
                    se: 0,
                },
                Color32::from_rgb(0x2B, 0x2B, 0x2D),
            );
        }

        // Pin icon (`10×10`, `visible: root.isMainTimeline`).
        let mut inner_x = (tab_rect.min.x + 12.0).round();
        if tab.is_main {
            let pin_rect = Rect::from_min_size(
                Pos2::new(inner_x, (tab_rect.min.y + 7.0).round()),
                Vec2::splat(10.0),
            );
            let pin_tex = if tab.is_current {
                &editor_icons.tl_tab_pin_active
            } else {
                &editor_icons.tl_tab_pin_inactive
            };
            clip_painter.image(pin_tex.id(), pin_rect, uv, Color32::WHITE);
            inner_x += 14.0;
        }

        // Tab name (`LVFont.ButtonSemibold11`, `elide: Text.ElideMiddle`).
        let text_fg = if tab.is_current { active_fg } else { inactive_fg };
        let text_bg = if !tab.is_current && tab_hovered {
            Color32::from_rgb(0x2B, 0x2B, 0x2D)
        } else {
            bg
        };
        let mut clipped_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
        clipped_ui.set_clip_rect(list_rect);
        cleartype_text.paint_left_center_w(
            &clipped_ui,
            Pos2::new(inner_x, tab_rect.center().y.round()),
            &tab.display_name,
            11.0,
            CtWeight::SemiBold,
            text_fg,
            text_bg,
        );

        // `16×16` 3-line menu trigger (`more_timeline_4/5/3/2.svg`).
        let show_more = tab.is_current || tab_hovered || menu_open_for_tab;
        if show_more {
            if more_hovered || menu_open_for_tab {
                clip_painter.rect_filled(
                    more_rect,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                );
            }
            let more_tex = if tab.is_current {
                &editor_icons.tl_tab_more_active
            } else {
                &editor_icons.tl_tab_more_inactive
            };
            clip_painter.image(more_tex.id(), more_rect, uv, Color32::WHITE);
        }

        // `1×10` vertical separator (`MainTimelineTabItem.qml:315-322`).
        if !tab.is_current && idx + 1 != active_idx && idx + 1 != count {
            let gap_rect = Rect::from_min_size(
                Pos2::new((tab_rect.max.x - 1.0).round(), (tab_rect.min.y + 7.0).round()),
                Vec2::new(1.0, 10.0),
            );
            clip_painter.rect_filled(gap_rect, CornerRadius::ZERO, gap_color);
        }

        if tab.truncated && tab_resp.hovered() && !more_hovered {
            hovered_truncated_tip = Some((
                Pos2::new(tab_rect.center().x, tab_rect.max.y + 2.0),
                tab.full_name.clone(),
            ));
        }

        // Clicks: `≡` button or right-click opens the 5-item tab context menu; left-click switches tab.
        if more_resp
            .as_ref()
            .is_some_and(|r| r.clicked() || r.secondary_clicked())
        {
            open_menu_req = Some((tab.id, Pos2::new(more_rect.min.x, tab_rect.max.y + 2.0)));
        } else if tab_resp.secondary_clicked() {
            let pos = tab_resp
                .interact_pointer_pos()
                .unwrap_or_else(|| Pos2::new(tab_rect.min.x + 12.0, tab_rect.max.y + 2.0));
            open_menu_req = Some((tab.id, pos));
        } else if tab_resp.clicked() && !ui_state.timeline_tabs.drag_active {
            switch_target = Some(tab.id);
        }

        // Horizontal drag-to-reorder (`MainTimelineTabItem.qml:106-195`).
        if tab_resp.drag_started() {
            if let Some(pos) = tab_resp.interact_pointer_pos() {
                ui_state.timeline_tabs.drag_source_idx = Some(idx);
                ui_state.timeline_tabs.drag_start_x = pos.x;
                ui_state.timeline_tabs.drag_active = false;
                ui_state.timeline_tabs.drag_insert_idx = None;
            }
        }
    }

    // Track ongoing horizontal tab drag + paint `2px` `#5900C1CD` `insertIndicator`.
    if let Some(src_idx) = ui_state.timeline_tabs.drag_source_idx {
        let pointer = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
        let still_down = ui.input(|i| i.pointer.primary_down());
        if let Some(ptr) = pointer {
            if !ui_state.timeline_tabs.drag_active
                && (ptr.x - ui_state.timeline_tabs.drag_start_x).abs() > 5.0
            {
                ui_state.timeline_tabs.drag_active = true;
            }
            if ui_state.timeline_tabs.drag_active {
                let mut target_idx = src_idx;
                let mut indicator_x: Option<f32> = None;
                for (i, tr) in tab_rects.iter().enumerate() {
                    if ptr.x >= tr.min.x && ptr.x <= tr.max.x {
                        if ptr.x > tr.center().x {
                            indicator_x = Some(tr.max.x);
                            target_idx = if src_idx > i {
                                (i + 1).min(count - 1)
                            } else {
                                i
                            };
                        } else {
                            indicator_x = Some(tr.min.x);
                            target_idx = if src_idx > i { i } else { i.saturating_sub(1) };
                        }
                        break;
                    }
                }
                if indicator_x.is_none() && !tab_rects.is_empty() {
                    if ptr.x < tab_rects[0].min.x {
                        indicator_x = Some(tab_rects[0].min.x);
                        target_idx = 0;
                    } else if let Some(last) = tab_rects.last() {
                        indicator_x = Some(last.max.x);
                        target_idx = count - 1;
                    }
                }
                ui_state.timeline_tabs.drag_insert_idx = Some(target_idx);
                if let Some(ix) = indicator_x {
                    clip_painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(ix.round(), strip_rect.min.y),
                            Vec2::new(2.0, TIMELINE_TAB_BAR_HEIGHT),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 0x59),
                    );
                }
            }
        }
        if !still_down {
            if ui_state.timeline_tabs.drag_active {
                if let Some(dst_idx) = ui_state.timeline_tabs.drag_insert_idx {
                    let _ = state.move_timeline_tab(src_idx, dst_idx);
                }
            }
            ui_state.timeline_tabs.drag_source_idx = None;
            ui_state.timeline_tabs.drag_active = false;
            ui_state.timeline_tabs.drag_insert_idx = None;
        }
    }

    // Right-aligned `timelineCbx` (`20×20`, `rightMargin: 7`) when tabs overflow horizontally.
    if show_overflow {
        let drop_rect = Rect::from_min_size(
            Pos2::new((strip_rect.max.x - 7.0 - 20.0).round(), (strip_rect.min.y + 2.0).round()),
            Vec2::splat(20.0),
        );
        let drop_resp = ui.interact(
            drop_rect,
            egui::Id::NULL.with("tl_tab_overflow_drop"),
            Sense::click(),
        );
        if drop_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if ui_state.timeline_tabs.overflow_dropdown_open || drop_resp.hovered() {
            ui.painter().rect_filled(
                drop_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(0, 0, 0, 51),
            );
        }
        ui.painter()
            .image(editor_icons.tl_tab_drop.id(), drop_rect, uv, Color32::WHITE);
        ui_state.timeline_tabs.overflow_anchor = Some(drop_rect);
        if drop_resp.clicked() {
            ui_state.timeline_tabs.overflow_dropdown_open =
                !ui_state.timeline_tabs.overflow_dropdown_open;
            ui_state.timeline_tabs.context_menu_timeline_id = None;
        }
    } else {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        ui_state.timeline_tabs.overflow_anchor = None;
    }

    // `separateLine` (`MainTimelineDocker.qml:273-283`, `height: 1`, `LVColor.Black0` `#070709`).
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(strip_rect.min.x, strip_rect.max.y),
            Vec2::new(strip_rect.width(), TIMELINE_TAB_SEPARATOR_HEIGHT),
        ),
        CornerRadius::ZERO,
        sep_color,
    );

    if let Some((pos, tip)) = hovered_truncated_tip {
        paint_instant_lv_tooltip(ui, pos, ui.ctx().content_rect(), &tip, cleartype_text);
    }

    if let Some((tid, pos)) = open_menu_req {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        ui_state.timeline_tabs.context_menu_timeline_id = Some(tid);
        ui_state.timeline_tabs.context_menu_pos = pos;
        ui_state.select_tool_menu_open = false;
        ui_state.tl_clip_ctx_menu.open = false;
    } else if let Some(tid) = switch_target {
        ui_state.timeline_tabs.close_popups();
        trigger_switch_timeline(tid, state, ui_state, ui.ctx());
    }

    TIMELINE_TAB_TOTAL_HEIGHT
}

/// Renders all foreground overlays owned by Multi-Timeline (`LVMenu` 5-item tab context menu,
/// `timelineCbx` overflow picker, `"Rename"` modal, and `"Delete timeline?"` confirmation modal).
pub(super) fn show_timeline_tab_overlays(
    ui: &mut egui::Ui,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    show_tab_context_menu(ui, window_rect, state, ui_state, editor_icons, cleartype_text, now);
    show_tab_overflow_dropdown(ui, window_rect, state, ui_state, cleartype_text);
    show_timeline_rename_modal(ui, window_rect, state, ui_state, cleartype_text);
    show_timeline_delete_confirm_modal(ui, window_rect, state, ui_state, editor_icons, cleartype_text, now);
}

#[allow(clippy::too_many_arguments)]
fn show_tab_context_menu(
    ui: &mut egui::Ui,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let Some(target_id) = ui_state.timeline_tabs.context_menu_timeline_id else {
        return;
    };
    let Some((target_name, is_main, total_count)) = state
        .timelines
        .entries
        .iter()
        .find(|e| e.id == target_id)
        .map(|e| (e.name.clone(), e.is_main, state.timelines.entries.len()))
    else {
        ui_state.timeline_tabs.context_menu_timeline_id = None;
        return;
    };

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.timeline_tabs.context_menu_timeline_id = None;
        return;
    }

    // Exact CapCut `10.1.0.4336` `MainTimelineDockerViewModel::rightClickTab` 5-item list:
    // 1. New timeline (`timeline_create`)
    // 2. Rename (`timeline_rename`)
    // 3. Pin (`timeline_pin`, disabled if already pinned, `?` helpTip `timeline_pin_toast`)
    // 4. Delete (`timeline_delete`, disabled if last remaining timeline)
    // 5. Timeline settings (`timeline_settings`)
    const ITEM_COUNT: usize = 5;
    let pad_v = 4.0;
    let menu_h = (ITEM_COUNT as f32) * TAB_CTX_ITEM_H + pad_v * 2.0;
    let menu_x = ui_state
        .timeline_tabs
        .context_menu_pos
        .x
        .clamp(
            window_rect.min.x + 6.0,
            (window_rect.max.x - TAB_CTX_MENU_W - 6.0).max(window_rect.min.x + 6.0),
        )
        .round();
    let menu_y = ui_state
        .timeline_tabs
        .context_menu_pos
        .y
        .clamp(
            window_rect.min.y + 6.0,
            (window_rect.max.y - menu_h - 6.0).max(window_rect.min.y + 6.0),
        )
        .round();
    let menu_rect = Rect::from_min_size(Pos2::new(menu_x, menu_y), Vec2::new(TAB_CTX_MENU_W, menu_h));

    let clicked_outside = ui.input(|i| {
        (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !menu_rect.contains(p))
    });
    if clicked_outside {
        ui_state.timeline_tabs.context_menu_timeline_id = None;
        return;
    }

    #[derive(Clone, Copy)]
    enum TabMenuAction {
        NewTimeline,
        Rename,
        Pin,
        Delete,
        TimelineSettings,
    }

    let rows: [(&str, bool, bool, TabMenuAction); ITEM_COUNT] = [
        (TIMELINE_CREATE_LABEL, true, false, TabMenuAction::NewTimeline),
        (TIMELINE_RENAME_LABEL, true, false, TabMenuAction::Rename),
        (TIMELINE_PIN_LABEL, !is_main, true, TabMenuAction::Pin),
        (TIMELINE_DELETE_LABEL, total_count > 1, false, TabMenuAction::Delete),
        (TIMELINE_SETTINGS_LABEL, true, false, TabMenuAction::TimelineSettings),
    ];

    let mut chosen: Option<TabMenuAction> = None;
    let mut pin_help_hover: Option<Pos2> = None;
    let menu_bg = Color32::from_rgb(0x28, 0x28, 0x2A);
    let hover_bg = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    let fg_on = rgb(EditorPalette::TEXT_PRIMARY);
    let fg_off = Color32::from_rgb(0x6E, 0x6E, 0x73);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_tl_tab_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu_rect.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
            paint_lv_menu_surface(ui.painter(), r, 6);

            for (idx, &(label, enabled, has_help_tip, action)) in rows.iter().enumerate() {
                let row_rect = Rect::from_min_size(
                    Pos2::new(r.min.x + 4.0, (r.min.y + pad_v + (idx as f32) * TAB_CTX_ITEM_H).round()),
                    Vec2::new(r.width() - 8.0, TAB_CTX_ITEM_H),
                );
                let resp = ui.interact(
                    row_rect,
                    egui::Id::NULL.with(("ed_tl_tab_ctx_row", idx)),
                    if enabled { Sense::click() } else { Sense::hover() },
                );
                let bg = if enabled && resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::same(4), hover_bg);
                    hover_bg
                } else {
                    menu_bg
                };
                let fg = if enabled { fg_on } else { fg_off };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row_rect.min.x + 10.0).round(), row_rect.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    fg,
                    bg,
                );
                if has_help_tip {
                    let lbl_w = cleartype_text.measure_width(ui, label, 11.5, CtWeight::Regular, fg, bg);
                    let help_rect = Rect::from_min_size(
                        Pos2::new(
                            (row_rect.min.x + 10.0 + lbl_w + 5.0).round(),
                            (row_rect.center().y - 5.0).round(),
                        ),
                        Vec2::splat(10.0),
                    );
                    ui.painter()
                        .image(editor_icons.help_tip.id(), help_rect, uv, Color32::WHITE);
                    let help_hovered = ui
                        .input(|i| i.pointer.hover_pos())
                        .is_some_and(|p| help_rect.expand(3.0).contains(p));
                    if help_hovered {
                        pin_help_hover = Some(Pos2::new(help_rect.center().x, help_rect.max.y + 4.0));
                    }
                }
                if enabled && resp.clicked() {
                    chosen = Some(action);
                }
            }
        });

    if let Some(tip_pos) = pin_help_hover {
        paint_instant_lv_tooltip(
            ui,
            tip_pos,
            ui.ctx().content_rect(),
            TIMELINE_PIN_HELP_TIP,
            cleartype_text,
        );
    }

    if let Some(action) = chosen {
        ui_state.timeline_tabs.context_menu_timeline_id = None;
        match action {
            TabMenuAction::NewTimeline => {
                trigger_add_new_timeline(state, ui_state, ui.ctx(), now);
            }
            TabMenuAction::Rename => {
                ui_state.timeline_tabs.open_rename_modal(target_id, &target_name);
            }
            TabMenuAction::Pin => {
                let _ = state.pin_timeline(target_id);
            }
            TabMenuAction::Delete => {
                if ui_state.timeline_tabs.suppress_delete_confirm {
                    execute_delete_timeline_now(target_id, state, ui_state, ui.ctx(), now);
                } else {
                    ui_state.timeline_tabs.open_delete_confirm(target_id);
                }
            }
            TabMenuAction::TimelineSettings => {
                ui_state.modify_draft = None;
                ui_state.modify_dialog_open = true;
            }
        }
    }
}

fn show_tab_overflow_dropdown(
    ui: &mut egui::Ui,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.timeline_tabs.overflow_dropdown_open {
        return;
    }
    let Some(anchor) = ui_state.timeline_tabs.overflow_anchor else {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        return;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        return;
    }

    let entries: Vec<(u64, String, bool)> = state
        .timelines
        .entries
        .iter()
        .map(|e| (e.id, e.name.clone(), e.id == state.timelines.active_timeline_id))
        .collect();
    let visible_rows = entries.len().clamp(1, 10);
    let dd_w = 180.0_f32;
    let row_h = 26.0_f32;
    let pad_v = 4.0_f32;
    let dd_h = (visible_rows as f32) * row_h + pad_v * 2.0;
    let dd_x = (anchor.max.x - dd_w)
        .clamp(window_rect.min.x + 6.0, (window_rect.max.x - dd_w - 6.0).max(window_rect.min.x + 6.0))
        .round();
    let dd_y = (anchor.max.y + 3.0)
        .clamp(window_rect.min.y + 6.0, (window_rect.max.y - dd_h - 6.0).max(window_rect.min.y + 6.0))
        .round();
    let dd_rect = Rect::from_min_size(Pos2::new(dd_x, dd_y), Vec2::new(dd_w, dd_h));

    let clicked_outside = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !dd_rect.contains(p) && !anchor.contains(p))
    });
    if clicked_outside {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        return;
    }

    let mut picked: Option<u64> = None;
    let bg = Color32::from_rgb(0x28, 0x28, 0x2A);
    let hover_bg = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    let fg = rgb(EditorPalette::TEXT_PRIMARY);
    let cyan = rgb(EditorPalette::BRAND_CYAN);

    egui::Area::new(egui::Id::NULL.with("ed_tl_tab_overflow_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(dd_rect.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(dd_rect.size(), Sense::hover());
            paint_lv_menu_surface(ui.painter(), r, 6);
            let inner = r.shrink2(Vec2::new(4.0, pad_v));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            egui::ScrollArea::vertical()
                .id_salt("ed_tl_tab_overflow_scroll")
                .max_height(inner.height())
                .show(&mut child, |ui| {
                    for (tid, name, is_cur) in &entries {
                        let (row_rect, resp) = ui.allocate_exact_size(
                            Vec2::new(inner.width(), row_h),
                            Sense::click(),
                        );
                        let row_bg = if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter()
                                .rect_filled(row_rect, CornerRadius::same(4), hover_bg);
                            hover_bg
                        } else {
                            bg
                        };
                        let (disp, _, _) = elide_middle(
                            ui,
                            name,
                            row_rect.width() - 28.0,
                            if *is_cur { cyan } else { fg },
                            row_bg,
                            cleartype_text,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row_rect.min.x + 10.0).round(), row_rect.center().y.round()),
                            &disp,
                            11.5,
                            if *is_cur { CtWeight::SemiBold } else { CtWeight::Regular },
                            if *is_cur { cyan } else { fg },
                            row_bg,
                        );
                        if resp.clicked() {
                            picked = Some(*tid);
                        }
                    }
                });
        });

    if let Some(tid) = picked {
        ui_state.timeline_tabs.overflow_dropdown_open = false;
        ui_state.timeline_tabs.pending_scroll_into_view = Some(tid);
        trigger_switch_timeline(tid, state, ui_state, ui.ctx());
    }
}

/// CapCut `10.1.0.4336` `"Rename"` timeline modal (`MainTimelineDockerViewModel::showRenameDialog`).
fn show_timeline_rename_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(tid) = ui_state.timeline_tabs.rename_dialog_timeline_id else {
        return;
    };
    if !state.timelines.entries.iter().any(|e| e.id == tid) {
        ui_state.timeline_tabs.rename_dialog_timeline_id = None;
        return;
    }

    egui::Area::new(egui::Id::NULL.with("ed_tl_rename_blocker"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(parent_rect.size(), Sense::click());
        });

    let modal_pos = Pos2::new(
        (parent_rect.center().x - TAB_RENAME_MODAL_W * 0.5).round(),
        (parent_rect.center().y - TAB_RENAME_MODAL_H * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x3A, 0x3A, 0x3A);
    let divider_c = Color32::from_rgb(0x31, 0x31, 0x34);
    let input_bg = Color32::from_rgb(0x08, 0x08, 0x0A);
    let warn_c = Color32::from_rgb(0xF0, 0x58, 0x58);

    let mut do_save = false;
    let mut do_cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_tl_rename_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(TAB_RENAME_MODAL_W, TAB_RENAME_MODAL_H),
                Sense::hover(),
            );
            let shadow = egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 165),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            const TITLE_H: f32 = 34.0;
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((rect.min.x + 14.0).round(), (rect.min.y + TITLE_H * 0.5).round()),
                TIMELINE_RENAME_LABEL,
                12.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                modal_bg,
            );
            ui.painter().hline(
                (rect.min.x + 1.0)..=(rect.max.x - 1.0),
                rect.min.y + TITLE_H,
                Stroke::new(1.0, divider_c),
            );

            let input_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), (rect.min.y + TITLE_H + 16.0).round()),
                Vec2::new(TAB_RENAME_MODAL_W - 32.0, 24.0),
            );
            ui.painter()
                .rect_filled(input_rect, CornerRadius::same(4), input_bg);

            let mut child_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(input_rect.shrink2(Vec2::new(8.0, 3.0))),
            );
            child_ui.visuals_mut().selection.bg_fill =
                Color32::from_rgba_unmultiplied(255, 255, 255, 130);
            child_ui.visuals_mut().selection.stroke =
                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN));
            child_ui.visuals_mut().text_cursor.stroke =
                Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN));
            let te_id = egui::Id::NULL.with("ed_tl_rename_input");
            let te = egui::TextEdit::singleline(&mut ui_state.timeline_tabs.rename_draft)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::from_rgb(0xEB, 0xEB, 0xF0));
            let te_resp = child_ui.add_sized(Vec2::new(input_rect.width() - 16.0, 18.0), te);
            if ui_state.timeline_tabs.rename_needs_focus {
                te_resp.request_focus();
                if let Some(mut ts) = egui::TextEdit::load_state(ui.ctx(), te_id) {
                    let end = egui::text::CCursor::new(
                        ui_state.timeline_tabs.rename_draft.chars().count(),
                    );
                    ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        end,
                    )));
                    ts.store(ui.ctx(), te_id);
                }
                ui_state.timeline_tabs.rename_needs_focus = false;
            }
            let sanitized = sanitize_timeline_name_input(&ui_state.timeline_tabs.rename_draft);
            if sanitized != ui_state.timeline_tabs.rename_draft {
                ui_state.timeline_tabs.rename_draft = sanitized;
            }

            let trimmed = ui_state.timeline_tabs.rename_draft.trim();
            let duplicate = state.timelines.is_duplicate_name(trimmed, tid);
            let can_save = !trimmed.is_empty() && !duplicate;

            if te_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_save {
                do_save = true;
            }

            if duplicate {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(
                        (rect.min.x + 16.0).round(),
                        (input_rect.max.y + 11.0).round(),
                    ),
                    TIMELINE_RENAME_DUPLICATE_ERR,
                    10.0,
                    CtWeight::Regular,
                    warn_c,
                    modal_bg,
                );
            }

            let btn_y = (rect.min.y + 104.0).round();
            let btn_gap = 8.0;
            let btn_w = ((TAB_RENAME_MODAL_W - 32.0 - btn_gap) * 0.5).floor();
            let save_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let cancel_rect = Rect::from_min_size(
                Pos2::new((save_rect.max.x + btn_gap).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );

            let save_resp = ui.interact(
                save_rect,
                egui::Id::NULL.with("ed_tl_rename_save"),
                if can_save { Sense::click() } else { Sense::hover() },
            );
            let (save_bg, save_fg) = if !can_save {
                (
                    Color32::from_rgb(0x1C, 0x52, 0x56),
                    Color32::from_rgb(0x88, 0xA8, 0xAA),
                )
            } else if save_resp.is_pointer_button_down_on() {
                (Color32::from_rgb(0x00, 0x4B, 0x51), Color32::WHITE)
            } else if save_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                (rgb(EditorPalette::BRAND_CYAN_HOVER), Color32::WHITE)
            } else {
                (rgb(EditorPalette::BRAND_CYAN), Color32::WHITE)
            };
            ui.painter()
                .rect_filled(save_rect, CornerRadius::same(4), save_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(save_rect.center().x.round(), (save_rect.center().y - 0.5).round()),
                "Save",
                11.5,
                CtWeight::SemiBold,
                save_fg,
                save_bg,
            );
            if can_save && save_resp.clicked() {
                do_save = true;
            }

            let cancel_resp = ui.interact(
                cancel_rect,
                egui::Id::NULL.with("ed_tl_rename_cancel"),
                Sense::click(),
            );
            let cancel_bg = if cancel_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if cancel_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter()
                .rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(
                    cancel_rect.center().x.round(),
                    (cancel_rect.center().y - 0.5).round(),
                ),
                "Cancel",
                11.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                cancel_bg,
            );
            if cancel_resp.clicked() {
                do_cancel = true;
            }
        });

    if do_save {
        let draft = ui_state.timeline_tabs.rename_draft.clone();
        if state.rename_timeline(tid, &draft).is_ok() {
            ui_state.timeline_tabs.rename_dialog_timeline_id = None;
        }
    } else if do_cancel {
        ui_state.timeline_tabs.rename_dialog_timeline_id = None;
    }
}

/// CapCut `10.1.0.4336` `"Delete timeline?"` confirmation modal (`NoMoreConfirmForDeleteTimeline`).
#[allow(clippy::too_many_arguments)]
fn show_timeline_delete_confirm_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let Some(tid) = ui_state.timeline_tabs.delete_confirm_timeline_id else {
        return;
    };
    if !state.timelines.entries.iter().any(|e| e.id == tid) {
        ui_state.timeline_tabs.delete_confirm_timeline_id = None;
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.timeline_tabs.delete_confirm_timeline_id = None;
        return;
    }

    egui::Area::new(egui::Id::NULL.with("ed_tl_del_confirm_backdrop"))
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
        (parent_rect.center().x - TAB_DELETE_MODAL_W * 0.5).round(),
        (parent_rect.center().y - TAB_DELETE_MODAL_H * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x35, 0x35, 0x35);
    let sub_color = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_del_confirm_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(TAB_DELETE_MODAL_W, TAB_DELETE_MODAL_H),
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
                TIMELINE_DELETE_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            // Exact `TIMELINE_DELETE_BODY` wrapped cleanly into 2 balanced lines inside 248px width.
            debug_assert!(TIMELINE_DELETE_BODY.contains("Everything on this timeline"));
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 42.0).round()),
                "Everything on this timeline will be deleted.",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 57.0).round()),
                "You can still find the clips in the media panel.",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );

            // `"Don't ask again"` (`pc_pay_credits_remind`) checkbox row.
            let cb_y = (rect.max.y - 68.0).round();
            let lbl_w = cleartype_text.measure_width(
                ui,
                TIMELINE_DELETE_DONT_ASK_LABEL,
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );
            let total_cb_w = 12.0 + 6.0 + lbl_w;
            let cb_x = (cx - total_cb_w * 0.5).round();
            let cb_row_rect = Rect::from_min_size(
                Pos2::new(cb_x - 2.0, cb_y - 3.0),
                Vec2::new(total_cb_w + 4.0, 18.0),
            );
            let cb_resp = ui.interact(
                cb_row_rect,
                egui::Id::NULL.with("ed_tl_del_dont_ask"),
                Sense::click(),
            );
            if cb_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if cb_resp.clicked() {
                ui_state.timeline_tabs.delete_dont_ask_checked =
                    !ui_state.timeline_tabs.delete_dont_ask_checked;
            }
            let box_rect = Rect::from_min_size(Pos2::new(cb_x, cb_y), Vec2::splat(12.0));
            timeline_toolbar::paint_popup_checkbox(
                ui.painter(),
                box_rect,
                ui_state.timeline_tabs.delete_dont_ask_checked,
                editor_icons,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((box_rect.max.x + 6.0).round(), box_rect.center().y.round()),
                TIMELINE_DELETE_DONT_ASK_LABEL,
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );

            // Bottom equal-width buttons (`Delete` + `Cancel`).
            let btn_y = (rect.max.y - 16.0 - 24.0).round();
            let btn_w = ((TAB_DELETE_MODAL_W - 32.0 - 8.0) * 0.5).floor();
            let del_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((del_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );

            let del_resp = ui.interact(
                del_rect,
                egui::Id::NULL.with("ed_tl_del_confirm_ok"),
                Sense::click(),
            );
            let del_bg = if del_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x00, 0x4B, 0x51)
            } else if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter()
                .rect_filled(del_rect, CornerRadius::same(4), del_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(del_rect.center().x.round(), (del_rect.center().y - 0.5).round()),
                TIMELINE_DELETE_LABEL,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                del_bg,
            );
            if del_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_tl_del_confirm_cancel"),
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
        if ui_state.timeline_tabs.delete_dont_ask_checked {
            ui_state.timeline_tabs.suppress_delete_confirm = true;
        }
        ui_state.timeline_tabs.delete_confirm_timeline_id = None;
        execute_delete_timeline_now(tid, state, ui_state, ui.ctx(), now);
    } else if cancel {
        ui_state.timeline_tabs.delete_confirm_timeline_id = None;
    }
}
