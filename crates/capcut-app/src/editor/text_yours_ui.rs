//! CapCut 10.0 Panel 1 `Text > Yours` (`Favorites`, `Presets`, `AI fonts`) and
//! interconnected `Text effects` / `Text template` browsing views.

use capcut_core::editor::{EditorPalette, StickerPanelMetrics, TextTreeChild, TextTreeGroup};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use timeline::{
    CaptionClip, DEFAULT_TEXT_DURATION_SECS, EditorWorkspaceState, TEXT_EFFECT_PRESETS,
    TextEffectSpec, TextTemplateCategory, TextTemplateSpec, filter_text_effects_for_tree_child,
    filter_text_templates, find_text_effect_index_by_id,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::text_effects_ui::{paint_drawer_chevron, paint_star_glyph, paint_text_effect_art};
use super::text_yours_layout::{
    brand_space_shows_dropdown, compute_category_pill_width, compute_empty_cta_layout,
    compute_empty_icon_top, compute_grid_columns, wrap_words_to_width,
};
use super::{media_import, EditorIconTextures, EditorUiState};

/// Active filter tab inside CapCut 10.0 `Text > Yours > Favorites` (`Effects | Text template`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FavoritesSubTab {
    #[default]
    Effects,
    TextTemplate,
}

/// Drag-to-timeline payload initiated from `Text > Yours` (`Favorites`, `Presets`, `AI fonts`)
/// or `Text effects` / `Text template` cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TextYoursDragPayload {
    Effect { index: usize, name: &'static str },
    Template { id: &'static str, name: &'static str },
    UserPreset { index: usize, name: String },
    BrandPreset { index: usize, name: String },
    AiFont { id: String, name: String },
}

impl TextYoursDragPayload {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Effect { name, .. } | Self::Template { name, .. } => name,
            Self::UserPreset { name, .. }
            | Self::BrandPreset { name, .. }
            | Self::AiFont { name, .. } => name.as_str(),
        }
    }
}

fn add_text_clip_with_empty_auto_zoom(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    start_secs: f64,
) -> Option<u64> {
    let was_empty = !state.has_any_timeline_content();
    let eff_start = if was_empty { 0.0 } else { start_secs };
    let id = state.add_default_text_clip(eff_start, DEFAULT_TEXT_DURATION_SECS)?;
    if was_empty {
        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
        ui_state.timeline_scroll_x = 0.0;
    }
    Some(id)
}

/// Commits a dragged `Text > Yours` card onto the Timeline at `drop_secs`.
pub(super) fn drop_text_yours_payload_on_timeline(
    payload: TextYoursDragPayload,
    drop_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> bool {
    match payload {
        TextYoursDragPayload::Effect { index, name } => {
            if add_text_clip_with_empty_auto_zoom(state, ui_state, drop_secs).is_some() {
                if let Some(clip) = state.selected_text_clip_mut() {
                    let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
                    st.apply_text_effect(Some(index));
                }
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.reset_player_cache();
                ui_state.show_toast(format!("Added effect \"{name}\" to track"), now);
                return true;
            }
        }
        TextYoursDragPayload::Template { id, name } => {
            let spec = filter_text_templates(None, false).into_iter().find(|t| t.id == id);
            if let Some(spec) = spec {
                if add_text_clip_with_empty_auto_zoom(state, ui_state, drop_secs).is_some() {
                    if let Some(clip) = state.selected_text_clip_mut() {
                        apply_text_template_to_clip(clip, spec, true);
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast(format!("Added template \"{name}\" to track"), now);
                    return true;
                }
            }
        }
        TextYoursDragPayload::UserPreset { index, name } => {
            let preset = state.text_presets.get(index).cloned();
            if let Some(preset) = preset {
                if add_text_clip_with_empty_auto_zoom(state, ui_state, drop_secs).is_some() {
                    if let Some(clip) = state.selected_text_clip_mut() {
                        clip.text_style = Some(preset.style);
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast(format!("Added preset \"{name}\" to track"), now);
                    return true;
                }
            }
        }
        TextYoursDragPayload::BrandPreset { index, name } => {
            let bp = state.brand_text_presets.get(index).cloned();
            if let Some(bp) = bp {
                if add_text_clip_with_empty_auto_zoom(state, ui_state, drop_secs).is_some() {
                    if let Some(clip) = state.selected_text_clip_mut() {
                        apply_brand_preset_to_clip(clip, &bp, true);
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast(format!("Added brand preset \"{name}\" to track"), now);
                    return true;
                }
            }
        }
        TextYoursDragPayload::AiFont { id, name } => {
            let font = state.saved_ai_fonts.iter().find(|f| f.id == id).cloned();
            if let Some(font) = font {
                if add_text_clip_with_empty_auto_zoom(state, ui_state, drop_secs).is_some() {
                    if let Some(clip) = state.selected_text_clip_mut() {
                        apply_saved_ai_font_to_clip(clip, &font, true);
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast(format!("Added AI font \"{name}\" to track"), now);
                    return true;
                }
            }
        }
    }
    false
}

/// Persistent ephemeral UI state for `Text > Yours`.
#[derive(Clone, Default)]
pub(super) struct TextYoursUiState {
    pub fav_tab: FavoritesSubTab,
    pub commercial_only: bool,
    pub filter_popup_open: bool,
    pub scroll_y: f32,
    pub gallery_scroll_y: f32,
    pub presets_scroll_y: f32,
    pub presets_refresh_count: u32,
    pub brand_space_menu_open: bool,
    pub preset_rename_idx: Option<usize>,
    pub preset_rename_buf: String,
    pub no_access_modal_open: bool,
    pub ai_fonts_scroll_y: f32,
    pub ai_fonts_refresh_count: u32,
}

/// Temp storage ID for `TextYoursUiState` (used by editor & deterministic UI tests).
pub(super) fn text_yours_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_txt_yours_ui_state")
}

/// Renders CapCut 10.0 `Text > Yours > Favorites` (`Effects | Text template`, `[Filter ▼]`,
/// empty state CTA links, and starred items grid).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_yours_favorites_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + 12.0).round();

    let st_id = text_yours_ui_state_id();
    let mut yst = ui
        .ctx()
        .data(|d| d.get_temp::<TextYoursUiState>(st_id))
        .unwrap_or_default();

    // 1. Sub-tab pills (`Effects` | `Text template`) + Filter dropdown button (`FourthCategoryTabPanel.qml`).
    let eff_w = compute_category_pill_width(cleartype_text.measure_width(
        ui,
        "Effects",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        panel_bg,
    ));
    let eff_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(eff_w, 24.0));
    let eff_resp = ui.interact(eff_r, egui::Id::NULL.with("ed_txt_fav_tab_effects"), Sense::click());
    paint_pill_tab(
        ui,
        eff_r,
        "Effects",
        yst.fav_tab == FavoritesSubTab::Effects,
        eff_resp.hovered(),
        cleartype_text,
    );
    if eff_resp.clicked() {
        yst.fav_tab = FavoritesSubTab::Effects;
        yst.filter_popup_open = false;
    }

    let tpl_w = compute_category_pill_width(cleartype_text.measure_width(
        ui,
        "Text template",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        panel_bg,
    ));
    let tpl_r = Rect::from_min_size(Pos2::new(eff_r.max.x + 8.0, top_y), Vec2::new(tpl_w, 24.0));
    let tpl_resp = ui.interact(tpl_r, egui::Id::NULL.with("ed_txt_fav_tab_template"), Sense::click());
    paint_pill_tab(
        ui,
        tpl_r,
        "Text template",
        yst.fav_tab == FavoritesSubTab::TextTemplate,
        tpl_resp.hovered(),
        cleartype_text,
    );
    if tpl_resp.clicked() {
        yst.fav_tab = FavoritesSubTab::TextTemplate;
        yst.filter_popup_open = false;
    }

    let flt_r = paint_text_commercial_filter_button(ui, right_x, top_y, &mut yst, editor_icons, uv);

    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 32.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 80.0)),
    );
    match yst.fav_tab {
        FavoritesSubTab::Effects => {
            let fav_fx: Vec<(usize, &'static TextEffectSpec)> = TEXT_EFFECT_PRESETS
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    state.is_text_effect_favorite(s.id) && (!yst.commercial_only || s.commercial_free)
                })
                .collect();
            if fav_fx.is_empty() {
                if yst.commercial_only {
                    paint_text_commercial_empty_state(
                        ui,
                        body_r,
                        editor_icons,
                        cleartype_text,
                        panel_bg,
                        uv,
                    );
                } else if paint_text_favorites_empty_with_cta(
                    ui,
                    body_r,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    "View text effects",
                    "ed_txt_fav_view_effects",
                ) {
                    state.select_text_child(TextTreeGroup::TextEffects, TextTreeChild::EffectsTrending);
                }
            } else {
                paint_text_effect_gallery_grid(
                    ui,
                    body_r,
                    &fav_fx,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                    &mut yst.scroll_y,
                    "ed_txt_fav_fx",
                );
            }
        }
        FavoritesSubTab::TextTemplate => {
            let fav_tpls: Vec<&'static TextTemplateSpec> =
                filter_text_templates(None, yst.commercial_only)
                    .into_iter()
                    .filter(|t| state.is_text_template_favorite(t.id))
                    .collect();
            if fav_tpls.is_empty() {
                if yst.commercial_only {
                    paint_text_commercial_empty_state(
                        ui,
                        body_r,
                        editor_icons,
                        cleartype_text,
                        panel_bg,
                        uv,
                    );
                } else if paint_text_favorites_empty_with_cta(
                    ui,
                    body_r,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    "View text templates",
                    "ed_txt_fav_view_templates",
                ) {
                    state.select_text_child(TextTreeGroup::TextTemplate, TextTreeChild::TemplateTrending);
                }
            } else {
                paint_text_template_gallery_grid(
                    ui,
                    body_r,
                    &fav_tpls,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                    &mut yst.scroll_y,
                    "ed_txt_fav_tpl",
                );
            }
        }
    }

    if yst.filter_popup_open {
        paint_favorites_filter_popup(ui.ctx(), flt_r, &mut yst, cleartype_text);
    }
    ui.ctx().data_mut(|d| d.insert_temp(st_id, yst));
}

pub(super) fn paint_pill_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    active: bool,
    hovered: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        if hovered {
            Color32::from_rgb(0x58, 0x58, 0x5E)
        } else {
            Color32::from_rgb(0x4F, 0x4F, 0x4F)
        }
    } else if hovered {
        Color32::from_rgb(0x46, 0x46, 0x4C)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    cleartype_text.paint_center_w(
        ui,
        rect.center(),
        label,
        11.0,
        CtWeight::SemiBold,
        if active {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x9E, 0x9E, 0xA6)
        },
        bg,
    );
}

pub(super) fn paint_filter_funnel_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.3, col);
    // Funnel trapezoid top + stem on left, 3 horizontal lines on right (matching CapCut filter icon).
    painter.line_segment([Pos2::new(c.x - 6.0, c.y - 4.0), Pos2::new(c.x, c.y - 4.0)], st);
    painter.line_segment([Pos2::new(c.x - 6.0, c.y - 4.0), Pos2::new(c.x - 3.6, c.y)], st);
    painter.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x - 2.4, c.y)], st);
    painter.line_segment([Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x - 3.0, c.y + 4.5)], st);
    painter.line_segment([Pos2::new(c.x + 1.5, c.y - 1.5), Pos2::new(c.x + 6.0, c.y - 1.5)], st);
    painter.line_segment([Pos2::new(c.x + 1.5, c.y + 1.5), Pos2::new(c.x + 5.0, c.y + 1.5)], st);
    painter.line_segment([Pos2::new(c.x + 1.5, c.y + 4.5), Pos2::new(c.x + 4.0, c.y + 4.5)], st);
}

fn paint_favorites_filter_popup(
    ctx: &egui::Context,
    anchor: Rect,
    yst: &mut TextYoursUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    paint_commercial_filter_popup(
        ctx,
        anchor,
        &mut yst.commercial_only,
        &mut yst.filter_popup_open,
        cleartype_text,
        "ed_txt_fav_filter_popup",
    );
}

pub(super) fn paint_commercial_filter_popup(
    ctx: &egui::Context,
    anchor: Rect,
    commercial_only: &mut bool,
    filter_popup_open: &mut bool,
    cleartype_text: &mut ClearTypeTextCache,
    id_salt: &'static str,
) {
    let pop_w = 132.0_f32;
    let pop_h = 66.0_f32;
    let pop_r = Rect::from_min_size(
        Pos2::new((anchor.max.x - pop_w).round(), (anchor.max.y + 4.0).round()),
        Vec2::new(pop_w, pop_h),
    );
    let bg = Color32::from_rgb(0x28, 0x28, 0x2D);
    let cyan = rgb(EditorPalette::BRAND_CYAN);

    egui::Area::new(egui::Id::NULL.with(id_salt))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect(
                pop_r,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            let opts = [(false, "All"), (true, "Commercial")];
            for (idx, &(is_com, lbl)) in opts.iter().enumerate() {
                let row_r = Rect::from_min_size(
                    Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (idx as f32) * 27.0),
                    Vec2::new(pop_w - 12.0, 26.0),
                );
                let resp = ui.interact(row_r, egui::Id::NULL.with((id_salt, "opt", idx)), Sense::click());
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = *commercial_only == is_com;
                let rbg = if resp.hovered() {
                    Color32::from_rgb(0x34, 0x34, 0x3A)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(row_r, CornerRadius::same(5), rbg);
                }
                if active {
                    let cx = row_r.min.x + 12.0;
                    let cy = row_r.center().y;
                    ui.painter().line_segment(
                        [Pos2::new(cx - 3.0, cy), Pos2::new(cx - 0.5, cy + 3.0)],
                        Stroke::new(1.6, cyan),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(cx - 0.5, cy + 3.0), Pos2::new(cx + 4.0, cy - 3.0)],
                        Stroke::new(1.6, cyan),
                    );
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row_r.min.x + 26.0, row_r.center().y),
                    lbl,
                    11.0,
                    if active { CtWeight::SemiBold } else { CtWeight::Regular },
                    Color32::WHITE,
                    rbg,
                );
                if resp.clicked() {
                    *commercial_only = is_com;
                    *filter_popup_open = false;
                }
            }
        });

    if *filter_popup_open {
        let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_outside = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_r.contains(p) && !anchor.contains(p))
        });
        if esc_pressed || clicked_outside {
            *filter_popup_open = false;
        }
    }
}

