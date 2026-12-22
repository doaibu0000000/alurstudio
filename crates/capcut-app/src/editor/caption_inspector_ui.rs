//! CapCut 10.0 Caption / Text Inspector Panel (`caption_inspector_ui.rs`).
//!
//! Matches Panel 2 (`frame_032.png`, `frame_038.png`, `frame_046.png`) shown automatically
//! when one or more caption clips on the Timeline are selected:
//! - Header tabs: `Captions` | `Text` (default cyan) | `Animation` | `Text to speech` | `AI...`
//! - `Text` sub-tabs: `Basic` | `Templates` | `Bubble` | `Effects`
//! - `Basic` controls: `[✓] Apply to all`, `Font` (`System` combo + stepper), `Font size`
//!   (`4..=36` slider + numeric box `10` + stepper), `Pattern` (`B` `U` `I`), `Case`
//!   (`TT` `tt` `Tt`), and fixed footer `Save as preset`.
//! - `Captions` tab: scrollable batch list of all generated/imported caption clips with live
//!   inline text editing synced immediately to Timeline and Player preview.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use capcut_core::editor::{EditorLayoutMetrics, EditorPalette};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    caption_word_time_span, CaptionCaseMode, CaptionTextAlignment, EditorWorkspaceState,
    TEXT_PRESET_STYLES,
};

use super::auto_captions_engine::scan_captions_for_filler_words;
use super::font_catalog::FontCatalogEntry;
use super::{paint_panel_shell, EditorUiState};
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

const CAPTION_INSPECTOR_TABS: [&str; 5] = [
    "Captions",
    "Text",
    "Animation",
    "Text to speech",
    "AI stylize",
];
const TEXT_INSPECTOR_TABS: [&str; 5] = [
    "Text",
    "Animation",
    "Tracking",
    "Text to speech",
    "AI avatars",
];
const CAPTION_TEXT_SUBTABS: [&str; 4] = ["Basic", "Templates", "Bubble", "Effects"];
const TEXT_CLIP_SUBTABS: [&str; 3] = ["Basic", "Bubble", "Effects"];

/// Renders CapCut 10.0's Caption/Text Inspector inside Panel 2 (`rects.details`).
pub(super) fn show_caption_inspector_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    let _ = super::tts_worker::poll_generate_tts_speech(ui.ctx(), state, ui_state, now);
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let header_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    let (header_rect, body_rect) =
        paint_panel_shell(ui.painter(), rect, EditorLayoutMetrics::PANEL_HEADER_HEIGHT);

    let is_text = state.selected_overlay_is_text();
    let tabs: &[&str] = if is_text {
        &TEXT_INSPECTOR_TABS
    } else {
        &CAPTION_INSPECTOR_TABS
    };
    let active_tab = if is_text {
        state.text_inspector_tab.min(tabs.len() - 1)
    } else {
        state.caption_inspector_tab.min(tabs.len() - 1)
    };

    // 1. Top tab bar (`Text | Animation | Tracking | Text to speech | AI avatars [◆]` for Text clips,
    //    `Captions | Text | Animation | Text to speech | AI stylize` for Caption clips, with `<` / `>` scroll pills).
    let tab_scroll_id = egui::Id::NULL.with(("ed_cap_insp_tab_scroll", is_text));
    let mut tab_scroll = ui.ctx().data(|d| d.get_temp::<f32>(tab_scroll_id)).unwrap_or(0.0);
    let mut tab_widths = Vec::with_capacity(tabs.len());
    for (idx, &lbl) in tabs.iter().enumerate() {
        let w = cleartype_text.measure_width(ui, lbl, 12.0, CtWeight::SemiBold, Color32::WHITE, header_bg);
        let badge_w = if is_text && idx == 4 { 18.0 } else { 0.0 };
        tab_widths.push(w + badge_w + 26.0);
    }
    let total_w: f32 = tab_widths.iter().sum::<f32>() + 4.0;
    let base_avail = (header_rect.width() - 24.0).max(40.0);
    let max_tab_scroll = (total_w - base_avail).max(0.0);
    tab_scroll = tab_scroll.clamp(0.0, max_tab_scroll);

    let show_left_arrow = tab_scroll > 0.5;
    let show_right_arrow = max_tab_scroll > 0.5 && tab_scroll < max_tab_scroll - 1.0;
    let tab_area = Rect::from_min_max(
        Pos2::new(header_rect.min.x + if show_left_arrow { 21.0 } else { 0.0 }, header_rect.min.y),
        Pos2::new(
            (header_rect.max.x - if show_right_arrow { 22.0 } else { 6.0 })
                .max(header_rect.min.x + 40.0),
            header_rect.max.y,
        ),
    );
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    ui.scope_builder(egui::UiBuilder::new().max_rect(tab_area), |ui| {
        ui.set_clip_rect(tab_area);
        let mut x = (header_rect.min.x + 12.0 - tab_scroll).round();
        let cy = tab_area.center().y.round();
        for (idx, (&lbl, &tw)) in tabs.iter().zip(tab_widths.iter()).enumerate() {
            let content_w = (tw - 26.0).max(16.0);
            let tr = Rect::from_min_size(Pos2::new(x, tab_area.min.y), Vec2::new(content_w, tab_area.height()));
            let hit = Rect::from_min_size(Pos2::new(x - 6.0, tab_area.min.y), Vec2::new(content_w + 12.0, tab_area.height())).intersect(tab_area);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_cap_insp_tab", is_text, idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_cap_insp_tab", is_text, idx)), Sense::hover())
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                if is_text {
                    state.text_inspector_tab = idx;
                } else {
                    state.caption_inspector_tab = idx;
                }
            }
            let active = active_tab == idx;
            let fg = if active {
                rgb(EditorPalette::BRAND_CYAN)
            } else if resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xC6, 0xC6, 0xCE)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tr.min.x.round(), cy),
                lbl,
                12.0,
                if active { CtWeight::SemiBold } else { CtWeight::Medium },
                fg,
                header_bg,
            );
            if is_text && idx == 4 {
                let badge_x = (tr.max.x - 14.0).round();
                let badge_r = Rect::from_min_size(Pos2::new(badge_x, (cy - 7.0).round()), Vec2::splat(14.0));
                ui.painter().image(editor_icons.proj_vip_diamond.id(), badge_r, uv, Color32::WHITE);
            }
            x += tw;
        }
    });

    // Left / right tab-strip scroll chevron pills (`<` on left when scrolled, `>` on right when overflowed).
    if show_left_arrow {
        let arrow_l = Rect::from_min_size(
            Pos2::new(header_rect.min.x + 4.0, (header_rect.center().y - 10.0).round()),
            Vec2::new(15.0, 20.0),
        );
        let l_resp = ui.interact(arrow_l, egui::Id::NULL.with(("ed_cap_insp_scroll_l", is_text)), Sense::click());
        let l_bg = if l_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x5E, 0x5E, 0x64)
        } else {
            Color32::from_rgb(0x4F, 0x4F, 0x4F)
        };
        ui.painter().rect_filled(arrow_l, CornerRadius::same(4), l_bg);
        let ac = arrow_l.center();
        let ast = Stroke::new(1.3, Color32::from_rgb(0xD8, 0xD8, 0xDF));
        ui.painter().line_segment([Pos2::new(ac.x + 1.8, ac.y - 3.2), Pos2::new(ac.x - 1.8, ac.y)], ast);
        ui.painter().line_segment([Pos2::new(ac.x - 1.8, ac.y), Pos2::new(ac.x + 1.8, ac.y + 3.2)], ast);
        if l_resp.clicked() {
            tab_scroll = 0.0;
        }
    }
    if show_right_arrow {
        let arrow_r = Rect::from_min_size(
            Pos2::new(header_rect.max.x - 19.0, (header_rect.center().y - 10.0).round()),
            Vec2::new(15.0, 20.0),
        );
        let a_resp = ui.interact(arrow_r, egui::Id::NULL.with(("ed_cap_insp_scroll_r", is_text)), Sense::click());
        let a_bg = if a_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x5E, 0x5E, 0x64)
        } else {
            Color32::from_rgb(0x4F, 0x4F, 0x4F)
        };
        ui.painter().rect_filled(arrow_r, CornerRadius::same(4), a_bg);
        let ac = arrow_r.center();
        let ast = Stroke::new(1.3, Color32::from_rgb(0xD8, 0xD8, 0xDF));
        ui.painter().line_segment([Pos2::new(ac.x - 1.8, ac.y - 3.2), Pos2::new(ac.x + 1.8, ac.y)], ast);
        ui.painter().line_segment([Pos2::new(ac.x + 1.8, ac.y), Pos2::new(ac.x - 1.8, ac.y + 3.2)], ast);
        if a_resp.clicked() {
            tab_scroll = max_tab_scroll;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(tab_scroll_id, tab_scroll));

    // 2. Body dispatch (`Text` clip: `0 = Text`, `1..4 = category`; `Caption` clip: `0 = Captions`, `1 = Text`).
    if is_text {
        match active_tab {
            0 => show_caption_text_tab(
                ui,
                body_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                now,
                true,
            ),
            1 => super::text_animation_ui::show_caption_animation_tab(
                ui,
                body_rect,
                state,
                editor_icons,
                cleartype_text,
                panel_bg,
                true,
            ),
            2 => super::text_tracking_ui::show_caption_tracking_tab(
                ui,
                body_rect,
                state,
                cleartype_text,
                panel_bg,
            ),
            3 => super::text_to_speech_ui::show_caption_tts_tab(
                ui,
                body_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
                true,
            ),
            4 => super::text_ai_avatar_ui::show_caption_ai_avatar_tab(
                ui,
                body_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
            ),
            other => {
                let title = tabs.get(other).copied().unwrap_or("Text");
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(body_rect.center().x.round(), (body_rect.center().y - 6.0).round()),
                    title,
                    12.5,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    panel_bg,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(body_rect.center().x.round(), (body_rect.center().y + 14.0).round()),
                    "Select a preset to apply to text",
                    11.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_MUTED),
                    panel_bg,
                );
            }
        }
    } else {
        match active_tab {
            0 => show_captions_batch_list_tab(
                ui,
                body_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                now,
            ),
            1 => show_caption_text_tab(
                ui,
                body_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                now,
                false,
            ),
            2 => super::text_animation_ui::show_caption_animation_tab(
                ui,
                body_rect,
                state,
                editor_icons,
                cleartype_text,
                panel_bg,
                false,
            ),
            3 => super::text_to_speech_ui::show_caption_tts_tab(
                ui,
                body_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
                false,
            ),
            other => {
                let title = tabs.get(other).copied().unwrap_or("Text");
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(body_rect.center().x.round(), (body_rect.center().y - 6.0).round()),
                    title,
                    12.5,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    panel_bg,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(body_rect.center().x.round(), (body_rect.center().y + 14.0).round()),
                    "Select a preset to apply to captions",
                    11.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_MUTED),
                    panel_bg,
                );
            }
        }
    }
}

/// `Captions` tab matching CapCut 10.0 `CaptionsTabHeader.qml` (`0x9d228ac`) + `FilterWordsView.qml`
/// (`0x9d1ffac`): top `Search` + `Remove filler words` toggle bar, normal inline batch caption
/// editor, and interactive `FilterWordsView` word-chip highlight/strikethrough + one-click `Remove`.
#[allow(clippy::too_many_arguments)]
fn show_captions_batch_list_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    if state.caption_clips.is_empty() {
        cleartype_text.paint_center_w(
            ui,
            body_rect.center().round(),
            "No captions on timeline",
            11.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
        return;
    }

    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let pad_x = 12.0;
    let header_h = 36.0;
    let header_rect = Rect::from_min_size(body_rect.min, Vec2::new(body_rect.width(), header_h));
    let content_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, header_rect.max.y),
        body_rect.max,
    );

    // 1. CapCut 10.0 `CaptionsTabHeader.qml` top bar: `Search` + `Remove filler words` toggle pill.
    let search_id = egui::Id::NULL.with("ed_cap_batch_search_q");
    let mut search_query = ui
        .ctx()
        .data(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let filter_mode = state.caption_filter_words_mode;

    let toggle_lbl = "Filler words";
    let toggle_txt_w = cleartype_text.measure_width(
        ui,
        toggle_lbl,
        10.5,
        CtWeight::Medium,
        Color32::WHITE,
        panel_bg,
    );
    let toggle_w = (12.0 + 14.0 + toggle_txt_w + if filter_mode { 18.0 } else { 8.0 }).round();
    let toggle_r = Rect::from_min_size(
        Pos2::new((header_rect.max.x - pad_x - toggle_w).round(), (header_rect.min.y + 6.0).round()),
        Vec2::new(toggle_w, 24.0),
    );
    let search_r = Rect::from_min_max(
        Pos2::new((header_rect.min.x + pad_x).round(), (header_rect.min.y + 6.0).round()),
        Pos2::new((toggle_r.min.x - 8.0).max(header_rect.min.x + pad_x + 48.0), (header_rect.min.y + 30.0).round()),
    );

    // Search input (disabled with exact `pc_caption_menu_search_no` toast when in `Remove filler words` mode).
    let search_bg = if filter_mode {
        Color32::from_rgb(0x21, 0x21, 0x24)
    } else {
        Color32::from_rgb(0x27, 0x27, 0x2B)
    };
    let search_border = if filter_mode {
        Color32::from_rgb(0x2C, 0x2C, 0x30)
    } else {
        Color32::from_rgb(0x36, 0x36, 0x3C)
    };
    ui.painter().rect(
        search_r,
        CornerRadius::same(4),
        search_bg,
        Stroke::new(1.0, search_border),
        StrokeKind::Inside,
    );
    // Magnifier glyph.
    let mag_c = Pos2::new(search_r.min.x + 11.0, search_r.center().y - 0.5);
    let mag_col = if filter_mode {
        Color32::from_rgb(0x52, 0x52, 0x5A)
    } else {
        Color32::from_rgb(0x94, 0x94, 0x9E)
    };
    ui.painter().circle_stroke(mag_c, 3.6, Stroke::new(1.2, mag_col));
    ui.painter().line_segment(
        [Pos2::new(mag_c.x + 2.6, mag_c.y + 2.6), Pos2::new(mag_c.x + 5.2, mag_c.y + 5.2)],
        Stroke::new(1.2, mag_col),
    );

    if filter_mode {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(search_r.min.x + 22.0, search_r.center().y.round()),
            "Search",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x52, 0x52, 0x5A),
            search_bg,
        );
        let dis_resp = ui
            .interact(search_r, egui::Id::NULL.with("ed_cap_search_disabled"), Sense::click())
            .on_hover_text("Can’t find and replace text when “Remove filler words” is selected");
        if dis_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
        }
        if dis_resp.clicked() {
            ui_state.show_toast(
                "Can’t find and replace text when “Remove filler words” is selected",
                now,
            );
        }
    } else {
        let clear_w = if search_query.is_empty() { 4.0 } else { 20.0 };
        let edit_r = Rect::from_min_max(
            Pos2::new(search_r.min.x + 20.0, search_r.min.y + 2.0),
            Pos2::new((search_r.max.x - clear_w).max(search_r.min.x + 24.0), search_r.max.y - 2.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut search_query)
                    .frame(egui::Frame::NONE)
                    .desired_width(edit_r.width())
                    .hint_text("Search"),
            );
        });
        if !search_query.is_empty() {
            let clr_r = Rect::from_min_size(
                Pos2::new(search_r.max.x - 18.0, search_r.min.y + 3.0),
                Vec2::new(16.0, 18.0),
            );
            let cr = ui.interact(clr_r, egui::Id::NULL.with("ed_cap_search_clr"), Sense::click());
            if cr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let cc = clr_r.center();
            let cst = Stroke::new(1.2, if cr.hovered() { Color32::WHITE } else { Color32::from_rgb(0x98, 0x98, 0xA2) });
            ui.painter().line_segment([Pos2::new(cc.x - 3.0, cc.y - 3.0), Pos2::new(cc.x + 3.0, cc.y + 3.0)], cst);
            ui.painter().line_segment([Pos2::new(cc.x + 3.0, cc.y - 3.0), Pos2::new(cc.x - 3.0, cc.y + 3.0)], cst);
            if cr.clicked() {
                search_query.clear();
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(search_id, search_query.clone()));
    }

    // `Remove filler words` toggle button (`MassEditHeaderView.qml:358-414`).
    // Entering `Remove filler words` mode runs `runAutoDetect()` immediately if no filler words are
    // currently marked (`MassEditView.qml:605-614`).
    let t_resp = ui
        .interact(toggle_r, egui::Id::NULL.with("ed_cap_filter_words_toggle"), Sense::click())
        .on_hover_text("Remove filler words");
    if t_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if t_resp.clicked() {
        state.caption_filter_words_mode = !state.caption_filter_words_mode;
        if state.caption_filter_words_mode
            && !state.caption_track_locked
            && state.total_marked_filler_words() == 0
        {
            let found = scan_captions_for_filler_words(&mut state.caption_clips);
            let msg = match found {
                0 => "No filler words identified".to_owned(),
                1 => "1 filler word identified".to_owned(),
                n => format!("{n} filler words identified"),
            };
            ui_state.show_timeline_toast(msg, now);
        }
    }
    let filter_mode = state.caption_filter_words_mode;
    let (t_bg, t_border, t_fg) = if filter_mode {
        (
            Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, if t_resp.hovered() { 64 } else { 44 }),
            rgb(EditorPalette::BRAND_CYAN),
            rgb(EditorPalette::BRAND_CYAN),
        )
    } else if t_resp.hovered() {
        (
            Color32::from_rgb(0x3C, 0x3C, 0x42),
            Color32::from_rgb(0x4C, 0x4C, 0x54),
            Color32::WHITE,
        )
    } else {
        (
            Color32::from_rgb(0x2D, 0x2D, 0x32),
            Color32::from_rgb(0x3B, 0x3B, 0x42),
            Color32::from_rgb(0xD8, 0xD8, 0xE0),
        )
    };
    ui.painter().rect(toggle_r, CornerRadius::same(4), t_bg, Stroke::new(1.0, t_border), StrokeKind::Inside);
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(
            Pos2::new((toggle_r.min.x + 6.0).round(), (toggle_r.center().y - 5.5).round()),
            Vec2::splat(11.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((toggle_r.min.x + 20.0).round(), toggle_r.center().y.round()),
        toggle_lbl,
        10.5,
        CtWeight::Medium,
        t_fg,
        if filter_mode { Color32::from_rgb(0x1B, 0x34, 0x38) } else { t_bg },
    );
    if filter_mode {
        let xc = Pos2::new(toggle_r.max.x - 9.0, toggle_r.center().y);
        let xst = Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN));
        ui.painter().line_segment([Pos2::new(xc.x - 2.6, xc.y - 2.6), Pos2::new(xc.x + 2.6, xc.y + 2.6)], xst);
        ui.painter().line_segment([Pos2::new(xc.x + 2.6, xc.y - 2.6), Pos2::new(xc.x - 2.6, xc.y + 2.6)], xst);
    }

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(header_rect.min.x, header_rect.max.y - 1.0), Vec2::new(header_rect.width(), 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x2C, 0x2C, 0x31),
    );

    if filter_mode {
        show_caption_filter_words_view(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            now,
        );
        return;
    }

    // 2. Normal inline batch editor list (with live search filtering).
    let inner = content_rect.shrink2(Vec2::new(12.0, 8.0));
    let query_lower = search_query.trim().to_lowercase();
    let matching_indices: Vec<usize> = if query_lower.is_empty() {
        (0..state.caption_clips.len()).collect()
    } else {
        state
            .caption_clips
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.text.to_lowercase().contains(&query_lower)
                    || c.bilingual_text
                        .as_deref()
                        .is_some_and(|b| b.to_lowercase().contains(&query_lower))
            })
            .map(|(i, _)| i)
            .collect()
    };

    if matching_indices.is_empty() {
        cleartype_text.paint_center_w(
            ui,
            inner.center().round(),
            "No matching captions",
            11.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
        return;
    }

    let scroll_id = egui::Id::NULL.with("ed_cap_batch_scroll");
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
    let row_h = 34.0;
    let total_h = (matching_indices.len() as f32) * (row_h + 6.0);
    let max_scroll = (total_h - inner.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| inner.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let mut select_and_seek: Option<(u64, f64)> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        let locked = state.caption_track_locked;
        let selected_id = state.selected_caption_clip_id;
        let row_pitch = row_h + 6.0;
        let first_vis = ((scroll_y / row_pitch).floor().max(0.0) as usize).min(matching_indices.len());
        let vis_count = ((inner.height() / row_pitch).ceil().max(0.0) as usize) + 2;
        let end_vis = first_vis.saturating_add(vis_count).min(matching_indices.len());
        for (row_pos, &clip_idx) in matching_indices[first_vis..end_vis].iter().enumerate() {
            let y = (inner.min.y + ((first_vis + row_pos) as f32) * row_pitch - scroll_y).round();
            let clip = &mut state.caption_clips[clip_idx];
            let rr = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), row_h));
            if rr.max.y >= inner.min.y && rr.min.y <= inner.max.y {
                let is_sel = selected_id == Some(clip.id);
                let rbg = if is_sel {
                    Color32::from_rgb(0x32, 0x32, 0x38)
                } else {
                    Color32::from_rgb(0x27, 0x27, 0x2A)
                };
                ui.painter().rect(
                    rr,
                    CornerRadius::same(5),
                    rbg,
                    Stroke::new(
                        1.0,
                        if is_sel {
                            rgb(EditorPalette::BRAND_CYAN)
                        } else {
                            Color32::from_rgb(0x33, 0x33, 0x38)
                        },
                    ),
                    StrokeKind::Inside,
                );
                let ts = format_mm_ss(clip.start_secs);
                let ts_r = Rect::from_min_size(rr.min, Vec2::new(48.0, rr.height()));
                let ts_resp = ui.interact(ts_r.intersect(inner), egui::Id::NULL.with(("ed_cap_row_ts", clip.id)), Sense::click());
                if ts_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if ts_resp.clicked() {
                    select_and_seek = Some((clip.id, clip.start_secs));
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rr.min.x + 8.0, rr.center().y.round()),
                    &ts,
                    10.5,
                    CtWeight::Regular,
                    if is_sel {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0x9A, 0x9A, 0xA4)
                    },
                    rbg,
                );
                if !clip.filler_word_indices.is_empty() {
                    ui.painter().circle_filled(
                        Pos2::new(rr.min.x + 43.0, rr.center().y),
                        2.5,
                        rgb(EditorPalette::BRAND_CYAN),
                    );
                }

                let edit_r = Rect::from_min_max(
                    Pos2::new(rr.min.x + 50.0, rr.min.y + 4.0),
                    Pos2::new(rr.max.x - 8.0, rr.max.y - 4.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
                    let resp = ui.add_enabled(
                        !locked,
                        egui::TextEdit::singleline(&mut clip.text)
                            .frame(egui::Frame::NONE)
                            .desired_width(edit_r.width()),
                    );
                    if resp.changed() {
                        let wc = clip.text.split_whitespace().count();
                        clip.filler_word_indices.retain(|&idx| idx < wc);
                        if clip.filler_word_indices.is_empty() {
                            clip.filler_words.clear();
                        }
                    }
                    if resp.gained_focus() {
                        select_and_seek = Some((clip.id, clip.start_secs));
                    }
                });
            }
        }
    });

    if let Some((cid, t)) = select_and_seek {
        state.select_single_caption_clip(cid);
        state.timeline_playhead_secs = t;
    }
}

/// CapCut 10.0 `FilterWordsView.qml` (`0x9d1ffac`): interactive word-chip transcript view where
/// identified filler/repeated words appear highlighted in cyan (`Alpha20CY2` + `#00C1CD`) with
/// horizontal strikethrough, any word can be clicked to mark/unmark, and the `36px` bottom bar
/// provides `Identify filler words` re-scan and one-click `Remove`.
#[allow(clippy::too_many_arguments)]
fn show_caption_filter_words_view(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let footer_h = 36.0;
    let list_outer = Rect::from_min_max(
        content_rect.min,
        Pos2::new(content_rect.max.x, (content_rect.max.y - footer_h).max(content_rect.min.y)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(content_rect.min.x, list_outer.max.y),
        content_rect.max,
    );
    let inner = list_outer.shrink2(Vec2::new(12.0, 8.0));

    // Pre-compute flow-wrapped word-chip rectangles for every clip so height & scrolling are exact.
    let card_pad_x = 8.0;
    let card_pad_top = 24.0; // header timestamp + optional `Filler` tag row
    let card_pad_bot = 8.0;
    let chip_h = 22.0;
    let chip_pad_x = 6.0;
    let chip_gap_x = 4.0;
    let chip_gap_y = 4.0;
    let card_gap = 6.0;
    let chips_avail_w = (inner.width() - card_pad_x * 2.0).max(60.0);

    #[derive(Clone)]
    struct ClipWordLayout {
        clip_id: u64,
        start_secs: f64,
        end_secs: f64,
        has_fillers: bool,
        card_h: f32,
        /// `(word_idx, word_text, rel_x, rel_y, width, is_marked, word_start_secs)`
        chips: Vec<(usize, String, f32, f32, f32, bool, f64)>,
    }

    #[derive(Clone)]
    struct CachedFilterWordsLayout {
        fingerprint: u64,
        total_h: f32,
        layouts: Vec<ClipWordLayout>,
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (chips_avail_w.round() as i32).hash(&mut hasher);
    state.caption_clips.len().hash(&mut hasher);
    for clip in &state.caption_clips {
        clip.id.hash(&mut hasher);
        clip.text.hash(&mut hasher);
        clip.filler_word_indices.hash(&mut hasher);
        clip.start_secs.to_bits().hash(&mut hasher);
        clip.end_secs.to_bits().hash(&mut hasher);
    }
    let layout_fingerprint = hasher.finish();

    let cache_id = egui::Id::NULL.with("ed_cap_filter_words_layout_cache");
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<std::sync::Arc<CachedFilterWordsLayout>>(cache_id))
        .filter(|c| c.fingerprint == layout_fingerprint);

    let chip_normal_bg = Color32::from_rgb(0x31, 0x31, 0x35);
    let chip_normal_fg = Color32::from_rgb(0xC2, 0xC2, 0xCA);

    let layout_arc = if let Some(hit) = cached {
        hit
    } else {
        let mut layouts: Vec<ClipWordLayout> = Vec::with_capacity(state.caption_clips.len());
        let mut total_h = 0.0_f32;
        let mut word_width_cache: HashMap<&str, f32> = HashMap::new();

        for clip in &state.caption_clips {
            let mut chips = Vec::new();
            let mut cx = 0.0_f32;
            let mut cy = 0.0_f32;
            let mut rows_used = 0usize;
            for (word_idx, word) in clip.text.split_whitespace().enumerate() {
                let tw = *word_width_cache.entry(word).or_insert_with(|| {
                    cleartype_text.measure_width(
                        ui,
                        word,
                        11.0,
                        CtWeight::Regular,
                        chip_normal_fg,
                        chip_normal_bg,
                    )
                });
                let cw = (tw + chip_pad_x * 2.0).min(chips_avail_w).max(18.0).round();
                if cx > 0.0 && cx + cw > chips_avail_w {
                    cx = 0.0;
                    cy += chip_h + chip_gap_y;
                }
                let is_marked = clip.filler_word_indices.contains(&word_idx);
                let word_start_secs = caption_word_time_span(clip, word_idx)
                    .map_or(clip.start_secs, |(ws, _)| ws);
                chips.push((word_idx, word.to_owned(), cx, cy, cw, is_marked, word_start_secs));
                cx += cw + chip_gap_x;
                rows_used = rows_used.max(1);
            }
            let body_h = if rows_used == 0 { chip_h } else { cy + chip_h };
            let card_h = card_pad_top + body_h + card_pad_bot;
            total_h += card_h + card_gap;
            layouts.push(ClipWordLayout {
                clip_id: clip.id,
                start_secs: clip.start_secs,
                end_secs: clip.end_secs,
                has_fillers: !clip.filler_word_indices.is_empty(),
                card_h,
                chips,
            });
        }
        let built = std::sync::Arc::new(CachedFilterWordsLayout {
            fingerprint: layout_fingerprint,
            total_h,
            layouts,
        });
        ui.ctx().data_mut(|d| d.insert_temp(cache_id, std::sync::Arc::clone(&built)));
        built
    };
    let total_h = layout_arc.total_h;
    let layouts = &layout_arc.layouts;

    let scroll_id = egui::Id::NULL.with("ed_cap_filter_scroll");
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
    let max_scroll = (total_h - inner.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| inner.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let mut select_and_seek: Option<(u64, f64, bool)> = None;
    let mut toggle_word: Option<(u64, usize, f64)> = None;
    let selected_id = state.selected_caption_clip_id;
    let playhead = state.timeline_playhead_secs;

    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        let mut y = (inner.min.y - scroll_y).round();
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        for item in layouts {
            let card_r = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), item.card_h));
            if card_r.max.y >= inner.min.y && card_r.min.y <= inner.max.y {
                let is_sel = selected_id == Some(item.clip_id);
                let is_at_playhead = playhead >= item.start_secs - 1e-3 && playhead < item.end_secs;
                let card_bg = if is_sel {
                    Color32::from_rgb(0x2B, 0x2B, 0x30)
                } else {
                    Color32::from_rgb(0x24, 0x24, 0x28)
                };
                ui.painter().rect(
                    card_r,
                    CornerRadius::same(5),
                    card_bg,
                    Stroke::new(1.0, if is_sel { cyan } else { Color32::from_rgb(0x30, 0x30, 0x36) }),
                    StrokeKind::Inside,
                );

                // Timestamp + optional cyan `Filler` tag pill (`FilterWordsView.qml:88-165`).
                let ts = format_mm_ss(item.start_secs);
                let ts_r = Rect::from_min_size(Pos2::new(card_r.min.x + card_pad_x, card_r.min.y + 4.0), Vec2::new(42.0, 16.0));
                let ts_hit = ts_r.intersect(inner);
                if ts_hit.is_positive() {
                    let ts_resp = ui.interact(ts_hit, egui::Id::NULL.with(("ed_cap_fw_ts", item.clip_id)), Sense::click());
                    if ts_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if ts_resp.double_clicked() {
                        select_and_seek = Some((item.clip_id, item.start_secs, true));
                    } else if ts_resp.clicked() {
                        select_and_seek = Some((item.clip_id, item.start_secs, false));
                    }
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(ts_r.min.x, ts_r.center().y.round()),
                    &ts,
                    10.5,
                    CtWeight::Regular,
                    if is_sel || is_at_playhead { cyan } else { Color32::from_rgb(0x8E, 0x8E, 0x96) },
                    card_bg,
                );
                if item.has_fillers {
                    let tag_r = Rect::from_min_size(
                        Pos2::new((ts_r.max.x + 2.0).round(), (card_r.min.y + 4.0).round()),
                        Vec2::new(36.0, 16.0),
                    );
                    let tag_bg = Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 51);
                    ui.painter().rect_filled(tag_r, CornerRadius::same(2), tag_bg);
                    cleartype_text.paint_center_w(
                        ui,
                        tag_r.center().round(),
                        "Filler",
                        9.5,
                        CtWeight::SemiBold,
                        cyan,
                        Color32::from_rgb(0x1C, 0x3A, 0x3E),
                    );
                }

                // Flow-wrapped interactive word chips (`height: 22`, `radius: 2`).
                let chips_origin = Pos2::new(card_r.min.x + card_pad_x, card_r.min.y + card_pad_top);
                for (w_idx, word, rx, ry, cw, is_marked, word_start_secs) in &item.chips {
                    let cr = Rect::from_min_size(
                        Pos2::new((chips_origin.x + *rx).round(), (chips_origin.y + *ry).round()),
                        Vec2::new(*cw, chip_h),
                    );
                    let chit = cr.intersect(inner);
                    let hov = if chit.is_positive() {
                        let resp = ui.interact(
                            chit,
                            egui::Id::NULL.with(("ed_cap_fw_chip", item.clip_id, *w_idx)),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            toggle_word = Some((item.clip_id, *w_idx, *word_start_secs));
                        }
                        resp.hovered()
                    } else {
                        false
                    };
                    let (c_bg, c_text_bg, c_fg) = if *is_marked {
                        (
                            Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, if hov { 72 } else { 51 }),
                            Color32::from_rgb(0x1C, 0x3D, 0x42),
                            cyan,
                        )
                    } else if hov {
                        (
                            Color32::from_rgb(0x3D, 0x3D, 0x44),
                            Color32::from_rgb(0x3D, 0x3D, 0x44),
                            Color32::WHITE,
                        )
                    } else {
                        (chip_normal_bg, chip_normal_bg, chip_normal_fg)
                    };
                    ui.painter().rect_filled(cr, CornerRadius::same(2), c_bg);
                    cleartype_text.paint_center_w(
                        ui,
                        cr.center().round(),
                        word,
                        11.0,
                        CtWeight::Regular,
                        c_fg,
                        c_text_bg,
                    );
                    // CapCut `FilterWordsView.qml:179`: `<del>word</del>` horizontal strikethrough.
                    if *is_marked {
                        let sy = (cr.center().y + 0.5).round();
                        ui.painter().line_segment(
                            [Pos2::new(cr.min.x + chip_pad_x - 1.0, sy), Pos2::new(cr.max.x - chip_pad_x + 1.0, sy)],
                            Stroke::new(1.1, cyan),
                        );
                    }
                }
            }
            y += item.card_h + card_gap;
        }
    });

    if let Some((cid, t, start_play)) = select_and_seek {
        state.select_single_caption_clip(cid);
        state.timeline_playhead_secs = t;
        if start_play {
            state.is_playing = true;
        }
    }
    if let Some((cid, w_idx, t)) = toggle_word {
        state.toggle_caption_filler_word(cid, w_idx);
        state.select_single_caption_clip(cid);
        state.timeline_playhead_secs = t;
    }

    // Fixed `36px` `#303030` bottom bar (`FilterWordsView.qml:301-405`: `Identify filler words` + `Remove`,
    // `leftBottomRadius: 8, rightBottomRadius: 8`).
    let footer_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    ui.painter().rect_filled(
        footer_rect,
        super::panel_footer_corner_radius(true, true),
        footer_bg,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(footer_rect.min, Vec2::new(footer_rect.width(), 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x3C, 0x3C, 0x42),
    );

    let marked_count = state.total_marked_filler_words();
    let btn_h = 24.0;
    let btn_y = (footer_rect.center().y - btn_h * 0.5).round();
    let remove_w = 72.0;
    let remove_r = Rect::from_min_size(
        Pos2::new((footer_rect.max.x - 12.0 - remove_w).round(), btn_y),
        Vec2::new(remove_w, btn_h),
    );
    let identify_r = Rect::from_min_max(
        Pos2::new((footer_rect.min.x + 12.0).round(), btn_y),
        Pos2::new((remove_r.min.x - 8.0).max(footer_rect.min.x + 100.0), btn_y + btn_h),
    );

    // Left button: `◆ Identify filler words` (`pc_caption_menu_auto_mark_redundant`).
    let id_resp = ui.interact(identify_r, egui::Id::NULL.with("ed_cap_fw_auto_detect"), Sense::click());
    let id_bg = if id_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x49, 0x49, 0x50)
    } else {
        Color32::from_rgb(0x3D, 0x3D, 0x43)
    };
    ui.painter().rect_filled(identify_r, CornerRadius::same(4), id_bg);
    let id_lbl = "Identify filler words";
    let id_tw = cleartype_text.measure_width(ui, id_lbl, 11.0, CtWeight::Medium, Color32::WHITE, id_bg);
    let id_row_w = 11.0 + 4.0 + id_tw;
    let id_start_x = (identify_r.center().x - id_row_w * 0.5).max(identify_r.min.x + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(id_start_x, (identify_r.center().y - 5.5).round()), Vec2::splat(11.0)),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((id_start_x + 15.0).round(), identify_r.center().y.round()),
        id_lbl,
        11.0,
        CtWeight::Medium,
        Color32::WHITE,
        id_bg,
    );
    if id_resp.clicked() {
        if state.caption_track_locked {
            ui_state.show_toast("Caption track is locked", now);
        } else {
            let found = scan_captions_for_filler_words(&mut state.caption_clips);
            let msg = match found {
                0 => "No filler words identified".to_owned(),
                1 => "1 filler word identified".to_owned(),
                n => format!("{n} filler words identified"),
            };
            ui_state.show_timeline_toast(msg, now);
        }
    }

    // Right button: primary cyan `Remove` (`pc_caption_menu_delete`, enabled when `selectedWordsCount > 0`).
    let can_remove = marked_count > 0 && !state.caption_track_locked;
    let rm_resp = ui.interact(
        remove_r,
        egui::Id::NULL.with("ed_cap_fw_remove"),
        if can_remove { Sense::click() } else { Sense::hover() },
    );
    let (rm_bg, rm_fg) = if !can_remove {
        (Color32::from_rgb(0x3B, 0x3B, 0x40), Color32::from_rgb(0x74, 0x74, 0x7C))
    } else if rm_resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0x00, 0x8C, 0x96), Color32::WHITE)
    } else if rm_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        (rgb(EditorPalette::BRAND_CYAN_HOVER), Color32::WHITE)
    } else {
        (rgb(EditorPalette::BRAND_CYAN), Color32::WHITE)
    };
    ui.painter().rect_filled(remove_r, CornerRadius::same(4), rm_bg);
    cleartype_text.paint_center_w(
        ui,
        remove_r.center().round(),
        "Remove",
        11.0,
        CtWeight::SemiBold,
        rm_fg,
        rm_bg,
    );
    if can_remove && rm_resp.clicked() {
        let removed = state.remove_marked_caption_filler_words();
        if removed > 0 {
            let msg = if removed == 1 {
                "1 filler word removed".to_owned()
            } else {
                format!("{removed} filler words removed")
            };
            ui_state.show_timeline_toast(msg, now);
        }
    }
    let _ = panel_bg;
}