/// Renders CapCut 10.0 `NewLoadTipPanel.qml` L258-349 empty state for `Text > Yours > Favorites`
/// (`collection_empty_icon.svg` 48×48 + wrapped `"Your favorite items will appear here."` beside
/// vertically centered cyan `"View text effects"` / `"View text templates"` CTA link).
#[allow(clippy::too_many_arguments)]
fn paint_text_favorites_empty_with_cta(
    ui: &mut egui::Ui,
    body_r: Rect,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    link_label: &str,
    link_id: &'static str,
) -> bool {
    let cx = body_r.center().x.round();
    let icon_top = compute_empty_icon_top(body_r.min.y, body_r.height(), 80.0);
    let icon_r = Rect::from_min_size(Pos2::new((cx - 24.0).round(), icon_top), Vec2::splat(48.0));
    ui.painter()
        .image(editor_icons.text_collection_empty.id(), icon_r, uv, Color32::WHITE);

    let prefix = "Your favorite items will appear here.";
    let muted_col = Color32::from_rgb(0x86, 0x86, 0x8C);
    let cyan_col = rgb(EditorPalette::BRAND_CYAN);
    let pre_w = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_col, panel_bg);
    let link_w = cleartype_text.measure_width(ui, link_label, 11.0, CtWeight::Regular, cyan_col, panel_bg);
    let link_gap = 6.0_f32;
    let layout = compute_empty_cta_layout(body_r.width(), pre_w, link_w + link_gap, false);

    let lines = if layout.wrapped {
        wrap_words_to_width(prefix, layout.prefix_max_width, |s| {
            cleartype_text.measure_width(ui, s, 11.0, CtWeight::Regular, muted_col, panel_bg)
        })
    } else {
        vec![prefix.to_owned()]
    };
    let line_h = 15.0_f32;
    let block_h = (lines.len().max(1) as f32) * line_h;
    let text_top = (icon_r.max.y + 4.0).round();
    let start_x = (cx - layout.total_row_width * 0.5).max(body_r.min.x + 8.0).round();

    for (idx, line) in lines.iter().enumerate() {
        let ly = (text_top + (idx as f32) * line_h + line_h * 0.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(start_x, ly),
            line,
            11.0,
            CtWeight::Regular,
            muted_col,
            panel_bg,
        );
    }

    let link_x = (start_x + layout.prefix_max_width + link_gap).round();
    let link_cy = (text_top + block_h * 0.5).round();
    let link_r = Rect::from_min_size(Pos2::new(link_x, link_cy - 10.0), Vec2::new(link_w + 4.0, 20.0));
    let resp = ui.interact(link_r.intersect(body_r), egui::Id::NULL.with(link_id), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let link_col = if resp.hovered() {
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        cyan_col
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(link_r.min.x, link_cy),
        link_label,
        11.0,
        CtWeight::Regular,
        link_col,
        panel_bg,
    );
    resp.clicked()
}

/// Renders CapCut 10.0 `NewLoadTipPanel.qml` L352-389 commercial empty placeholder
/// (`media_common_empty_icon.svg` 49×48 + `"No available commercial materials yet"`).
fn paint_text_commercial_empty_state(
    ui: &mut egui::Ui,
    body_r: Rect,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
) {
    let cx = body_r.center().x.round();
    let icon_top = compute_empty_icon_top(body_r.min.y, body_r.height(), 80.0);
    let icon_r = Rect::from_min_size(Pos2::new((cx - 24.5).round(), icon_top), Vec2::new(49.0, 48.0));
    ui.painter()
        .image(editor_icons.media_common_empty.id(), icon_r, uv, Color32::WHITE);
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(cx, (icon_r.max.y + 12.0).round()),
        "No available commercial materials yet",
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x86, 0x86, 0x8C),
        panel_bg,
    );
}

pub(super) fn paint_favorites_empty_with_cta(
    ui: &mut egui::Ui,
    body_r: Rect,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    link_label: &str,
    link_id: &'static str,
) -> bool {
    let cx = body_r.center().x.round();
    let cy = body_r.center().y.round();
    let icon_c = Pos2::new(cx, cy - 22.0);
    let box_col = Color32::from_rgb(0x5C, 0x5C, 0x64);
    let st = Stroke::new(1.5, box_col);
    // Outlined CapCut box-with-star vector glyph matching `fav_001.png` & `fav_002.png`.
    let body_box = Rect::from_center_size(Pos2::new(icon_c.x, icon_c.y + 3.0), Vec2::new(28.0, 20.0));
    ui.painter().rect_stroke(body_box, CornerRadius::same(4), st, StrokeKind::Inside);
    ui.painter().line_segment(
        [Pos2::new(body_box.min.x + 3.0, body_box.min.y - 4.0), Pos2::new(body_box.max.x - 3.0, body_box.min.y - 4.0)],
        st,
    );
    paint_star_glyph(ui.painter(), body_box.center(), 5.5, box_col, true);

    let prefix = "Your favorite items will appear here. ";
    let pre_w = cleartype_text.measure_width(
        ui,
        prefix,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_MUTED),
        panel_bg,
    );
    let link_w = cleartype_text.measure_width(
        ui,
        link_label,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::BRAND_CYAN),
        panel_bg,
    );
    let total_w = pre_w + link_w;
    let start_x = (cx - total_w * 0.5).round();
    let text_y = cy + 6.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(start_x, text_y),
        prefix,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_MUTED),
        panel_bg,
    );
    let link_r = Rect::from_min_size(
        Pos2::new(start_x + pre_w, text_y - 10.0),
        Vec2::new(link_w + 4.0, 20.0),
    );
    let resp = ui.interact(link_r.intersect(body_r), egui::Id::NULL.with(link_id), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let link_col = if resp.hovered() {
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(link_r.min.x, text_y),
        link_label,
        11.0,
        CtWeight::Regular,
        link_col,
        panel_bg,
    );
    resp.clicked()
}

/// Shared cyan empty-state CTA button shown when catalog search/commercial filters yield no matches.
/// Paints an empty-search/filter reset CTA link centered inside `grid_r`, optionally preceded by a muted caption line.
pub(super) fn paint_empty_search_reset_cta_with_caption(
    ui: &mut egui::Ui,
    grid_r: Rect,
    caption: Option<&str>,
    cta_label: &str,
    id: egui::Id,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> bool {
    let cy = grid_r.center().y.round();
    if let Some(muted_caption) = caption {
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(grid_r.center().x, cy - 10.0),
            muted_caption,
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
    }
    let cta_weight = if caption.is_some() {
        CtWeight::Medium
    } else {
        CtWeight::Regular
    };
    let w = (cleartype_text.measure_width(
        ui,
        cta_label,
        11.0,
        cta_weight,
        rgb(EditorPalette::BRAND_CYAN),
        panel_bg,
    ) + 24.0)
        .clamp(150.0, grid_r.width().max(150.0));
    let cta_y = if caption.is_some() { cy + 12.0 } else { cy };
    let reset_r = Rect::from_center_size(Pos2::new(grid_r.center().x, cta_y), Vec2::new(w, 24.0));
    let rresp = ui.interact(reset_r, id, Sense::click());
    if rresp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_center_w(
        ui,
        reset_r.center(),
        cta_label,
        11.0,
        cta_weight,
        if rresp.hovered() {
            rgb(EditorPalette::BRAND_CYAN_HOVER)
        } else {
            rgb(EditorPalette::BRAND_CYAN)
        },
        panel_bg,
    );
    rresp.clicked()
}

pub(super) fn paint_empty_search_reset_cta(
    ui: &mut egui::Ui,
    grid_r: Rect,
    msg: &str,
    id: egui::Id,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> bool {
    paint_empty_search_reset_cta_with_caption(ui, grid_r, None, msg, id, cleartype_text, panel_bg)
}

/// Paints a smooth vertical alpha fade gradient into `panel_bg` over clipped scroll edges.
pub(super) fn paint_vertical_scroll_fade(
    painter: &egui::Painter,
    min_x: f32,
    max_x: f32,
    fade_top: f32,
    fade_bottom: f32,
    steps: usize,
    max_alpha: f32,
    panel_bg: Color32,
) {
    if fade_bottom <= fade_top || steps == 0 {
        return;
    }
    let band_h = (fade_bottom - fade_top) / steps as f32;
    for step in 0..steps {
        let t = (step as f32 + 0.5) / steps as f32;
        let alpha = (t * t * max_alpha).round().clamp(0.0, 255.0) as u8;
        let y0 = fade_top + band_h * step as f32;
        let y1 = (y0 + band_h + 0.5).min(fade_bottom);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(min_x, y0), Pos2::new(max_x, y1)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(panel_bg.r(), panel_bg.g(), panel_bg.b(), alpha),
        );
    }
}

pub(super) fn update_grid_scroll(ui: &egui::Ui, rect: Rect, content_h: f32, scroll_y: &mut f32) {
    let max_s = (content_h - rect.height()).max(0.0);
    if ui.rect_contains_pointer(rect) && max_s > 0.0 {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy * 0.85).clamp(0.0, max_s);
        }
    }
    *scroll_y = scroll_y.clamp(0.0, max_s);
}