/// `Text` tab matching CapCut 10.0 Text Inspector (`Basic | Bubble | Effects`) and Caption
/// Inspector (`Basic | Templates | Bubble | Effects`).
#[allow(clippy::too_many_arguments)]
fn show_caption_text_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
    is_text: bool,
) {
    let footer_h = EditorLayoutMetrics::DETAILS_FOOTER_HEIGHT;
    let main_rect = Rect::from_min_max(
        body_rect.min,
        Pos2::new(body_rect.max.x, (body_rect.max.y - footer_h).max(body_rect.min.y)),
    );
    let footer_rect = Rect::from_min_max(Pos2::new(body_rect.min.x, main_rect.max.y), body_rect.max);

    let pad_x = 12.0;
    let left_x = (main_rect.min.x + pad_x).round();
    let right_x = (main_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(160.0);

    // Sub-tab segmented pill bar (`Basic | Bubble | Effects` for Text; `Basic | Templates | Bubble | Effects` for Captions).
    let subtabs: &[&str] = if is_text {
        &TEXT_CLIP_SUBTABS
    } else {
        &CAPTION_TEXT_SUBTABS
    };
    let active_sub = if is_text {
        state.text_inspector_subtab.min(subtabs.len() - 1)
    } else {
        state.caption_text_subtab.min(subtabs.len() - 1)
    };
    let sub_bar = Rect::from_min_size(Pos2::new(left_x, (main_rect.min.y + 12.0).round()), Vec2::new(inner_w, 24.0));
    let sub_bar_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
    ui.painter().rect_filled(sub_bar, CornerRadius::same(4), sub_bar_bg);
    let seg_w = sub_bar.width() / (subtabs.len() as f32);
    for (idx, &lbl) in subtabs.iter().enumerate() {
        let seg_x0 = (sub_bar.min.x + idx as f32 * seg_w).round();
        let seg_x1 = if idx + 1 == subtabs.len() {
            sub_bar.max.x
        } else {
            (sub_bar.min.x + (idx + 1) as f32 * seg_w).round()
        };
        let sr = Rect::from_min_max(
            Pos2::new(seg_x0, sub_bar.min.y),
            Pos2::new(seg_x1, sub_bar.max.y),
        );
        let resp = ui.interact(sr, egui::Id::NULL.with(("ed_cap_txt_sub", is_text, idx)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            if is_text {
                state.text_inspector_subtab = idx;
            } else {
                state.caption_text_subtab = idx;
            }
        }
        let active = active_sub == idx;
        let bg = if active {
            let c = Color32::from_rgb(0x3B, 0x3B, 0x3B);
            ui.painter().rect_filled(sr, CornerRadius::same(4), c);
            c
        } else {
            sub_bar_bg
        };
        let fg = if active || resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xB8, 0xB8, 0xC2)
        };
        cleartype_text.paint_center_w(ui, sr.center().round(), lbl, 11.5, CtWeight::Medium, fg, bg);
    }

    let mut font_combo_rect = Rect::NOTHING;

    if active_sub == 0 {
        let content_top = (sub_bar.max.y + 12.0).round();
        let lbl_fg = Color32::from_rgb(0xCC, 0xCC, 0xD4);
        let ctrl_fill = Color32::from_rgb(0x3B, 0x3B, 0x3B);
        let ctrl_hover = Color32::from_rgb(0x48, 0x48, 0x4C);
        let box_dark_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
        let scroll_rect = if is_text {
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, content_top), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            // Pinned (`sticky`) CapCut `Text > Basic` multiline `TextArea` (`item_a15dca8.qml`):
            // `64px` default height for short text, auto-grows cleanly up to CapCut's exact `96px`
            // height for long pasted paragraphs (`WrapAnywhere` character wrap + internal `6px`
            // `#838383` rounded scrollbar with smooth drag, wheel scroll, and scroll-to-cursor).
            let cur_clip_id = state.selected_text_clip().map(|c| c.id).unwrap_or(0);
            let mut text_draft = state
                .selected_text_clip()
                .map(|c| c.text.clone())
                .unwrap_or_default();
            let te_font_id = egui::FontId::new(12.0, egui::FontFamily::Proportional);
            let te_text_color = Color32::from_rgb(0xE5, 0xE5, 0xEC);
            let te_wrap_w = (inner_w - 22.0).max(40.0);
            let pre_measured_h = {
                let mut job = egui::text::LayoutJob::default();
                job.wrap = egui::text::TextWrapping {
                    max_width: te_wrap_w,
                    break_anywhere: true,
                    ..Default::default()
                };
                job.append(
                    &text_draft,
                    0.0,
                    egui::TextFormat {
                        font_id: te_font_id.clone(),
                        color: te_text_color,
                        ..Default::default()
                    },
                );
                ui.fonts_mut(|f| f.layout_job(job)).size().y
            };
            let sticky_box_h = (pre_measured_h + 12.0).clamp(64.0, 96.0).round();
            let sticky_box_r = Rect::from_min_size(
                Pos2::new(left_x, (content_top + 1.0 + 9.0).round()),
                Vec2::new(inner_w, sticky_box_h),
            );
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::NULL.with("ed_text_basic_sticky_rect"), sticky_box_r);
            });
            ui.painter().rect_filled(sticky_box_r, CornerRadius::same(4), box_dark_bg);
            let edit_inner = Rect::from_min_max(
                Pos2::new(sticky_box_r.min.x + 8.0, sticky_box_r.min.y + 6.0),
                Pos2::new((sticky_box_r.max.x - 12.0).max(sticky_box_r.min.x + 32.0), sticky_box_r.max.y - 6.0),
            );
            let te_id = egui::Id::NULL.with(("ed_text_basic_edit", cur_clip_id));
            let te_scroll_id = egui::Id::NULL.with(("ed_text_basic_edit_scroll", cur_clip_id));
            let te_sb_override_id = egui::Id::NULL.with(("ed_text_basic_sb_override", cur_clip_id));
            let sb_override_y = ui.ctx().data_mut(|d| {
                let v = d.get_temp::<f32>(te_sb_override_id);
                if v.is_some() {
                    d.remove::<f32>(te_sb_override_id);
                }
                v
            });
            let mut te_changed = false;
            let mut te_scroll_metrics: Option<(f32, f32, f32)> = None;
            ui.scope_builder(egui::UiBuilder::new().max_rect(edit_inner), |ui| {
                ui.set_clip_rect(edit_inner);
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap = egui::text::TextWrapping {
                        max_width: wrap_width.max(24.0),
                        break_anywhere: true,
                        ..Default::default()
                    };
                    job.append(
                        buf.as_str(),
                        0.0,
                        egui::TextFormat {
                            font_id: te_font_id.clone(),
                            color: te_text_color,
                            ..Default::default()
                        },
                    );
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let mut sa = egui::ScrollArea::vertical()
                    .id_salt(te_scroll_id)
                    .max_height(edit_inner.height())
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(off_y) = sb_override_y {
                    sa = sa.vertical_scroll_offset(off_y);
                }
                let sa_out = sa.show(ui, |ui| {
                    let te_resp = ui.add(
                        egui::TextEdit::multiline(&mut text_draft)
                            .id(te_id)
                            .frame(egui::Frame::NONE)
                            .font(te_font_id.clone())
                            .text_color(te_text_color)
                            .desired_width(edit_inner.width())
                            .desired_rows(3)
                            .layouter(&mut layouter),
                    );
                    te_changed = te_resp.changed();
                });
                te_scroll_metrics = Some((
                    sa_out.state.clamped_offset().y,
                    sa_out.content_size.y,
                    sa_out.inner_rect.height(),
                ));
            });
            if let Some((mut cur_scroll_y, te_content_h, te_view_h)) = te_scroll_metrics {
                let te_max_scroll = (te_content_h - te_view_h).max(0.0);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with("ed_text_basic_max_scroll"), te_max_scroll);
                });
                if te_max_scroll > 0.5 {
                    let sb_w = ::timeline::FONT_PICKER_SCROLLBAR_WIDTH;
                    let sb_track = Rect::from_min_max(
                        Pos2::new(sticky_box_r.max.x - 10.0, sticky_box_r.min.y + 4.0),
                        Pos2::new(sticky_box_r.max.x - 2.0, sticky_box_r.max.y - 4.0),
                    );
                    let sb_resp = ui.interact(
                        sb_track,
                        egui::Id::NULL.with(("ed_text_basic_sb", cur_clip_id)),
                        Sense::click_and_drag(),
                    );
                    let sb_drag_id = egui::Id::NULL.with(("ed_text_basic_sb_drag", cur_clip_id));
                    let sb_grab_id = egui::Id::NULL.with(("ed_text_basic_sb_grab", cur_clip_id));
                    let mut sb_dragging = ui.ctx().data(|d| d.get_temp::<bool>(sb_drag_id)).unwrap_or(false);
                    let (cur_off, thumb_h) = ::timeline::compute_font_scrollbar_thumb(
                        te_view_h,
                        te_content_h,
                        sb_track.height(),
                        cur_scroll_y,
                    );
                    let primary_down = ui.input(|i| i.pointer.primary_down());
                    let ptr_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
                    if !sb_dragging && (sb_resp.drag_started() || (sb_resp.is_pointer_button_down_on() && primary_down)) {
                        sb_dragging = true;
                        let grab = ptr_pos.map_or(thumb_h * 0.5, |p| {
                            let t0 = sb_track.min.y + cur_off;
                            if p.y >= t0 - 4.0 && p.y <= t0 + thumb_h + 4.0 {
                                (p.y - t0).clamp(0.0, thumb_h)
                            } else {
                                thumb_h * 0.5
                            }
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(sb_grab_id, grab));
                    }
                    if !primary_down {
                        sb_dragging = false;
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(sb_drag_id, sb_dragging));
                    if sb_dragging || sb_resp.dragged() || sb_resp.clicked() {
                        if let Some(p) = ptr_pos {
                            let grab = ui.ctx().data(|d| d.get_temp::<f32>(sb_grab_id)).unwrap_or(thumb_h * 0.5);
                            let usable = (sb_track.height() - thumb_h).max(1.0);
                            let frac = ((p.y - grab - sb_track.min.y) / usable).clamp(0.0, 1.0);
                            cur_scroll_y = (frac * te_max_scroll).clamp(0.0, te_max_scroll);
                            ui.ctx().data_mut(|d| d.insert_temp(te_sb_override_id, cur_scroll_y));
                            ui.ctx().request_repaint();
                        }
                    }
                    if sb_resp.hovered() || sb_dragging {
                        ui.ctx().set_cursor_icon(CursorIcon::Default);
                    }
                    let (new_off, new_h) = ::timeline::compute_font_scrollbar_thumb(
                        te_view_h,
                        te_content_h,
                        sb_track.height(),
                        cur_scroll_y,
                    );
                    let pill = Rect::from_min_size(
                        Pos2::new(sticky_box_r.max.x - sb_w - 2.0, (sb_track.min.y + new_off).round()),
                        Vec2::new(sb_w, new_h.round()),
                    );
                    ui.painter().rect_filled(
                        pill,
                        CornerRadius::same(3),
                        if sb_dragging {
                            Color32::from_rgb(0x6E, 0x6E, 0x73)
                        } else {
                            Color32::from_rgb(0x83, 0x83, 0x83)
                        },
                    );
                }
            }
            if te_changed
                && let Some(clip) = state.selected_text_clip_mut()
            {
                clip.text = text_draft;
            }
            Rect::from_min_max(Pos2::new(main_rect.min.x, sticky_box_r.max.y + 8.0), main_rect.max)
        } else {
            Rect::from_min_max(Pos2::new(main_rect.min.x, content_top), main_rect.max)
        };

        let scroll_id = egui::Id::NULL.with(("ed_cap_basic_scroll", is_text));
        let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
        let pointer_in_scroll = ui.input(|i| {
            i.pointer
                .interact_pos()
                .or_else(|| i.pointer.latest_pos())
                .is_some_and(|p| scroll_rect.contains(p))
        });

        let mut cur_style = if is_text {
            state
                .selected_text_clip()
                .map(|c| {
                    let mut st = c.effective_style(&state.caption_style).clone();
                    st.pos_offset_norm = c.effective_pos_offset(&state.caption_style);
                    st.scale = c.effective_scale(&state.caption_style);
                    st.rotation_deg = c.effective_rotation_deg(&state.caption_style);
                    st
                })
                .unwrap_or_else(::timeline::CaptionClip::default_text_style)
        } else {
            state.caption_style.clone()
        };
        let active_clip_timing: Option<(f64, f64)> = if is_text {
            state.selected_text_clip().map(|c| (c.start_secs, c.end_secs))
        } else {
            state
                .selected_caption_clip_id
                .and_then(|id| state.caption_clips.iter().find(|c| c.id == id))
                .map(|c| (c.start_secs, c.end_secs))
        };
        let kf_local_secs: f64 = active_clip_timing
            .map(|(st, en)| (state.timeline_playhead_secs - st).clamp(0.0, (en - st).max(0.0)))
            .unwrap_or(0.0);
        let mut seek_playhead_to: Option<f64> = None;
        let font_sz_bounds = ::timeline::font_size_control_bounds(is_text);
        let mut style_changed = false;
        let mut transform_changed = false;
        let mut font_size_drag_active = false;
        let mut font_size_instant_commit = false;
        let mut font_size_pause_playback = false;
        let mut content_height = 0.0_f32;
        let mut color_anchors = [Rect::NOTHING; 5];

        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            ui.set_clip_rect(scroll_rect);
            let mut y = (scroll_rect.min.y - scroll_y).round();

            if is_text {
                // `sticky_box_r.max.y + 8.0 + 20.0 == sticky_box_r.min.y + 64.0 + 28.0`, keeping exact
                // `scroll_y == 0` alignment below the pinned `Default text` box.
                y += 20.0;
            } else {
                // 1. `[✓] Apply to all` checkbox (`frame_032.png`).
                let chk_r = Rect::from_min_size(Pos2::new(left_x, (y + 2.0).round()), Vec2::splat(13.0));
                let chk_hit = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(96.0, 18.0));
                let chk_resp = ui.interact(chk_hit, egui::Id::NULL.with("ed_cap_apply_all"), Sense::click());
                if chk_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if chk_resp.clicked() {
                    cur_style.apply_to_all = !cur_style.apply_to_all;
                    style_changed = true;
                }
                if cur_style.apply_to_all {
                    ui.painter().rect_filled(chk_r, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
                    let c = chk_r.center();
                    ui.painter().line_segment([Pos2::new(c.x - 3.0, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.6)], Stroke::new(1.5, Color32::WHITE));
                    ui.painter().line_segment([Pos2::new(c.x - 0.6, c.y + 2.6), Pos2::new(c.x + 3.4, c.y - 2.0)], Stroke::new(1.5, Color32::WHITE));
                } else {
                    ui.painter().rect_filled(chk_r, CornerRadius::same(3), Color32::from_rgb(0x42, 0x42, 0x47));
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(chk_r.max.x + 7.0, chk_r.center().y.round()),
                    "Apply to all",
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xDC, 0xDC, 0xE2),
                    panel_bg,
                );
                y += 26.0;

                // Horizontal subtle separator hairline.
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 1.0)),
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x37, 0x37, 0x37),
                );
                y += 14.0;
            }

            // 2. `Font` row (`System` `#3B3B3B` pill + `16×22` `#3B3B3B` up/down stepper).
            let ctrl_x = (left_x + 104.0).round();
            let step_w = 16.0;
            let step_gap = 3.0;
            let row_h = 22.0;
            let cy = (y + row_h * 0.5).round();
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, cy), "Font", 11.5, CtWeight::Regular, lbl_fg, panel_bg);

            let f_box = Rect::from_min_size(
                Pos2::new(ctrl_x, y),
                Vec2::new((right_x - ctrl_x - step_w - step_gap).max(80.0), row_h),
            );
            font_combo_rect = f_box;
            let f_resp = ui.interact(f_box, egui::Id::NULL.with("ed_cap_font_combo"), Sense::click());
            let f_bg = if f_resp.hovered() || ui_state.font_picker.open {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ctrl_hover
            } else {
                ctrl_fill
            };
            ui.painter().rect_filled(f_box, CornerRadius::same(4), f_bg);
            cleartype_text.paint_center_w(
                ui,
                f_box.center().round(),
                &cur_style.font_family,
                11.5,
                CtWeight::Regular,
                Color32::from_rgb(0xE6, 0xE6, 0xEC),
                f_bg,
            );
            if f_resp.clicked() {
                ui_state.font_picker.open = !ui_state.font_picker.open;
                if ui_state.font_picker.open {
                    ui_state.font_picker.ensure_loaded();
                }
            }

            let f_step = Rect::from_min_size(Pos2::new(right_x - step_w, y), Vec2::new(step_w, row_h));
            if let Some(dir) = paint_up_down_stepper(ui, f_step, "ed_cap_font_step", ctrl_fill, ctrl_hover, editor_icons) {
                let next_font = ui_state.font_picker.step_font(&cur_style.font_family, dir);
                ui_state.font_picker.select_font(&next_font);
                super::font_catalog::ensure_caption_font_loaded(ui.ctx(), &next_font, cur_style.bold);
                cur_style.font_family = next_font;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            y += row_h + 16.0;

            // 3. `Font size` row (`VECreator.dll` `VESpinBoxSlider` + `VESlider.qml`:
            //    double-click label resets to `15`/`10`, `2px` track, `8×12` vertical white capsule
            //    thumb over `5..=300`, separate numeric/stepper edit limit `5..=9999`, single Undo).
            let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 2.0), Vec2::new(72.0, 14.0));
            let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with(("ed_cap_fontsize_lbl", is_text)), Sense::click());
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (y + 5.0).round()), "Font size", 11.5, CtWeight::Regular, lbl_fg, panel_bg);
            if lbl_resp.double_clicked() || lbl_resp.triple_clicked() {
                if (cur_style.font_size - font_sz_bounds.default_value).abs() > 1e-4 {
                    cur_style.font_size = font_sz_bounds.default_value;
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
            }
            y += 13.0;
            let num_w = 54.0;
            let slider_r = Rect::from_min_size(
                Pos2::new(left_x, y),
                Vec2::new((right_x - left_x - num_w - step_w - step_gap - 18.0).max(60.0), row_h),
            );
            let sl_resp = ui.interact(
                slider_r,
                egui::Id::NULL.with(("ed_cap_fontsize_sl", is_text)),
                Sense::click_and_drag(),
            );
            if sl_resp.hovered() || sl_resp.dragged() || sl_resp.is_pointer_button_down_on() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let thumb_w = ::timeline::VE_SLIDER_THUMB_WIDTH;
            let thumb_h = ::timeline::VE_SLIDER_THUMB_HEIGHT;
            let half_thumb_w = thumb_w * 0.5;
            let track_left = slider_r.min.x + half_thumb_w;
            let track_span = (slider_r.width() - thumb_w).max(1.0);
            let dragging_now = sl_resp.drag_started()
                || sl_resp.dragged()
                || sl_resp.is_pointer_button_down_on();
            if dragging_now {
                font_size_drag_active = true;
            }
            if dragging_now || sl_resp.clicked() {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                    let t = ((pos.x - track_left) / track_span).clamp(0.0, 1.0);
                    let next_sz = ::timeline::slider_norm_to_font_size(t, is_text);
                    if (next_sz - cur_style.font_size).abs() > 1e-4 {
                        cur_style.font_size = next_sz;
                        style_changed = true;
                        if sl_resp.clicked() && !dragging_now {
                            font_size_instant_commit = true;
                        }
                    }
                    font_size_pause_playback = true;
                }
            }
            let sl_cy = slider_r.center().y.round();
            let t_norm = ::timeline::font_size_to_slider_norm(cur_style.font_size, is_text);
            let thumb_x = (track_left + t_norm * track_span).round();
            let track_h = ::timeline::VE_SLIDER_TRACK_HEIGHT;
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(slider_r.min.x, sl_cy - track_h * 0.5),
                    Vec2::new(slider_r.width(), track_h),
                ),
                CornerRadius::same(1),
                Color32::from_rgb(0x40, 0x40, 0x40),
            );
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(slider_r.min.x, sl_cy - track_h * 0.5),
                    Vec2::new((thumb_x - slider_r.min.x).max(0.0), track_h),
                ),
                CornerRadius::same(1),
                Color32::WHITE,
            );
            // CapCut `VESlider.qml` (`slider.svg`, `8×12` shield thumb: flat-topped `r=2`, rounded semicircle bottom `r=4`).
            let uv_thumb = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(
                editor_icons.player_scale_slider.id(),
                Rect::from_center_size(Pos2::new(thumb_x, sl_cy), Vec2::new(thumb_w, thumb_h)),
                uv_thumb,
                Color32::WHITE,
            );

            let num_r = Rect::from_min_size(Pos2::new(right_x - step_w - step_gap - num_w, y), Vec2::new(num_w, row_h));
            ui.painter().rect_filled(num_r, CornerRadius::same(4), box_dark_bg);
            let sz_edit_id = egui::Id::NULL.with(("ed_cap_sz_num", is_text));
            let sz_active_id = egui::Id::NULL.with(("ed_cap_sz_active", is_text));
            let num_widget_id = egui::Id::NULL.with(("ed_cap_sz_input", is_text));
            let mut editing_sz = ui.ctx().data(|d| d.get_temp::<bool>(sz_active_id)).unwrap_or(false);
            if editing_sz {
                let mut sz_buf = ui
                    .ctx()
                    .data(|d| d.get_temp::<String>(sz_edit_id))
                    .unwrap_or_else(|| format!("{}", cur_style.font_size.round() as i32));
                let num_inner = num_r.shrink2(Vec2::new(4.0, 3.0));
                let num_resp = ui.put(
                    num_inner,
                    egui::TextEdit::singleline(&mut sz_buf)
                        .id(num_widget_id)
                        .frame(egui::Frame::NONE)
                        .align(egui::Align2::CENTER_CENTER)
                        .font(egui::FontId::new(11.5, egui::FontFamily::Proportional))
                        .text_color(Color32::WHITE)
                        .desired_width(num_inner.width()),
                );
                let commit_sz = ui.input(|i| i.key_pressed(egui::Key::Enter)) || num_resp.lost_focus();
                let cancel_sz = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if cancel_sz {
                    editing_sz = false;
                } else if commit_sz {
                    if let Ok(parsed) = sz_buf.trim().parse::<f32>() {
                        let next_sz = ::timeline::clamp_font_size_edit(parsed, is_text);
                        if (next_sz - cur_style.font_size).abs() > 1e-4 {
                            cur_style.font_size = next_sz;
                            style_changed = true;
                            font_size_instant_commit = true;
                            font_size_pause_playback = true;
                        }
                    }
                    editing_sz = false;
                }
                ui.ctx().data_mut(|d| {
                    d.insert_temp(sz_edit_id, sz_buf);
                    d.insert_temp(sz_active_id, editing_sz);
                });
            } else {
                let num_click = ui.interact(num_r, egui::Id::NULL.with(("ed_cap_sz_hit", is_text)), Sense::click());
                if num_click.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Text);
                }
                let size_str = format!("{}", cur_style.font_size.round() as i32);
                cleartype_text.paint_center_w(
                    ui,
                    num_r.center().round(),
                    &size_str,
                    11.5,
                    CtWeight::Regular,
                    Color32::WHITE,
                    box_dark_bg,
                );
                if num_click.clicked() {
                    let len = size_str.chars().count();
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(sz_edit_id, size_str);
                        d.insert_temp(sz_active_id, true);
                    });
                    let mut ts = egui::TextEdit::load_state(ui.ctx(), num_widget_id).unwrap_or_default();
                    ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(len),
                    )));
                    ts.store(ui.ctx(), num_widget_id);
                    ui.ctx().memory_mut(|m| m.request_focus(num_widget_id));
                }
            }

            let sz_step = Rect::from_min_size(Pos2::new(right_x - step_w, y), Vec2::new(step_w, row_h));
            if let Some(dir) = paint_up_down_stepper(ui, sz_step, "ed_cap_sz_step", ctrl_fill, ctrl_hover, editor_icons) {
                let next_sz = ::timeline::clamp_font_size_edit(cur_style.font_size + dir as f32, is_text);
                if (next_sz - cur_style.font_size).abs() > 1e-4 {
                    cur_style.font_size = next_sz;
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
            }
            y += row_h + 16.0;

            // 4. `Pattern` row (`item_9d18cfa.qml:486-629`: 3 × `26×22` `boldHov.svg` / `undersHov.svg`
            //    / `ltalicHov.svg`, `spacing: 12`, inactive `Black5` `#3B3B3B`, active `Black0` `#141414`).
            let uv_full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            let active_dark_pill = Color32::from_rgb(0x14, 0x14, 0x14);
            let active_dark_hover = Color32::from_rgb(0x1F, 0x1F, 0x22);
            let pat_cy = (y + row_h * 0.5).round();
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, pat_cy), "Pattern", 11.5, CtWeight::Regular, lbl_fg, panel_bg);
            let pat_items: [(egui::TextureId, &str, bool, usize); 3] = [
                (editor_icons.text_pat_bold.id(), "Bold", cur_style.bold, 0),
                (editor_icons.text_pat_underline.id(), "Underline", cur_style.underline, 1),
                (editor_icons.text_pat_italic.id(), "Italic", cur_style.italic, 2),
            ];
            for (i, (tex_id, tip, is_on, code)) in pat_items.into_iter().enumerate() {
                let br = Rect::from_min_size(Pos2::new(ctrl_x + (i as f32) * 38.0, y), Vec2::new(26.0, row_h));
                let resp = ui.interact(br, egui::Id::NULL.with(("ed_cap_pat", code)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let bg = if is_on {
                    if resp.hovered() { active_dark_hover } else { active_dark_pill }
                } else if resp.hovered() {
                    ctrl_hover
                } else {
                    ctrl_fill
                };
                ui.painter().rect_filled(br, CornerRadius::same(4), bg);
                ui.painter().image(tex_id, br, uv_full, Color32::WHITE);
                let _ = resp.clone().on_hover_text(tip);
                if resp.clicked() {
                    match code {
                        0 => cur_style.bold = !cur_style.bold,
                        1 => cur_style.underline = !cur_style.underline,
                        _ => cur_style.italic = !cur_style.italic,
                    }
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
            }
            y += row_h + 16.0;

            // 5. `Case` row (`item_9d18cfa.qml:632-759`: unified `#3B3B3B` `108×22` container,
            //    `upper_TT.svg` / `lower_tt.svg` / `up_and_down_Tt.svg` `26×22` at `3, 41, 79`).
            let case_cy = (y + row_h * 0.5).round();
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, case_cy), "Case", 11.5, CtWeight::Regular, lbl_fg, panel_bg);
            let case_bar = Rect::from_min_size(Pos2::new(ctrl_x, y), Vec2::new(108.0, row_h));
            ui.painter().rect_filled(case_bar, CornerRadius::same(4), ctrl_fill);
            let case_modes: [(egui::TextureId, &str, f32, CaptionCaseMode); 3] = [
                (editor_icons.text_case_upper.id(), "All uppercase", 3.0, CaptionCaseMode::Upper),
                (editor_icons.text_case_lower.id(), "All lowercase", 41.0, CaptionCaseMode::Lower),
                (editor_icons.text_case_title.id(), "Capitalize first letter", 79.0, CaptionCaseMode::Title),
            ];
            for (i, (tex_id, tip, off_x, mode)) in case_modes.into_iter().enumerate() {
                let cr = Rect::from_min_size(Pos2::new(case_bar.min.x + off_x, y), Vec2::new(26.0, row_h));
                let resp = ui.interact(cr, egui::Id::NULL.with(("ed_cap_case", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = cur_style.case_mode == mode;
                if active {
                    ui.painter().rect_filled(
                        cr.shrink2(Vec2::new(0.0, 1.0)),
                        CornerRadius::same(3),
                        if resp.hovered() { active_dark_hover } else { active_dark_pill },
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        cr.shrink2(Vec2::new(0.0, 1.0)),
                        CornerRadius::same(3),
                        ctrl_hover,
                    );
                }
                ui.painter().image(tex_id, cr, uv_full, Color32::WHITE);
                let _ = resp.clone().on_hover_text(tip);
                if resp.clicked() {
                    cur_style.case_mode = if active { CaptionCaseMode::Original } else { mode };
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
            }
            y += row_h + 16.0;

            // 6. `Color` row (`VEColorComboBox` `84×22` borderless `64×18` swatch + `downPull.svg` + live
            //    `VEKeyFrame` `< ◇ >` `KFTypeTextColor` navigation & toggle).
            let live_text_color = ::timeline::evaluate_text_color_at(&cur_style, kf_local_secs);
            let (col_anchor, col_lbl_dbl) = paint_color_swatch_row_slot(
                ui,
                left_x,
                ctrl_x,
                y,
                "ed_cap_text_color",
                "Color",
                1,
                live_text_color,
                scroll_rect,
                cleartype_text,
                lbl_fg,
                panel_bg,
                ctrl_fill,
                ctrl_hover,
                editor_icons,
            );
            color_anchors[0] = col_anchor;
            if col_lbl_dbl {
                let def = ::timeline::TEXT_COLOR_DEFAULT_RGBA;
                if cur_style.color_rgba != def || live_text_color != def {
                    cur_style.color_rgba = def;
                    if !cur_style.color_keyframes.is_empty() {
                        ::timeline::upsert_color_keyframe_at(&mut cur_style.color_keyframes, kf_local_secs, def);
                    }
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
            }
            let kf_has_cur = ::timeline::has_color_keyframe_at(&cur_style.color_keyframes, kf_local_secs);
            let kf_prev = ::timeline::prev_color_keyframe_before(&cur_style.color_keyframes, kf_local_secs);
            let kf_next = ::timeline::next_color_keyframe_after(&cur_style.color_keyframes, kf_local_secs);
            let kf_act = paint_keyframe_cluster_live(
                ui,
                right_x,
                (y + row_h * 0.5).round(),
                "ed_cap_kf_color",
                kf_has_cur,
                kf_prev.is_some(),
                kf_next.is_some(),
                editor_icons,
            );
            if kf_act.toggle_clicked {
                let _ = ::timeline::toggle_color_keyframe_at(
                    &mut cur_style.color_keyframes,
                    kf_local_secs,
                    live_text_color,
                );
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            } else if kf_act.prev_clicked
                && let (Some(prev_local), Some((clip_start, _))) = (kf_prev, active_clip_timing)
            {
                seek_playhead_to = Some(clip_start + prev_local);
            } else if kf_act.next_clicked
                && let (Some(next_local), Some((clip_start, _))) = (kf_next, active_clip_timing)
            {
                seek_playhead_to = Some(clip_start + next_local);
            }
            y += row_h + 16.0;

            // 7. `Character` & `Line` spacing row (`item_9d18cfa.qml:23, 811-952`:
            //    `valueLeftMargin: 68`, `VESpinBox` `width: 72` (`54px` box + `2px` gap + `16px` stepper),
            //    `lineSpacingItem` at `left_x + 160`, `lineSpacingSpinBox` at `line_lbl_x + 42`, `-10..=100`,
            //    double-click label resets to `0`).
            let spacing_cy = (y + row_h * 0.5).round();
            let spin_w = 72.0_f32;
            let char_spin_x = (left_x + 68.0).round();
            let char_lbl_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(64.0, row_h));
            let char_lbl_resp = ui.interact(char_lbl_r, egui::Id::NULL.with("ed_cap_char_lbl"), Sense::click());
            if char_lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, spacing_cy),
                "Character",
                11.5,
                CtWeight::Regular,
                lbl_fg,
                panel_bg,
            );
            if (char_lbl_resp.double_clicked() || char_lbl_resp.triple_clicked())
                && cur_style.char_spacing.abs() > 1e-4
            {
                cur_style.char_spacing = ::timeline::TEXT_CHAR_SPACING_DEFAULT as f32;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            let char_box = Rect::from_min_size(Pos2::new(char_spin_x, y), Vec2::new(spin_w, row_h));
            if let Some(new_val) = paint_compact_int_stepper(
                ui,
                char_box,
                "ed_cap_char_sp",
                cur_style.char_spacing.round() as i32,
                ::timeline::TEXT_CHAR_SPACING_MIN,
                ::timeline::TEXT_CHAR_SPACING_MAX,
                "",
                box_dark_bg,
                ctrl_fill,
                ctrl_hover,
                cleartype_text,
                editor_icons,
            ) {
                cur_style.char_spacing = new_val as f32;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }

            let line_lbl_x = (char_box.max.x + 20.0).min(right_x - 42.0 - spin_w).round();
            let line_lbl_r = Rect::from_min_size(Pos2::new(line_lbl_x, y), Vec2::new(38.0, row_h));
            let line_lbl_resp = ui.interact(line_lbl_r, egui::Id::NULL.with("ed_cap_line_lbl"), Sense::click());
            if line_lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(line_lbl_x, spacing_cy),
                "Line",
                11.5,
                CtWeight::Regular,
                lbl_fg,
                panel_bg,
            );
            if (line_lbl_resp.double_clicked() || line_lbl_resp.triple_clicked())
                && cur_style.line_spacing.abs() > 1e-4
            {
                cur_style.line_spacing = ::timeline::TEXT_LINE_SPACING_DEFAULT as f32;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            let line_box = Rect::from_min_size(
                Pos2::new((line_lbl_x + 42.0).min(right_x - spin_w).round(), y),
                Vec2::new(spin_w, row_h),
            );
            if let Some(new_val) = paint_compact_int_stepper(
                ui,
                line_box,
                "ed_cap_line_sp",
                cur_style.line_spacing.round() as i32,
                ::timeline::TEXT_LINE_SPACING_MIN,
                ::timeline::TEXT_LINE_SPACING_MAX,
                "",
                box_dark_bg,
                ctrl_fill,
                ctrl_hover,
                cleartype_text,
                editor_icons,
            ) {
                cur_style.line_spacing = new_val as f32;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            y += row_h + 16.0;

            // 8. `Alignment` 6-mode bar (`item_9d18cfa.qml:954-1062`: `#3B3B3B` `208×22` container,
            //    `leftMargin: 6`, `spacing: 8`, 6 × `14×14` REA SVGs — H-Left/Center/Right + V-Top/Center/Bottom).
            let align_h = row_h;
            let align_cy = (y + align_h * 0.5).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, align_cy),
                "Alignment",
                11.5,
                CtWeight::Regular,
                lbl_fg,
                panel_bg,
            );
            let align_bar = Rect::from_min_size(
                Pos2::new(ctrl_x, y),
                Vec2::new((right_x - ctrl_x).clamp(156.0, 208.0), align_h),
            );
            if let Some(next_align) = paint_alignment_bar(ui, align_bar, cur_style.alignment, ctrl_fill, editor_icons) {
                cur_style.alignment = next_align;
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            y += align_h + 16.0;

            // 9. `Preset style` 7-column collapsible card grid (`⊘` Clear + 22 CapCut style presets,
            //    matching `TextEditSettingPanel.qml` + `TextPresetPanel.qml` 1:1).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            y += 16.0;
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (y + 8.0).round()),
                "Preset style",
                11.5,
                CtWeight::Regular,
                lbl_fg,
                panel_bg,
            );
            y += 32.0;

            let (preset_grid_h, picked_preset) = paint_preset_style_grid(
                ui,
                Pos2::new(left_x, y),
                inner_w,
                cur_style.preset_style_index,
                scroll_rect,
                panel_bg,
                editor_icons,
            );
            if let Some(opt_idx) = picked_preset {
                cur_style.apply_preset_style(opt_idx);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        egui::Id::NULL.with("ed_cap_stroke_expanded"),
                        cur_style.stroke_enabled,
                    );
                    d.insert_temp(
                        egui::Id::NULL.with("ed_cap_bg_expanded"),
                        cur_style.background_enabled,
                    );
                    d.insert_temp(
                        egui::Id::NULL.with("ed_cap_glow_expanded"),
                        cur_style.glow_enabled,
                    );
                    d.insert_temp(
                        egui::Id::NULL.with("ed_cap_shadow_expanded"),
                        cur_style.shadow_enabled,
                    );
                });
                style_changed = true;
                font_size_instant_commit = true;
                font_size_pause_playback = true;
            }
            y += preset_grid_h + 16.0;

            // 10. `Transform` collapsible section (`TextPositionPanel.qml`: `rowHeight: 22`, `rowSpacing: 16`,
            // `PanelSettingsGroup.qml`: `dataY: titleHeight (22) + 16 = 38`, `TextSplitLine`: `16px` top/bottom).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            y += 17.0;
            let tf_exp_id = egui::Id::NULL.with("ed_cap_tf_expanded");
            let mut tf_expanded = ui.ctx().data(|d| d.get_temp::<bool>(tf_exp_id)).unwrap_or(true);
            let hdr_act = paint_collapsible_section_header(
                ui,
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 22.0)),
                "ed_cap_tf_hdr",
                "Transform",
                None,
                tf_expanded,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if hdr_act.toggled_expand {
                tf_expanded = !tf_expanded;
                ui.ctx().data_mut(|d| d.insert_temp(tf_exp_id, tf_expanded));
            }
            if hdr_act.reset_clicked {
                cur_style.reset_transform();
                style_changed = true;
                transform_changed = true;
            }
            y += 38.0;

            if tf_expanded {
                let scale_pct = (cur_style.scale * 100.0).round() as i32;
                if let Some(new_pct) = paint_slider_num_stepper_kf(
                    ui,
                    left_x,
                    right_x,
                    y,
                    "ed_cap_tf_scale",
                    "Scale",
                    scale_pct,
                    20,
                    500,
                    "%",
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                ) {
                    cur_style.scale = (new_pct as f32) / 100.0;
                    if cur_style.uniform_scale {
                        cur_style.scale_x = cur_style.scale;
                        cur_style.scale_y = cur_style.scale;
                    }
                    style_changed = true;
                    transform_changed = true;
                }
                y += 51.0;

                if !cur_style.uniform_scale {
                    let sx_pct = (cur_style.scale_x * 100.0).round() as i32;
                    if let Some(new_x) = paint_slider_num_stepper_kf(
                        ui,
                        left_x,
                        right_x,
                        y,
                        "ed_cap_tf_sx",
                        "Scale X",
                        sx_pct,
                        20,
                        500,
                        "%",
                        cleartype_text,
                        lbl_fg,
                        panel_bg,
                        box_dark_bg,
                        ctrl_fill,
                        ctrl_hover,
                        editor_icons,
                    ) {
                        cur_style.scale_x = (new_x as f32) / 100.0;
                        cur_style.scale = (cur_style.scale_x + cur_style.scale_y) * 0.5;
                        style_changed = true;
                        transform_changed = true;
                    }
                    y += 51.0;
                    let sy_pct = (cur_style.scale_y * 100.0).round() as i32;
                    if let Some(new_y) = paint_slider_num_stepper_kf(
                        ui,
                        left_x,
                        right_x,
                        y,
                        "ed_cap_tf_sy",
                        "Scale Y",
                        sy_pct,
                        20,
                        500,
                        "%",
                        cleartype_text,
                        lbl_fg,
                        panel_bg,
                        box_dark_bg,
                        ctrl_fill,
                        ctrl_hover,
                        editor_icons,
                    ) {
                        cur_style.scale_y = (new_y as f32) / 100.0;
                        cur_style.scale = (cur_style.scale_x + cur_style.scale_y) * 0.5;
                        style_changed = true;
                        transform_changed = true;
                    }
                    y += 51.0;
                }

                // `Uniform scale` switch row (`TextPositionPanel.qml:283-336`: `rowHeight: 22`,
                // `VESwitchButton` `36×16` pill with `8×8` white dot, `rowSpacing: 16` -> `y += 38`).
                let us_cy = (y + 11.0).round();
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(left_x, us_cy),
                    "Uniform scale",
                    11.0,
                    CtWeight::Regular,
                    lbl_fg,
                    panel_bg,
                );
                let sw_r = Rect::from_min_size(
                    Pos2::new((right_x - 36.0).round(), (y + 3.0).round()),
                    Vec2::new(36.0, 16.0),
                );
                if paint_cyan_switch(ui, sw_r, "ed_cap_tf_unif", cur_style.uniform_scale) {
                    cur_style.uniform_scale = !cur_style.uniform_scale;
                    if cur_style.uniform_scale {
                        cur_style.scale_x = cur_style.scale;
                        cur_style.scale_y = cur_style.scale;
                    }
                    style_changed = true;
                    transform_changed = true;
                }
                y += 38.0;

                // `Position` `X` / `Y` + `< ◇ >` row (`TextPositionPanel.qml:337-384`).
                let pos_x_val = (cur_style.pos_offset_norm[0] * 1000.0).round() as i32;
                let pos_y_val = (-cur_style.pos_offset_norm[1] * 1000.0).round() as i32;
                let (nx_opt, ny_opt) = paint_position_xy_row(
                    ui,
                    left_x,
                    right_x,
                    y,
                    pos_x_val,
                    pos_y_val,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                );
                if let Some(nx) = nx_opt {
                    cur_style.pos_offset_norm[0] = (nx as f32 / 1000.0).clamp(-0.60, 0.60);
                    style_changed = true;
                    transform_changed = true;
                }
                if let Some(ny) = ny_opt {
                    cur_style.pos_offset_norm[1] = -(ny as f32 / 1000.0).clamp(-0.85, 0.55);
                    style_changed = true;
                    transform_changed = true;
                }
                y += 38.0;

                // `Plane rotation` `0.00°` box + stepper + `VERotatingDial` + `< ◇ >` row (`TextPositionPanel.qml:386-482`).
                if let Some(new_deg) = paint_plane_rotation_row(
                    ui,
                    left_x,
                    right_x,
                    y,
                    cur_style.rotation_deg,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                ) {
                    cur_style.rotation_deg = new_deg;
                    style_changed = true;
                    transform_changed = true;
                }
                y += 38.0;

                // 8-button Canvas Align / Snap Bar (`TextPositionPanel.qml:484-679`: `294×22`, `#3B3B3B`, `r=4`).
                let snap_bar = Rect::from_min_size(
                    Pos2::new(left_x, y),
                    Vec2::new(inner_w.min(294.0), 22.0),
                );
                if let Some(snap_idx) =
                    paint_canvas_snap_bar(ui, snap_bar, ctrl_fill, ctrl_hover, editor_icons)
                {
                    let y_mid = if is_text { 0.0 } else { -0.268 };
                    match snap_idx {
                        0 => cur_style.pos_offset_norm[0] = -0.36,
                        1 => cur_style.pos_offset_norm[0] = 0.0,
                        2 => cur_style.pos_offset_norm[0] = 0.36,
                        3 => cur_style.pos_offset_norm[1] = if is_text { -0.38 } else { -0.68 },
                        4 => cur_style.pos_offset_norm[1] = y_mid,
                        5 => cur_style.pos_offset_norm[1] = if is_text { 0.38 } else { 0.0 },
                        _ => {}
                    }
                    style_changed = true;
                    transform_changed = true;
                }
                y += 38.0;
            }

            // 11. `[✓] Blend` section (`TextMixPanel.qml` + `PanelSettingsGroup.qml`: `Opacity` slider + `%` box).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            y += 17.0;
            let blend_exp_id = egui::Id::NULL.with("ed_cap_blend_expanded");
            let mut blend_expanded = ui.ctx().data(|d| d.get_temp::<bool>(blend_exp_id)).unwrap_or(true);
            let blend_act = paint_collapsible_section_header(
                ui,
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 22.0)),
                "ed_cap_blend_hdr",
                "Blend",
                Some(cur_style.blend_enabled),
                blend_expanded,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if blend_act.toggled_enable {
                cur_style.blend_enabled = !cur_style.blend_enabled;
                style_changed = true;
            }
            if blend_act.toggled_expand {
                blend_expanded = !blend_expanded;
                ui.ctx().data_mut(|d| d.insert_temp(blend_exp_id, blend_expanded));
            }
            if blend_act.reset_clicked {
                cur_style.reset_blend();
                style_changed = true;
            }
            y += 38.0;
            if blend_expanded {
                let op_val = cur_style.opacity.round() as i32;
                if let Some(new_op) = paint_slider_num_stepper_kf(
                    ui,
                    left_x,
                    right_x,
                    y,
                    "ed_cap_blend_op",
                    "Opacity",
                    op_val,
                    0,
                    100,
                    "%",
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                ) {
                    cur_style.opacity = new_op as f32;
                    cur_style.blend_enabled = true;
                    style_changed = true;
                }
                y += 51.0;
            }

            // 12. `[ ] Stroke` section (`Color` swatch + `Thickness` slider + stepper).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            y += 17.0;
            let stroke_exp_id = egui::Id::NULL.with("ed_cap_stroke_expanded");
            let mut stroke_expanded = ui
                .ctx()
                .data(|d| d.get_temp::<bool>(stroke_exp_id))
                .unwrap_or(cur_style.stroke_enabled);
            let stroke_act = paint_collapsible_section_header(
                ui,
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 22.0)),
                "ed_cap_stroke_hdr",
                "Stroke",
                Some(cur_style.stroke_enabled),
                stroke_expanded,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if stroke_act.toggled_enable {
                cur_style.stroke_enabled = !cur_style.stroke_enabled;
                if cur_style.stroke_enabled {
                    stroke_expanded = true;
                    ui.ctx().data_mut(|d| d.insert_temp(stroke_exp_id, true));
                }
                style_changed = true;
            }
            if stroke_act.toggled_expand {
                stroke_expanded = !stroke_expanded;
                ui.ctx().data_mut(|d| d.insert_temp(stroke_exp_id, stroke_expanded));
            }
            if stroke_act.reset_clicked {
                cur_style.reset_stroke();
                style_changed = true;
            }
            y += 38.0;
            if stroke_expanded {
                let (st_anc, st_lbl_dbl) = paint_color_swatch_row_slot(
                    ui,
                    left_x,
                    ctrl_x,
                    y,
                    "ed_cap_stroke_color",
                    "Color",
                    2,
                    cur_style.stroke_color_rgba,
                    scroll_rect,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                );
                color_anchors[1] = st_anc;
                if st_lbl_dbl && cur_style.stroke_color_rgba != [0, 0, 0, 255] {
                    cur_style.stroke_color_rgba = [0, 0, 0, 255];
                    style_changed = true;
                }
                let _ = paint_keyframe_cluster_live(
                    ui,
                    right_x,
                    (y + 11.0).round(),
                    "ed_cap_kf_stroke_color",
                    false,
                    false,
                    false,
                    editor_icons,
                );
                y += 38.0;
                let th_val = cur_style.stroke_thickness.round() as i32;
                if let Some(new_th) = paint_slider_num_stepper_kf(
                    ui,
                    left_x,
                    right_x,
                    y,
                    "ed_cap_stroke_th",
                    "Thickness",
                    th_val,
                    0,
                    100,
                    "",
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                ) {
                    cur_style.stroke_thickness = new_th as f32;
                    cur_style.stroke_enabled = true;
                    style_changed = true;
                }
                y += 51.0;
            }

            // 13. `[ ] Background` section (`Color`, `Opacity`, `Corner radius`, `Width`, `Height`).
            let (bg_hdr, bg_expanded) = begin_collapsible_effect_section(
                ui,
                left_x,
                inner_w,
                &mut y,
                "ed_cap_bg",
                "Background",
                cur_style.background_enabled,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            let mut bg_exp = bg_expanded;
            if bg_hdr.toggled_enable {
                cur_style.background_enabled = !cur_style.background_enabled;
                if cur_style.background_enabled {
                    bg_exp = true;
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_bg_expanded"), true));
                }
                style_changed = true;
            }
            if bg_hdr.toggled_expand {
                bg_exp = !bg_exp;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_bg_expanded"), bg_exp));
            }
            if bg_hdr.reset_clicked {
                cur_style.reset_background();
                style_changed = true;
            }
            y += 38.0;
            if bg_exp {
                // Exact CapCut `TextFramePanel.qml:230-285` style selector cards (`62×62`, `r=8`, `16px` gap,
                // `40×40` `text_background_square.svg` / `text_background_wrap.svg`, `1.5px` cyan selected border).
                let card_sz = 62.0_f32;
                let card_gap = 16.0_f32;
                let card_y = y;
                let uv_card = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                for (ci, (mode, icon_tex, tip)) in [
                    (
                        ::timeline::CaptionBackgroundWrapMode::Square,
                        editor_icons.text_bg_square.id(),
                        "Uniform rectangle background",
                    ),
                    (
                        ::timeline::CaptionBackgroundWrapMode::Wrap,
                        editor_icons.text_bg_wrap.id(),
                        "Line-wrapped background",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let cr = Rect::from_min_size(
                        Pos2::new((left_x + (ci as f32) * (card_sz + card_gap)).round(), card_y.round()),
                        Vec2::splat(card_sz),
                    );
                    let c_resp = ui
                        .interact(cr, egui::Id::NULL.with(("ed_cap_bg_style", ci)), Sense::click())
                        .on_hover_text(tip);
                    if c_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let selected = cur_style.background_wrap_mode == mode;
                    let fill_col = if c_resp.hovered() { ctrl_hover } else { ctrl_fill };
                    let alpha_u8 = if cur_style.background_enabled { 255 } else { 115 };
                    ui.painter().rect_filled(cr, CornerRadius::same(8), fill_col);
                    let icon_r = Rect::from_center_size(cr.center().round(), Vec2::splat(40.0));
                    ui.painter().image(
                        icon_tex,
                        icon_r,
                        uv_card,
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8),
                    );
                    if selected {
                        let cyan = rgb(EditorPalette::BRAND_CYAN);
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.5,
                                Color32::from_rgba_unmultiplied(cyan.r(), cyan.g(), cyan.b(), alpha_u8),
                            ),
                            StrokeKind::Inside,
                        );
                    }
                    if c_resp.clicked() {
                        cur_style.set_background_wrap_mode(mode);
                        cur_style.background_enabled = true;
                        style_changed = true;
                        font_size_instant_commit = true;
                        font_size_pause_playback = true;
                    }
                }
                y += 78.0;

                let (bg_anc, bg_lbl_dbl) = paint_color_swatch_row_slot(
                    ui,
                    left_x,
                    ctrl_x,
                    y,
                    "ed_cap_bg_color",
                    "Color",
                    3,
                    cur_style.background_color_rgba,
                    scroll_rect,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                );
                color_anchors[2] = bg_anc;
                if bg_lbl_dbl && cur_style.background_color_rgba != [0, 0, 0, 255] {
                    cur_style.background_color_rgba = [0, 0, 0, 255];
                    style_changed = true;
                }
                let _ = paint_keyframe_cluster_live(
                    ui,
                    right_x,
                    (y + 11.0).round(),
                    "ed_cap_kf_bg_color",
                    false,
                    false,
                    false,
                    editor_icons,
                );
                y += 38.0;
                let default_rad = ::timeline::CaptionStyle::default_background_radius(cur_style.background_wrap_mode)
                    .round() as i32;
                for (sid, lbl, val, def_v) in [
                    ("ed_cap_bg_op", "Opacity", cur_style.background_opacity.round() as i32, 100),
                    ("ed_cap_bg_rad", "Rounded rectangle", cur_style.background_radius.round() as i32, default_rad),
                    ("ed_cap_bg_h", "Height", cur_style.background_padding_h.round() as i32, 14),
                    ("ed_cap_bg_w", "Width", cur_style.background_padding_w.round() as i32, 14),
                    ("ed_cap_bg_yoff", "Y-offset", cur_style.background_offset_y.round() as i32, 50),
                    ("ed_cap_bg_xoff", "X-offset", cur_style.background_offset_x.round() as i32, 50),
                ] {
                    let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 3.0), Vec2::new(140.0, 16.0));
                    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((sid, "lbl_dbl")), Sense::click());
                    let reset_to = if (lbl_resp.double_clicked() || lbl_resp.triple_clicked()) && val != def_v {
                        Some(def_v)
                    } else {
                        None
                    };
                    let changed = paint_slider_num_stepper_kf(
                        ui, left_x, right_x, y, sid, lbl, val, 0, 100, "%",
                        cleartype_text, lbl_fg, panel_bg, box_dark_bg, ctrl_fill, ctrl_hover, editor_icons,
                    )
                    .or(reset_to);
                    if let Some(nv) = changed {
                        match sid {
                            "ed_cap_bg_op" => cur_style.background_opacity = nv as f32,
                            "ed_cap_bg_rad" => cur_style.background_radius = nv as f32,
                            "ed_cap_bg_h" => cur_style.background_padding_h = nv as f32,
                            "ed_cap_bg_w" => cur_style.background_padding_w = nv as f32,
                            "ed_cap_bg_yoff" => cur_style.background_offset_y = nv as f32,
                            _ => cur_style.background_offset_x = nv as f32,
                        }
                        cur_style.background_enabled = true;
                        style_changed = true;
                    }
                    y += 51.0;
                }
            }

            // 14. `[ ] Glow` section (`TextGlowPanel.qml`: `Rays`/`Halo` style cards, `Color`, `Intensity`, `Range`, `Y-offset`, `X-offset`).
            let (glow_hdr, mut glow_exp) = begin_collapsible_effect_section(
                ui,
                left_x,
                inner_w,
                &mut y,
                "ed_cap_glow",
                "Glow",
                cur_style.glow_enabled,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if glow_hdr.toggled_enable {
                cur_style.glow_enabled = !cur_style.glow_enabled;
                if cur_style.glow_enabled {
                    glow_exp = true;
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_glow_expanded"), true));
                }
                style_changed = true;
            }
            if glow_hdr.toggled_expand {
                glow_exp = !glow_exp;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_glow_expanded"), glow_exp));
            }
            if glow_hdr.reset_clicked {
                cur_style.reset_glow();
                style_changed = true;
            }
            y += 38.0;
            if glow_exp {
                // Exact CapCut `TextGlowPanel.qml:216-282` style selector cards (`62×62`, `r=8`, `16px` gap,
                // `Rays` card with top-left `14×14` VIP diamond badge + `Halo` soft glow card).
                let glow_thumbs = super::preset_style_thumbs::glow_style_textures(ui.ctx());
                let card_sz = 62.0_f32;
                let card_gap = 16.0_f32;
                let card_y = y;
                let uv_card = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                for (ci, (mode, is_vip, tip)) in [
                    (::timeline::CaptionGlowStyle::Rays, true, "Volumetric light rays glow"),
                    (::timeline::CaptionGlowStyle::Halo, false, "Soft outer halo glow"),
                ]
                .into_iter()
                .enumerate()
                {
                    let cr = Rect::from_min_size(
                        Pos2::new((left_x + (ci as f32) * (card_sz + card_gap)).round(), card_y.round()),
                        Vec2::splat(card_sz),
                    );
                    let c_resp = ui
                        .interact(cr, egui::Id::NULL.with(("ed_cap_glow_style", ci)), Sense::click())
                        .on_hover_text(tip);
                    if c_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let selected = cur_style.glow_style == mode;
                    let alpha_u8 = if cur_style.glow_enabled { 255 } else { 115 };
                    ui.painter().image(
                        glow_thumbs[ci].id(),
                        cr,
                        uv_card,
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8),
                    );
                    if is_vip {
                        let vip_r = Rect::from_min_size(
                            Pos2::new(cr.min.x + 4.0, cr.min.y + 4.0),
                            Vec2::splat(14.0),
                        );
                        ui.painter().image(
                            editor_icons.voiceover_vip_subscribed.id(),
                            vip_r,
                            uv_card,
                            Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8),
                        );
                    }
                    if selected {
                        let cyan = rgb(EditorPalette::BRAND_CYAN);
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(8),
                            Stroke::new(
                                1.5,
                                Color32::from_rgba_unmultiplied(cyan.r(), cyan.g(), cyan.b(), alpha_u8),
                            ),
                            StrokeKind::Inside,
                        );
                    } else if c_resp.hovered() {
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(8),
                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                            StrokeKind::Inside,
                        );
                    }
                    if c_resp.clicked() {
                        cur_style.glow_style = mode;
                        cur_style.glow_enabled = true;
                        style_changed = true;
                        font_size_instant_commit = true;
                        font_size_pause_playback = true;
                    }
                }
                y += 78.0;

                let (gl_anc, gl_lbl_dbl) = paint_color_swatch_row_slot(
                    ui,
                    left_x,
                    ctrl_x,
                    y,
                    "ed_cap_glow_color",
                    "Color",
                    4,
                    cur_style.glow_color_rgba,
                    scroll_rect,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                );
                color_anchors[3] = gl_anc;
                if gl_lbl_dbl && cur_style.glow_color_rgba != [255, 255, 255, 255] {
                    cur_style.glow_color_rgba = [255, 255, 255, 255];
                    style_changed = true;
                }
                let _ = paint_keyframe_cluster_live(
                    ui,
                    right_x,
                    (y + 11.0).round(),
                    "ed_cap_kf_glow_color",
                    false,
                    false,
                    false,
                    editor_icons,
                );
                y += 38.0;

                for (sid, lbl, val, min_v, max_v, sfx, def_v) in [
                    ("ed_cap_glow_int", "Intensity", cur_style.glow_intensity.round() as i32, 10, 100, "", 30),
                    ("ed_cap_glow_rng", "Range", cur_style.glow_range.round() as i32, 10, 100, "", 20),
                ] {
                    let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 3.0), Vec2::new(120.0, 16.0));
                    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((sid, "lbl_dbl")), Sense::click());
                    let reset_to = if (lbl_resp.double_clicked() || lbl_resp.triple_clicked()) && val != def_v {
                        Some(def_v)
                    } else {
                        None
                    };
                    if let Some(nv) = paint_slider_num_stepper_kf(
                        ui, left_x, right_x, y, sid, lbl, val, min_v, max_v, sfx,
                        cleartype_text, lbl_fg, panel_bg, box_dark_bg, ctrl_fill, ctrl_hover, editor_icons,
                    )
                    .or(reset_to)
                    {
                        if sid == "ed_cap_glow_int" {
                            cur_style.glow_intensity = nv as f32;
                        } else {
                            cur_style.glow_range = nv as f32;
                        }
                        cur_style.glow_enabled = true;
                        style_changed = true;
                    }
                    y += 51.0;
                }

                if cur_style.glow_style == ::timeline::CaptionGlowStyle::Rays {
                    for (sid, lbl, val) in [
                        ("ed_cap_glow_yoff", "Y-offset", cur_style.glow_offset_y.round() as i32),
                        ("ed_cap_glow_xoff", "X-offset", cur_style.glow_offset_x.round() as i32),
                    ] {
                        let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 3.0), Vec2::new(120.0, 16.0));
                        let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((sid, "lbl_dbl")), Sense::click());
                        let reset_to = if (lbl_resp.double_clicked() || lbl_resp.triple_clicked()) && val != 0 {
                            Some(0)
                        } else {
                            None
                        };
                        if let Some(nv) = paint_slider_num_stepper_kf(
                            ui, left_x, right_x, y, sid, lbl, val, -50, 50, "°",
                            cleartype_text, lbl_fg, panel_bg, box_dark_bg, ctrl_fill, ctrl_hover, editor_icons,
                        )
                        .or(reset_to)
                        {
                            if sid == "ed_cap_glow_yoff" {
                                cur_style.glow_offset_y = nv as f32;
                            } else {
                                cur_style.glow_offset_x = nv as f32;
                            }
                            cur_style.glow_enabled = true;
                            style_changed = true;
                        }
                        y += 51.0;
                    }
                }
            }

            // 15. `[ ] Shadow` section (`Color`, `Opacity`, `Blur`, `Distance`, `Angle`).
            let (sh_hdr, mut sh_exp) = begin_collapsible_effect_section(
                ui,
                left_x,
                inner_w,
                &mut y,
                "ed_cap_shadow",
                "Shadow",
                cur_style.shadow_enabled,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if sh_hdr.toggled_enable {
                cur_style.shadow_enabled = !cur_style.shadow_enabled;
                if cur_style.shadow_enabled {
                    sh_exp = true;
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_shadow_expanded"), true));
                }
                style_changed = true;
            }
            if sh_hdr.toggled_expand {
                sh_exp = !sh_exp;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_shadow_expanded"), sh_exp));
            }
            if sh_hdr.reset_clicked {
                cur_style.reset_shadow();
                style_changed = true;
            }
            y += 38.0;
            if sh_exp {
                let (sh_anc, sh_lbl_dbl) = paint_color_swatch_row_slot(
                    ui,
                    left_x,
                    ctrl_x,
                    y,
                    "ed_cap_shadow_color",
                    "Color",
                    5,
                    cur_style.shadow_color_rgba,
                    scroll_rect,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                );
                color_anchors[4] = sh_anc;
                if sh_lbl_dbl && cur_style.shadow_color_rgba != [0, 0, 0, 255] {
                    cur_style.shadow_color_rgba = [0, 0, 0, 255];
                    style_changed = true;
                }
                let _ = paint_keyframe_cluster_live(
                    ui,
                    right_x,
                    (y + 11.0).round(),
                    "ed_cap_kf_shadow_color",
                    false,
                    false,
                    false,
                    editor_icons,
                );
                y += 38.0;
                for (sid, lbl, val, min_v, max_v, sfx, def_v, dual_way, kf_enabled) in [
                    ("ed_cap_sh_op", "Opacity", cur_style.shadow_opacity.round() as i32, 0, 100, "%", 90, false, true),
                    ("ed_cap_sh_blur", "Bluriness", cur_style.shadow_blur.round() as i32, 0, 100, "%", 15, false, true),
                    ("ed_cap_sh_dist", "Distance", cur_style.shadow_distance.round() as i32, 0, 100, "", 5, false, false),
                    ("ed_cap_sh_ang", "Angle", cur_style.shadow_angle_deg.round() as i32, -180, 180, "°", -45, true, false),
                ] {
                    let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 3.0), Vec2::new(120.0, 16.0));
                    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((sid, "lbl_dbl")), Sense::click());
                    let reset_to = if (lbl_resp.double_clicked() || lbl_resp.triple_clicked()) && val != def_v {
                        Some(def_v)
                    } else {
                        None
                    };
                    if let Some(nv) = paint_slider_num_stepper_kf_ex(
                        ui, left_x, right_x, y, sid, lbl, val, min_v, max_v, sfx, dual_way, kf_enabled,
                        cleartype_text, lbl_fg, panel_bg, box_dark_bg, ctrl_fill, ctrl_hover, editor_icons,
                    )
                    .or(reset_to)
                    {
                        match sid {
                            "ed_cap_sh_op" => cur_style.shadow_opacity = nv as f32,
                            "ed_cap_sh_blur" => cur_style.shadow_blur = nv as f32,
                            "ed_cap_sh_dist" => cur_style.shadow_distance = nv as f32,
                            _ => cur_style.shadow_angle_deg = nv as f32,
                        }
                        cur_style.shadow_enabled = true;
                        style_changed = true;
                    }
                    y += 51.0;
                }
            }

            // 16. `[ ] Curve` section (`TextCurvePanel.qml`: `62×62` `text_curve.svg` card + `Strength` `-360..=360°` DualWay, default `72°`).
            let (cv_hdr, mut cv_exp) = begin_collapsible_effect_section(
                ui,
                left_x,
                inner_w,
                &mut y,
                "ed_cap_curve",
                "Curve",
                cur_style.curve_enabled,
                true,
                cleartype_text,
                panel_bg,
                editor_icons,
            );
            if cv_hdr.toggled_enable {
                cur_style.curve_enabled = !cur_style.curve_enabled;
                if cur_style.curve_enabled {
                    cv_exp = true;
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_curve_expanded"), true));
                }
                style_changed = true;
            }
            if cv_hdr.toggled_expand {
                cv_exp = !cv_exp;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_curve_expanded"), cv_exp));
            }
            if cv_hdr.reset_clicked {
                cur_style.reset_curve();
                style_changed = true;
            }
            y += 38.0;
            if cv_exp {
                // Exact CapCut `TextCurvePanel.qml:108-153` `CurveStyleCellItem` (`62×62`, `r=8`,
                // `#3B3B3B`, `1.5px` cyan selected border, `text_curve.svg` arched `A B C D E`).
                let card_sz = 62.0_f32;
                let cr = Rect::from_min_size(
                    Pos2::new(left_x.round(), (y + 8.0).round()),
                    Vec2::splat(card_sz),
                );
                let c_resp = ui
                    .interact(cr, egui::Id::NULL.with("ed_cap_curve_style_card"), Sense::click())
                    .on_hover_text("Circular text curve");
                if c_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let alpha_u8 = if cur_style.curve_enabled { 255 } else { 96 };
                let fill_col = if c_resp.hovered() && cur_style.curve_enabled {
                    ctrl_hover
                } else {
                    ctrl_fill
                };
                ui.painter().rect_filled(
                    cr,
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(fill_col.r(), fill_col.g(), fill_col.b(), alpha_u8),
                );
                ui.painter().image(
                    editor_icons.text_curve_icon.id(),
                    cr,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8),
                );
                let cyan = rgb(EditorPalette::BRAND_CYAN);
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.5,
                        Color32::from_rgba_unmultiplied(cyan.r(), cyan.g(), cyan.b(), alpha_u8),
                    ),
                    StrokeKind::Inside,
                );
                if c_resp.clicked() && !cur_style.curve_enabled {
                    cur_style.curve_enabled = true;
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
                y += 84.0;

                let cv_val = cur_style.curve_strength.round() as i32;
                let lbl_r = Rect::from_min_size(Pos2::new(left_x, y - 3.0), Vec2::new(120.0, 16.0));
                let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with(("ed_cap_cv_str", "lbl_dbl")), Sense::click());
                let reset_to = if (lbl_resp.double_clicked() || lbl_resp.triple_clicked()) && cv_val != 72 {
                    Some(72)
                } else {
                    None
                };
                if let Some(nv) = paint_slider_num_stepper_kf_ex(
                    ui,
                    left_x,
                    right_x,
                    y,
                    "ed_cap_cv_str",
                    "Strength",
                    cv_val,
                    -360,
                    360,
                    "°",
                    true,
                    true,
                    cleartype_text,
                    lbl_fg,
                    panel_bg,
                    box_dark_bg,
                    ctrl_fill,
                    ctrl_hover,
                    editor_icons,
                )
                .or(reset_to)
                {
                    cur_style.curve_strength = nv as f32;
                    cur_style.curve_enabled = true;
                    style_changed = true;
                }
                y += 51.0;
            }

            content_height = y - (scroll_rect.min.y - scroll_y);
        });

        let max_scroll = (content_height - scroll_rect.height()).max(0.0);
        if pointer_in_scroll && max_scroll > 0.0 && !ui_state.font_picker.open {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel.abs() > 0.0 {
                scroll_y -= wheel;
            }
        }
        scroll_y = scroll_y.clamp(0.0, max_scroll);
        if max_scroll > 0.5 {
            let track = Rect::from_min_size(
                Pos2::new(scroll_rect.max.x - 8.0, scroll_rect.min.y + 4.0),
                Vec2::new(5.0, (scroll_rect.height() - 8.0).max(24.0)),
            );
            let thumb_h = ((scroll_rect.height() / content_height.max(1.0)) * track.height())
                .clamp(24.0, track.height());
            let mut sb_active = false;
            if !ui_state.font_picker.open {
                let sb_resp = ui.interact(
                    track.expand2(Vec2::new(3.0, 0.0)),
                    egui::Id::NULL.with(("ed_cap_basic_sb", is_text)),
                    Sense::click_and_drag(),
                );
                sb_active = sb_resp.hovered() || sb_resp.dragged();
                if sb_resp.dragged() {
                    let travel = (track.height() - thumb_h).max(1.0);
                    scroll_y = (scroll_y + sb_resp.drag_delta().y * (max_scroll / travel))
                        .clamp(0.0, max_scroll);
                } else if sb_resp.clicked()
                    && let Some(pos) = sb_resp.interact_pointer_pos()
                {
                    let travel = (track.height() - thumb_h).max(1.0);
                    let ratio = ((pos.y - track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                    scroll_y = ratio * max_scroll;
                }
            }
            let ratio = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track.min.y + (track.height() - thumb_h) * ratio;
            let sb_col = if sb_active {
                Color32::from_rgb(0x9E, 0x9E, 0xA8)
            } else {
                Color32::from_rgb(0x78, 0x78, 0x80)
            };
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(track.min.x, thumb_y), Vec2::new(track.width(), thumb_h)),
                CornerRadius::same(2),
                sb_col,
            );
        }
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

        // Handle active color palette popup (`slot 1 = Text, 2 = Stroke, 3 = Bg, 4 = Glow, 5 = Shadow`).
        let color_pop_id = egui::Id::NULL.with("ed_cap_color_pop_slot");
        let slot = ui.ctx().data(|d| d.get_temp::<u8>(color_pop_id)).unwrap_or(0);
        if (1..=5).contains(&slot) {
            let anchor = color_anchors[(slot - 1) as usize];
            if anchor.is_positive() {
                let current_rgba = match slot {
                    1 => ::timeline::evaluate_text_color_at(&cur_style, kf_local_secs),
                    2 => cur_style.stroke_color_rgba,
                    3 => cur_style.background_color_rgba,
                    4 => cur_style.glow_color_rgba,
                    _ => cur_style.shadow_color_rgba,
                };
                let (picked, close_pop, over_popup) =
                    show_color_picker_popup(ui, anchor, slot, current_rgba, cleartype_text, editor_icons);
                if over_popup {
                    ui_state.media_click_over_popup = true;
                }
                if let Some(rgba) = picked {
                    match slot {
                        1 => {
                            cur_style.color_rgba = rgba;
                            if !cur_style.color_keyframes.is_empty() {
                                ::timeline::upsert_color_keyframe_at(
                                    &mut cur_style.color_keyframes,
                                    kf_local_secs,
                                    rgba,
                                );
                            }
                        }
                        2 => {
                            cur_style.stroke_color_rgba = rgba;
                            cur_style.stroke_enabled = true;
                        }
                        3 => {
                            cur_style.background_color_rgba = rgba;
                            cur_style.background_enabled = true;
                        }
                        4 => {
                            cur_style.glow_color_rgba = rgba;
                            cur_style.glow_enabled = true;
                        }
                        _ => {
                            cur_style.shadow_color_rgba = rgba;
                            cur_style.shadow_enabled = true;
                        }
                    }
                    style_changed = true;
                    font_size_instant_commit = true;
                    font_size_pause_playback = true;
                }
                if close_pop {
                    ui.ctx().data_mut(|d| d.insert_temp(color_pop_id, 0_u8));
                }
            }
        }

        if let Some(target_secs) = seek_playhead_to {
            state.timeline_playhead_secs = target_secs.max(0.0);
            state.is_playing = false;
        }

        if font_size_pause_playback {
            state.is_playing = false;
        }
        let sz_undo_key = egui::Id::NULL.with(("ed_cap_sz_drag_undo", is_text));
        let mut instant_undo_prev: Option<Vec<::timeline::CaptionClip>> = None;
        if is_text {
            if font_size_drag_active {
                let has_stashed = ui
                    .ctx()
                    .data(|d| d.get_temp::<Vec<::timeline::CaptionClip>>(sz_undo_key).is_some());
                if !has_stashed {
                    let prev_caps = state.caption_clips.clone();
                    ui.ctx().data_mut(|d| d.insert_temp(sz_undo_key, prev_caps));
                }
            } else if font_size_instant_commit && style_changed {
                instant_undo_prev = Some(state.caption_clips.clone());
            }
        }

        if style_changed {
            if is_text {
                if let Some(clip) = state.selected_text_clip_mut() {
                    if transform_changed {
                        clip.pos_offset_norm = Some(cur_style.pos_offset_norm);
                        clip.scale = Some(cur_style.scale);
                        clip.rotation_deg = Some(cur_style.rotation_deg);
                    }
                    clip.text_style = Some(cur_style);
                }
            } else {
                if transform_changed {
                    for clip in &mut state.caption_clips {
                        if !clip.is_text_overlay() && cur_style.apply_to_all {
                            clip.pos_offset_norm = None;
                            clip.scale = None;
                            clip.rotation_deg = None;
                        }
                    }
                }
                state.caption_style = cur_style;
            }
        }

        if is_text && !font_size_drag_active {
            let stashed_prev = ui.ctx().data_mut(|d| {
                let v = d.get_temp::<Vec<::timeline::CaptionClip>>(sz_undo_key);
                if v.is_some() {
                    d.remove::<Vec<::timeline::CaptionClip>>(sz_undo_key);
                }
                v
            });
            if let Some(prev_caps) = stashed_prev.or(instant_undo_prev) {
                if prev_caps != state.caption_clips {
                    state.push_caption_undo_snapshot(prev_caps);
                }
            }
        }
    } else if subtabs.get(active_sub) == Some(&"Bubble") {
        super::text_bubble_ui::show_text_bubble_subtab(
            ui,
            main_rect,
            sub_bar.max.y,
            state,
            editor_icons,
            cleartype_text,
            panel_bg,
            is_text,
        );
    } else if subtabs.get(active_sub) == Some(&"Effects") {
        super::text_effects_ui::show_text_effects_subtab(
            ui,
            main_rect,
            sub_bar.max.y,
            state,
            editor_icons,
            cleartype_text,
            panel_bg,
            is_text,
        );
    } else {
        let sub_lbl = subtabs.get(active_sub).copied().unwrap_or("Basic");
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(main_rect.center().x.round(), (main_rect.center().y + 10.0).round()),
            sub_lbl,
            12.0,
            CtWeight::SemiBold,
            rgb(EditorPalette::TEXT_SECONDARY),
            panel_bg,
        );
    }

    // Fixed bottom footer (`36px`, `#303030`, cyan `#00C1CD` `Save as preset` + `Reset` on Bubble/Effects).
    let show_reset_footer = matches!(subtabs.get(active_sub).copied(), Some("Bubble" | "Effects"));
    let footer_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    ui.painter().rect_filled(
        footer_rect,
        super::panel_footer_corner_radius(true, true),
        footer_bg,
    );
    let reset_w = 70.0;
    let save_w = 94.0;
    let footer_btn_gap = 8.0;
    let save_x = if show_reset_footer {
        (right_x - reset_w - footer_btn_gap - save_w).round()
    } else {
        (right_x - save_w).round()
    };
    let save_r = Rect::from_min_size(
        Pos2::new(save_x, (footer_rect.center().y - 11.0).round()),
        Vec2::new(save_w, 22.0),
    );
    let save_resp = ui.interact(save_r, egui::Id::NULL.with("ed_cap_save_preset"), Sense::click());
    let save_bg = if save_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter().rect_filled(save_r, CornerRadius::same(4), save_bg);
    cleartype_text.paint_center_w(
        ui,
        save_r.center().round(),
        "Save as preset",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        save_bg,
    );
    if save_resp.clicked() {
        if let Some(name) = state.save_selected_text_preset() {
            ui_state.show_toast(format!("Saved preset \"{name}\""), now);
        }
    }

    if show_reset_footer {
        let rst_r = Rect::from_min_size(
            Pos2::new((right_x - reset_w).round(), (footer_rect.center().y - 11.0).round()),
            Vec2::new(reset_w, 22.0),
        );
        let rst_resp = ui.interact(rst_r, egui::Id::NULL.with("ed_cap_sub_reset"), Sense::click());
        let rst_bg = if rst_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x52, 0x52, 0x58)
        } else {
            Color32::from_rgb(0x42, 0x42, 0x46)
        };
        ui.painter().rect_filled(rst_r, CornerRadius::same(4), rst_bg);
        cleartype_text.paint_center_w(
            ui,
            rst_r.center().round(),
            "Reset",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0xE8, 0xE8, 0xEE),
            rst_bg,
        );
        if rst_resp.clicked() {
            let on_effects = subtabs.get(active_sub).copied() == Some("Effects");
            if is_text {
                if let Some(clip) = state.selected_text_clip_mut() {
                    let ts = clip
                        .text_style
                        .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                    if on_effects {
                        ts.reset_text_effect();
                    } else {
                        ts.reset_bubble();
                    }
                }
            } else if on_effects {
                state.caption_style.reset_text_effect();
            } else {
                state.caption_style.reset_bubble();
            }
        }
    }

    // CapCut 10.0 `Font` picker popup (`Recently used`, `Presets` + 4,523 CapCut fonts + Windows faces,
    // real WIC `fontImage` graphics, live hover preview, draggable scrollbar, `[◆]`, `[↓]`, `[☆]`).
    if ui_state.font_picker.open && font_combo_rect.is_positive() {
        show_font_picker_popup(
            ui,
            font_combo_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            is_text,
        );
    } else {
        ui_state.font_picker.hovered_preview_font = None;
        ui_state.font_picker.keyboard_focus_name = None;
        ui_state.font_picker.scrollbar_dragging = false;
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with("ed_cap_font_popup_rect"), Rect::NOTHING);
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FontPickerSection {
    Favorites,
    RecentlyUsed,
    Presets,
}

enum FontPickerRow {
    SectionHeader {
        label: &'static str,
        expanded: bool,
        section: FontPickerSection,
    },
    FontEntry {
        catalog_idx: usize,
        section: FontPickerSection,
    },
}

impl FontPickerRow {
    fn height(&self) -> f32 {
        match self {
            Self::SectionHeader { .. } => ::timeline::FONT_PICKER_SECTION_HEADER_HEIGHT,
            Self::FontEntry { .. } => ::timeline::FONT_PICKER_ROW_HEIGHT,
        }
    }
}

/// Paints a font row's preview graphic (`VEFontSpinComboBoxItemView.qml`: full centered `3:1`
/// CapCut `fontImage` at exact `height: 28` starting at `leftMargin = 35` so every preset aligns
/// dead-center at `x = 76.5` with its Pro diamond aligned in a vertical column at `x = 120`, or
/// left-aligned at `x = 40` for `System` / Windows DirectWrite faces) and returns the right edge
/// X coordinate of the painted graphic/text for positioning the purple Pro diamond badge.
#[allow(clippy::too_many_arguments)]
fn paint_font_picker_row_label(
    ui: &mut egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    preview_textures: &mut super::font_preview_wic::FontPreviewTextureCache,
    entry: &FontCatalogEntry,
    img_x: f32,
    text_x: f32,
    center_y: f32,
    fg: Color32,
    bg: Color32,
    action_left_x: f32,
    uv: Rect,
) -> f32 {
    if entry.name == "System" {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(text_x, center_y),
            &entry.name,
            12.0,
            CtWeight::Regular,
            fg,
            bg,
        );
        let w = cleartype_text
            .measure_width(ui, &entry.name, 12.0, CtWeight::Regular, fg, bg)
            .min((action_left_x - text_x - 6.0).max(24.0));
        return text_x + w;
    }

    // 1. Real CapCut `fontImage/<md5(eid)>.img` PNG/WebP graphic (`VEFontSpinComboBoxItemView.qml:45-74`):
    //    `height: 28`, `width: 128`, `PreserveAspectFit` on full centered `3:1` canvas -> `83.2×28px`,
    //    starting at `img_x = popup.left + 35` so text centers at `+76.5` & Pro diamond sits at `+120`!
    if !entry.preview_image_path.is_empty() && !entry.effect_id.is_empty() {
        if let Some((tex_id, [iw, ih])) =
            preview_textures.get_or_request(ui.ctx(), &entry.effect_id, &entry.preview_image_path)
        {
            let max_img_w = (action_left_x - img_x - if entry.is_pro { 18.0 } else { 6.0 })
                .clamp(24.0, 128.0);
            let (dw, dh) = ::timeline::compute_font_preview_draw_size(
                iw as f32,
                ih as f32,
                max_img_w,
                ::timeline::FONT_PICKER_ROW_HEIGHT,
            );
            let draw_x = img_x.round();
            let draw_y = (center_y - dh * 0.5).round();
            let img_rect = Rect::from_min_size(Pos2::new(draw_x, draw_y), Vec2::new(dw.round(), dh.round()));
            ui.painter().image(tex_id, img_rect, uv, fg);
            return img_rect.max.x;
        }
    }

    // 2. Real DirectWrite / `.ttf`/`.otf` typeface preview (`frame_019`: left-aligned at `popup.left + 40`).
    let max_text_w = (action_left_x - text_x - if entry.is_pro { 18.0 } else { 6.0 }).max(24.0);
    let (fam, italic) = super::font_catalog::resolve_picker_preview_font(ui.ctx(), entry);
    let mut job = egui::text::LayoutJob::default();
    job.wrap = egui::text::TextWrapping {
        max_width: max_text_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job.append(
        &entry.name,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::new(12.5, fam),
            color: fg,
            italics: italic,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    let w = galley.size().x.min(max_text_w);
    // Center on actual ink bounds so fonts with large `hhea.lineGap` / `hhea.descent`
    // (e.g. `DouyinSans.otf`, `CC-Manga.ttf`) stay vertically centered inside the 28px row.
    let ink_center_y = if galley.mesh_bounds.is_positive()
        && galley.mesh_bounds.min.y.is_finite()
        && galley.mesh_bounds.max.y.is_finite()
    {
        galley.mesh_bounds.center().y
    } else {
        galley.size().y * 0.5
    };
    let draw_pos = Pos2::new(text_x, (center_y - ink_center_y).round());
    ui.painter().galley(draw_pos, galley, Color32::TRANSPARENT);
    text_x + w
}

/// Renders CapCut `10.0.0.4298`'s floating `Font` picker popup (`240×518` `#2F2F2F` panel with
/// `"Search for text"`, `All` / `Commercial` filter pills, collapsible `Recently used` & `Presets`,
/// real CapCut `fontImage` graphics + Windows DirectWrite multi-face rows, live hover preview on
/// the Player canvas, keyboard `Up`/`Down`/`Enter`/`Escape`, draggable thin scrollbar, top `▲` /
/// bottom `▾` hover-scroll cues, Pro diamond `[◆]`, `[↓]`, and `[☆]` stars).
#[allow(clippy::too_many_arguments)]
fn show_font_picker_popup(
    ui: &mut egui::Ui,
    font_combo_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    is_text: bool,
) {
    ui_state.font_picker.ensure_loaded();
    ui_state.font_picker.poll_async(ui.ctx());
    // Block Timeline / Media / Player background click-through on the same frame the popup is open
    // (including the frame it opens or is dragged over the Timeline canvas).
    ui_state.media_click_over_popup = true;
    let screen = ui.ctx().content_rect();
    let (pop_x, pop_y, pop_w, pop_h) = ::timeline::compute_font_popup_geometry(
        font_combo_rect.max.x,
        font_combo_rect.max.y,
        screen.min.x,
        screen.min.y,
        screen.max.x,
        screen.max.y,
    );
    let pop_pos = Pos2::new(pop_x, pop_y);
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_font_popup_rect"), pop_rect);
    });

    // Include 2px right-edge scrollbar grace so clicking right on the outer edge of the 6px pill
    // initiates scrollbar drag cleanly instead of dismissing the popup.
    let pop_hit_rect = Rect::from_min_max(
        pop_rect.min,
        Pos2::new(pop_rect.max.x + 2.0, pop_rect.max.y),
    );
    // Exact CapCut 10.0 `LVPopupWindow` + `VEFontSpinComboBoxEx.qml` surface measured pixel-for-pixel:
    // `#303030` interior fill, subtle thin `1px #272729` hairline border (no bright outer outline),
    // and silky smooth GPU feathered drop shadow (no thick black stepped halo).
    let pop_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let pop_border = Color32::from_rgb(0x27, 0x27, 0x29);
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if ui.input(|i| i.pointer.any_pressed())
        && !ui_state.font_picker.scrollbar_dragging
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        && !pop_hit_rect.contains(pos)
        && !font_combo_rect.contains(pos)
    {
        close = true;
    }

    let active_family = if is_text {
        state
            .selected_text_clip()
            .map(|c| c.effective_style(&state.caption_style).font_family.clone())
            .unwrap_or_else(|| "System".to_owned())
    } else {
        state.caption_style.font_family.clone()
    };
    let mut chosen_font: Option<String> = None;
    let mut frame_hovered_font: Option<String> = None;

    egui::Area::new(egui::Id::NULL.with("ed_cap_font_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());

            // Exact CapCut `LVPopupWindow` smooth feathered drop shadow (matching pixel scan
            // `#232323 -> #1D1D1D` over ~16px with zero dark black band) + `#303030` surface +
            // subtle `1px #272729` hairline border.
            let shadow = egui::Shadow {
                offset: [0, 6],
                blur: 22,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 72),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                pop_bg,
                Stroke::new(1.0, pop_border),
                StrokeKind::Inside,
            );

            // 1. `"Search for text"` `#1B1B1B` search box (`216×24`, `r=4`, `frame_002.png` measured).
            let search_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 12.0, rect.min.y + 9.0),
                Vec2::new((rect.width() - 24.0).max(120.0), 24.0),
            );
            let search_bg = Color32::from_rgb(0x1B, 0x1B, 0x1B);
            let search_id = egui::Id::NULL.with("ed_cap_font_search");
            let search_focused = ui.ctx().memory(|m| m.has_focus(search_id));
            let search_border = if search_focused {
                Color32::from_rgb(0x52, 0x52, 0x58)
            } else {
                Color32::from_rgb(0x37, 0x37, 0x37)
            };
            ui.painter().rect(
                search_rect,
                CornerRadius::same(4),
                search_bg,
                Stroke::new(1.0, search_border),
                StrokeKind::Inside,
            );
            // Sleek CapCut magnifying glass icon at left of search field.
            let mag_c = Pos2::new(
                (search_rect.min.x + 11.5).round(),
                (search_rect.center().y - 0.6).round(),
            );
            let mag_st = Stroke::new(1.15, Color32::from_rgb(0x6E, 0x6E, 0x72));
            ui.painter().circle_stroke(mag_c, 3.5, mag_st);
            ui.painter().line_segment(
                [
                    Pos2::new(mag_c.x + 2.5, mag_c.y + 2.5),
                    Pos2::new(mag_c.x + 5.0, mag_c.y + 5.0),
                ],
                mag_st,
            );

            let has_query = !ui_state.font_picker.search_query.is_empty();
            if !has_query {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((search_rect.min.x + 22.0).round(), search_rect.center().y.round()),
                    "Search for text",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x6C, 0x6C, 0x72),
                    search_bg,
                );
            }
            let text_box = Rect::from_min_max(
                Pos2::new(search_rect.min.x + 20.0, search_rect.min.y + 2.0),
                Pos2::new(
                    search_rect.max.x - if has_query { 22.0 } else { 6.0 },
                    search_rect.max.y - 2.0,
                ),
            );
            let prev_query = ui_state.font_picker.search_query.clone();
            let mut search_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_box));
            search_ui.centered_and_justified(|ui| {
                ui.add_sized(
                    Vec2::new(text_box.width(), 18.0),
                    egui::TextEdit::singleline(&mut ui_state.font_picker.search_query)
                        .id(search_id)
                        .frame(egui::Frame::NONE)
                        .text_color(Color32::from_rgb(0xE6, 0xE6, 0xEC))
                        .font(egui::FontId::new(11.0, egui::FontFamily::Proportional))
                        .desired_width(text_box.width()),
                );
            });
            if ui_state.font_picker.search_query != prev_query {
                ui_state.font_picker.scroll_y = 0.0;
                ui_state.font_picker.keyboard_focus_name = None;
            }
            if has_query {
                let clr_r = Rect::from_min_size(
                    Pos2::new(search_rect.max.x - 20.0, search_rect.min.y + 2.0),
                    Vec2::new(18.0, 20.0),
                );
                let clr_resp = ui.interact(
                    clr_r,
                    egui::Id::NULL.with("ed_cap_font_search_clr"),
                    Sense::click(),
                );
                let c = clr_r.center();
                let circle_bg = if clr_resp.hovered() {
                    Color32::from_rgb(0x4E, 0x4E, 0x54)
                } else {
                    Color32::from_rgb(0x36, 0x36, 0x3B)
                };
                ui.painter().circle_filled(c, 6.2, circle_bg);
                let clr_col = if clr_resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0x9C, 0x9C, 0xA4)
                };
                ui.painter().line_segment(
                    [Pos2::new(c.x - 2.4, c.y - 2.4), Pos2::new(c.x + 2.4, c.y + 2.4)],
                    Stroke::new(1.15, clr_col),
                );
                ui.painter().line_segment(
                    [Pos2::new(c.x + 2.4, c.y - 2.4), Pos2::new(c.x - 2.4, c.y + 2.4)],
                    Stroke::new(1.15, clr_col),
                );
                if clr_resp.clicked() {
                    ui_state.font_picker.search_query.clear();
                    ui_state.font_picker.scroll_y = 0.0;
                    ui_state.font_picker.keyboard_focus_name = None;
                }
            }

            // 2. `All` / `Commercial` compact capsule filter pills (`frame_002.png`: `30×22` & `76×22`).
            let pill_y = search_rect.max.y + 13.0;
            let pill_h = 22.0;
            let all_rect = Rect::from_min_size(Pos2::new(rect.min.x + 12.0, pill_y), Vec2::new(30.0, pill_h));
            let comm_rect = Rect::from_min_size(Pos2::new(all_rect.max.x + 8.0, pill_y), Vec2::new(76.0, pill_h));
            for (is_comm, pr, lbl) in [(false, all_rect, "All"), (true, comm_rect, "Commercial")] {
                let pr_resp = ui.interact(
                    pr,
                    egui::Id::NULL.with(("ed_cap_font_filter", is_comm)),
                    Sense::click(),
                );
                let active = ui_state.font_picker.commercial_only == is_comm;
                let bg = if active {
                    Color32::from_rgb(0x4F, 0x4F, 0x4F)
                } else if pr_resp.hovered() {
                    Color32::from_rgb(0x43, 0x43, 0x46)
                } else {
                    Color32::from_rgb(0x3A, 0x3A, 0x3A)
                };
                ui.painter().rect_filled(pr, CornerRadius::same(11), bg);
                cleartype_text.paint_center_w(
                    ui,
                    pr.center().round(),
                    lbl,
                    10.5,
                    CtWeight::Regular,
                    if active {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(0xA4, 0xA4, 0xAC)
                    },
                    bg,
                );
                if pr_resp.clicked() && ui_state.font_picker.commercial_only != is_comm {
                    ui_state.font_picker.commercial_only = is_comm;
                    ui_state.font_picker.scroll_y = 0.0;
                    ui_state.font_picker.keyboard_focus_name = None;
                }
            }

            // 3. Scrollable virtualized list (`y = +76 .. pop_h - 8`, no permanent dead arrow bars!).
            let list_rect = Rect::from_min_max(
                Pos2::new(rect.min.x, comm_rect.max.y + 8.0),
                Pos2::new(rect.max.x, rect.max.y - 8.0),
            );
            let favorite_indices = ui_state.font_picker.filtered_favorite_indices();
            let recent_indices = ui_state.font_picker.filtered_recent_indices();
            let preset_indices = ui_state.font_picker.filtered_preset_indices();
            let mut rows: Vec<FontPickerRow> = Vec::with_capacity(
                favorite_indices.len() + recent_indices.len() + preset_indices.len() + 3,
            );
            if !favorite_indices.is_empty() {
                rows.push(FontPickerRow::SectionHeader {
                    label: "Favorites",
                    expanded: ui_state.font_picker.favorites_expanded,
                    section: FontPickerSection::Favorites,
                });
                if ui_state.font_picker.favorites_expanded {
                    for catalog_idx in favorite_indices {
                        rows.push(FontPickerRow::FontEntry {
                            catalog_idx,
                            section: FontPickerSection::Favorites,
                        });
                    }
                }
            }
            if !recent_indices.is_empty() {
                rows.push(FontPickerRow::SectionHeader {
                    label: "Recently used",
                    expanded: ui_state.font_picker.recently_used_expanded,
                    section: FontPickerSection::RecentlyUsed,
                });
                if ui_state.font_picker.recently_used_expanded {
                    for catalog_idx in recent_indices {
                        rows.push(FontPickerRow::FontEntry {
                            catalog_idx,
                            section: FontPickerSection::RecentlyUsed,
                        });
                    }
                }
            }
            if !preset_indices.is_empty() || rows.is_empty() {
                rows.push(FontPickerRow::SectionHeader {
                    label: "Presets",
                    expanded: ui_state.font_picker.presets_expanded,
                    section: FontPickerSection::Presets,
                });
                if ui_state.font_picker.presets_expanded {
                    for &catalog_idx in &preset_indices {
                        rows.push(FontPickerRow::FontEntry {
                            catalog_idx,
                            section: FontPickerSection::Presets,
                        });
                    }
                }
            }

            // Keyboard Up / Down / Enter navigation (`VEFontSpinComboBox.qml:926-948`).
            let key_up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
            let key_down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
            let key_enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let font_row_indices: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| matches!(r, FontPickerRow::FontEntry { .. }).then_some(i))
                .collect();
            if (key_up || key_down) && !font_row_indices.is_empty() {
                let anchor_name = ui_state
                    .font_picker
                    .keyboard_focus_name
                    .as_deref()
                    .unwrap_or(&active_family);
                let cur_pos = font_row_indices
                    .iter()
                    .position(|&ri| {
                        matches!(
                            &rows[ri],
                            FontPickerRow::FontEntry { catalog_idx, .. }
                                if ui_state.font_picker.catalog[*catalog_idx]
                                    .name
                                    .eq_ignore_ascii_case(anchor_name)
                        )
                    })
                    .unwrap_or(0);
                let next_pos = ::timeline::step_font_index(
                    cur_pos,
                    font_row_indices.len(),
                    if key_down { 1 } else { -1 },
                );
                let target_ri = font_row_indices[next_pos];
                if let FontPickerRow::FontEntry { catalog_idx, .. } = &rows[target_ri] {
                    ui_state.font_picker.keyboard_focus_name =
                        Some(ui_state.font_picker.catalog[*catalog_idx].name.clone());
                    let row_top: f32 = rows[..target_ri].iter().map(FontPickerRow::height).sum();
                    let row_bot = row_top + ::timeline::FONT_PICKER_ROW_HEIGHT;
                    if row_top < ui_state.font_picker.scroll_y {
                        ui_state.font_picker.scroll_y = row_top;
                    } else if row_bot > ui_state.font_picker.scroll_y + list_rect.height() {
                        ui_state.font_picker.scroll_y = (row_bot - list_rect.height()).max(0.0);
                    }
                }
            }
            if key_enter {
                if let Some(ref kname) = ui_state.font_picker.keyboard_focus_name {
                    chosen_font = Some(kname.clone());
                } else if let Some(ref hname) = ui_state.font_picker.hovered_preview_font {
                    chosen_font = Some(hname.clone());
                }
            }

            let total_h: f32 = rows.iter().map(FontPickerRow::height).sum();
            let max_scroll = (total_h - list_rect.height()).max(0.0);

            // Process right-edge CapCut `Fusion/ScrollBar.qml` (`width: 6`, `padding: 2` -> `10px`
            // control track, `minimumSize: width / height` -> `10px` min pill height, `Qt.ArrowCursor`)
            // BEFORE rendering rows so dragging has zero 1-frame lag, preserves exact grab offset,
            // never overlaps the `☆` star column, and tracks smoothly outside the popup.
            let sb_w = ::timeline::FONT_PICKER_SCROLLBAR_WIDTH;
            let sb_pad = ::timeline::FONT_PICKER_SCROLLBAR_PADDING;
            let sb_ctrl_w = sb_w + sb_pad * 2.0; // 10.0px
            let mut sb_visual_info: Option<(Rect, bool)> = None;
            if max_scroll > 0.5 {
                let track_h = (list_rect.height() - sb_pad * 2.0).max(sb_ctrl_w);
                let track_hit = Rect::from_min_max(
                    Pos2::new(rect.max.x - sb_ctrl_w, list_rect.min.y + sb_pad),
                    Pos2::new(rect.max.x + 2.0, list_rect.max.y - sb_pad),
                );
                let sb_resp = ui.interact(
                    track_hit,
                    egui::Id::NULL.with("ed_cap_font_scrollbar"),
                    Sense::click_and_drag(),
                );
                let (cur_thumb_off, thumb_h) = ::timeline::compute_font_scrollbar_thumb(
                    list_rect.height(),
                    total_h,
                    track_h,
                    ui_state.font_picker.scroll_y,
                );
                let primary_down = ui.input(|i| i.pointer.primary_down());
                let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
                let ptr_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));

                let pressed_on_track =
                    primary_pressed && ptr_pos.is_some_and(|p| track_hit.contains(p));
                if !ui_state.font_picker.scrollbar_dragging
                    && (pressed_on_track
                        || sb_resp.drag_started()
                        || (sb_resp.is_pointer_button_down_on() && primary_down))
                {
                    ui_state.font_picker.scrollbar_dragging = true;
                    if let Some(p) = ptr_pos {
                        let thumb_top = track_hit.min.y + cur_thumb_off;
                        let thumb_bot = thumb_top + thumb_h;
                        // 4px vertical tolerance around the 10px pill prevents jump on grab.
                        ui_state.font_picker.scrollbar_drag_offset =
                            if p.y >= thumb_top - 4.0 && p.y <= thumb_bot + 4.0 {
                                (p.y - thumb_top).clamp(0.0, thumb_h)
                            } else {
                                thumb_h * 0.5
                            };
                    } else {
                        ui_state.font_picker.scrollbar_drag_offset = thumb_h * 0.5;
                    }
                }
                if !primary_down {
                    ui_state.font_picker.scrollbar_dragging = false;
                }
                if ui_state.font_picker.scrollbar_dragging || sb_resp.dragged() || sb_resp.clicked() {
                    if let Some(p) = ptr_pos {
                        let usable = (track_h - thumb_h).max(1.0);
                        let grab = if ui_state.font_picker.scrollbar_dragging {
                            ui_state.font_picker.scrollbar_drag_offset
                        } else {
                            thumb_h * 0.5
                        };
                        let frac = ((p.y - grab - track_hit.min.y) / usable).clamp(0.0, 1.0);
                        ui_state.font_picker.scroll_y = (frac * max_scroll).clamp(0.0, max_scroll);
                    }
                }
                let active_sb = sb_resp.hovered() || ui_state.font_picker.scrollbar_dragging;
                if active_sb {
                    // Exact CapCut `Fusion/ScrollBar.qml` (`Qt.ArrowCursor`): normal arrow on hover & drag.
                    ui.ctx().set_cursor_icon(CursorIcon::Default);
                }
                let (new_thumb_off, new_thumb_h) = ::timeline::compute_font_scrollbar_thumb(
                    list_rect.height(),
                    total_h,
                    track_h,
                    ui_state.font_picker.scroll_y,
                );
                // Exact CapCut `Fusion/ScrollBar.qml`: `6px` wide pill at `right - 8 .. right - 2`.
                let visual_rect = Rect::from_min_size(
                    Pos2::new(
                        rect.max.x - sb_w - sb_pad,
                        (track_hit.min.y + new_thumb_off).round(),
                    ),
                    Vec2::new(sb_w, new_thumb_h.round()),
                );
                sb_visual_info = Some((visual_rect, ui_state.font_picker.scrollbar_dragging));
            } else {
                ui_state.font_picker.scrollbar_dragging = false;
            }

            let pending_dy = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_cap_font_pending_wheel_dy")))
                .unwrap_or(0.0);
            let wheel_dy = if pending_dy.abs() > 0.01 {
                pending_dy
            } else if ui.input(|i| {
                i.pointer
                    .latest_pos()
                    .or_else(|| i.pointer.interact_pos())
                    .is_some_and(|p| rect.contains(p))
            }) {
                ui.input(|i| i.smooth_scroll_delta.y)
            } else {
                0.0
            };
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::NULL.with("ed_cap_font_pending_wheel_dy"), 0.0_f32);
            });
            if !ui_state.font_picker.scrollbar_dragging && wheel_dy.abs() > 0.01 {
                ui_state.font_picker.scroll_y =
                    (ui_state.font_picker.scroll_y - wheel_dy).clamp(0.0, max_scroll);
            } else {
                ui_state.font_picker.scroll_y =
                    ui_state.font_picker.scroll_y.clamp(0.0, max_scroll);
            }
            if let Some((ref mut vr, _)) = sb_visual_info
                && max_scroll > 0.5
            {
                let track_h = (list_rect.height() - sb_pad * 2.0).max(sb_ctrl_w);
                let (off, th) = ::timeline::compute_font_scrollbar_thumb(
                    list_rect.height(),
                    total_h,
                    track_h,
                    ui_state.font_picker.scroll_y,
                );
                let y0 = (list_rect.min.y + sb_pad + off).round();
                *vr = Rect::from_min_size(Pos2::new(vr.min.x, y0), Vec2::new(vr.width(), th.round()));
            }
            let scroll_y = ui_state.font_picker.scroll_y;
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            let mut toggle_favorites = false;
            let mut toggle_recent = false;
            let mut toggle_presets = false;
            let mut download_font: Option<String> = None;
            let mut toggle_star_font: Option<String> = None;
            let mut first_vis_row_idx: Option<usize> = None;
            let mut last_vis_row_idx: Option<usize> = None;
            let sb_dragging_now = ui_state.font_picker.scrollbar_dragging;

            if preset_indices.is_empty() && rows.len() <= 1 {
                cleartype_text.paint_center_w(
                    ui,
                    list_rect.center().round(),
                    "No matching fonts",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x88, 0x88, 0x90),
                    pop_bg,
                );
            } else {
                let catalog = &ui_state.font_picker.catalog;
                let preview_textures = &mut ui_state.font_picker.preview_textures;
                let favorites = &ui_state.font_picker.favorites;
                let downloaded_presets = &ui_state.font_picker.downloaded_presets;
                let kb_focus_name = ui_state.font_picker.keyboard_focus_name.as_deref();

                ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                    ui.set_clip_rect(list_rect);
                    // Rows span `rect.min.x + 8 .. rect.max.x - 11`, leaving a clean `10px` right gutter for the scrollbar with zero overlap.
                    let row_min_x = rect.min.x + 8.0;
                    let row_max_x = (rect.max.x - sb_ctrl_w - 1.0).max(row_min_x + 120.0);
                    let mut cur_y = list_rect.min.y - scroll_y;
                    for (idx, item) in rows.iter().enumerate() {
                        let rh = item.height();
                        let ry = cur_y;
                        cur_y += rh;
                        if ry + rh < list_rect.min.y || ry > list_rect.max.y {
                            continue;
                        }
                        if first_vis_row_idx.is_none() {
                            first_vis_row_idx = Some(idx);
                        }
                        last_vis_row_idx = Some(idx);

                        let rr = Rect::from_min_max(Pos2::new(row_min_x, ry), Pos2::new(row_max_x, ry + rh));
                        let vis_rr = rr.intersect(list_rect);
                        if !vis_rr.is_positive() {
                            continue;
                        }
                        match item {
                            FontPickerRow::SectionHeader {
                                label,
                                expanded,
                                section,
                            } => {
                                let hdr_resp = ui.interact(
                                    vis_rr,
                                    egui::Id::NULL.with(("ed_cap_fam_hdr", *section)),
                                    Sense::click(),
                                );
                                let h_col = if !sb_dragging_now && hdr_resp.hovered() {
                                    Color32::from_rgb(0xBA, 0xBA, 0xC4)
                                } else {
                                    Color32::from_rgb(0x80, 0x80, 0x88)
                                };
                                let tx = (rect.min.x + 28.0).round();
                                let ty = (rr.center().y - 1.0).round();
                                let lbl_w = cleartype_text.measure_width(
                                    ui,
                                    label,
                                    10.5,
                                    CtWeight::Regular,
                                    h_col,
                                    pop_bg,
                                );
                                cleartype_text.paint_left_center_w(
                                    ui,
                                    Pos2::new(tx, ty),
                                    label,
                                    10.5,
                                    CtWeight::Regular,
                                    h_col,
                                    pop_bg,
                                );
                                // Exact CapCut Screenshot 1 filled small downward/right triangle next to section label.
                                let tri_c = Pos2::new((tx + lbl_w + 10.0).round(), ty);
                                let tri_pts = if *expanded {
                                    vec![
                                        Pos2::new(tri_c.x - 3.5, tri_c.y - 1.5),
                                        Pos2::new(tri_c.x + 3.5, tri_c.y - 1.5),
                                        Pos2::new(tri_c.x, tri_c.y + 2.5),
                                    ]
                                } else {
                                    vec![
                                        Pos2::new(tri_c.x - 1.5, tri_c.y - 3.5),
                                        Pos2::new(tri_c.x + 2.5, tri_c.y),
                                        Pos2::new(tri_c.x - 1.5, tri_c.y + 3.5),
                                    ]
                                };
                                ui.painter().add(egui::Shape::convex_polygon(
                                    tri_pts,
                                    h_col,
                                    Stroke::NONE,
                                ));
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(rect.min.x + 12.0, rr.max.y - 1.0),
                                        Pos2::new(rect.max.x - 24.0, rr.max.y - 1.0),
                                    ],
                                    Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x45)),
                                );
                                if !sb_dragging_now && hdr_resp.clicked() {
                                    match section {
                                        FontPickerSection::Favorites => toggle_favorites = true,
                                        FontPickerSection::RecentlyUsed => toggle_recent = true,
                                        FontPickerSection::Presets => toggle_presets = true,
                                    }
                                }
                            }
                            FontPickerRow::FontEntry {
                                catalog_idx,
                                section,
                            } => {
                                let entry = &catalog[*catalog_idx];
                                let downloaded =
                                    entry.has_local_font_file() || downloaded_presets.contains(&entry.name);
                                let show_dl = *section == FontPickerSection::Presets && entry.is_preset && !downloaded;
                                let is_fav = favorites.contains(&entry.name);

                                // Exact CapCut `VEFontSpinComboBoxItemView.qml` `16×16` star icon
                                // (`favoriteFalseBtn.svg` / `favoriteTrueBtn.svg`, centered at `max.x - 19.5`,
                                // ending at `max.x - 11.5`, cleanly separated from `10px` scrollbar).
                                let star_center_x = (rect.max.x - 19.5).round();
                                let star_r = Rect::from_center_size(
                                    Pos2::new(star_center_x, rr.center().y.round()),
                                    Vec2::splat(16.0),
                                );
                                let dl_r = Rect::from_center_size(
                                    Pos2::new((star_r.min.x - 11.0).round(), rr.center().y.round()),
                                    Vec2::splat(16.0),
                                );
                                let action_left_x = if show_dl { dl_r.min.x } else { star_r.min.x };
                                let click_rr = Rect::from_min_max(
                                    rr.min,
                                    Pos2::new(action_left_x.max(rr.min.x + 20.0), rr.max.y),
                                )
                                .intersect(list_rect);

                                let row_resp = if click_rr.is_positive() {
                                    ui.interact(
                                        click_rr,
                                        egui::Id::NULL.with(("ed_cap_fam_opt", *section, idx)),
                                        Sense::click(),
                                    )
                                } else {
                                    continue;
                                };
                                let star_vis = star_r.intersect(list_rect);
                                let star_resp = star_vis.is_positive().then(|| {
                                    ui.interact(
                                        star_vis,
                                        egui::Id::NULL.with(("ed_cap_fam_star", *section, idx)),
                                        Sense::click(),
                                    )
                                });
                                let dl_resp = (show_dl && dl_r.intersect(list_rect).is_positive()).then(|| {
                                    ui.interact(
                                        dl_r.intersect(list_rect),
                                        egui::Id::NULL.with(("ed_cap_fam_dl", idx)),
                                        Sense::click(),
                                    )
                                });

                                let kb_focused = kb_focus_name
                                    .is_some_and(|n| n.eq_ignore_ascii_case(&entry.name));
                                let any_hovered = !sb_dragging_now
                                    && (row_resp.hovered()
                                        || star_resp.as_ref().is_some_and(egui::Response::hovered)
                                        || dl_resp.as_ref().is_some_and(egui::Response::hovered));
                                if any_hovered {
                                    frame_hovered_font = Some(entry.name.clone());
                                    super::font_catalog::ensure_caption_font_loaded(
                                        ui.ctx(),
                                        &entry.name,
                                        false,
                                    );
                                }
                                let bg = if any_hovered || kb_focused {
                                    let c = Color32::from_rgb(0x40, 0x40, 0x43);
                                    ui.painter().rect_filled(rr, CornerRadius::same(4), c);
                                    c
                                } else {
                                    pop_bg
                                };

                                let sel = active_family.eq_ignore_ascii_case(&entry.name);
                                if sel {
                                    let pick_r = Rect::from_center_size(
                                        Pos2::new((rect.min.x + 22.0).round(), rr.center().y.round()),
                                        Vec2::splat(28.0),
                                    );
                                    ui.painter().image(
                                        editor_icons.font_pick_check.id(),
                                        pick_r,
                                        uv,
                                        Color32::WHITE,
                                    );
                                }

                                // Exact CapCut `VEFontSpinComboBoxItemView.qml` columns:
                                // `fontNameImage` starts at `popup.left + 35` (centers glyphs at `+76.5`),
                                // Windows / `System` text starts at `popup.left + 40`.
                                let img_x = (rect.min.x + 35.0).round();
                                let text_x = (rect.min.x + 40.0).round();
                                let center_y = rr.center().y.round();
                                let fg = if sel || any_hovered {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(0xE8, 0xE8, 0xEE)
                                };
                                let label_right_x = paint_font_picker_row_label(
                                    ui,
                                    cleartype_text,
                                    preview_textures,
                                    entry,
                                    img_x,
                                    text_x,
                                    center_y,
                                    fg,
                                    bg,
                                    action_left_x,
                                    uv,
                                );

                                if entry.is_pro {
                                    let badge_x = (label_right_x + 2.0).round();
                                    if badge_x + 11.0 <= action_left_x {
                                        let badge_r = Rect::from_min_size(
                                            Pos2::new(badge_x, (center_y - 5.5).round()),
                                            Vec2::splat(11.0),
                                        );
                                        ui.painter().image(
                                            editor_icons.proj_vip_diamond.id(),
                                            badge_r,
                                            uv,
                                            Color32::WHITE,
                                        );
                                    }
                                }

                                if let Some(ref dr) = dl_resp {
                                    ui.painter().image(
                                        editor_icons.font_download.id(),
                                        dl_r,
                                        uv,
                                        Color32::WHITE,
                                    );
                                    if !sb_dragging_now && dr.clicked() {
                                        download_font = Some(entry.name.clone());
                                    }
                                }
                                if let Some(ref sr) = star_resp {
                                    let star_tex = if is_fav {
                                        &editor_icons.font_fav_true
                                    } else {
                                        &editor_icons.font_fav_false
                                    };
                                    ui.painter().image(star_tex.id(), star_r, uv, Color32::WHITE);
                                    if !sb_dragging_now && sr.clicked() {
                                        toggle_star_font = Some(entry.name.clone());
                                    }
                                }
                                if !sb_dragging_now && row_resp.clicked() {
                                    chosen_font = Some(entry.name.clone());
                                }
                            }
                        }
                    }
                });

                // Prefetch WIC `fontImage` graphics for 6 rows above & below the visible viewport.
                if let (Some(first), Some(last)) = (first_vis_row_idx, last_vis_row_idx) {
                    let pre_lo = first.saturating_sub(6);
                    let pre_hi = (last + 6).min(rows.len().saturating_sub(1));
                    for ri in pre_lo..=pre_hi {
                        if (first..=last).contains(&ri) {
                            continue;
                        }
                        if let FontPickerRow::FontEntry { catalog_idx, .. } = &rows[ri] {
                            let entry = &catalog[*catalog_idx];
                            if !entry.preview_image_path.is_empty() && !entry.effect_id.is_empty() {
                                let _ = preview_textures.get_or_request(
                                    ui.ctx(),
                                    &entry.effect_id,
                                    &entry.preview_image_path,
                                );
                            }
                        }
                    }
                }
            }

            if toggle_favorites {
                ui_state.font_picker.favorites_expanded = !ui_state.font_picker.favorites_expanded;
            }
            if toggle_recent {
                ui_state.font_picker.recently_used_expanded =
                    !ui_state.font_picker.recently_used_expanded;
            }
            if toggle_presets {
                ui_state.font_picker.presets_expanded = !ui_state.font_picker.presets_expanded;
            }
            if let Some(dl_name) = download_font {
                ui_state.font_picker.downloaded_presets.insert(dl_name);
            }
            if let Some(star_name) = toggle_star_font {
                ui_state.font_picker.toggle_favorite(&star_name);
            }

            // Paint CapCut `Fusion/ScrollBar.qml` 6px rounded scrollbar pill (`#838383` mid / `#6E6E73` pressed).
            if let Some((visual_rect, pressed_sb)) = sb_visual_info {
                ui.painter().rect_filled(
                    visual_rect,
                    CornerRadius::same(3),
                    if pressed_sb {
                        Color32::from_rgb(0x6E, 0x6E, 0x73)
                    } else {
                        Color32::from_rgb(0x83, 0x83, 0x83)
                    },
                );
            }

            // CapCut `VEFontSpinComboBoxEx.qml:741-869` `scrollUpItem` (`upBtn.svg`, visible when
            // `!atYBeginning`) and `scrollDownItem` (`dnBtn.svg`, visible when `!atYEnd`).
            if max_scroll > 0.5 {
                let ptr_pos = ui.input(|i| i.pointer.latest_pos());
                let bar_w = (rect.width() - 24.0).max(40.0);
                if ui_state.font_picker.scroll_y > 0.5 {
                    let top_zone = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, list_rect.min.y),
                        Vec2::new(bar_w, 12.0),
                    );
                    ui.painter().rect_filled(top_zone, CornerRadius::same(4), pop_bg);
                    let icon_r = Rect::from_center_size(
                        Pos2::new(top_zone.center().x.round(), (top_zone.min.y + 8.0).round()),
                        Vec2::splat(8.0),
                    );
                    ui.painter()
                        .image(editor_icons.font_scroll_up.id(), icon_r, uv, Color32::WHITE);
                    if !sb_dragging_now && ptr_pos.is_some_and(|p| top_zone.contains(p)) {
                        ui_state.font_picker.scroll_y =
                            (ui_state.font_picker.scroll_y - 6.0).clamp(0.0, max_scroll);
                        ui.ctx().request_repaint();
                    }
                }
                if ui_state.font_picker.scroll_y < max_scroll - 0.5 {
                    let bot_zone = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, list_rect.max.y - 12.0),
                        Vec2::new(bar_w, 12.0),
                    );
                    ui.painter().rect_filled(bot_zone, CornerRadius::same(4), pop_bg);
                    let icon_r = Rect::from_center_size(
                        Pos2::new(bot_zone.center().x.round(), (bot_zone.max.y - 8.0).round()),
                        Vec2::splat(8.0),
                    );
                    ui.painter()
                        .image(editor_icons.font_scroll_down.id(), icon_r, uv, Color32::WHITE);
                    if !sb_dragging_now && ptr_pos.is_some_and(|p| bot_zone.contains(p)) {
                        ui_state.font_picker.scroll_y =
                            (ui_state.font_picker.scroll_y + 6.0).clamp(0.0, max_scroll);
                        ui.ctx().request_repaint();
                    }
                }
            }
        });

    // Update live hover preview (`itemHoverd()` / `itemLeaver()`) for real-time Player rendering.
    if frame_hovered_font.is_some() {
        ui_state.font_picker.keyboard_focus_name = None;
    }
    ui_state.font_picker.hovered_preview_font =
        frame_hovered_font.or_else(|| ui_state.font_picker.keyboard_focus_name.clone());

    if let Some(fam) = chosen_font {
        ui_state.font_picker.select_font(&fam);
        super::font_catalog::ensure_caption_font_loaded(ui.ctx(), &fam, false);
        if is_text {
            let prev = state.caption_clips.clone();
            if let Some(clip) = state.selected_text_clip_mut() {
                let ts = clip
                    .text_style
                    .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                ts.font_family = fam;
            }
            if state.caption_clips != prev {
                state.push_caption_undo_snapshot(prev);
            }
        } else {
            state.caption_style.font_family = fam;
        }
        close = true;
    }

    if close {
        ui_state.font_picker.open = false;
        ui_state.font_picker.hovered_preview_font = None;
        ui_state.font_picker.keyboard_focus_name = None;
        ui_state.font_picker.scrollbar_dragging = false;
    }
}