/// Computes content height/max scroll for a 32px-pitch CapCut Panel 1 left tree and applies wheel scroll.
pub(super) fn update_left_tree_scroll(
    ui: &egui::Ui,
    tree_rect: Rect,
    row_count: usize,
    scroll_y: &mut f32,
) -> (f32, f32) {
    let content_h = 15.0 + (row_count as f32) * 32.0 + 8.0;
    let max_scroll = (content_h - tree_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    (content_h, max_scroll)
}

/// Paints the slim left-navigation scrollbar thumb when the tree overflows `tree_rect`.
pub(super) fn paint_left_tree_scrollbar(
    ui: &egui::Ui,
    tree_rect: Rect,
    content_h: f32,
    max_scroll: f32,
    scroll_y: f32,
) {
    if max_scroll <= 0.0 {
        return;
    }
    let track_h = (tree_rect.height() - 16.0).max(20.0);
    let thumb_h = (track_h * (tree_rect.height() / content_h)).max(20.0);
    let ratio = scroll_y / max_scroll;
    let ty = tree_rect.min.y + 8.0 + (track_h - thumb_h) * ratio;
    let sb = Rect::from_min_size(Pos2::new(tree_rect.max.x - 4.0, ty), Vec2::new(3.0, thumb_h));
    ui.painter()
        .rect_filled(sb, CornerRadius::same(2), Color32::from_rgb(0x4C, 0x4C, 0x52));
}

/// Shared purple-gold square starburst icon rendered beside `New Year` across CapCut tree panels.
pub(super) fn paint_fireworks_badge(painter: &egui::Painter, center: Pos2) {
    let badge = Rect::from_center_size(center, Vec2::splat(12.0));
    painter.rect_filled(badge, CornerRadius::same(3), Color32::from_rgb(104, 44, 126));
    painter.rect_stroke(
        badge,
        CornerRadius::same(3),
        Stroke::new(0.7, Color32::from_rgb(148, 72, 168)),
        StrokeKind::Inside,
    );
    let gold = Color32::from_rgb(248, 194, 78);
    let rose = Color32::from_rgb(242, 122, 156);
    for angle_deg in [0.0_f32, 45.0, 90.0, 135.0] {
        let rad = angle_deg.to_radians();
        let dx = rad.cos() * 4.0;
        let dy = rad.sin() * 4.0;
        painter.line_segment(
            [Pos2::new(center.x - dx, center.y - dy), Pos2::new(center.x + dx, center.y + dy)],
            Stroke::new(1.0, if angle_deg as i32 % 90 == 0 { gold } else { rose }),
        );
    }
    painter.circle_filled(center, 1.5, Color32::from_rgb(255, 236, 152));
}

/// Shared golden four-point double sparkle icon (`✨`) across CapCut tree categories.
pub(super) fn paint_sparkle_icon(painter: &egui::Painter, center: Pos2) {
    let gold = Color32::from_rgb(248, 198, 66);
    let soft_gold = Color32::from_rgb(255, 224, 128);
    let main_pts = vec![
        Pos2::new(center.x + 1.0, center.y - 4.8),
        Pos2::new(center.x + 2.3, center.y - 1.2),
        Pos2::new(center.x + 5.6, center.y),
        Pos2::new(center.x + 2.3, center.y + 1.2),
        Pos2::new(center.x + 1.0, center.y + 4.8),
        Pos2::new(center.x - 0.3, center.y + 1.2),
        Pos2::new(center.x - 3.6, center.y),
        Pos2::new(center.x - 0.3, center.y - 1.2),
    ];
    painter.add(egui::Shape::convex_polygon(main_pts, gold, Stroke::NONE));
    painter.circle_filled(Pos2::new(center.x - 3.2, center.y - 3.0), 1.3, soft_gold);
    painter.circle_filled(Pos2::new(center.x - 3.0, center.y + 3.2), 1.0, gold);
}

/// Ephemeral right-click context menu state for Text Effect / Text Template gallery cards.
#[derive(Clone)]
struct TextCardContextMenu {
    pos: Pos2,
    spec_idx: usize,
    spec_id: &'static str,
    spec_name: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextCardContextAction {
    AddToTrack,
    ToggleFavorite,
}

/// Renders CapCut 10.0 right-click context menu (`Add to track`, `Add/Remove from favorites`)
/// for Text Effect and Text Template gallery cards, dismissing on `Escape` or outside click.
fn paint_text_card_context_menu(
    ctx: &egui::Context,
    menu: &TextCardContextMenu,
    is_fav: bool,
    cleartype_text: &mut ClearTypeTextCache,
    id_salt: &'static str,
) -> (Option<TextCardContextAction>, bool) {
    let pop_w = 160.0_f32;
    let pop_h = 68.0_f32;
    let screen = ctx.content_rect();
    let x = menu.pos.x.min((screen.max.x - pop_w - 6.0).max(screen.min.x)).round();
    let y = menu.pos.y.min((screen.max.y - pop_h - 6.0).max(screen.min.y)).round();
    let pop_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(pop_w, pop_h));
    let bg = Color32::from_rgb(0x28, 0x28, 0x2D);
    let mut chosen: Option<TextCardContextAction> = None;
    let mut keep_open = true;

    egui::Area::new(egui::Id::NULL.with((id_salt, "ctx_menu_area")))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect(
                pop_r,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            let rows = [
                (TextCardContextAction::AddToTrack, "Add to track"),
                (
                    TextCardContextAction::ToggleFavorite,
                    if is_fav {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    },
                ),
            ];
            for (idx, (act, lbl)) in rows.into_iter().enumerate() {
                let row_r = Rect::from_min_size(
                    Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (idx as f32) * 28.0),
                    Vec2::new(pop_w - 12.0, 26.0),
                );
                let resp =
                    ui.interact(row_r, egui::Id::NULL.with((id_salt, "ctx_opt", idx)), Sense::click());
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let rbg = if resp.hovered() {
                    Color32::from_rgb(0x34, 0x34, 0x3A)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(row_r, CornerRadius::same(5), rbg);
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                    lbl,
                    11.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    rbg,
                );
                if resp.clicked() {
                    chosen = Some(act);
                    keep_open = false;
                }
            }
        });

    if keep_open {
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let out_click = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| !pop_r.contains(p))
        });
        if esc || out_click {
            keep_open = false;
        }
    }
    (chosen, keep_open)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_text_effect_gallery_grid(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[(usize, &'static TextEffectSpec)],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    id_salt: &'static str,
) {
    let _ = panel_bg;
    let card_w = 86.0_f32;
    let gap = 12.0_f32;
    let cols = compute_grid_columns(body_r.width(), card_w, gap);
    let rows = items.len().div_ceil(cols);
    let content_h = (rows as f32) * (card_w + gap);
    update_grid_scroll(ui, body_r, content_h, scroll_y);

    let active_idx = state
        .selected_text_clip()
        .and_then(|c| c.effective_style(&state.caption_style).text_effect_index);

    let ctx_menu_id = egui::Id::NULL.with((id_salt, "ctx_menu_state"));
    let mut ctx_menu = ui.ctx().data(|d| d.get_temp::<TextCardContextMenu>(ctx_menu_id));

    let mut toggle_fav: Option<&'static str> = None;
    let mut apply_idx: Option<usize> = None;
    let mut add_idx: Option<(usize, &'static str)> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
        ui.set_clip_rect(body_r);
        for (slot, &(spec_idx, spec)) in items.iter().enumerate() {
            let col = slot % cols;
            let row = slot / cols;
            let cr = Rect::from_min_size(
                Pos2::new(
                    (body_r.min.x + 1.0 + (col as f32) * (card_w + gap)).round(),
                    (body_r.min.y + 4.0 + (row as f32) * (card_w + gap) - *scroll_y).round(),
                ),
                Vec2::splat(card_w),
            );
            if cr.max.y < body_r.min.y || cr.min.y > body_r.max.y {
                continue;
            }
            let star_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.min.y + 4.0), Vec2::splat(18.0));
            let add_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.max.y - 22.0), Vec2::splat(18.0));
            let over_sub = ui.input(|i| {
                i.pointer.interact_pos().is_some_and(|p| star_r.contains(p) || add_r.contains(p))
            });
            let card_resp = ui.interact(
                if over_sub { Rect::NOTHING } else { cr.intersect(body_r) },
                egui::Id::NULL.with((id_salt, "card", spec_idx)),
                Sense::click_and_drag(),
            );
            let star_resp = ui.interact(
                star_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "star", spec_idx)),
                Sense::click(),
            );
            let add_resp = ui.interact(
                add_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "add", spec_idx)),
                Sense::click(),
            );
            let hovered = card_resp.hovered() || star_resp.hovered() || add_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let selected = active_idx == Some(spec_idx);
            let cbg = Color32::from_rgb(0x38, 0x38, 0x3E);
            ui.painter().rect_filled(cr, CornerRadius::same(8), cbg);
            paint_text_effect_art(ui.painter(), cr, spec);
            if selected {
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            } else if hovered {
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(1.0, Color32::from_rgb(0x6C, 0x6C, 0x74)),
                    StrokeKind::Inside,
                );
            } else {
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                    StrokeKind::Inside,
                );
            }
            let is_fav = state.is_text_effect_favorite(spec.id);
            if hovered || is_fav {
                ui.painter().circle_filled(
                    star_r.center(),
                    9.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 128),
                );
                paint_star_glyph(
                    ui.painter(),
                    star_r.center(),
                    5.0,
                    if is_fav {
                        Color32::from_rgb(0xFF, 0xC8, 0x3D)
                    } else {
                        Color32::from_rgb(0xD2, 0xD2, 0xDE)
                    },
                    is_fav,
                );
                if star_resp.hovered() {
                    star_resp.clone().on_hover_text(if is_fav {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    });
                }
            }
            if hovered || selected {
                let bcol = if add_resp.hovered() {
                    rgb(EditorPalette::BRAND_CYAN_HOVER)
                } else {
                    rgb(EditorPalette::BRAND_CYAN)
                };
                ui.painter().circle_filled(add_r.center(), 9.0, bcol);
                ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                if add_resp.hovered() {
                    add_resp.clone().on_hover_text("Add to track");
                }
            }
            if card_resp.drag_started() {
                ui_state.dragging_text_item = Some(TextYoursDragPayload::Effect {
                    index: spec_idx,
                    name: spec.name,
                });
            }
            if card_resp.secondary_clicked() {
                let pos = ui
                    .input(|i| i.pointer.interact_pos())
                    .unwrap_or_else(|| cr.center());
                ctx_menu = Some(TextCardContextMenu {
                    pos,
                    spec_idx,
                    spec_id: spec.id,
                    spec_name: spec.name,
                });
            }
            if star_resp.clicked() {
                toggle_fav = Some(spec.id);
            } else if add_resp.clicked() || card_resp.double_clicked() {
                add_idx = Some((spec_idx, spec.name));
            } else if card_resp.clicked() {
                apply_idx = Some(spec_idx);
            }
        }
    });

    if let Some(menu) = ctx_menu.clone() {
        let is_fav = state.is_text_effect_favorite(menu.spec_id);
        let (action, keep_open) =
            paint_text_card_context_menu(ui.ctx(), &menu, is_fav, cleartype_text, id_salt);
        if let Some(act) = action {
            match act {
                TextCardContextAction::AddToTrack => add_idx = Some((menu.spec_idx, menu.spec_name)),
                TextCardContextAction::ToggleFavorite => toggle_fav = Some(menu.spec_id),
            }
        }
        if !keep_open {
            ctx_menu = None;
        }
    }
    ui.ctx().data_mut(|d| {
        if let Some(m) = ctx_menu {
            d.insert_temp(ctx_menu_id, m);
        } else {
            d.remove::<TextCardContextMenu>(ctx_menu_id);
        }
    });

    if let Some(id) = toggle_fav {
        state.toggle_favorite_text_effect(id);
    } else if let Some((idx, name)) = add_idx {
        let ph = state.timeline_playhead_secs;
        if add_text_clip_with_empty_auto_zoom(state, ui_state, ph).is_some() {
            if let Some(clip) = state.selected_text_clip_mut() {
                let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
                st.apply_text_effect(Some(idx));
            }
            state.auto_saved_time = Some(media_import::local_time_hms());
            ui_state.reset_player_cache();
            ui_state.show_toast(format!("Added effect \"{name}\" to track"), now);
        }
    } else if let Some(idx) = apply_idx {
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
            st.apply_text_effect(Some(idx));
            ui_state.reset_player_cache();
            ui_state.show_toast(format!("Applied effect \"{}\"", TEXT_EFFECT_PRESETS[idx].name), now);
        }
    }
}

fn apply_text_template_to_clip(clip: &mut CaptionClip, spec: &TextTemplateSpec, set_sample_text: bool) {
    if set_sample_text {
        clip.text = spec.sample_text.to_owned();
    }
    let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
    st.font_size = spec.font_size;
    st.bold = spec.bold;
    st.italic = spec.italic;
    st.color_rgba = spec.fill_rgba;
    st.stroke_enabled = true;
    st.stroke_color_rgba = spec.outline_rgba;
    st.background_enabled = true;
    st.background_color_rgba = spec.bg_rgba;
    if let Some(fx_idx) = spec.effect_id.and_then(find_text_effect_index_by_id) {
        st.apply_text_effect(Some(fx_idx));
    } else {
        st.reset_text_effect();
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_text_template_gallery_grid(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[&'static TextTemplateSpec],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    id_salt: &'static str,
) {
    let card_w = 86.0_f32;
    let gap = 12.0_f32;
    let row_h = card_w + 18.0;
    let cols = compute_grid_columns(body_r.width(), card_w, gap);
    let rows = items.len().div_ceil(cols);
    let content_h = (rows as f32) * (row_h + 6.0);
    update_grid_scroll(ui, body_r, content_h, scroll_y);

    let ctx_menu_id = egui::Id::NULL.with((id_salt, "ctx_menu_state"));
    let mut ctx_menu = ui.ctx().data(|d| d.get_temp::<TextCardContextMenu>(ctx_menu_id));

    let mut toggle_fav: Option<&'static str> = None;
    let mut apply_tpl: Option<&'static TextTemplateSpec> = None;
    let mut add_tpl: Option<&'static TextTemplateSpec> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
        ui.set_clip_rect(body_r);
        for (slot, &spec) in items.iter().enumerate() {
            let col = slot % cols;
            let row = slot / cols;
            let cr = Rect::from_min_size(
                Pos2::new(
                    (body_r.min.x + 1.0 + (col as f32) * (card_w + gap)).round(),
                    (body_r.min.y + 4.0 + (row as f32) * (row_h + 6.0) - *scroll_y).round(),
                ),
                Vec2::splat(card_w),
            );
            if cr.max.y + 18.0 < body_r.min.y || cr.min.y > body_r.max.y {
                continue;
            }
            let star_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.min.y + 4.0), Vec2::splat(18.0));
            let add_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.max.y - 22.0), Vec2::splat(18.0));
            let over_sub = ui.input(|i| {
                i.pointer.interact_pos().is_some_and(|p| star_r.contains(p) || add_r.contains(p))
            });
            let card_resp = ui.interact(
                if over_sub { Rect::NOTHING } else { cr.intersect(body_r) },
                egui::Id::NULL.with((id_salt, "card", spec.id)),
                Sense::click_and_drag(),
            );
            let star_resp = ui.interact(
                star_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "star", spec.id)),
                Sense::click(),
            );
            let add_resp = ui.interact(
                add_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "add", spec.id)),
                Sense::click(),
            );
            let hovered = card_resp.hovered() || star_resp.hovered() || add_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let bg = Color32::from_rgba_unmultiplied(spec.bg_rgba[0], spec.bg_rgba[1], spec.bg_rgba[2], 255);
            let fg = Color32::from_rgba_unmultiplied(spec.fill_rgba[0], spec.fill_rgba[1], spec.fill_rgba[2], 255);
            let acc = Color32::from_rgba_unmultiplied(spec.accent_rgba[0], spec.accent_rgba[1], spec.accent_rgba[2], 255);
            ui.painter().rect_filled(cr, CornerRadius::same(8), bg);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(cr.min.x + 8.0, cr.center().y + 10.0), Vec2::new(card_w - 16.0, 3.0)),
                CornerRadius::same(2),
                acc,
            );
            ui.painter().text(
                Pos2::new(cr.center().x, cr.center().y - 4.0),
                egui::Align2::CENTER_CENTER,
                spec.sample_text,
                FontId::new(11.5, FontFamily::Proportional),
                fg,
            );
            if hovered {
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            } else {
                ui.painter().rect_stroke(
                    cr,
                    CornerRadius::same(8),
                    Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                    StrokeKind::Inside,
                );
            }
            let is_fav = state.is_text_template_favorite(spec.id);
            if hovered || is_fav {
                ui.painter().circle_filled(
                    star_r.center(),
                    9.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 128),
                );
                paint_star_glyph(
                    ui.painter(),
                    star_r.center(),
                    5.0,
                    if is_fav {
                        Color32::from_rgb(0xFF, 0xC8, 0x3D)
                    } else {
                        Color32::from_rgb(0xD2, 0xD2, 0xDE)
                    },
                    is_fav,
                );
                if star_resp.hovered() {
                    star_resp.clone().on_hover_text(if is_fav {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    });
                }
            }
            if hovered {
                let bcol = if add_resp.hovered() {
                    rgb(EditorPalette::BRAND_CYAN_HOVER)
                } else {
                    rgb(EditorPalette::BRAND_CYAN)
                };
                ui.painter().circle_filled(add_r.center(), 9.0, bcol);
                ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                if add_resp.hovered() {
                    add_resp.clone().on_hover_text("Add to track");
                }
            }
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cr.center().x, cr.max.y + 9.0),
                spec.name,
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0xC6, 0xC6, 0xCE),
                panel_bg,
            );

            if card_resp.drag_started() {
                ui_state.dragging_text_item = Some(TextYoursDragPayload::Template {
                    id: spec.id,
                    name: spec.name,
                });
            }
            if card_resp.secondary_clicked() {
                let pos = ui
                    .input(|i| i.pointer.interact_pos())
                    .unwrap_or_else(|| cr.center());
                ctx_menu = Some(TextCardContextMenu {
                    pos,
                    spec_idx: slot,
                    spec_id: spec.id,
                    spec_name: spec.name,
                });
            }
            if star_resp.clicked() {
                toggle_fav = Some(spec.id);
            } else if add_resp.clicked() || card_resp.double_clicked() {
                add_tpl = Some(spec);
            } else if card_resp.clicked() {
                apply_tpl = Some(spec);
            }
        }
    });

    if let Some(menu) = ctx_menu.clone() {
        let is_fav = state.is_text_template_favorite(menu.spec_id);
        let (action, keep_open) =
            paint_text_card_context_menu(ui.ctx(), &menu, is_fav, cleartype_text, id_salt);
        if let Some(act) = action {
            match act {
                TextCardContextAction::AddToTrack => {
                    if let Some(&spec) = items.iter().find(|s| s.id == menu.spec_id) {
                        add_tpl = Some(spec);
                    }
                }
                TextCardContextAction::ToggleFavorite => toggle_fav = Some(menu.spec_id),
            }
        }
        if !keep_open {
            ctx_menu = None;
        }
    }
    ui.ctx().data_mut(|d| {
        if let Some(m) = ctx_menu {
            d.insert_temp(ctx_menu_id, m);
        } else {
            d.remove::<TextCardContextMenu>(ctx_menu_id);
        }
    });

    if let Some(id) = toggle_fav {
        state.toggle_favorite_text_template(id);
    } else if let Some(spec) = add_tpl {
        let ph = state.timeline_playhead_secs;
        if add_text_clip_with_empty_auto_zoom(state, ui_state, ph).is_some() {
            if let Some(clip) = state.selected_text_clip_mut() {
                apply_text_template_to_clip(clip, spec, true);
            }
            state.auto_saved_time = Some(media_import::local_time_hms());
            ui_state.reset_player_cache();
            ui_state.show_toast(format!("Added template \"{}\" to track", spec.name), now);
        }
    } else if let Some(spec) = apply_tpl {
        if let Some(clip) = state.selected_text_clip_mut() {
            apply_text_template_to_clip(clip, spec, false);
            ui_state.reset_player_cache();
            ui_state.show_toast(format!("Applied template \"{}\"", spec.name), now);
        }
    }
}