/// Paints CapCut 10.0's `16×22` `#3B3B3B` `VESpinBox` up/down stepper using exact REA
/// `new_color_table_upPull.svg` / `new_color_table_downPull.svg` (`14×8`, `1.75px` `#EBEBEB`)
/// with individual half hover feedback and Qt-style press-and-hold auto-repeat (`350ms` / `65ms`).
fn paint_up_down_stepper(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    bg: Color32,
    hover_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<i32> {
    let mid_y = rect.center().y.round();
    let top_r = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, mid_y));
    let bot_r = Rect::from_min_max(Pos2::new(rect.min.x, mid_y), rect.max);
    let tr = ui.interact(top_r, egui::Id::NULL.with((id_salt, 0)), Sense::click());
    let br = ui.interact(bot_r, egui::Id::NULL.with((id_salt, 1)), Sense::click());
    if tr.hovered() || br.hovered() || tr.is_pointer_button_down_on() || br.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    if tr.hovered() || tr.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            top_r,
            CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 },
            if tr.is_pointer_button_down_on() { Color32::from_rgb(0x2A, 0x2A, 0x2E) } else { hover_bg },
        );
    } else if br.hovered() || br.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            bot_r,
            CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 },
            if br.is_pointer_button_down_on() { Color32::from_rgb(0x2A, 0x2A, 0x2E) } else { hover_bg },
        );
    }
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let icon_x = (rect.center().x - 7.0).round();
    let up_icon_r = Rect::from_min_size(Pos2::new(icon_x, (rect.min.y + 2.0).round()), Vec2::new(14.0, 8.0));
    let dn_icon_r = Rect::from_min_size(Pos2::new(icon_x, (rect.min.y + 12.0).round()), Vec2::new(14.0, 8.0));
    ui.painter().image(
        editor_icons.text_spin_up.id(),
        up_icon_r,
        uv,
        if tr.hovered() { Color32::WHITE } else { Color32::from_rgb(0xE8, 0xE8, 0xEC) },
    );
    ui.painter().image(
        editor_icons.text_spin_down.id(),
        dn_icon_r,
        uv,
        if br.hovered() { Color32::WHITE } else { Color32::from_rgb(0xE8, 0xE8, 0xEC) },
    );

    // Qt `VESpinBox` press-and-hold auto-repeat (`350ms` initial delay, `65ms` interval).
    let hold_id = egui::Id::NULL.with((id_salt, "hold_repeat"));
    let now = ui.input(|i| i.time);
    let held_dir = if tr.is_pointer_button_down_on() {
        Some(1)
    } else if br.is_pointer_button_down_on() {
        Some(-1)
    } else {
        None
    };
    let mut fired: Option<i32> = None;
    let mut prev_repeated = false;
    if let Some(dir) = held_dir {
        let mut st = ui
            .ctx()
            .data(|d| d.get_temp::<(i32, f64, f64, bool)>(hold_id))
            .unwrap_or((dir, now, now, false));
        if st.0 != dir {
            st = (dir, now, now, false);
        } else if now - st.1 >= 0.35 && now - st.2 >= 0.065 {
            fired = Some(dir);
            st.2 = now;
            st.3 = true;
        }
        prev_repeated = st.3;
        ui.ctx().data_mut(|d| d.insert_temp(hold_id, st));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    } else {
        if let Some(st) = ui.ctx().data(|d| d.get_temp::<(i32, f64, f64, bool)>(hold_id)) {
            prev_repeated = st.3;
            ui.ctx().data_mut(|d| d.remove::<(i32, f64, f64, bool)>(hold_id));
        }
    }
    if fired.is_some() {
        fired
    } else if !prev_repeated && tr.clicked() {
        Some(1)
    } else if !prev_repeated && br.clicked() {
        Some(-1)
    } else {
        None
    }
}