/// Renders CapCut 10.0 `MaterialCommonFilterButton.qml` + `NewCommercialFilterButton.qml`
/// (`32×24`, transparent idle fill, `rgba(255,255,255,0.12)` hover, exact SVG funnel & chevron).
fn paint_text_commercial_filter_button(
    ui: &mut egui::Ui,
    right_x: f32,
    top_y: f32,
    yst: &mut TextYoursUiState,
    editor_icons: &EditorIconTextures,
    uv: Rect,
) -> Rect {
    let flt_r = Rect::from_min_size(Pos2::new((right_x - 32.0).round(), top_y), Vec2::new(32.0, 24.0));
    let flt_resp = ui.interact(flt_r, egui::Id::NULL.with("ed_txt_fav_filter_btn"), Sense::click());
    if flt_resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            flt_r,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x1A),
        );
    } else if flt_resp.hovered() || yst.filter_popup_open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            flt_r,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x1F),
        );
    }
    let cy = flt_r.center().y.round();
    let filter_tex = if yst.commercial_only {
        editor_icons.media_bar_filter_active.id()
    } else {
        editor_icons.media_bar_filter.id()
    };
    ui.painter().image(
        filter_tex,
        Rect::from_center_size(Pos2::new((flt_r.min.x + 12.0).round(), cy), Vec2::splat(20.0)),
        uv,
        Color32::WHITE,
    );
    let arrow_tex = match (yst.commercial_only, yst.filter_popup_open) {
        (false, false) => editor_icons.media_bar_compose_down.id(),
        (false, true) => editor_icons.media_bar_compose_up.id(),
        (true, false) => editor_icons.media_bar_compose_down_cyan.id(),
        (true, true) => editor_icons.media_bar_compose_up_cyan.id(),
    };
    ui.painter().image(
        arrow_tex,
        Rect::from_center_size(Pos2::new((flt_r.min.x + 26.0).round(), cy), Vec2::new(8.0, 16.0)),
        uv,
        Color32::WHITE,
    );
    if flt_resp.hovered() {
        flt_resp.clone().on_hover_text("Filter");
    }
    if flt_resp.clicked() {
        yst.filter_popup_open = !yst.filter_popup_open;
    }
    flt_r
}

pub(super) fn paint_commercial_filter_button_with_flag(
    ui: &mut egui::Ui,
    right_x: f32,
    top_y: f32,
    commercial_only: bool,
    filter_popup_open: &mut bool,
    id_salt: &'static str,
) -> Rect {
    let flt_r = Rect::from_min_size(Pos2::new((right_x - 38.0).round(), top_y), Vec2::new(38.0, 24.0));
    let flt_resp = ui.interact(flt_r, egui::Id::NULL.with(id_salt), Sense::click());
    if flt_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let flt_bg = if *filter_popup_open || commercial_only {
        Some(Color32::from_rgb(0x42, 0x42, 0x48))
    } else if flt_resp.hovered() {
        Some(Color32::from_rgb(0x36, 0x36, 0x3C))
    } else {
        None
    };
    if let Some(bg) = flt_bg {
        ui.painter().rect_filled(flt_r, CornerRadius::same(6), bg);
    }
    paint_filter_funnel_glyph(
        ui.painter(),
        Pos2::new(flt_r.min.x + 12.0, flt_r.center().y),
        if commercial_only {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0xD4, 0xD4, 0xDC)
        },
    );
    paint_drawer_chevron(
        ui.painter(),
        Pos2::new(flt_r.max.x - 10.0, flt_r.center().y),
        *filter_popup_open,
        Color32::from_rgb(0xB8, 0xB8, 0xC2),
    );
    if flt_resp.clicked() {
        *filter_popup_open = !*filter_popup_open;
    }
    flt_r
}

/// Renders populated left-sidebar `Text > Text effects` or `Text > Text template` galleries
/// with `★` star buttons synced to `Text > Yours > Favorites`, `+` Add-to-track, and `Commercial` filter.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_left_effects_or_template_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    child: TextTreeChild,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + 10.0).round();

    let st_id = text_yours_ui_state_id();
    let mut yst = ui
        .ctx()
        .data(|d| d.get_temp::<TextYoursUiState>(st_id))
        .unwrap_or_default();

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, top_y + 12.0),
        child.label(),
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        panel_bg,
    );
    let flt_r = paint_text_commercial_filter_button(ui, right_x, top_y, &mut yst, editor_icons, uv);
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 32.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 80.0)),
    );

    if let Some(tpl_cat) = TextTemplateCategory::from_tree_child(child) {
        let items = filter_text_templates(Some(tpl_cat), yst.commercial_only);
        paint_text_template_gallery_grid(
            ui,
            body_r,
            &items,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
            &mut yst.gallery_scroll_y,
            "ed_txt_left_tpl",
        );
    } else {
        let items: Vec<(usize, &'static TextEffectSpec)> = filter_text_effects_for_tree_child(child)
            .into_iter()
            .filter(|(_, s)| !yst.commercial_only || s.commercial_free)
            .collect();
        let fallback;
        let show_items = if items.is_empty() && !yst.commercial_only {
            fallback = TEXT_EFFECT_PRESETS.iter().enumerate().take(6).collect::<Vec<_>>();
            &fallback[..]
        } else {
            &items[..]
        };
        paint_text_effect_gallery_grid(
            ui,
            body_r,
            show_items,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
            &mut yst.gallery_scroll_y,
            "ed_txt_left_fx",
        );
    }

    if yst.filter_popup_open {
        paint_favorites_filter_popup(ui.ctx(), flt_r, &mut yst, cleartype_text);
    }
    ui.ctx().data_mut(|d| d.insert_temp(st_id, yst));
}

/// Paints a CapCut circular sync/refresh arrow icon (`↻`) centered at `c`.
pub(super) fn paint_refresh_circle_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let r = 6.2_f32;
    let st = Stroke::new(1.4, col);
    for (start_deg, end_deg) in [(25.0_f32, 165.0_f32), (205.0_f32, 345.0_f32)] {
        let mut pts = Vec::with_capacity(8);
        for step in 0..=6 {
            let deg = start_deg + (end_deg - start_deg) * (step as f32) / 6.0;
            let rad = deg.to_radians();
            pts.push(Pos2::new(c.x + r * rad.cos(), c.y + r * rad.sin()));
        }
        for pair in pts.windows(2) {
            painter.line_segment([pair[0], pair[1]], st);
        }
    }
    // Two directional arrow tips matching `pre_001.png` / `ai_font_001.png`.
    painter.line_segment([Pos2::new(c.x + 4.5, c.y - 2.0), Pos2::new(c.x + 6.8, c.y - 4.2)], st);
    painter.line_segment([Pos2::new(c.x + 6.8, c.y - 4.2), Pos2::new(c.x + 4.0, c.y - 5.2)], st);
    painter.line_segment([Pos2::new(c.x - 4.5, c.y + 2.0), Pos2::new(c.x - 6.8, c.y + 4.2)], st);
    painter.line_segment([Pos2::new(c.x - 6.8, c.y + 4.2), Pos2::new(c.x - 4.0, c.y + 5.2)], st);
}

pub(super) fn paint_brand_hex_settings_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let r = 6.8_f32;
    let st = Stroke::new(1.4, col);
    let mut hex = Vec::with_capacity(6);
    for i in 0..6 {
        let ang = ((i as f32) * 60.0 - 30.0).to_radians();
        hex.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
    }
    for i in 0..6 {
        painter.line_segment([hex[i], hex[(i + 1) % 6]], st);
    }
    painter.circle_stroke(c, 2.2, st);
}

fn apply_brand_preset_to_clip(clip: &mut CaptionClip, bp: &::timeline::BrandTextPreset, set_sample: bool) {
    if set_sample {
        clip.text = bp.sample_text.clone();
    }
    let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
    st.font_size = f32::from(bp.font_size);
    st.bold = bp.bold;
    st.color_rgba = bp.fill_rgba;
    st.stroke_enabled = false;
    st.background_enabled = false;
}

#[derive(Clone)]
struct PresetCardContextMenu {
    pos: Pos2,
    idx: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PresetContextAction {
    Rename,
    Delete,
}

/// Renders CapCut 10.0 `TextPresetMenu.qml` right-click menu (`Rename`, `Delete`) on saved presets.
fn paint_text_preset_context_menu(
    ctx: &egui::Context,
    menu: &PresetCardContextMenu,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Option<PresetContextAction>, bool) {
    let pop_w = 136.0_f32;
    let pop_h = 68.0_f32;
    let screen = ctx.content_rect();
    let x = menu.pos.x.min((screen.max.x - pop_w - 6.0).max(screen.min.x)).round();
    let y = menu.pos.y.min((screen.max.y - pop_h - 6.0).max(screen.min.y)).round();
    let pop_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(pop_w, pop_h));
    let bg = Color32::from_rgb(0x28, 0x28, 0x2D);
    let mut chosen: Option<PresetContextAction> = None;
    let mut keep_open = true;

    egui::Area::new(egui::Id::NULL.with("ed_txt_preset_ctx_menu_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect(
                pop_r,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            let rows = [
                (PresetContextAction::Rename, "Rename"),
                (PresetContextAction::Delete, "Delete"),
            ];
            for (idx, (act, lbl)) in rows.into_iter().enumerate() {
                let row_r = Rect::from_min_size(
                    Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (idx as f32) * 28.0),
                    Vec2::new(pop_w - 12.0, 26.0),
                );
                let resp = ui.interact(
                    row_r,
                    egui::Id::NULL.with(("ed_txt_preset_ctx_opt", idx)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let rbg = if resp.hovered() {
                    Color32::from_rgb(0x34, 0x34, 0x3A)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(row_r, CornerRadius::same(5), rbg);
                }
                let fg = if act == PresetContextAction::Delete {
                    Color32::from_rgb(0xF2, 0x6A, 0x6A)
                } else {
                    Color32::WHITE
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                    lbl,
                    11.0,
                    CtWeight::Regular,
                    fg,
                    rbg,
                );
                if resp.clicked() {
                    chosen = Some(act);
                    keep_open = false;
                }
            }
        });

    if keep_open {
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let out_click = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| !pop_r.contains(p))
        });
        if esc || out_click {
            keep_open = false;
        }
    }
    (chosen, keep_open)
}

/// Renders CapCut 10.0 `BrandMaterialMenuWindow.qml` space switcher popup when `brand_spaces.len() > 1`.
fn paint_brand_space_dropdown_popup(
    ctx: &egui::Context,
    anchor: Rect,
    state: &mut EditorWorkspaceState,
    open: &mut bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let row_h = 28.0_f32;
    let pop_w = (anchor.width() + 28.0).clamp(180.0, 240.0).round();
    let pop_h = (state.brand_spaces.len().max(1) as f32) * row_h + 12.0;
    let pop_r = Rect::from_min_size(
        Pos2::new(anchor.min.x.round(), (anchor.max.y + 4.0).round()),
        Vec2::new(pop_w, pop_h),
    );
    let bg = Color32::from_rgb(0x28, 0x28, 0x2D);
    let mut switch_to: Option<usize> = None;

    egui::Area::new(egui::Id::NULL.with("ed_txt_brand_space_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect(
                pop_r,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            for (idx, space_name) in state.brand_spaces.iter().enumerate() {
                let row_r = Rect::from_min_size(
                    Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (idx as f32) * row_h),
                    Vec2::new(pop_w - 12.0, row_h - 2.0),
                );
                let resp = ui.interact(
                    row_r,
                    egui::Id::NULL.with(("ed_txt_brand_space_opt", idx)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = idx == state.active_brand_space_index;
                let rbg = if resp.hovered() {
                    Color32::from_rgb(0x34, 0x34, 0x3A)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(row_r, CornerRadius::same(5), rbg);
                }
                let label_disp = fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    space_name,
                    11.0,
                    if active { CtWeight::SemiBold } else { CtWeight::Regular },
                    Color32::WHITE,
                    rbg,
                    (row_r.width() - 34.0).max(40.0),
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                    &label_disp,
                    11.0,
                    if active { CtWeight::SemiBold } else { CtWeight::Regular },
                    Color32::WHITE,
                    rbg,
                );
                if active {
                    ui.painter().image(
                        editor_icons.combobox_hook_cyan.id(),
                        Rect::from_center_size(
                            Pos2::new(row_r.max.x - 12.0, row_r.center().y),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                }
                if resp.clicked() {
                    switch_to = Some(idx);
                    *open = false;
                }
            }
        });

    if let Some(idx) = switch_to {
        state.switch_brand_space(idx);
    } else if *open {
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let out_click = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_r.contains(p) && !anchor.contains(p))
        });
        if esc || out_click {
            *open = false;
        }
    }
}

/// Renders CapCut 10.0 modal dialog for renaming a saved user text preset.
fn paint_preset_rename_modal(
    ctx: &egui::Context,
    rename_idx: &mut Option<usize>,
    rename_buf: &mut String,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let Some(idx) = *rename_idx else {
        return;
    };
    let screen = ctx.content_rect();
    let mw = 288.0_f32;
    let mh = 138.0_f32;
    let mrect = Rect::from_center_size(screen.center(), Vec2::new(mw, mh));
    let mbg = Color32::from_rgb(0x26, 0x26, 0x2A);
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let mut confirm = false;
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_txt_preset_rename_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let scrim = ui.interact(
                screen,
                egui::Id::NULL.with("ed_txt_preset_rename_scrim"),
                Sense::click(),
            );
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            );
            ui.painter().rect(
                mrect,
                CornerRadius::same(10),
                mbg,
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(mrect.min.x + 18.0, mrect.min.y + 24.0),
                "Rename preset",
                13.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                mbg,
            );

            let input_r = Rect::from_min_size(
                Pos2::new(mrect.min.x + 18.0, mrect.min.y + 44.0),
                Vec2::new(mw - 36.0, 30.0),
            );
            let input_bg = Color32::from_rgb(0x1D, 0x1D, 0x20);
            ui.painter().rect(
                input_r,
                CornerRadius::same(6),
                input_bg,
                Stroke::new(1.0, cyan),
                StrokeKind::Inside,
            );
            let edit_r = input_r.shrink2(Vec2::new(8.0, 5.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
                let mut visuals = ui.style().visuals.clone();
                visuals.extreme_bg_color = Color32::TRANSPARENT;
                *ui.visuals_mut() = visuals;
                let resp = ui.add_sized(
                    edit_r.size(),
                    egui::TextEdit::singleline(rename_buf)
                        .id_salt("ed_txt_preset_rename_input")
                        .font(FontId::new(11.5, FontFamily::Proportional))
                        .text_color(Color32::WHITE)
                        .frame(egui::Frame::NONE),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
            });

            let btn_w = 88.0_f32;
            let btn_h = 30.0_f32;
            let btn_y = mrect.max.y - 44.0;
            let confirm_r = Rect::from_min_size(
                Pos2::new(mrect.max.x - 18.0 - btn_w, btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let cancel_r = Rect::from_min_size(
                Pos2::new(confirm_r.min.x - 8.0 - btn_w, btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let cancel_resp = ui.interact(
                cancel_r,
                egui::Id::NULL.with("ed_txt_preset_rename_cancel"),
                Sense::click(),
            );
            let confirm_resp = ui.interact(
                confirm_r,
                egui::Id::NULL.with("ed_txt_preset_rename_confirm"),
                Sense::click(),
            );
            if cancel_resp.hovered() || confirm_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let cancel_bg = if cancel_resp.hovered() {
                Color32::from_rgb(0x46, 0x46, 0x4E)
            } else {
                Color32::from_rgb(0x38, 0x38, 0x3E)
            };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(6), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                cancel_r.center(),
                "Cancel",
                11.5,
                CtWeight::Regular,
                Color32::WHITE,
                cancel_bg,
            );

            let can_confirm = !rename_buf.trim().is_empty();
            let confirm_bg = if !can_confirm {
                Color32::from_rgb(0x28, 0x58, 0x5C)
            } else if confirm_resp.hovered() {
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                cyan
            };
            ui.painter().rect_filled(confirm_r, CornerRadius::same(6), confirm_bg);
            cleartype_text.paint_center_w(
                ui,
                confirm_r.center(),
                "Confirm",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0E, 0x16, 0x18),
                confirm_bg,
            );

            if confirm_resp.clicked() && can_confirm {
                confirm = true;
            }
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            let out_click = scrim.clicked()
                && ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| !mrect.contains(p)));
            if cancel_resp.clicked() || esc || out_click {
                cancel = true;
            }
        });

    if confirm {
        let trimmed = rename_buf.trim().to_owned();
        if state.rename_text_preset(idx, &trimmed) {
            ui_state.show_toast(format!("Renamed preset to \"{trimmed}\""), now);
        }
        *rename_idx = None;
    } else if cancel {
        *rename_idx = None;
    }
}

/// Renders CapCut 10.0 `Text > Yours > Presets` (`BrandMaterialMenuBar.qml` pinned header with
/// `<brand_space_name>` + `[↻] | [⏣]`, `"No content"` empty state with `media_common_empty_icon.svg`,
/// and populated `My presets` / Brand Space preset cards).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_yours_presets_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let st_id = text_yours_ui_state_id();
    let mut yst = ui
        .ctx()
        .data(|d| d.get_temp::<TextYoursUiState>(st_id))
        .unwrap_or_default();

    let presets = state.text_presets.clone();
    let brand_presets = state.brand_text_presets.clone();
    let card_w = 86.0_f32;
    let gap = 12.0_f32;
    let left_start = (content_rect.min.x + 13.0).round();
    let header_left = (content_rect.min.x + 12.0).round();
    let right_x = (content_rect.max.x - 12.0).round();
    let header_top = (content_rect.min.y + 12.0).round();
    let header_h = 24.0_f32;
    let header_cy = (header_top + header_h * 0.5).round();
    let avail_w = (content_rect.max.x - 12.0 - left_start).max(card_w);
    let cols = compute_grid_columns(avail_w, card_w, gap);
    let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);

    // 1. Pinned CapCut 10.0 `BrandMaterialMenuBar.qml` header:
    //    Left: active brand space name (`"doa ibu778 ruang"`, ElideRight).
    //    Right: `24×24` Refresh (`panel_refresh_exact` 16×16) | `1×8` divider | `24×24` Settings (`panel_settings_exact` 18×18).
    let gear_r = Rect::from_min_size(Pos2::new((right_x - 24.0).round(), header_top), Vec2::splat(24.0));
    let div_x = (gear_r.min.x - 4.5).round();
    let ref_r = Rect::from_min_size(
        Pos2::new((gear_r.min.x - 9.0 - 24.0).round(), header_top),
        Vec2::splat(24.0),
    );

    let show_space_dropdown = brand_space_shows_dropdown(state.brand_spaces.len());
    let space_max_w = (ref_r.min.x - header_left - if show_space_dropdown { 22.0 } else { 10.0 }).max(40.0);
    let space_col = Color32::from_rgb(0xE0, 0xE0, 0xE8);
    let space_disp = fit_label_ellipsis(
        ui,
        cleartype_text,
        &state.brand_space_name,
        11.5,
        CtWeight::Regular,
        space_col,
        panel_bg,
        space_max_w,
    );
    let space_text_w = cleartype_text.measure_width(
        ui,
        &space_disp,
        11.5,
        CtWeight::Regular,
        space_col,
        panel_bg,
    );
    let space_anchor_r = Rect::from_min_size(
        Pos2::new(header_left - 4.0, header_top),
        Vec2::new(
            (space_text_w + if show_space_dropdown { 22.0 } else { 8.0 }).min(ref_r.min.x - header_left),
            header_h,
        ),
    );
    if show_space_dropdown {
        let space_resp = ui.interact(
            space_anchor_r,
            egui::Id::NULL.with("ed_txt_presets_space_switcher"),
            Sense::click(),
        );
        if space_resp.hovered() || yst.brand_space_menu_open {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                space_anchor_r,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            );
        }
        let sbg = if space_resp.hovered() || yst.brand_space_menu_open {
            Color32::from_rgb(0x36, 0x36, 0x3A)
        } else {
            panel_bg
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(header_left, header_cy),
            &space_disp,
            11.5,
            CtWeight::Regular,
            space_col,
            sbg,
        );
        let arrow_tex = if yst.brand_space_menu_open {
            editor_icons.media_bar_compose_up.id()
        } else {
            editor_icons.media_bar_compose_down.id()
        };
        ui.painter().image(
            arrow_tex,
            Rect::from_center_size(
                Pos2::new((header_left + space_text_w + 8.0).round(), header_cy),
                Vec2::new(8.0, 16.0),
            ),
            uv,
            Color32::WHITE,
        );
        if space_resp.clicked() {
            yst.brand_space_menu_open = !yst.brand_space_menu_open;
        }
    } else {
        yst.brand_space_menu_open = false;
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(header_left, header_cy),
            &space_disp,
            11.5,
            CtWeight::Regular,
            space_col,
            panel_bg,
        );
    }

    let ref_resp = ui.interact(ref_r, egui::Id::NULL.with("ed_txt_presets_refresh_btn"), Sense::click());
    let gear_resp = ui.interact(gear_r, egui::Id::NULL.with("ed_txt_presets_brand_gear_btn"), Sense::click());
    if ref_resp.hovered() || gear_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ref_resp.hovered() {
        ui.painter().rect_filled(
            ref_r,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        );
        ref_resp.clone().on_hover_text("Refresh");
    }
    ui.painter().image(
        editor_icons.panel_refresh_exact.id(),
        Rect::from_center_size(ref_r.center(), Vec2::splat(16.0)),
        uv,
        if ref_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xE0, 0xE0, 0xE8)
        },
    );
    ui.painter().line_segment(
        [Pos2::new(div_x, header_cy - 4.0), Pos2::new(div_x, header_cy + 4.0)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 31)),
    );
    if gear_resp.hovered() {
        ui.painter().rect_filled(
            gear_r,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        );
        gear_resp.clone().on_hover_text("Brand kit");
    }
    ui.painter().image(
        editor_icons.panel_settings_exact.id(),
        Rect::from_center_size(gear_r.center(), Vec2::splat(18.0)),
        uv,
        if gear_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xE0, 0xE0, 0xE8)
        },
    );
    if ref_resp.clicked() {
        yst.presets_refresh_count += 1;
        ui_state.show_toast("Presets synced", now);
    }
    if gear_resp.clicked() {
        yst.no_access_modal_open = true;
    }

    // 2. Body below `BrandMaterialMenuBar` (`topMargin: 4` -> `content_rect.min.y + 40.0`).
    let body_r = Rect::from_min_max(
        Pos2::new(content_rect.min.x, (header_top + header_h + 4.0).round()),
        Pos2::new(content_rect.max.x, (content_rect.max.y - 6.0).max(header_top + header_h + 64.0)),
    );

    let preset_ctx_id = egui::Id::NULL.with("ed_txt_my_preset_ctx_menu");
    let mut preset_ctx = ui.ctx().data(|d| d.get_temp::<PresetCardContextMenu>(preset_ctx_id));

    if presets.is_empty() && brand_presets.is_empty() {
        // Exact CapCut 10.0 `TextBrandPresetPanelView.qml` + `NewLoadTipPanel.qml` empty state:
        // centered `media_common_empty_icon.svg` (49×48) + `"No content"`.
        let cx = body_r.center().x.round();
        let icon_top = compute_empty_icon_top(body_r.min.y, body_r.height(), 80.0);
        let icon_r = Rect::from_min_size(Pos2::new((cx - 24.5).round(), icon_top), Vec2::new(49.0, 48.0));
        ui.painter()
            .image(editor_icons.media_common_empty.id(), icon_r, uv, Color32::WHITE);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, (icon_r.max.y + 12.0).round()),
            "No content",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x86, 0x86, 0x8C),
            panel_bg,
        );
    } else {
        let brand_rows = brand_presets.len().div_ceil(cols);
        let my_rows = presets.len().div_ceil(cols);
        let preset_row_pitch = card_w + 26.0;
        let mut total_h = 4.0_f32;
        if !presets.is_empty() {
            total_h += (my_rows as f32) * preset_row_pitch + if brand_presets.is_empty() { 4.0 } else { 12.0 };
        }
        if !brand_presets.is_empty() {
            total_h += (brand_rows as f32) * (card_w + 28.0) + 8.0;
        }
        update_grid_scroll(ui, body_r, total_h, &mut yst.presets_scroll_y);

        ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
            ui.set_clip_rect(body_r);
            let mut cursor_y = (body_r.min.y - yst.presets_scroll_y).round();

            // 2a. User-saved `My presets` cards (`86×86` card + `18px` caption = `104px` cell height).
            if !presets.is_empty() {
                for (idx, preset) in presets.iter().enumerate() {
                    let col = idx % cols;
                    let row = idx / cols;
                    let cr = Rect::from_min_size(
                        Pos2::new(
                            (left_start + (col as f32) * (card_w + gap)).round(),
                            (cursor_y + (row as f32) * preset_row_pitch).round(),
                        ),
                        Vec2::splat(card_w),
                    );
                    if cr.max.y + 18.0 < body_r.min.y || cr.min.y > body_r.max.y {
                        continue;
                    }
                    let add_r = Rect::from_min_size(
                        Pos2::new((cr.max.x - 4.0 - 18.0).round(), (cr.max.y - 4.0 - 18.0).round()),
                        Vec2::splat(18.0),
                    );
                    let over_add = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| add_r.contains(p)));
                    let card_resp = ui.interact(
                        if over_add { Rect::NOTHING } else { cr.intersect(body_r) },
                        egui::Id::NULL.with(("ed_txt_my_preset_card", idx)),
                        Sense::click_and_drag(),
                    );
                    let add_resp = ui.interact(
                        add_r.intersect(body_r),
                        egui::Id::NULL.with(("ed_txt_my_preset_add", idx)),
                        Sense::click(),
                    );
                    let hovered = card_resp.hovered() || add_resp.hovered();
                    if hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(cr, CornerRadius::same(8), card_bg);
                    if hovered {
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(8),
                            Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                            StrokeKind::Inside,
                        );
                    } else {
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(8),
                            Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                            StrokeKind::Inside,
                        );
                    }
                    let preview_center = cr.center().round();
                    if let Some(b_spec) = preset
                        .style
                        .bubble_style_index
                        .and_then(|i| ::timeline::TEXT_BUBBLE_PRESETS.get(i))
                    {
                        super::text_bubble_ui::paint_bubble_shape(
                            ui.painter(),
                            Rect::from_center_size(preview_center, Vec2::new(card_w - 22.0, 28.0)),
                            b_spec,
                            0.0,
                            preview_center,
                            1.0,
                        );
                    }
                    if let Some(fx_spec) = preset
                        .style
                        .text_effect_index
                        .and_then(|i| TEXT_EFFECT_PRESETS.get(i))
                    {
                        let plan = super::text_effects_ui::text_effect_render_plan(fx_spec, 0.72, 1.0);
                        let font = FontId::new(14.5, FontFamily::Proportional);
                        super::text_effects_ui::paint_centered_text_with_effect_plan(
                            ui.painter(),
                            preview_center,
                            Vec2::new(22.0, 10.0),
                            &font,
                            "Text",
                            &plan,
                        );
                    } else {
                        let [tr, tg, tb, ta] = preset.style.color_rgba;
                        cleartype_text.paint_center_w(
                            ui,
                            preview_center,
                            "Text",
                            13.0,
                            if preset.style.bold {
                                CtWeight::SemiBold
                            } else {
                                CtWeight::Regular
                            },
                            Color32::from_rgba_unmultiplied(tr, tg, tb, ta),
                            card_bg,
                        );
                    }
                    let name_col = Color32::from_rgb(0xB4, 0xB4, 0xBE);
                    let name_disp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        &preset.name,
                        10.5,
                        CtWeight::Regular,
                        name_col,
                        panel_bg,
                        card_w,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(cr.min.x, (cr.max.y + 9.0).round()),
                        &name_disp,
                        10.5,
                        CtWeight::Regular,
                        name_col,
                        panel_bg,
                    );
                    if hovered {
                        let btn_fill = if add_resp.hovered() {
                            rgb(EditorPalette::BRAND_CYAN_HOVER)
                        } else {
                            rgb(EditorPalette::BRAND_CYAN)
                        };
                        ui.painter().circle_filled(add_r.center(), 9.0, btn_fill);
                        ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                        if add_resp.hovered() {
                            add_resp.clone().on_hover_text("Add to track");
                        }
                    }
                    if card_resp.drag_started() {
                        ui_state.dragging_text_item = Some(TextYoursDragPayload::UserPreset {
                            index: idx,
                            name: preset.name.clone(),
                        });
                    }
                    if card_resp.secondary_clicked() {
                        let pos = ui
                            .input(|i| i.pointer.interact_pos())
                            .unwrap_or_else(|| cr.center());
                        preset_ctx = Some(PresetCardContextMenu { pos, idx });
                    }
                    if add_resp.clicked() || card_resp.double_clicked() {
                        let ph = state.timeline_playhead_secs;
                        if add_text_clip_with_empty_auto_zoom(state, ui_state, ph).is_some() {
                            if let Some(clip) = state.selected_text_clip_mut() {
                                clip.text_style = Some(preset.style.clone());
                            }
                            state.auto_saved_time = Some(media_import::local_time_hms());
                            ui_state.reset_player_cache();
                            ui_state.show_toast(format!("Added preset \"{}\" to track", preset.name), now);
                        }
                    } else if card_resp.clicked() {
                        if let Some(clip) = state.selected_text_clip_mut() {
                            clip.text_style = Some(preset.style.clone());
                            ui_state.reset_player_cache();
                            ui_state.show_toast(format!("Applied preset \"{}\"", preset.name), now);
                        }
                    }
                }
                cursor_y += (my_rows as f32) * preset_row_pitch + 12.0;
            }

            // 2b. Brand Space preset cards (when synced/present in active space).
            for (bidx, bp) in brand_presets.iter().enumerate() {
                let col = bidx % cols;
                let row = bidx / cols;
                let cr = Rect::from_min_size(
                    Pos2::new(
                        (left_start + (col as f32) * (card_w + gap)).round(),
                        (cursor_y + (row as f32) * (card_w + 28.0)).round(),
                    ),
                    Vec2::splat(card_w),
                );
                if cr.max.y + 18.0 < body_r.min.y || cr.min.y > body_r.max.y {
                    continue;
                }
                let add_r = Rect::from_min_size(
                    Pos2::new((cr.max.x - 22.0).round(), (cr.max.y - 22.0).round()),
                    Vec2::splat(18.0),
                );
                let over_add = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| add_r.contains(p)));
                let c_resp = ui.interact(
                    if over_add { Rect::NOTHING } else { cr.intersect(body_r) },
                    egui::Id::NULL.with(("ed_txt_brand_preset", bidx)),
                    Sense::click_and_drag(),
                );
                let a_resp = ui.interact(
                    add_r.intersect(body_r),
                    egui::Id::NULL.with(("ed_txt_brand_add", bidx)),
                    Sense::click(),
                );
                let hovered = c_resp.hovered() || a_resp.hovered();
                if hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(cr, CornerRadius::same(8), card_bg);
                if hovered {
                    ui.painter().rect_stroke(
                        cr,
                        CornerRadius::same(8),
                        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                        StrokeKind::Inside,
                    );
                } else {
                    ui.painter().rect_stroke(
                        cr,
                        CornerRadius::same(8),
                        Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                        StrokeKind::Inside,
                    );
                }
                let [br, bg_c, bb, ba] = bp.fill_rgba;
                cleartype_text.paint_center_w(
                    ui,
                    cr.center(),
                    &bp.sample_text,
                    10.5,
                    if bp.bold {
                        CtWeight::SemiBold
                    } else {
                        CtWeight::Regular
                    },
                    Color32::from_rgba_unmultiplied(br, bg_c, bb, ba),
                    card_bg,
                );
                if hovered {
                    let bfill = if a_resp.hovered() {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_r.center(), 9.0, bfill);
                    ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                    if a_resp.hovered() {
                        a_resp.clone().on_hover_text("Add to track");
                    }
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(cr.min.x, cr.max.y + 10.0),
                    &bp.name,
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xB4, 0xB4, 0xBE),
                    panel_bg,
                );
                if c_resp.drag_started() {
                    ui_state.dragging_text_item = Some(TextYoursDragPayload::BrandPreset {
                        index: bidx,
                        name: bp.name.clone(),
                    });
                }
                if a_resp.clicked() || c_resp.double_clicked() {
                    let ph = state.timeline_playhead_secs;
                    if add_text_clip_with_empty_auto_zoom(state, ui_state, ph).is_some() {
                        if let Some(clip) = state.selected_text_clip_mut() {
                            apply_brand_preset_to_clip(clip, bp, true);
                        }
                        state.auto_saved_time = Some(media_import::local_time_hms());
                        ui_state.reset_player_cache();
                        ui_state.show_toast(format!("Added brand preset \"{}\" to track", bp.name), now);
                    }
                } else if c_resp.clicked() {
                    if let Some(clip) = state.selected_text_clip_mut() {
                        apply_brand_preset_to_clip(clip, bp, false);
                        ui_state.reset_player_cache();
                        ui_state.show_toast(format!("Applied brand preset \"{}\"", bp.name), now);
                    }
                }
            }
        });
    }

    if let Some(menu) = preset_ctx.clone() {
        let (action, keep_open) = paint_text_preset_context_menu(ui.ctx(), &menu, cleartype_text);
        if let Some(act) = action {
            match act {
                PresetContextAction::Rename => {
                    if let Some(p) = state.text_presets.get(menu.idx) {
                        yst.preset_rename_idx = Some(menu.idx);
                        yst.preset_rename_buf = p.name.clone();
                    }
                }
                PresetContextAction::Delete => {
                    if let Some(removed) = state.remove_text_preset(menu.idx) {
                        ui_state.show_toast(format!("Deleted preset \"{}\"", removed.name), now);
                    }
                }
            }
        }
        if !keep_open {
            preset_ctx = None;
        }
    }
    ui.ctx().data_mut(|d| {
        if let Some(m) = preset_ctx {
            d.insert_temp(preset_ctx_id, m);
        } else {
            d.remove::<PresetCardContextMenu>(preset_ctx_id);
        }
    });

    if yst.brand_space_menu_open && show_space_dropdown {
        paint_brand_space_dropdown_popup(
            ui.ctx(),
            space_anchor_r,
            state,
            &mut yst.brand_space_menu_open,
            editor_icons,
            cleartype_text,
            uv,
        );
    }

    if yst.preset_rename_idx.is_some() {
        paint_preset_rename_modal(
            ui.ctx(),
            &mut yst.preset_rename_idx,
            &mut yst.preset_rename_buf,
            state,
            ui_state,
            cleartype_text,
            now,
        );
    }

    if yst.no_access_modal_open {
        paint_brand_kit_no_access_modal(ui.ctx(), &mut yst.no_access_modal_open, cleartype_text);
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, yst));
}