/// Paints a CapCut `VESpinBox` (`#1C1C1C` integer input field + `#3B3B3B` `16×22` REA SVG stepper)
/// with click-to-edit select-all, Escape cancel, Enter/blur commit, Up/Down keys, and auto-repeat.
#[allow(clippy::too_many_arguments)]
fn paint_compact_int_stepper(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    value: i32,
    min: i32,
    max: i32,
    suffix: &str,
    box_bg: Color32,
    step_bg: Color32,
    step_hover: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
) -> Option<i32> {
    let step_w = 16.0;
    let step_gap = 2.0;
    let box_r = Rect::from_min_size(
        rect.min,
        Vec2::new((rect.width() - step_w - step_gap).max(32.0), rect.height()),
    );
    let step_r = Rect::from_min_size(
        Pos2::new(rect.max.x - step_w, rect.min.y),
        Vec2::new(step_w, rect.height()),
    );

    let mut out: Option<i32> = None;
    let ed_id = egui::Id::NULL.with((id_salt, "buf"));
    let active_id = egui::Id::NULL.with((id_salt, "editing"));
    ui.painter().rect_filled(box_r, CornerRadius::same(4), box_bg);

    let mut editing = ui.ctx().data(|d| d.get_temp::<bool>(active_id)).unwrap_or(false);
    if editing {
        let mut txt = ui
            .ctx()
            .data(|d| d.get_temp::<String>(ed_id))
            .unwrap_or_else(|| format!("{value}{suffix}"));
        let ed_inner = box_r.shrink2(Vec2::new(4.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ed_inner));
        let resp = child.centered_and_justified(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut txt)
                    .id(ed_id)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::CENTER_CENTER)
                    .font(egui::FontId::new(11.5, egui::FontFamily::Proportional))
                    .text_color(Color32::WHITE)
                    .desired_width(ed_inner.width()),
            )
        });
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let commit = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.inner.lost_focus();
        if cancel {
            editing = false;
        } else if commit {
            if let Ok(parsed) = txt.trim().trim_end_matches(suffix).trim().parse::<i32>() {
                let clamped = parsed.clamp(min, max);
                if clamped != value {
                    out = Some(clamped);
                }
            }
            editing = false;
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            let clamped = (value + 1).clamp(min, max);
            txt = format!("{clamped}{suffix}");
            if clamped != value {
                out = Some(clamped);
            }
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            let clamped = (value - 1).clamp(min, max);
            txt = format!("{clamped}{suffix}");
            if clamped != value {
                out = Some(clamped);
            }
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(ed_id, txt);
            d.insert_temp(active_id, editing);
        });
    } else {
        let hit = ui.interact(box_r, egui::Id::NULL.with((id_salt, "box_hit")), Sense::click());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
        let disp = format!("{value}{suffix}");
        cleartype_text.paint_center_w(
            ui,
            box_r.center().round(),
            &disp,
            11.5,
            CtWeight::Regular,
            Color32::WHITE,
            box_bg,
        );
        if hit.clicked() {
            let len = disp.chars().count();
            ui.ctx().data_mut(|d| {
                d.insert_temp(ed_id, disp);
                d.insert_temp(active_id, true);
            });
            let mut ts = egui::TextEdit::load_state(ui.ctx(), ed_id).unwrap_or_default();
            ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
            ts.store(ui.ctx(), ed_id);
            ui.ctx().memory_mut(|m| m.request_focus(ed_id));
        }
    }

    if let Some(dir) = paint_up_down_stepper(ui, step_r, id_salt, step_bg, step_hover, editor_icons) {
        let clamped = (value + dir).clamp(min, max);
        if clamped != value {
            out = Some(clamped);
            ui.ctx().data_mut(|d| d.insert_temp(active_id, false));
        }
    }
    out
}