pub(super) fn paint_brand_kit_no_access_modal(
    ctx: &egui::Context,
    open: &mut bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let screen = ctx.content_rect();
    let mw = 300.0_f32;
    let mh = 192.0_f32;
    let mrect = Rect::from_center_size(screen.center(), Vec2::new(mw, mh));
    let mbg = Color32::from_rgb(0x26, 0x26, 0x2A);
    let cyan = rgb(EditorPalette::BRAND_CYAN);

    egui::Area::new(egui::Id::NULL.with("ed_txt_brand_no_access_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let scrim_resp = ui.interact(
                screen,
                egui::Id::NULL.with("ed_txt_brand_no_access_scrim"),
                Sense::click(),
            );
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            );
            ui.painter().rect(
                mrect,
                CornerRadius::same(10),
                mbg,
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40)),
                StrokeKind::Inside,
            );

            // Warning yellow triangle icon with overlaid white rounded mini-logo (`no_access.png`).
            let tri_c = Pos2::new(mrect.center().x, mrect.min.y + 44.0);
            let tri_pts = vec![
                Pos2::new(tri_c.x, tri_c.y - 18.0),
                Pos2::new(tri_c.x + 21.0, tri_c.y + 15.0),
                Pos2::new(tri_c.x - 21.0, tri_c.y + 15.0),
            ];
            let warn_col = Color32::from_rgb(0xF6, 0xC3, 0x32);
            ui.painter().add(eframe::egui::Shape::convex_polygon(
                tri_pts,
                warn_col,
                Stroke::new(2.5, warn_col),
            ));
            let ex_col = Color32::from_rgb(0x1E, 0x1E, 0x22);
            ui.painter().line_segment(
                [Pos2::new(tri_c.x, tri_c.y - 6.0), Pos2::new(tri_c.x, tri_c.y + 4.0)],
                Stroke::new(2.6, ex_col),
            );
            ui.painter().circle_filled(Pos2::new(tri_c.x, tri_c.y + 9.5), 1.6, ex_col);

            let badge_r = Rect::from_center_size(Pos2::new(tri_c.x + 15.0, tri_c.y + 10.0), Vec2::splat(20.0));
            ui.painter().rect_filled(badge_r, CornerRadius::same(5), Color32::WHITE);
            let bc = badge_r.center();
            let bs = Stroke::new(1.8, Color32::from_rgb(0x12, 0x12, 0x16));
            ui.painter().line_segment([Pos2::new(bc.x - 5.0, bc.y - 4.0), Pos2::new(bc.x + 4.0, bc.y - 1.5)], bs);
            ui.painter().line_segment([Pos2::new(bc.x - 5.0, bc.y + 4.0), Pos2::new(bc.x + 4.0, bc.y + 1.5)], bs);
            ui.painter().line_segment([Pos2::new(bc.x - 5.0, bc.y - 4.0), Pos2::new(bc.x - 5.0, bc.y + 4.0)], bs);
            ui.painter().line_segment([Pos2::new(bc.x + 5.0, bc.y - 4.0), Pos2::new(bc.x - 1.0, bc.y)], bs);
            ui.painter().line_segment([Pos2::new(bc.x - 1.0, bc.y), Pos2::new(bc.x + 5.0, bc.y + 4.0)], bs);

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(mrect.center().x, mrect.min.y + 88.0),
                "No access",
                15.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                mbg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(mrect.center().x, mrect.min.y + 114.0),
                "Manage brand assets in \"Brand kit\".",
                11.5,
                CtWeight::Regular,
                Color32::from_rgb(0x9C, 0x9C, 0xA6),
                mbg,
            );

            let ok_r = Rect::from_min_size(
                Pos2::new(mrect.min.x + 24.0, mrect.max.y - 52.0),
                Vec2::new(mw - 48.0, 34.0),
            );
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_txt_brand_no_access_ok"), Sense::click());
            if ok_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let ok_bg = if ok_resp.hovered() {
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                cyan
            };
            ui.painter().rect_filled(ok_r, CornerRadius::same(6), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                ok_r.center(),
                "OK",
                12.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0E, 0x16, 0x18),
                ok_bg,
            );

            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            let out_click = scrim_resp.clicked()
                && ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| !mrect.contains(p)));
            if ok_resp.clicked() || esc || out_click {
                *open = false;
            }
        });
}

/// Shared empty Brand Kit space view used by `Audio > Yours > Brand music` and
/// `Stickers > Yours > Brand stickers`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_brand_empty_space_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    brand_space_name: &str,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    refresh_count: &mut u32,
    no_access_modal_open: &mut bool,
    sync_toast: &'static str,
    id_salt: &'static str,
    now: f64,
) {
    let left_x = (content_rect.min.x + 13.0).round();
    let right_x = (content_rect.max.x - 14.0).round();
    let top_y = (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round();

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, top_y + 10.0),
        brand_space_name,
        11.5,
        CtWeight::Regular,
        Color32::from_rgb(0xE0, 0xE0, 0xE8),
        panel_bg,
    );

    let gear_r = Rect::from_min_size(Pos2::new((right_x - 20.0).round(), top_y), Vec2::splat(20.0));
    let div_x = (gear_r.min.x - 8.0).round();
    let ref_r = Rect::from_min_size(Pos2::new((div_x - 26.0).round(), top_y), Vec2::splat(20.0));
    let ref_resp = ui.interact(ref_r, egui::Id::NULL.with((id_salt, "ref")), Sense::click());
    let gear_resp = ui.interact(gear_r, egui::Id::NULL.with((id_salt, "gear")), Sense::click());
    if ref_resp.hovered() || gear_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_refresh_circle_glyph(
        ui.painter(),
        ref_r.center(),
        if ref_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xBC, 0xBC, 0xC6)
        },
    );
    ui.painter().line_segment(
        [Pos2::new(div_x, top_y + 4.0), Pos2::new(div_x, top_y + 16.0)],
        Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x46)),
    );
    paint_brand_hex_settings_glyph(
        ui.painter(),
        gear_r.center(),
        if gear_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xBC, 0xBC, 0xC6)
        },
    );
    if ref_resp.hovered() {
        ref_resp.clone().on_hover_text("Refresh");
    }
    if gear_resp.hovered() {
        gear_resp.clone().on_hover_text("Brand kit");
    }
    if ref_resp.clicked() {
        *refresh_count += 1;
        ui_state.show_toast(sync_toast, now);
    }
    if gear_resp.clicked() {
        *no_access_modal_open = true;
    }

    let cx = content_rect.center().x.round();
    let cy = (content_rect.center().y + 4.0).round();
    let icon_col = Color32::from_rgb(0x64, 0x64, 0x6D);
    let st = Stroke::new(1.5, icon_col);
    // Double tilted Brand Kit tag/card glyph matching CapCut 10.0 `Stickers > Yours`.
    let tag_c = Pos2::new(cx, cy - 22.0);
    let front_pts = vec![
        Pos2::new(tag_c.x - 13.0, tag_c.y - 2.0),
        Pos2::new(tag_c.x + 8.0, tag_c.y - 10.0),
        Pos2::new(tag_c.x + 13.0, tag_c.y + 5.0),
        Pos2::new(tag_c.x - 8.0, tag_c.y + 13.0),
        Pos2::new(tag_c.x - 13.0, tag_c.y + 5.0),
    ];
    for seg in front_pts.windows(2) {
        ui.painter().line_segment([seg[0], seg[1]], st);
    }
    ui.painter()
        .line_segment([front_pts[4], front_pts[0]], st);
    // Back peeking tag edge above top-left.
    ui.painter().line_segment(
        [Pos2::new(tag_c.x - 8.0, tag_c.y - 9.0), Pos2::new(tag_c.x + 3.0, tag_c.y - 13.5)],
        st,
    );
    ui.painter().line_segment(
        [Pos2::new(tag_c.x + 3.0, tag_c.y - 13.5), Pos2::new(tag_c.x + 5.5, tag_c.y - 9.0)],
        st,
    );
    ui.painter()
        .circle_stroke(Pos2::new(tag_c.x - 6.5, tag_c.y + 3.5), 2.3, st);

    let msg_col = Color32::from_rgb(0x78, 0x78, 0x82);
    let line1 = "Your brand assets will appear here. Upload media in Brand";
    let line1_w = cleartype_text.measure_width(ui, line1, 10.5, CtWeight::Regular, msg_col, panel_bg);
    let block_left = (cx - line1_w * 0.5).max(left_x);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(block_left, cy + 6.0),
        line1,
        10.5,
        CtWeight::Regular,
        msg_col,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(block_left, cy + 21.0),
        "kit.",
        10.5,
        CtWeight::Regular,
        msg_col,
        panel_bg,
    );

    if *no_access_modal_open {
        paint_brand_kit_no_access_modal(ui.ctx(), no_access_modal_open, cleartype_text);
    }
}

/// Applies a generated `SavedAiFont` visual style onto `clip`.
pub(super) fn apply_saved_ai_font_to_clip(
    clip: &mut CaptionClip,
    font: &::timeline::SavedAiFont,
    set_sample: bool,
) {
    if set_sample {
        clip.text = font.name.clone();
    }
    let st = clip.text_style.get_or_insert_with(CaptionClip::default_text_style);
    st.bold = font.bold;
    st.italic = font.italic;
    st.color_rgba = font.fill_rgba;
    st.stroke_enabled = true;
    st.stroke_color_rgba = font.outline_rgba;
    if let Some(fx_idx) = font.effect_id.as_deref().and_then(find_text_effect_index_by_id) {
        st.apply_text_effect(Some(fx_idx));
    } else {
        st.reset_text_effect();
    }
}

#[derive(Clone)]
struct AiFontContextMenu {
    pos: Pos2,
    id: String,
    name: String,
}

/// Renders CapCut 10.0 `AIFontAssetMenu.qml` right-click menu (`Delete`) on saved AI font cards.
fn paint_ai_font_context_menu(
    ctx: &egui::Context,
    menu: &AiFontContextMenu,
    cleartype_text: &mut ClearTypeTextCache,
) -> (bool, bool) {
    let pop_w = 132.0_f32;
    let pop_h = 38.0_f32;
    let screen = ctx.content_rect();
    let x = menu.pos.x.min((screen.max.x - pop_w - 6.0).max(screen.min.x)).round();
    let y = menu.pos.y.min((screen.max.y - pop_h - 6.0).max(screen.min.y)).round();
    let pop_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(pop_w, pop_h));
    let bg = Color32::from_rgb(0x28, 0x28, 0x2D);
    let mut delete_clicked = false;
    let mut keep_open = true;

    egui::Area::new(egui::Id::NULL.with("ed_txt_aifont_ctx_menu_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect(
                pop_r,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            let row_r = Rect::from_min_size(
                Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0),
                Vec2::new(pop_w - 12.0, 26.0),
            );
            let resp = ui.interact(
                row_r,
                egui::Id::NULL.with("ed_txt_aifont_ctx_opt_delete"),
                Sense::click(),
            );
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let rbg = if resp.hovered() {
                Color32::from_rgb(0x34, 0x34, 0x3A)
            } else {
                bg
            };
            if resp.hovered() {
                ui.painter().rect_filled(row_r, CornerRadius::same(5), rbg);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                "Delete",
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0xF2, 0x6A, 0x6A),
                rbg,
            );
            if resp.clicked() {
                delete_clicked = true;
                keep_open = false;
            }
        });

    if keep_open {
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let out_click = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| !pop_r.contains(p))
        });
        if esc || out_click {
            keep_open = false;
        }
    }
    (delete_clicked, keep_open)
}

/// Renders CapCut 10.0 `Text > Yours > AI fonts` (`AIFontAssetList.qml` top-right `[↻]` refresh,
/// `media_common_empty_icon.svg` + `"No AI fonts yet"` empty state, and `AIFontAssetCard.qml` cards).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_yours_ai_fonts_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let st_id = text_yours_ui_state_id();
    let mut yst = ui
        .ctx()
        .data(|d| d.get_temp::<TextYoursUiState>(st_id))
        .unwrap_or_default();

    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + 8.0).round();

    let ref_r = Rect::from_min_size(Pos2::new((right_x - 24.0).round(), top_y), Vec2::splat(24.0));
    let ref_resp = ui.interact(ref_r, egui::Id::NULL.with("ed_txt_aifonts_refresh_btn"), Sense::click());
    if ref_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            ref_r,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 31),
        );
        ref_resp.clone().on_hover_text("Refresh");
    }
    ui.painter().image(
        editor_icons.panel_refresh_exact.id(),
        Rect::from_center_size(ref_r.center(), Vec2::splat(16.0)),
        uv,
        if ref_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xE0, 0xE0, 0xE8)
        },
    );
    if ref_resp.clicked() {
        yst.ai_fonts_refresh_count += 1;
        ui_state.show_toast("AI fonts refreshed", now);
    }

    // `AIFontAssetList.qml`: `collectionViewTopMargin: 32`.
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (content_rect.min.y + 32.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(content_rect.min.y + 92.0)),
    );

    let ctx_menu_id = egui::Id::NULL.with("ed_txt_aifont_ctx_menu");
    let mut ctx_menu = ui.ctx().data(|d| d.get_temp::<AiFontContextMenu>(ctx_menu_id));

    if state.saved_ai_fonts.is_empty() {
        ctx_menu = None;
        let cx = body_r.center().x.round();
        let icon_top = compute_empty_icon_top(body_r.min.y, body_r.height(), 80.0);
        let icon_r = Rect::from_min_size(Pos2::new((cx - 24.5).round(), icon_top), Vec2::new(49.0, 48.0));
        ui.painter()
            .image(editor_icons.media_common_empty.id(), icon_r, uv, Color32::WHITE);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, (icon_r.max.y + 12.0).round()),
            "No AI fonts yet",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x86, 0x86, 0x8C),
            panel_bg,
        );
    } else {
        let fonts = state.saved_ai_fonts.clone();
        let card_w = 86.0_f32;
        let gap = 12.0_f32;
        let row_h = card_w + 18.0;
        let row_gap = 8.0_f32;
        let cols = compute_grid_columns(body_r.width(), card_w, gap);
        let rows = fonts.len().div_ceil(cols);
        update_grid_scroll(ui, body_r, (rows as f32) * (row_h + row_gap), &mut yst.ai_fonts_scroll_y);

        let mut remove_font: Option<(String, String)> = None;
        let mut apply_font: Option<::timeline::SavedAiFont> = None;
        let mut add_font: Option<::timeline::SavedAiFont> = None;

        ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
            ui.set_clip_rect(body_r);
            for (slot, font_item) in fonts.iter().enumerate() {
                let col = slot % cols;
                let row = slot / cols;
                let cr = Rect::from_min_size(
                    Pos2::new(
                        (body_r.min.x + 1.0 + (col as f32) * (card_w + gap)).round(),
                        (body_r.min.y + 4.0 + (row as f32) * (row_h + row_gap) - yst.ai_fonts_scroll_y)
                            .round(),
                    ),
                    Vec2::splat(card_w),
                );
                if cr.max.y + 18.0 < body_r.min.y || cr.min.y > body_r.max.y {
                    continue;
                }
                let del_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.min.y + 4.0), Vec2::splat(18.0));
                let add_r = Rect::from_min_size(Pos2::new(cr.max.x - 22.0, cr.max.y - 22.0), Vec2::splat(18.0));
                let over_sub = ui.input(|i| {
                    i.pointer.interact_pos().is_some_and(|p| del_r.contains(p) || add_r.contains(p))
                });
                let card_resp = ui.interact(
                    if over_sub { Rect::NOTHING } else { cr.intersect(body_r) },
                    egui::Id::NULL.with(("ed_txt_aifont_card", &font_item.id)),
                    Sense::click_and_drag(),
                );
                let del_resp = ui.interact(
                    del_r.intersect(body_r),
                    egui::Id::NULL.with(("ed_txt_aifont_del", &font_item.id)),
                    Sense::click(),
                );
                let add_resp = ui.interact(
                    add_r.intersect(body_r),
                    egui::Id::NULL.with(("ed_txt_aifont_add", &font_item.id)),
                    Sense::click(),
                );
                let hovered = card_resp.hovered() || del_resp.hovered() || add_resp.hovered();
                if hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                let cbg = Color32::from_rgb(0x2F, 0x2F, 0x35);
                ui.painter().rect_filled(cr, CornerRadius::same(8), cbg);
                if hovered {
                    ui.painter().rect_stroke(
                        cr,
                        CornerRadius::same(8),
                        Stroke::new(1.3, rgb(EditorPalette::BRAND_CYAN)),
                        StrokeKind::Inside,
                    );
                } else {
                    ui.painter().rect_stroke(
                        cr,
                        CornerRadius::same(8),
                        Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                        StrokeKind::Inside,
                    );
                }
                let glow = Color32::from_rgba_unmultiplied(
                    font_item.glow_rgba[0],
                    font_item.glow_rgba[1],
                    font_item.glow_rgba[2],
                    70,
                );
                ui.painter().circle_filled(cr.center(), 20.0, glow);
                let fg = Color32::from_rgba_unmultiplied(
                    font_item.fill_rgba[0],
                    font_item.fill_rgba[1],
                    font_item.fill_rgba[2],
                    255,
                );
                ui.painter().text(
                    cr.center(),
                    egui::Align2::CENTER_CENTER,
                    "Aa",
                    FontId::new(22.0, FontFamily::Proportional),
                    fg,
                );
                if hovered {
                    ui.painter().circle_filled(
                        del_r.center(),
                        9.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 128),
                    );
                    ui.painter().image(
                        editor_icons.ai_font_delete_trash.id(),
                        Rect::from_center_size(del_r.center(), Vec2::splat(13.0)),
                        uv,
                        if del_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(0xD8, 0xD8, 0xE2)
                        },
                    );
                    if del_resp.hovered() {
                        del_resp.clone().on_hover_text("Delete");
                    }

                    let bcol = if add_resp.hovered() {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_r.center(), 9.0, bcol);
                    ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                    if add_resp.hovered() {
                        add_resp.clone().on_hover_text("Add to track");
                    }
                }
                let cap_col = Color32::from_rgb(0xBE, 0xBE, 0xC8);
                let cap_disp = fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    &font_item.name,
                    10.0,
                    CtWeight::Regular,
                    cap_col,
                    panel_bg,
                    card_w,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(cr.center().x, cr.max.y + 9.0),
                    &cap_disp,
                    10.0,
                    CtWeight::Regular,
                    cap_col,
                    panel_bg,
                );
                if card_resp.drag_started() {
                    ui_state.dragging_text_item = Some(TextYoursDragPayload::AiFont {
                        id: font_item.id.clone(),
                        name: font_item.name.clone(),
                    });
                }
                if card_resp.secondary_clicked() {
                    let pos = ui
                        .input(|i| i.pointer.interact_pos())
                        .unwrap_or_else(|| cr.center());
                    ctx_menu = Some(AiFontContextMenu {
                        pos,
                        id: font_item.id.clone(),
                        name: font_item.name.clone(),
                    });
                }
                if del_resp.clicked() {
                    remove_font = Some((font_item.id.clone(), font_item.name.clone()));
                } else if add_resp.clicked() || card_resp.double_clicked() {
                    add_font = Some(font_item.clone());
                } else if card_resp.clicked() {
                    apply_font = Some(font_item.clone());
                }
            }
        });

        if let Some(menu) = ctx_menu.clone() {
            let (delete_clicked, keep_open) = paint_ai_font_context_menu(ui.ctx(), &menu, cleartype_text);
            if delete_clicked {
                remove_font = Some((menu.id.clone(), menu.name.clone()));
            }
            if !keep_open {
                ctx_menu = None;
            }
        }

        if let Some((id, name)) = remove_font {
            if state.remove_saved_ai_font(&id) {
                ui_state.show_toast(format!("Deleted AI font \"{name}\""), now);
            }
        } else if let Some(font_item) = add_font {
            let ph = state.timeline_playhead_secs;
            if add_text_clip_with_empty_auto_zoom(state, ui_state, ph).is_some() {
                if let Some(clip) = state.selected_text_clip_mut() {
                    apply_saved_ai_font_to_clip(clip, &font_item, true);
                }
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.reset_player_cache();
                ui_state.show_toast(format!("Added AI font \"{}\" to track", font_item.name), now);
            }
        } else if let Some(font_item) = apply_font {
            if let Some(clip) = state.selected_text_clip_mut() {
                apply_saved_ai_font_to_clip(clip, &font_item, false);
                ui_state.reset_player_cache();
                ui_state.show_toast(format!("Applied AI font \"{}\"", font_item.name), now);
            }
        }
    }

    ui.ctx().data_mut(|d| {
        if let Some(m) = ctx_menu {
            d.insert_temp(ctx_menu_id, m);
        } else {
            d.remove::<AiFontContextMenu>(ctx_menu_id);
        }
        d.insert_temp(st_id, yst);
    });
}