/// Paints CapCut `VEColorComboBox` (`84×22`, `radius: 4`, borderless `64×18` `radius: 2` color swatch
/// + `downPull.svg` / `upPull.svg` right dropdown arrow reflecting popup open state).
#[allow(clippy::too_many_arguments)]
fn paint_color_swatch_combo(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    rgba: [u8; 4],
    popup_open: bool,
    bg: Color32,
    hover_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> bool {
    let resp = ui.interact(rect, egui::Id::NULL.with(id_salt), Sense::click());
    let frame_bg = if resp.hovered() || popup_open {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        hover_bg
    } else {
        bg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(4), frame_bg);
    // CapCut `VEColorComboBox`: `width: 64`, `height: 18`, `radius: 2`, `leftMargin: 2`, `topMargin: 2` (no border).
    let swatch_w = (rect.width() - 20.0).max(18.0);
    let swatch_r = Rect::from_min_size(
        Pos2::new(rect.min.x + 2.0, rect.min.y + 2.0),
        Vec2::new(swatch_w, (rect.height() - 4.0).max(6.0)),
    );
    ui.painter().rect_filled(
        swatch_r,
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]),
    );
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let arrow_r = Rect::from_center_size(
        Pos2::new((rect.max.x - 9.0).round(), rect.center().y.round()),
        Vec2::new(14.0, 8.0),
    );
    let arrow_tex = if popup_open {
        editor_icons.text_spin_up.id()
    } else {
        editor_icons.text_color_chevron.id()
    };
    ui.painter().image(
        arrow_tex,
        arrow_r,
        uv,
        if resp.hovered() || popup_open {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xEB, 0xEB, 0xEB)
        },
    );
    resp.clicked()
}

/// Paints CapCut 10.0's full floating Color Picker `LVPopupWindow` (`240×385` `#262626`)
/// and returns `(picked_rgba, should_close, pointer_over_popup)`.
fn show_color_picker_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    slot: u8,
    current_rgba: [u8; 4],
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
) -> (Option<[u8; 4]>, bool, bool) {
    super::color_picker_ui::show_capcut_color_picker_popup(
        ui,
        anchor,
        slot,
        current_rgba,
        cleartype_text,
        editor_icons,
    )
}

/// Action returned by CapCut 10.0's right-side `VEKeyFrame` `< ◇ >` cluster.
#[derive(Debug, Clone, Copy, Default)]
struct KeyframeClusterAction {
    prev_clicked: bool,
    toggle_clicked: bool,
    next_clicked: bool,
}

/// Paints CapCut 10.0's `VEKeyFrame` `< ◇ >` cluster using exact REA SVGs (`left_active`/`noactive`,
/// `addpoint_unhovered`/`hovered` with `+`, `added_unhovered`/`hovered` with `-`, `right_active`/`noactive`).
#[allow(clippy::too_many_arguments)]
fn paint_keyframe_cluster_live(
    ui: &mut egui::Ui,
    right_x: f32,
    center_y: f32,
    id_salt: &str,
    has_current: bool,
    has_prev: bool,
    has_next: bool,
    editor_icons: &EditorIconTextures,
) -> KeyframeClusterAction {
    paint_keyframe_cluster_live_ex(
        ui,
        right_x,
        center_y,
        id_salt,
        has_current,
        has_prev,
        has_next,
        true,
        editor_icons,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_keyframe_cluster_live_ex(
    ui: &mut egui::Ui,
    right_x: f32,
    center_y: f32,
    id_salt: &str,
    has_current: bool,
    has_prev: bool,
    has_next: bool,
    enabled: bool,
    editor_icons: &EditorIconTextures,
) -> KeyframeClusterAction {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let cy = center_y.round();
    let prev_r = Rect::from_center_size(Pos2::new((right_x - 28.0).round(), cy), Vec2::new(10.0, 16.0));
    let dia_r = Rect::from_center_size(Pos2::new((right_x - 16.0).round(), cy), Vec2::new(14.0, 17.0));
    let next_r = Rect::from_center_size(Pos2::new((right_x - 4.0).round(), cy), Vec2::new(10.0, 16.0));

    let left_icon_r = Rect::from_center_size(prev_r.center(), Vec2::new(6.0, 16.0));
    let dia_icon_r = Rect::from_center_size(dia_r.center(), Vec2::new(12.0, 17.0));
    let right_icon_r = Rect::from_center_size(next_r.center(), Vec2::new(6.0, 16.0));

    if !enabled {
        // Exact CapCut `VEKeyFrame { keyFrameEnabled: false }` (e.g. `Shadow > Distance` & `Angle`):
        // dimmed non-interactive `< ◇ >` cluster matching `cbf26050.png` & `59eac084.png`.
        let dim = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 96);
        ui.painter()
            .image(editor_icons.kf_left_inactive.id(), left_icon_r, uv, dim);
        ui.painter()
            .image(editor_icons.kf_add_unhovered.id(), dia_icon_r, uv, dim);
        ui.painter()
            .image(editor_icons.kf_right_inactive.id(), right_icon_r, uv, dim);
        return KeyframeClusterAction {
            prev_clicked: false,
            toggle_clicked: false,
            next_clicked: false,
        };
    }

    let prev_resp = ui.interact(prev_r, egui::Id::NULL.with((id_salt, "prev")), Sense::click());
    let dia_resp = ui.interact(dia_r, egui::Id::NULL.with(id_salt), Sense::click());
    let next_resp = ui.interact(next_r, egui::Id::NULL.with((id_salt, "next")), Sense::click());

    if (prev_resp.hovered() && has_prev)
        || dia_resp.hovered()
        || (next_resp.hovered() && has_next)
    {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let left_tex = if has_prev {
        editor_icons.kf_left_active.id()
    } else {
        editor_icons.kf_left_inactive.id()
    };
    ui.painter().image(
        left_tex,
        left_icon_r,
        uv,
        if has_prev && prev_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xEB, 0xEB, 0xEB) },
    );

    let dia_tex = match (has_current, dia_resp.hovered()) {
        (true, true) => editor_icons.kf_added_hovered.id(),
        (true, false) => editor_icons.kf_added_unhovered.id(),
        (false, true) => editor_icons.kf_add_hovered.id(),
        (false, false) => editor_icons.kf_add_unhovered.id(),
    };
    ui.painter().image(dia_tex, dia_icon_r, uv, Color32::WHITE);

    let right_tex = if has_next {
        editor_icons.kf_right_active.id()
    } else {
        editor_icons.kf_right_inactive.id()
    };
    ui.painter().image(
        right_tex,
        right_icon_r,
        uv,
        if has_next && next_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xEB, 0xEB, 0xEB) },
    );

    if has_prev {
        let _ = prev_resp.clone().on_hover_text("Previous keyframe");
    }
    let _ = dia_resp
        .clone()
        .on_hover_text(if has_current { "Delete keyframe" } else { "Add keyframe" });
    if has_next {
        let _ = next_resp.clone().on_hover_text("Next keyframe");
    }

    KeyframeClusterAction {
        prev_clicked: has_prev && prev_resp.clicked(),
        toggle_clicked: dia_resp.clicked(),
        next_clicked: has_next && next_resp.clicked(),
    }
}

/// Paints CapCut 10.0's 6-mode `Alignment` bar (`item_9d18cfa.qml:964-1058`: uniform `#3B3B3B`
/// `208×22` pill, `leftMargin: 6`, `spacing: 8`, 6 × `14×14` REA SVGs switching from default
/// `0.5` opacity to crisp bright `0.9` selected white with zero inner cell box).
fn paint_alignment_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    active: CaptionTextAlignment,
    bg: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<CaptionTextAlignment> {
    let modes: [(CaptionTextAlignment, egui::TextureId, egui::TextureId, &str); 6] = [
        (
            CaptionTextAlignment::Left,
            editor_icons.text_align_left_sel.id(),
            editor_icons.text_align_left_def.id(),
            "Align left",
        ),
        (
            CaptionTextAlignment::Center,
            editor_icons.text_align_hcenter_sel.id(),
            editor_icons.text_align_hcenter_def.id(),
            "Align center",
        ),
        (
            CaptionTextAlignment::Right,
            editor_icons.text_align_right_sel.id(),
            editor_icons.text_align_right_def.id(),
            "Align right",
        ),
        (
            CaptionTextAlignment::VerticalLeft,
            editor_icons.text_align_vtop_sel.id(),
            editor_icons.text_align_vtop_def.id(),
            "Vertical align top",
        ),
        (
            CaptionTextAlignment::VerticalCenter,
            editor_icons.text_align_vcenter_sel.id(),
            editor_icons.text_align_vcenter_def.id(),
            "Vertical align center",
        ),
        (
            CaptionTextAlignment::VerticalRight,
            editor_icons.text_align_vbottom_sel.id(),
            editor_icons.text_align_vbottom_def.id(),
            "Vertical align bottom",
        ),
    ];
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    let pad_x = (rect.width() * (6.0 / 208.0)).clamp(2.0, 6.0);
    let inner_w = (rect.width() - pad_x * 2.0).max(60.0);
    let slot_step = inner_w / 6.0;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut selected: Option<CaptionTextAlignment> = None;

    for (i, &(mode, sel_tex, def_tex, tip)) in modes.iter().enumerate() {
        let cr = Rect::from_min_max(
            Pos2::new((rect.min.x + pad_x + (i as f32) * slot_step).round(), rect.min.y),
            Pos2::new(
                if i == 5 {
                    rect.max.x - pad_x
                } else {
                    (rect.min.x + pad_x + ((i + 1) as f32) * slot_step).round()
                },
                rect.max.y,
            ),
        );
        let resp = ui.interact(cr, egui::Id::NULL.with(("ed_cap_align_btn", i)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let is_act = active == mode;
        let tex = if is_act || resp.hovered() { sel_tex } else { def_tex };
        let tint = if is_act {
            Color32::WHITE
        } else if resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 215)
        } else {
            Color32::WHITE
        };
        let icon_r = Rect::from_center_size(cr.center().round(), Vec2::splat(14.0));
        ui.painter().image(tex, icon_r, uv, tint);
        let _ = resp.clone().on_hover_text(tip);
        if resp.clicked() {
            selected = Some(mode);
        }
    }
    selected
}

/// Paints the 7-column collapsible `Preset style` thumbnail grid (`⊘` clear + 22 `TEXT_PRESET_STYLES`
/// cards) matching CapCut 10.0 `TextPresetPanel.qml` 1:1 (`40×40` `r=8` square cards, `10px` row
/// spacing, collapsed Row 2 peek masked with `new_color_table_defaultStyleItemMask.svg` linear fade +
/// centered `12×12` `▾`/`▴` triangle bar) and returns `(height_consumed, Option<Option<usize>>)`.
fn paint_preset_style_grid(
    ui: &mut egui::Ui,
    origin: Pos2,
    inner_w: f32,
    active_index: Option<usize>,
    clip_bounds: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> (f32, Option<Option<usize>>) {
    let expand_id = egui::Id::NULL.with("ed_cap_preset_styles_expanded");
    let mut expanded = ui.ctx().data(|d| d.get_temp::<bool>(expand_id)).unwrap_or(false);

    const COLS: usize = 7;
    const GAP_Y: f32 = 10.0;
    let total_items = 1 + TEXT_PRESET_STYLES.len(); // 23 cards (`⊘` + 22 styled cards)
    let total_rows = total_items.div_ceil(COLS);
    let need_unfold = total_rows > 2;
    let collapsed = need_unfold && !expanded;

    // Exact CapCut `TextPresetPanel.qml` `styleIconSize: 40`, distributed evenly across `inner_w`.
    let (card_sz, gap_x) = if inner_w >= 316.0 {
        let sz = 40.0_f32;
        let gx = ((inner_w - (COLS as f32) * sz) / ((COLS - 1) as f32)).clamp(6.0, 16.0);
        (sz, gx)
    } else {
        let sz = ((inner_w - ((COLS - 1) as f32) * 6.0) / (COLS as f32))
            .floor()
            .clamp(28.0, 40.0);
        let gx = ((inner_w - (COLS as f32) * sz) / ((COLS - 1) as f32)).max(4.0);
        (sz, gx)
    };

    let preset_thumbs = super::preset_style_thumbs::preset_style_textures(ui.ctx());
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let visible_items = if collapsed {
        (COLS * 2).min(total_items)
    } else {
        total_items
    };
    let mut picked: Option<Option<usize>> = None;

    for idx in 0..visible_items {
        let r = idx / COLS;
        let c = idx % COLS;
        let cr = Rect::from_min_size(
            Pos2::new(
                (origin.x + (c as f32) * (card_sz + gap_x)).round(),
                (origin.y + (r as f32) * (card_sz + GAP_Y)).round(),
            ),
            Vec2::splat(card_sz),
        );
        let vis = cr.intersect(clip_bounds);
        if !vis.is_positive() {
            continue;
        }
        // In CapCut `TextPresetPanel.qml`, Row 1 tiles (`r == 1`) are masked by `maskImg` while
        // collapsed (`__focusable = false`); clicking the faded peek strip expands the grid.
        let tile_interactive = !(collapsed && r >= 1);
        let (hovered, clicked) = if tile_interactive {
            let resp = ui.interact(
                vis,
                egui::Id::NULL.with(("ed_cap_preset_tile", idx)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            (resp.hovered(), resp.clicked())
        } else {
            (false, false)
        };

        if idx == 0 {
            let selected = active_index.is_none();
            // `LVColor.Fill_Background_Level5` (`#3B3B3B`) + centered `24×24` `ic_no_n.svg`.
            ui.painter()
                .rect_filled(cr, CornerRadius::same(8), Color32::from_rgb(0x3B, 0x3B, 0x3B));
            let icon_sz = (card_sz * 0.60).round().clamp(18.0, 24.0);
            let icon_r = Rect::from_center_size(cr.center().round(), Vec2::splat(icon_sz));
            ui.painter()
                .image(editor_icons.preset_style_none.id(), icon_r, uv, Color32::WHITE);
            paint_preset_style_card_border(ui.painter(), cr, selected, hovered);
            if clicked {
                picked = Some(None);
            }
        } else {
            let spec_idx = idx - 1;
            let selected = active_index == Some(spec_idx);
            if let Some(tex) = preset_thumbs.get(spec_idx) {
                ui.painter().image(tex.id(), cr, uv, Color32::WHITE);
            }
            paint_preset_style_card_border(ui.painter(), cr, selected, hovered);
            if clicked {
                picked = Some(Some(spec_idx));
            }
        }
    }

    if collapsed {
        // Exact CapCut `TextPresetPanel.qml` `maskImg` (`new_color_table_defaultStyleItemMask.svg`):
        // sits at `topMargin: styleIconSize + 10` (`+50px`), `height: styleIconSize + 2` (`42px`),
        // fading smoothly from `panel_bg` alpha `0 -> 255` over top `51.8%` and solid `panel_bg`
        // over bottom `48.2%`, with centered `12×12` `defaultStyleUnfold.svg` (`▾`) at `topMargin: 24`.
        let mask_y = (origin.y + card_sz + GAP_Y).round();
        let mask_h = card_sz + 2.0;
        let mask_r = Rect::from_min_size(
            Pos2::new(origin.x - 1.0, mask_y),
            Vec2::new(inner_w + 2.0, mask_h),
        );
        paint_preset_style_fade_mask(ui.painter(), mask_r, panel_bg);

        let hit_r = Rect::from_min_size(Pos2::new(origin.x, mask_y), Vec2::new(inner_w, mask_h));
        let vis_tog = hit_r.intersect(clip_bounds);
        let mut hovered_tog = false;
        if vis_tog.is_positive() {
            let tr = ui.interact(
                vis_tog,
                egui::Id::NULL.with("ed_cap_preset_tog"),
                Sense::click(),
            );
            hovered_tog = tr.hovered();
            if hovered_tog {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if tr.clicked() {
                expanded = true;
                ui.ctx().data_mut(|d| d.insert_temp(expand_id, expanded));
            }
        }
        let arrow_tint = if hovered_tog {
            Color32::from_rgb(0xB8, 0xB8, 0xB8)
        } else {
            Color32::from_rgb(0x80, 0x80, 0x80)
        };
        let arrow_r = Rect::from_min_size(
            Pos2::new((origin.x + inner_w * 0.5 - 6.0).round(), (mask_y + 24.0).round()),
            Vec2::splat(12.0),
        );
        ui.painter()
            .image(editor_icons.preset_style_unfold.id(), arrow_r, uv, arrow_tint);

        // `TextPresetPanel.qml` L67: `styleIconSize * 2 + rowSpacing (16)` -> `96px` at `40px` tiles.
        (card_sz * 2.0 + 16.0, picked)
    } else {
        let grid_h =
            (total_rows as f32) * card_sz + ((total_rows.saturating_sub(1)) as f32) * GAP_Y;
        if need_unfold {
            // Exact CapCut `TextPresetPanel.qml` L198-236: `foldRect` height `24px`, `foldeImage`
            // `12×12` at `topMargin: 12`, horizontally centered.
            let fold_r = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + grid_h),
                Vec2::new(inner_w, 24.0),
            );
            let vis_tog = fold_r.intersect(clip_bounds);
            let mut hovered_tog = false;
            if vis_tog.is_positive() {
                let tr = ui.interact(
                    vis_tog,
                    egui::Id::NULL.with("ed_cap_preset_tog"),
                    Sense::click(),
                );
                hovered_tog = tr.hovered();
                if hovered_tog {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if tr.clicked() {
                    expanded = false;
                    ui.ctx().data_mut(|d| d.insert_temp(expand_id, expanded));
                }
            }
            let arrow_tint = if hovered_tog {
                Color32::from_rgb(0xB8, 0xB8, 0xB8)
            } else {
                Color32::from_rgb(0x80, 0x80, 0x80)
            };
            let arrow_r = Rect::from_min_size(
                Pos2::new(
                    (origin.x + inner_w * 0.5 - 6.0).round(),
                    (origin.y + grid_h + 12.0).round(),
                ),
                Vec2::splat(12.0),
            );
            ui.painter()
                .image(editor_icons.preset_style_fold.id(), arrow_r, uv, arrow_tint);
            (grid_h + 24.0, picked)
        } else {
            (grid_h, picked)
        }
    }
}

fn paint_preset_style_card_border(painter: &egui::Painter, cr: Rect, selected: bool, hovered: bool) {
    let border = if selected {
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.2, Color32::from_rgb(0x90, 0x90, 0x9A))
    } else {
        Stroke::NONE
    };
    if border != Stroke::NONE {
        painter.rect_stroke(cr, CornerRadius::same(8), border, StrokeKind::Inside);
    }
}

/// Paints CapCut 10.0's `new_color_table_defaultStyleItemMask.svg` vertical linear fade overlay
/// (`offset 0..0.5182`: `#262626` alpha `0 -> 255`; `offset 0.5182..1.0`: solid `#262626`).
fn paint_preset_style_fade_mask(painter: &egui::Painter, rect: Rect, panel_bg: Color32) {
    let top_col = Color32::from_rgba_unmultiplied(panel_bg.r(), panel_bg.g(), panel_bg.b(), 0);
    let mid_y = rect.min.y + rect.height() * (1.0 - 0.481_812);

    let mut mesh = egui::epaint::Mesh::default();
    let push_v = |m: &mut egui::epaint::Mesh, pos: Pos2, color: Color32| {
        m.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    };
    // 6 vertices: top-left (0), top-right (1), mid-left (2), mid-right (3), bot-left (4), bot-right (5).
    push_v(&mut mesh, Pos2::new(rect.min.x, rect.min.y), top_col);
    push_v(&mut mesh, Pos2::new(rect.max.x, rect.min.y), top_col);
    push_v(&mut mesh, Pos2::new(rect.min.x, mid_y), panel_bg);
    push_v(&mut mesh, Pos2::new(rect.max.x, mid_y), panel_bg);
    push_v(&mut mesh, Pos2::new(rect.min.x, rect.max.y), panel_bg);
    push_v(&mut mesh, Pos2::new(rect.max.x, rect.max.y), panel_bg);
    mesh.indices
        .extend_from_slice(&[0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4]);
    painter.add(egui::Shape::mesh(mesh));
}

struct SectionHeaderAction {
    toggled_enable: bool,
    toggled_expand: bool,
    reset_clicked: bool,
}

/// Paints a collapsible CapCut 10.0 `PanelSettingsGroup.qml` Inspector section header
/// (`12×12` `GroupCheckbox`, `8px` gap, `Label`, `6×3` solid triangle `new_color_table_collapseArrow.svg`,
/// `TitleButton` `insp_reset`, and `< ◇ >` keyframe cluster).
#[allow(clippy::too_many_arguments)]
fn paint_collapsible_section_header(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    label: &str,
    enabled_check: Option<bool>,
    expanded: bool,
    show_reset: bool,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> SectionHeaderAction {
    let mut act = SectionHeaderAction {
        toggled_enable: false,
        toggled_expand: false,
        reset_clicked: false,
    };
    let mut text_x = rect.min.x;
    let cy = rect.center().y.round();

    if let Some(is_on) = enabled_check {
        // Exact CapCut 10.0 `PanelSettingsGroup.qml:470-471`: `12×12` `GroupCheckbox`, `titleBar.spacing: 8`.
        let chk_r = Rect::from_min_size(Pos2::new(rect.min.x, (cy - 6.0).round()), Vec2::splat(12.0));
        let chk_resp = ui.interact(chk_r.expand(2.0), egui::Id::NULL.with((id_salt, "chk")), Sense::click());
        if chk_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if is_on {
            ui.painter().rect_filled(chk_r, CornerRadius::same(2), rgb(EditorPalette::BRAND_CYAN));
            let c = chk_r.center();
            ui.painter().line_segment(
                [Pos2::new(c.x - 2.8, c.y + 0.1), Pos2::new(c.x - 0.5, c.y + 2.4)],
                Stroke::new(1.4, Color32::WHITE),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - 0.5, c.y + 2.4), Pos2::new(c.x + 3.1, c.y - 2.0)],
                Stroke::new(1.4, Color32::WHITE),
            );
        } else {
            ui.painter().rect_filled(
                chk_r,
                CornerRadius::same(2),
                if chk_resp.hovered() {
                    Color32::from_rgb(0x52, 0x52, 0x58)
                } else {
                    Color32::from_rgb(0x46, 0x46, 0x4C)
                },
            );
        }
        if chk_resp.clicked() {
            act.toggled_enable = true;
        }
        text_x += 20.0;
    }

    let lbl_w = cleartype_text.measure_width(ui, label, 11.5, CtWeight::Medium, Color32::WHITE, panel_bg);
    let hdr_hit = Rect::from_min_max(
        Pos2::new(text_x, rect.min.y),
        Pos2::new((text_x + lbl_w + 18.0).min(rect.max.x - 70.0), rect.max.y),
    );
    let hdr_resp = ui.interact(hdr_hit, egui::Id::NULL.with((id_salt, "exp")), Sense::click());
    let fg = if hdr_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE4)
    };
    cleartype_text.paint_left_center_w(ui, Pos2::new(text_x, cy), label, 11.5, CtWeight::Medium, fg, panel_bg);

    // Exact CapCut 10.0 `FunctionPanel/resources/new_color_table_collapseArrow.svg`:
    // solid filled `6×3` `#929292` triangle (`▲` when expanded, `▼` when collapsed).
    let tri_col = if hdr_resp.hovered() {
        Color32::from_rgb(0xC8, 0xC8, 0xD0)
    } else {
        Color32::from_rgb(0x92, 0x92, 0x92)
    };
    let tri_cx = (text_x + lbl_w + 8.0).round();
    let tri_pts = if expanded {
        vec![
            Pos2::new(tri_cx - 3.0, cy + 1.5),
            Pos2::new(tri_cx, cy - 1.5),
            Pos2::new(tri_cx + 3.0, cy + 1.5),
        ]
    } else {
        vec![
            Pos2::new(tri_cx - 3.0, cy - 1.5),
            Pos2::new(tri_cx, cy + 1.5),
            Pos2::new(tri_cx + 3.0, cy - 1.5),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(tri_pts, tri_col, Stroke::NONE));

    if hdr_resp.clicked() {
        act.toggled_expand = true;
    }

    let _ = paint_keyframe_cluster_live(ui, rect.max.x, cy, &format!("{id_salt}_kf"), false, false, false, editor_icons);
    if show_reset {
        let rst_rect = Rect::from_center_size(Pos2::new((rect.max.x - 51.0).round(), cy), Vec2::splat(18.0));
        let rst_resp = ui
            .interact(rst_rect, egui::Id::NULL.with((id_salt, "rst")), Sense::click())
            .on_hover_text("Reset");
        let rst_tint = if rst_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::WHITE
        } else {
            Color32::from_rgb(0xC8, 0xC8, 0xCE)
        };
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter()
            .image(editor_icons.insp_reset.id(), rst_rect, uv, rst_tint);
        if rst_resp.clicked() {
            act.reset_clicked = true;
        }
    }
    act
}

/// Paints a stacked CapCut 10.0 `ParamSettingSliderView` + `VESpinBoxSlider` row (`label` + `13px`
/// offset -> `22px` slider row, `18px` slider-to-box gap, `54px` dark box + `2px` + `16px` stepper,
/// `4px` gap to `< ◇ >`).
#[allow(clippy::too_many_arguments)]
fn paint_slider_num_stepper_kf(
    ui: &mut egui::Ui,
    left_x: f32,
    right_x: f32,
    y: f32,
    id_salt: &str,
    label: &str,
    value: i32,
    min: i32,
    max: i32,
    suffix: &str,
    cleartype_text: &mut ClearTypeTextCache,
    lbl_fg: Color32,
    panel_bg: Color32,
    box_dark_bg: Color32,
    ctrl_fill: Color32,
    ctrl_hover: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<i32> {
    paint_slider_num_stepper_kf_ex(
        ui,
        left_x,
        right_x,
        y,
        id_salt,
        label,
        value,
        min,
        max,
        suffix,
        false,
        true,
        cleartype_text,
        lbl_fg,
        panel_bg,
        box_dark_bg,
        ctrl_fill,
        ctrl_hover,
        editor_icons,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_slider_num_stepper_kf_ex(
    ui: &mut egui::Ui,
    left_x: f32,
    right_x: f32,
    y: f32,
    id_salt: &str,
    label: &str,
    value: i32,
    min: i32,
    max: i32,
    suffix: &str,
    dual_way: bool,
    kf_enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
    lbl_fg: Color32,
    panel_bg: Color32,
    box_dark_bg: Color32,
    ctrl_fill: Color32,
    ctrl_hover: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<i32> {
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (y + 5.0).round()),
        label,
        11.0,
        CtWeight::Regular,
        lbl_fg,
        panel_bg,
    );
    let sy = y + 13.0;
    let row_h = 22.0;
    let num_w = 54.0;
    let step_w = 16.0;
    let step_gap = 2.0;
    let kf_w = 34.0;
    let kf_gap = 4.0;
    let slider_gap = 18.0;
    let box_total_w = num_w + step_gap + step_w;
    let box_r = Rect::from_min_size(
        Pos2::new((right_x - kf_w - kf_gap - box_total_w).round(), sy),
        Vec2::new(box_total_w, row_h),
    );
    let slider_r = Rect::from_min_size(
        Pos2::new(left_x, sy),
        Vec2::new((box_r.min.x - slider_gap - left_x).max(52.0), row_h),
    );

    let mut updated: Option<i32> = None;
    let sl_resp = ui.interact(slider_r, egui::Id::NULL.with((id_salt, "sl")), Sense::click_and_drag());
    if sl_resp.hovered() || sl_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let thumb_r = 6.0_f32;
    let span = (slider_r.width() - thumb_r * 2.0).max(1.0);
    if (sl_resp.clicked() || sl_resp.dragged())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
    {
        let t = ((pos.x - (slider_r.min.x + thumb_r)) / span).clamp(0.0, 1.0);
        let cand = (min as f32 + t * ((max - min) as f32)).round() as i32;
        if cand != value {
            updated = Some(cand.clamp(min, max));
        }
    }
    let cy = slider_r.center().y.round();
    let cur_v = updated.unwrap_or(value);
    let norm = (((cur_v - min) as f32) / ((max - min).max(1) as f32)).clamp(0.0, 1.0);
    let tx = (slider_r.min.x + thumb_r + norm * span).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(slider_r.min.x, cy - 1.0), Vec2::new(slider_r.width(), 2.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x40, 0x40, 0x40),
    );
    if dual_way && min < 0 && max > 0 {
        // Exact CapCut `VESpinBoxSlider.SliderType.DualWay` (`TextShadowPanel.qml:370`, `59eac084.png`):
        // white active fill runs strictly between `0` center and the thumb, with a `1×8` vertical
        // white tick mark anchored at `0`.
        let zero_norm = (((0 - min) as f32) / ((max - min).max(1) as f32)).clamp(0.0, 1.0);
        let zx = (slider_r.min.x + thumb_r + zero_norm * span).round();
        let fill_x0 = zx.min(tx);
        let fill_w = (zx.max(tx) - fill_x0).max(0.0);
        if fill_w > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(fill_x0, cy - 1.0), Vec2::new(fill_w, 2.0)),
                CornerRadius::same(1),
                Color32::WHITE,
            );
        }
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(zx - 0.5, cy - 4.0), Vec2::new(1.0, 8.0)),
            CornerRadius::ZERO,
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(slider_r.min.x, cy - 1.0), Vec2::new((tx - slider_r.min.x).max(0.0), 2.0)),
            CornerRadius::same(1),
            Color32::WHITE,
        );
    }
    ui.painter().image(
        editor_icons.player_scale_slider.id(),
        Rect::from_center_size(Pos2::new(tx, cy), Vec2::new(8.0, 12.0)),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );

    if let Some(v) = paint_compact_int_stepper(
        ui,
        box_r,
        id_salt,
        cur_v,
        min,
        max,
        suffix,
        box_dark_bg,
        ctrl_fill,
        ctrl_hover,
        cleartype_text,
        editor_icons,
    ) {
        updated = Some(v);
    }
    let _ = paint_keyframe_cluster_live_ex(
        ui,
        right_x,
        cy,
        &format!("{id_salt}_kf"),
        false,
        false,
        false,
        kf_enabled,
        editor_icons,
    );
    updated
}

/// Paints a CapCut 10.0 `VESwitchButton` (`36×16` cyan pill with `8×8` white knob / `4px` padding).
pub(super) fn paint_cyan_switch(ui: &mut egui::Ui, rect: Rect, id_salt: &str, on: bool) -> bool {
    let resp = ui.interact(rect, egui::Id::NULL.with(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let track_col = if on {
        rgb(EditorPalette::BRAND_CYAN)
    } else if resp.hovered() {
        Color32::from_rgb(0x52, 0x52, 0x5A)
    } else {
        Color32::from_rgb(0x44, 0x44, 0x4C)
    };
    let radius = (rect.height() * 0.5).round().max(4.0) as u8;
    ui.painter().rect_filled(rect, CornerRadius::same(radius), track_col);
    let pad = (rect.height() * 0.25).round().max(3.0);
    let knob_r = (rect.height() * 0.5 - pad).max(3.0);
    let thumb_x = if on {
        rect.max.x - pad - knob_r
    } else {
        rect.min.x + pad + knob_r
    };
    ui.painter()
        .circle_filled(Pos2::new(thumb_x, rect.center().y), knob_r, Color32::WHITE);
    resp.clicked()
}

/// Shared left X origin for CapCut 10.0 `Position` & `Plane rotation` value columns
/// (`TextPositionPanel.qml` `TableRowItemXS`: aligned `102px` right of `left_x`, clamped for narrow panels).
fn transform_value_col_x(left_x: f32, right_x: f32) -> f32 {
    (left_x + 102.0)
        .min(right_x - 38.0 - 184.0)
        .max(left_x + 76.0)
        .round()
}

/// Paints a CapCut 10.0 `VEDoubleSpinBox` axis (`68px` dark box with `X`/`Y` prefix at `leftMargin: 8`,
/// `4px` gap, `16px` stepper).
#[allow(clippy::too_many_arguments)]
fn paint_prefixed_int_stepper(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    prefix: &str,
    value: i32,
    min: i32,
    max: i32,
    box_bg: Color32,
    step_bg: Color32,
    step_hover: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
) -> Option<i32> {
    let step_w = 16.0;
    let step_gap = 4.0;
    let box_r = Rect::from_min_size(
        rect.min,
        Vec2::new((rect.width() - step_w - step_gap).max(36.0), rect.height()),
    );
    let step_r = Rect::from_min_size(
        Pos2::new(rect.max.x - step_w, rect.min.y),
        Vec2::new(step_w, rect.height()),
    );
    let cy = rect.center().y.round();

    let mut out: Option<i32> = None;
    let ed_id = egui::Id::NULL.with((id_salt, "buf"));
    let active_id = egui::Id::NULL.with((id_salt, "editing"));
    ui.painter().rect_filled(box_r, CornerRadius::same(4), box_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((box_r.min.x + 8.0).round(), cy),
        prefix,
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0x78, 0x78, 0x84),
        box_bg,
    );

    let val_r = Rect::from_min_max(Pos2::new(box_r.min.x + 20.0, box_r.min.y), box_r.max);
    let mut editing = ui.ctx().data(|d| d.get_temp::<bool>(active_id)).unwrap_or(false);
    if editing {
        let mut txt = ui
            .ctx()
            .data(|d| d.get_temp::<String>(ed_id))
            .unwrap_or_else(|| format!("{value}"));
        let ed_inner = val_r.shrink2(Vec2::new(2.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ed_inner));
        let resp = child.centered_and_justified(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut txt)
                    .id(ed_id)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::CENTER_CENTER)
                    .font(egui::FontId::new(11.5, egui::FontFamily::Proportional))
                    .text_color(Color32::WHITE)
                    .desired_width(ed_inner.width()),
            )
        });
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let commit = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.inner.lost_focus();
        if cancel {
            editing = false;
        } else if commit {
            if let Ok(parsed) = txt.trim().parse::<i32>() {
                let clamped = parsed.clamp(min, max);
                if clamped != value {
                    out = Some(clamped);
                }
            }
            editing = false;
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            let clamped = (value + 1).clamp(min, max);
            txt = format!("{clamped}");
            if clamped != value {
                out = Some(clamped);
            }
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            let clamped = (value - 1).clamp(min, max);
            txt = format!("{clamped}");
            if clamped != value {
                out = Some(clamped);
            }
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(ed_id, txt);
            d.insert_temp(active_id, editing);
        });
    } else {
        let hit = ui.interact(box_r, egui::Id::NULL.with((id_salt, "box_hit")), Sense::click());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
        let disp = format!("{value}");
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(val_r.center().x.round(), cy),
            &disp,
            11.5,
            CtWeight::Regular,
            Color32::WHITE,
            box_bg,
        );
        if hit.clicked() {
            let len = disp.chars().count();
            ui.ctx().data_mut(|d| {
                d.insert_temp(ed_id, disp);
                d.insert_temp(active_id, true);
            });
            let mut ts = egui::TextEdit::load_state(ui.ctx(), ed_id).unwrap_or_default();
            ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
            ts.store(ui.ctx(), ed_id);
            ui.ctx().memory_mut(|m| m.request_focus(ed_id));
        }
    }

    if let Some(dir) = paint_up_down_stepper(ui, step_r, id_salt, step_bg, step_hover, editor_icons) {
        let clamped = (value + dir).clamp(min, max);
        if clamped != value {
            out = Some(clamped);
            ui.ctx().data_mut(|d| d.insert_temp(active_id, false));
        }
    }
    out
}

/// Paints a CapCut 10.0 `VENamedSpinBox` (`86×22`, `decimals: 2`, e.g. `0.00°`, `stepSize: 1`).
#[allow(clippy::too_many_arguments)]
fn paint_compact_float_stepper(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    value: f32,
    min: f32,
    max: f32,
    suffix: &str,
    box_bg: Color32,
    step_bg: Color32,
    step_hover: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
) -> Option<f32> {
    let step_w = 16.0;
    let step_gap = 2.0;
    let box_r = Rect::from_min_size(
        rect.min,
        Vec2::new((rect.width() - step_w - step_gap).max(40.0), rect.height()),
    );
    let step_r = Rect::from_min_size(
        Pos2::new(rect.max.x - step_w, rect.min.y),
        Vec2::new(step_w, rect.height()),
    );

    let clean_val = if value.abs() < 0.005 { 0.0 } else { value };
    let fmt_val = |v: f32| -> String {
        let c = if v.abs() < 0.005 { 0.0 } else { v };
        format!("{c:.2}{suffix}")
    };

    let mut out: Option<f32> = None;
    let ed_id = egui::Id::NULL.with((id_salt, "buf"));
    let active_id = egui::Id::NULL.with((id_salt, "editing"));
    ui.painter().rect_filled(box_r, CornerRadius::same(4), box_bg);

    let mut editing = ui.ctx().data(|d| d.get_temp::<bool>(active_id)).unwrap_or(false);
    if editing {
        let mut txt = ui
            .ctx()
            .data(|d| d.get_temp::<String>(ed_id))
            .unwrap_or_else(|| fmt_val(clean_val));
        let ed_inner = box_r.shrink2(Vec2::new(4.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ed_inner));
        let resp = child.centered_and_justified(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut txt)
                    .id(ed_id)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::CENTER_CENTER)
                    .font(egui::FontId::new(11.5, egui::FontFamily::Proportional))
                    .text_color(Color32::WHITE)
                    .desired_width(ed_inner.width()),
            )
        });
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let commit = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.inner.lost_focus();
        if cancel {
            editing = false;
        } else if commit {
            if let Ok(parsed) = txt.trim().trim_end_matches(suffix).trim().parse::<f32>() {
                let clamped = ((parsed * 100.0).round() / 100.0).clamp(min, max);
                if (clamped - value).abs() > 1e-4 {
                    out = Some(clamped);
                }
            }
            editing = false;
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            let clamped = (((value + 1.0) * 100.0).round() / 100.0).clamp(min, max);
            txt = fmt_val(clamped);
            if (clamped - value).abs() > 1e-4 {
                out = Some(clamped);
            }
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            let clamped = (((value - 1.0) * 100.0).round() / 100.0).clamp(min, max);
            txt = fmt_val(clamped);
            if (clamped - value).abs() > 1e-4 {
                out = Some(clamped);
            }
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(ed_id, txt);
            d.insert_temp(active_id, editing);
        });
    } else {
        let hit = ui.interact(box_r, egui::Id::NULL.with((id_salt, "box_hit")), Sense::click());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }
        let disp = fmt_val(clean_val);
        cleartype_text.paint_center_w(
            ui,
            box_r.center().round(),
            &disp,
            11.5,
            CtWeight::Regular,
            Color32::WHITE,
            box_bg,
        );
        if hit.clicked() {
            let len = disp.chars().count();
            ui.ctx().data_mut(|d| {
                d.insert_temp(ed_id, disp);
                d.insert_temp(active_id, true);
            });
            let mut ts = egui::TextEdit::load_state(ui.ctx(), ed_id).unwrap_or_default();
            ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
            ts.store(ui.ctx(), ed_id);
            ui.ctx().memory_mut(|m| m.request_focus(ed_id));
        }
    }

    if let Some(dir) = paint_up_down_stepper(ui, step_r, id_salt, step_bg, step_hover, editor_icons) {
        let clamped = (((value + dir as f32) * 100.0).round() / 100.0).clamp(min, max);
        if (clamped - value).abs() > 1e-4 {
            out = Some(clamped);
            ui.ctx().data_mut(|d| d.insert_temp(active_id, false));
        }
    }
    out
}

/// Paints CapCut 10.0 `Position` row (`VEDoubleSpinBox`: two `68px + 4px + 16px` axes with `8px` gap) + `< ◇ >`.
#[allow(clippy::too_many_arguments)]
fn paint_position_xy_row(
    ui: &mut egui::Ui,
    left_x: f32,
    right_x: f32,
    y: f32,
    pos_x: i32,
    pos_y: i32,
    cleartype_text: &mut ClearTypeTextCache,
    lbl_fg: Color32,
    panel_bg: Color32,
    box_dark_bg: Color32,
    ctrl_fill: Color32,
    ctrl_hover: Color32,
    editor_icons: &EditorIconTextures,
) -> (Option<i32>, Option<i32>) {
    let row_h = 22.0;
    let cy = (y + row_h * 0.5).round();
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, cy), "Position", 11.0, CtWeight::Regular, lbl_fg, panel_bg);
    let x0 = transform_value_col_x(left_x, right_x);
    let xy_gap = 8.0;
    let max_pair_w = (right_x - 38.0 - x0).max(120.0);
    let axis_w = ((max_pair_w - xy_gap) * 0.5).floor().min(88.0).max(56.0);

    let rx = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(axis_w, row_h));
    let nx = paint_prefixed_int_stepper(
        ui,
        rx,
        "ed_cap_tf_px",
        "X",
        pos_x,
        -1000,
        1000,
        box_dark_bg,
        ctrl_fill,
        ctrl_hover,
        cleartype_text,
        editor_icons,
    );

    let ry = Rect::from_min_size(Pos2::new(rx.max.x + xy_gap, y), Vec2::new(axis_w, row_h));
    let ny = paint_prefixed_int_stepper(
        ui,
        ry,
        "ed_cap_tf_py",
        "Y",
        pos_y,
        -1000,
        1000,
        box_dark_bg,
        ctrl_fill,
        ctrl_hover,
        cleartype_text,
        editor_icons,
    );
    let _ = paint_keyframe_cluster_live(ui, right_x, cy, "ed_cap_tf_pos_kf", false, false, false, editor_icons);
    (nx, ny)
}

/// Paints CapCut 10.0 `Plane rotation` row (`VENamedSpinBox` `86×22` `0.00°` + `VERotatingDial` `22×22`
/// at `leftMargin: 32` + `< ◇ >` keyframes).
#[allow(clippy::too_many_arguments)]
fn paint_plane_rotation_row(
    ui: &mut egui::Ui,
    left_x: f32,
    right_x: f32,
    y: f32,
    rotation_deg: f32,
    cleartype_text: &mut ClearTypeTextCache,
    lbl_fg: Color32,
    panel_bg: Color32,
    box_dark_bg: Color32,
    ctrl_fill: Color32,
    ctrl_hover: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<f32> {
    let row_h = 22.0;
    let cy = (y + row_h * 0.5).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Plane rotation",
        11.0,
        CtWeight::Regular,
        lbl_fg,
        panel_bg,
    );
    let mut updated: Option<f32> = None;
    let x0 = transform_value_col_x(left_x, right_x);
    let deg_box = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(86.0, row_h));
    if let Some(v) = paint_compact_float_stepper(
        ui,
        deg_box,
        "ed_cap_tf_rot",
        rotation_deg,
        -180.0,
        180.0,
        "°",
        box_dark_bg,
        ctrl_fill,
        ctrl_hover,
        cleartype_text,
        editor_icons,
    ) {
        updated = Some(v);
    }

    // Exact CapCut 10.0 `VERotatingDial` (`TextPositionPanel.qml:429-455`: `22×22`, `leftMargin: 32`,
    // `ring_width: 1`, `ring_color: #444347`, `±10°` cyan arc, `#E0E0E0` white pointer spoke `r=3..7`).
    let dial_x = (deg_box.max.x + 32.0)
        .min(right_x - 38.0 - 22.0)
        .max(deg_box.max.x + 8.0)
        .round();
    let dial_rect = Rect::from_min_size(Pos2::new(dial_x, y), Vec2::splat(22.0));
    let knob_c = dial_rect.center();
    let knob_r = 9.0_f32;
    let kresp = ui.interact(dial_rect, egui::Id::NULL.with("ed_cap_tf_rot_knob"), Sense::click_and_drag());
    if kresp.hovered() || kresp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if (kresp.clicked() || kresp.dragged())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
    {
        let dv = pos - knob_c;
        if dv.length() >= 1.5 {
            updated = Some(dv.y.atan2(dv.x).to_degrees().round().clamp(-180.0, 180.0));
        }
    }
    let rad = updated.unwrap_or(rotation_deg).to_radians();
    // 1. Inner dark circle + 1px `#444347` ring (`drawBkCircle`).
    ui.painter().circle(
        knob_c,
        knob_r,
        box_dark_bg,
        Stroke::new(1.0, Color32::from_rgb(0x44, 0x43, 0x47)),
    );
    // 2. Cyan `±10°` arc indicator (`drawArcSlider`: `Brand_Primary_Default`).
    let half_arc = 10.0_f32.to_radians();
    const ARC_STEPS: usize = 8;
    let mut arc_pts = Vec::with_capacity(ARC_STEPS + 1);
    for i in 0..=ARC_STEPS {
        let a = (rad - half_arc) + (2.0 * half_arc) * (i as f32 / ARC_STEPS as f32);
        arc_pts.push(Pos2::new(knob_c.x + a.cos() * knob_r, knob_c.y + a.sin() * knob_r));
    }
    ui.painter().add(egui::Shape::line(
        arc_pts,
        Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)),
    ));
    // 3. Crisp white radial pointer bar (`drawPointer`: `pointer_margin: 3`, `pointer_size: 2`).
    let p0 = Pos2::new(knob_c.x + rad.cos() * 3.0, knob_c.y + rad.sin() * 3.0);
    let p1 = Pos2::new(knob_c.x + rad.cos() * (knob_r - 2.0), knob_c.y + rad.sin() * (knob_r - 2.0));
    ui.painter()
        .line_segment([p0, p1], Stroke::new(1.8, rgb(EditorPalette::TEXT_PRIMARY)));

    let _ = paint_keyframe_cluster_live(ui, right_x, cy, "ed_cap_tf_rot_kf", false, false, false, editor_icons);
    updated
}

/// Paints CapCut 10.0's `segAlignItem` 8-button Canvas Align / Snap Bar (`TextPositionPanel.qml:484-679`:
/// `294×22`, `#3B3B3B`, `radius: 4`, 6 buttons `26×22` at `leftMargin: 6` + `spacing: 9`, vertical
/// `spaceline` at `x + 218`, and 2 disabled distribute buttons at `leftMargin: 228`).
fn paint_canvas_snap_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    bg: Color32,
    hover_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> Option<usize> {
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    let scale = (rect.width() / 294.0).min(1.0);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let icons: [&egui::TextureHandle; 8] = [
        &editor_icons.insp_align_left,
        &editor_icons.insp_align_hcenter,
        &editor_icons.insp_align_right,
        &editor_icons.insp_align_top,
        &editor_icons.insp_align_vcenter,
        &editor_icons.insp_align_bottom,
        &editor_icons.insp_dist_h,
        &editor_icons.insp_dist_v,
    ];
    let sep_x = (rect.min.x + 218.0 * scale).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(sep_x, rect.min.y + 2.0), Vec2::new(1.5, rect.height() - 4.0)),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36),
    );

    let mut picked: Option<usize> = None;
    for (i, tex) in icons.into_iter().enumerate() {
        let rel_x = if i < 6 {
            6.0 + (i as f32) * 35.0
        } else {
            228.0 + ((i - 6) as f32) * 35.0
        };
        let bx = (rect.min.x + rel_x * scale).round();
        let bw = (26.0 * scale).round().max(16.0);
        let cr = Rect::from_min_size(Pos2::new(bx, rect.min.y), Vec2::new(bw, rect.height()));
        let enabled = i < 6;
        let resp = ui.interact(cr, egui::Id::NULL.with(("ed_cap_snap_btn", i)), Sense::click());
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(cr, CornerRadius::same(3), hover_bg);
        }
        let icon_rect = Rect::from_center_size(
            cr.center(),
            Vec2::new((24.0 * scale).min(bw), 20.0),
        );
        let tint = if !enabled {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 72)
        } else if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xE2, 0xE2, 0xE8)
        };
        ui.painter().image(tex.id(), icon_rect, uv, tint);
        if enabled && resp.clicked() {
            picked = Some(i);
        }
    }
    picked
}

/// Paints a labeled CapCut `VEColorComboBox` (`84×22`) row and returns `(anchor_rect, label_double_clicked)`.
#[allow(clippy::too_many_arguments)]
fn paint_color_swatch_row_slot(
    ui: &mut egui::Ui,
    left_x: f32,
    ctrl_x: f32,
    y: f32,
    id_salt: &str,
    label: &str,
    slot_id: u8,
    rgba: [u8; 4],
    clip_bounds: Rect,
    cleartype_text: &mut ClearTypeTextCache,
    lbl_fg: Color32,
    panel_bg: Color32,
    ctrl_fill: Color32,
    ctrl_hover: Color32,
    editor_icons: &EditorIconTextures,
) -> (Rect, bool) {
    let row_h = 22.0;
    let cy = (y + row_h * 0.5).round();
    let lbl_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(56.0, row_h));
    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((id_salt, "lbl")), Sense::click());
    if lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        label,
        11.5,
        CtWeight::Regular,
        lbl_fg,
        panel_bg,
    );
    let lbl_dbl = lbl_resp.double_clicked() || lbl_resp.triple_clicked();
    let swatch_box = Rect::from_min_size(Pos2::new(ctrl_x, y), Vec2::new(84.0, row_h));
    if !swatch_box.intersect(clip_bounds).is_positive() {
        return (Rect::NOTHING, lbl_dbl);
    }
    let open_id = egui::Id::NULL.with("ed_cap_color_pop_slot");
    let cur_slot = ui.ctx().data(|d| d.get_temp::<u8>(open_id)).unwrap_or(0);
    if paint_color_swatch_combo(
        ui,
        swatch_box,
        id_salt,
        rgba,
        cur_slot == slot_id,
        ctrl_fill,
        ctrl_hover,
        editor_icons,
    ) {
        let next_slot: u8 = if cur_slot == slot_id { 0 } else { slot_id };
        ui.ctx().data_mut(|d| d.insert_temp(open_id, next_slot));
    }
    (swatch_box, lbl_dbl)
}

/// Draws the divider + collapsible checkbox header for an effect section and returns `(action, expanded)`.
#[allow(clippy::too_many_arguments)]
fn begin_collapsible_effect_section(
    ui: &mut egui::Ui,
    left_x: f32,
    inner_w: f32,
    y: &mut f32,
    key_prefix: &str,
    label: &str,
    enabled: bool,
    show_reset: bool,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
) -> (SectionHeaderAction, bool) {
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(inner_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );
    *y += 17.0;
    let exp_id = egui::Id::NULL.with(format!("{key_prefix}_expanded"));
    let expanded = ui.ctx().data(|d| d.get_temp::<bool>(exp_id)).unwrap_or(enabled);
    let act = paint_collapsible_section_header(
        ui,
        Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(inner_w, 22.0)),
        &format!("{key_prefix}_hdr"),
        label,
        Some(enabled),
        expanded,
        show_reset,
        cleartype_text,
        panel_bg,
        editor_icons,
    );
    (act, expanded)
}

fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