/// Measures and truncates `raw` with `"..."` when wider than `max_w`.
#[allow(clippy::too_many_arguments)]
#[derive(Clone, Copy)]
enum LabelElideMode {
    Trailing,
    Middle,
}

#[allow(clippy::too_many_arguments)]
fn fit_label_with_mode(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    raw: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
    mode: LabelElideMode,
) -> String {
    if cleartype_text.measure_width(ui, raw, size, weight, fg, bg) <= max_w {
        return raw.to_owned();
    }
    let chars: Vec<char> = raw.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    match mode {
        LabelElideMode::Trailing => {
            let mut out = String::new();
            for ch in chars {
                let cand = format!("{out}{ch}...");
                if cleartype_text.measure_width(ui, &cand, size, weight, fg, bg) > max_w {
                    break;
                }
                out.push(ch);
            }
            format!("{out}...")
        }
        LabelElideMode::Middle => {
            for kept in (2..chars.len()).rev() {
                let head = kept.div_ceil(2);
                let tail = kept - head;
                let head_str: String = chars[..head].iter().collect();
                let tail_str: String = chars[chars.len() - tail..].iter().collect();
                let cand = format!("{head_str}...{tail_str}");
                if cleartype_text.measure_width(ui, &cand, size, weight, fg, bg) <= max_w {
                    return cand;
                }
            }
            fit_label_with_mode(
                ui,
                cleartype_text,
                raw,
                size,
                weight,
                fg,
                bg,
                max_w,
                LabelElideMode::Trailing,
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fit_label_ellipsis(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    raw: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> String {
    fit_label_with_mode(
        ui,
        cleartype_text,
        raw,
        size,
        weight,
        fg,
        bg,
        max_w,
        LabelElideMode::Trailing,
    )
}

/// Truncates `raw` in the center (`"Hardw...ecord"`) to fit `max_w` matching CapCut card captions.
#[allow(clippy::too_many_arguments)]
pub(super) fn fit_label_middle_ellipsis(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    raw: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> String {
    fit_label_with_mode(
        ui,
        cleartype_text,
        raw,
        size,
        weight,
        fg,
        bg,
        max_w,
        LabelElideMode::Middle,
    )
}

/// Shared dark CapCut Panel 1 search box with magnifying glass, placeholder truncation,
/// single-line input, and optional clear (`×`) button.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_panel_search_box(
    ui: &mut egui::Ui,
    search_r: Rect,
    query: &mut String,
    hint: &str,
    search_icon_id: egui::TextureId,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    id_salt: &'static str,
) {
    // CapCut 10.0 catalog search input: #1D1D20 dark fill, 1px #323236 border, crisp icon & placeholder.
    let search_bg = Color32::from_rgb(0x1D, 0x1D, 0x20);
    ui.painter().rect(
        search_r,
        CornerRadius::same(4),
        search_bg,
        Stroke::new(1.0, Color32::from_rgb(0x32, 0x32, 0x36)),
        StrokeKind::Inside,
    );
    ui.painter().image(
        search_icon_id,
        Rect::from_center_size(
            Pos2::new((search_r.min.x + 12.0).round(), search_r.center().y.round()),
            Vec2::splat(13.0),
        ),
        uv,
        Color32::from_rgb(0x62, 0x62, 0x68),
    );
    let is_empty = query.is_empty();
    let clear_r = Rect::from_min_size(
        Pos2::new((search_r.max.x - 20.0).round(), (search_r.min.y + 4.0).round()),
        Vec2::splat(16.0),
    );
    let edit_max_x = if is_empty {
        search_r.max.x - 6.0
    } else {
        clear_r.min.x - 2.0
    };
    if is_empty {
        let hint_col = Color32::from_rgb(0x76, 0x76, 0x7C);
        let hint_max_w = (edit_max_x - (search_r.min.x + 24.0)).max(24.0);
        let hint_disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            hint,
            10.5,
            CtWeight::Regular,
            hint_col,
            search_bg,
            hint_max_w,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((search_r.min.x + 24.0).round(), search_r.center().y.round()),
            &hint_disp,
            10.5,
            CtWeight::Regular,
            hint_col,
            search_bg,
        );
    }
    let edit_r = Rect::from_min_max(
        Pos2::new((search_r.min.x + 20.0).round(), (search_r.min.y + 4.0).round()),
        Pos2::new(edit_max_x.max(search_r.min.x + 28.0), (search_r.max.y - 3.0).round()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
        let mut visuals = ui.style().visuals.clone();
        visuals.extreme_bg_color = Color32::TRANSPARENT;
        visuals.selection.stroke = Stroke::NONE;
        if is_empty {
            visuals.text_cursor.stroke = Stroke::NONE;
        }
        *ui.visuals_mut() = visuals;
        ui.add_sized(
            edit_r.size(),
            egui::TextEdit::singleline(query)
                .id_salt((id_salt, "input"))
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::WHITE)
                .frame(egui::Frame::NONE),
        );
    });
    if !is_empty {
        let clr_resp = ui.interact(clear_r, egui::Id::NULL.with((id_salt, "clear")), Sense::click());
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cc = clear_r.center();
        let cst = Stroke::new(
            1.4,
            if clr_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0x88, 0x88, 0x92)
            },
        );
        ui.painter()
            .line_segment([Pos2::new(cc.x - 3.5, cc.y - 3.5), Pos2::new(cc.x + 3.5, cc.y + 3.5)], cst);
        ui.painter()
            .line_segment([Pos2::new(cc.x + 3.5, cc.y - 3.5), Pos2::new(cc.x - 3.5, cc.y + 3.5)], cst);
        if clr_resp.clicked() {
            query.clear();
        }
    }
}

/// Visual backing style for top-left `Pro` diamond badges on CapCut catalog thumbnails.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CatalogProBadgeStyle {
    DarkBackdrop,
    SoftPeriwinkle,
}

pub(super) fn paint_catalog_card_pro_badge(
    painter: &egui::Painter,
    card_rect: Rect,
    editor_icons: &EditorIconTextures,
    uv: Rect,
    style: CatalogProBadgeStyle,
) {
    match style {
        CatalogProBadgeStyle::DarkBackdrop => {
            let badge_r = Rect::from_min_size(card_rect.min + Vec2::splat(4.0), Vec2::splat(16.0));
            painter.rect_filled(
                badge_r,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(18, 18, 22, 185),
            );
            painter.image(
                editor_icons.proj_vip_diamond.id(),
                Rect::from_center_size(badge_r.center(), Vec2::splat(12.0)),
                uv,
                Color32::WHITE,
            );
        }
        CatalogProBadgeStyle::SoftPeriwinkle => {
            let badge_r = Rect::from_min_size(card_rect.min + Vec2::splat(3.5), Vec2::splat(15.0));
            painter.rect_filled(
                badge_r,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(118, 112, 188, 118),
            );
            painter.rect_stroke(
                badge_r,
                CornerRadius::same(4),
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(218, 214, 255, 48)),
                StrokeKind::Inside,
            );
            painter.image(
                editor_icons.proj_vip_diamond.id(),
                Rect::from_center_size(badge_r.center(), Vec2::splat(12.5)),
                uv,
                Color32::WHITE,
            );
        }
    }
}

/// Paints top-left `Pro` diamond badge, optional hover/starred `☆/★` favorite toggle,
/// and bottom-right `[⬇]` / cyan `[+]` overlay buttons shared across Stickers & Effects card grids.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_catalog_card_overlay_controls(
    painter: &egui::Painter,
    card_rect: Rect,
    star_rect: Rect,
    act_rect: Rect,
    editor_icons: &EditorIconTextures,
    uv: Rect,
    pro: bool,
    show_star: bool,
    is_fav: bool,
    downloaded: bool,
    hovered: bool,
    is_selected: bool,
    act_hovered: bool,
) {
    paint_catalog_card_overlay_controls_styled(
        painter,
        card_rect,
        star_rect,
        act_rect,
        editor_icons,
        uv,
        pro,
        CatalogProBadgeStyle::DarkBackdrop,
        show_star,
        is_fav,
        downloaded,
        hovered,
        is_selected,
        act_hovered,
    );
}

/// Styled variant of [`paint_catalog_card_overlay_controls`] allowing per-panel `Pro` badge styling.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_catalog_card_overlay_controls_styled(
    painter: &egui::Painter,
    card_rect: Rect,
    star_rect: Rect,
    act_rect: Rect,
    editor_icons: &EditorIconTextures,
    uv: Rect,
    pro: bool,
    pro_style: CatalogProBadgeStyle,
    show_star: bool,
    is_fav: bool,
    downloaded: bool,
    hovered: bool,
    is_selected: bool,
    act_hovered: bool,
) {
    if pro {
        paint_catalog_card_pro_badge(painter, card_rect, editor_icons, uv, pro_style);
    }

    if show_star && (hovered || is_fav) {
        painter.circle_filled(
            star_rect.center(),
            8.5,
            Color32::from_rgba_unmultiplied(18, 18, 22, 195),
        );
        paint_star_glyph(
            painter,
            star_rect.center(),
            4.8,
            if is_fav {
                Color32::from_rgb(0xFF, 0xC8, 0x3D)
            } else {
                Color32::from_rgb(0xC0, 0xC0, 0xCC)
            },
            is_fav,
        );
    }

    if downloaded || hovered || is_selected {
        let bcol = if act_hovered {
            rgb(EditorPalette::BRAND_CYAN_HOVER)
        } else {
            rgb(EditorPalette::BRAND_CYAN)
        };
        painter.circle_filled(act_rect.center(), 9.0, bcol);
        painter.image(editor_icons.media_card_add.id(), act_rect, uv, Color32::WHITE);
    } else {
        painter.circle_filled(
            act_rect.center(),
            8.5,
            Color32::from_rgba_unmultiplied(22, 22, 26, 180),
        );
        painter.circle_stroke(
            act_rect.center(),
            8.5,
            Stroke::new(0.6, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        );
        let dc = act_rect.center();
        let dst = Stroke::new(1.25, Color32::from_rgb(0xE8, 0xE8, 0xEE));
        // Downward arrow stem + chevron head above horizontal tray bar with end ticks (`⤓`).
        painter.line_segment([Pos2::new(dc.x, dc.y - 3.8), Pos2::new(dc.x, dc.y + 1.3)], dst);
        painter.line_segment([Pos2::new(dc.x - 2.5, dc.y - 1.0), Pos2::new(dc.x, dc.y + 1.5)], dst);
        painter.line_segment([Pos2::new(dc.x + 2.5, dc.y - 1.0), Pos2::new(dc.x, dc.y + 1.5)], dst);
        painter.line_segment([Pos2::new(dc.x - 3.5, dc.y + 3.4), Pos2::new(dc.x + 3.5, dc.y + 3.4)], dst);
        painter.line_segment([Pos2::new(dc.x - 3.5, dc.y + 1.9), Pos2::new(dc.x - 3.5, dc.y + 3.4)], dst);
        painter.line_segment([Pos2::new(dc.x + 3.5, dc.y + 1.9), Pos2::new(dc.x + 3.5, dc.y + 3.4)], dst);
    }
}

/// Paints the shared Video Inspector inline card frame (`#2E2E32`, 1px `#3D3D42` stroke, 6px
/// radius) with a cyan section tag and returns `(card_rect, card_bg, tag_width)`.
pub(super) fn paint_inspector_active_strip_frame(
    ui: &mut egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    body_rect: Rect,
    card_height: f32,
    tag_text: &str,
    tag_y_offset_from_top: Option<f32>,
) -> (Rect, Color32, f32) {
    let card_r = Rect::from_min_size(
        Pos2::new((body_rect.min.x + 12.0).round(), (body_rect.min.y + 8.0).round()),
        Vec2::new((body_rect.width() - 24.0).max(80.0).round(), card_height),
    );
    let card_bg = Color32::from_rgb(0x2E, 0x2E, 0x32);
    ui.painter().rect(
        card_r,
        CornerRadius::same(6),
        card_bg,
        Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
        StrokeKind::Inside,
    );
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let tag_y = match tag_y_offset_from_top {
        Some(offset) => (card_r.min.y + offset).round(),
        None => card_r.center().y.round(),
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 10.0, tag_y),
        tag_text,
        10.5,
        CtWeight::SemiBold,
        cyan,
        card_bg,
    );
    let tag_w = cleartype_text.measure_width(ui, tag_text, 10.5, CtWeight::SemiBold, cyan, card_bg);
    (card_r, card_bg, tag_w)
}

/// Renders an interactive `×` detach button inside an Inspector active strip and returns its `Response`.
pub(super) fn paint_inspector_close_x_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    half_arm: f32,
    stroke_w: f32,
) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let col = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xA6, 0xA6, 0xB0)
    };
    let rc = rect.center();
    ui.painter().line_segment(
        [Pos2::new(rc.x - half_arm, rc.y - half_arm), Pos2::new(rc.x + half_arm, rc.y + half_arm)],
        Stroke::new(stroke_w, col),
    );
    ui.painter().line_segment(
        [Pos2::new(rc.x + half_arm, rc.y - half_arm), Pos2::new(rc.x - half_arm, rc.y + half_arm)],
        Stroke::new(stroke_w, col),
    );
    resp
}
