//! CapCut 10.0 `Text > Effects` Inspector subtab (`text_effects_ui.rs`).
//!
//! Matches CapCut Desktop 10.0 (`FlowerSettingSubView.qml` + `FlowerItemInfoView.qml` +
//! `TextFlowerThirdTabList.qml` + `materialCollectEmptyItemView.qml`):
//! - Top search bar (`Search for text effects/style`)
//! - Scrollable/expandable pill bar (`[★]`, `Trending`, `Christmas 🎄`, `New Year🎆`, `Classic`,
//!   `NEW`, `Hits`) with horizontal fade masks & auto-scroll when collapsed, 2-row wrap + hairline
//!   divider when expanded
//! - Right-side `[funnel]` Commercial dropdown (`All` / `Commercial` with cyan `✓`) & `[▾/▴]` expand
//! - 4-column `62×62` (`gap=16`) gallery backed by live CapCut 1,016-effect catalog + WebP thumbnails
//!   (gracefully falling back to procedural `TEXT_EFFECT_PRESETS` when CapCut is not installed)
//! - Top-left VIP `[◆]` (`voiceover_vip_subscribed`) & bottom-right dark-circle `[☆]` favorite button.

use std::collections::HashSet;

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, TEXT_EFFECT_PRESETS, TextEffectCategory, TextEffectSpec,
    TextEffectStyleKind, text_effects_matching,
};

use super::text_bubble_ui::bubble_grid_metrics;
use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::text_effects_catalog_win::{
    CapCutTextEffectEntry, capcut_text_effects_catalog, try_capcut_text_effects_catalog,
    with_text_effect_thumb_cache,
};
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

/// Temp storage ID for `TextEffectsUiState` (exposed for deterministic Inspector UI tests).
pub(super) fn text_effects_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_cap_text_effects_ui_state")
}

/// Persistent UI state for CapCut 10.0 `Text > Effects` subtab.
#[derive(Clone)]
pub(super) struct TextEffectsUiState {
    pub search_query: String,
    pub active_category: TextEffectCategory,
    pub favorites_only: bool,
    pub commercial_only: bool,
    pub filter_open: bool,
    pub categories_expanded: bool,
    pub category_scroll_x: f32,
    pub scroll_y: f32,
    pub downloaded: HashSet<usize>,
    pub favorites: HashSet<usize>,
}

impl Default for TextEffectsUiState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            active_category: TextEffectCategory::Trending,
            favorites_only: false,
            commercial_only: false,
            filter_open: false,
            categories_expanded: false,
            category_scroll_x: 0.0,
            scroll_y: 0.0,
            downloaded: HashSet::new(),
            favorites: HashSet::new(),
        }
    }
}

/// Renders the CapCut 10.0 `Text > Effects` Inspector subtab inside `main_rect`
/// (`FlowerSettingSubView.qml` + `TextFlowerThirdTabList.qml`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_effects_subtab(
    ui: &mut egui::Ui,
    main_rect: Rect,
    sub_bar_bottom: f32,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    is_text: bool,
) {
    let pad_x = 12.0;
    let left_x = (main_rect.min.x + pad_x).round();
    let right_x = (main_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(160.0);

    let st_id = text_effects_ui_state_id();
    let mut fx_state = ui
        .ctx()
        .data(|d| d.get_temp::<TextEffectsUiState>(st_id))
        .unwrap_or_default();
    fx_state.favorites.clear();
    for (idx, spec) in TEXT_EFFECT_PRESETS.iter().enumerate() {
        if state.is_text_effect_favorite(spec.id) {
            fx_state.favorites.insert(idx);
        }
    }

    let mut cur_style = if is_text {
        state
            .selected_text_clip()
            .map(|c| c.effective_style(&state.caption_style).clone())
            .unwrap_or_else(::timeline::CaptionClip::default_text_style)
    } else {
        state.caption_style.clone()
    };
    let active_effect_idx = cur_style.text_effect_index;
    let active_asset_id = cur_style.text_effect_asset_id.clone();

    // 1. Hairline below `Basic | Bubble | Effects` (`#373737`) + `Search for text effects/style` box.
    let div_y = (sub_bar_bottom + 12.0).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, div_y), Vec2::new(inner_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );

    let search_rect = Rect::from_min_size(
        Pos2::new(left_x, (div_y + 12.0).round()),
        Vec2::new(inner_w, 26.0),
    );
    let search_bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
    ui.painter().rect(
        search_rect,
        CornerRadius::same(4),
        search_bg,
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3A)),
        StrokeKind::Inside,
    );
    paint_search_loupe(
        ui.painter(),
        Pos2::new((search_rect.min.x + 13.0).round(), search_rect.center().y.round()),
        4.6,
        Color32::from_rgb(0x76, 0x76, 0x7E),
    );

    let has_query = !fx_state.search_query.is_empty();
    let clear_reserve = if has_query { 22.0 } else { 8.0 };
    let text_edit_rect = Rect::from_min_max(
        Pos2::new(search_rect.min.x + 24.0, search_rect.min.y + 3.0),
        Pos2::new(search_rect.max.x - clear_reserve, search_rect.max.y - 3.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(text_edit_rect), |sub_ui| {
        sub_ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.hovered.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.active.bg_fill = Color32::TRANSPARENT;
        sub_ui.add_sized(
            text_edit_rect.size(),
            egui::TextEdit::singleline(&mut fx_state.search_query)
                .id(egui::Id::NULL.with("ed_cap_text_effects_search_input"))
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.5))
                .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEE))
                .hint_text(
                    egui::RichText::new("Search for text effects/style")
                        .size(11.0)
                        .color(Color32::from_rgb(0x76, 0x76, 0x7E)),
                ),
        );
    });
    if has_query {
        let clr_rect = Rect::from_center_size(
            Pos2::new(search_rect.max.x - 12.0, search_rect.center().y),
            Vec2::new(16.0, 16.0),
        );
        let clr_resp = ui.interact(
            clr_rect,
            egui::Id::NULL.with("ed_cap_text_effects_search_clear"),
            Sense::click(),
        );
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let col = if clr_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x88, 0x88, 0x90)
        };
        let r = 3.2;
        ui.painter().line_segment(
            [clr_rect.center() + Vec2::new(-r, -r), clr_rect.center() + Vec2::new(r, r)],
            Stroke::new(1.3, col),
        );
        ui.painter().line_segment(
            [clr_rect.center() + Vec2::new(-r, r), clr_rect.center() + Vec2::new(r, -r)],
            Stroke::new(1.3, col),
        );
        if clr_resp.clicked() {
            fx_state.search_query.clear();
            fx_state.scroll_y = 0.0;
        }
    }

    // 2. Category pill bar (`[★]`, `Trending`, `Christmas 🎄`, `New Year🎆`, `Classic`, `NEW`, `Hits`)
    //    + right-side `[funnel]` (opens `All`/`Commercial` popup) & `[▾/▴]` expand (`24×24`, `r=4`).
    let bar_top = (search_rect.max.y + 14.0).round();
    let btn_sz = 24.0;
    let expand_rect = Rect::from_min_size(
        Pos2::new((right_x - btn_sz).round(), bar_top),
        Vec2::new(btn_sz, btn_sz),
    );
    let commercial_rect = Rect::from_min_size(
        Pos2::new((expand_rect.min.x - 8.0 - btn_sz).round(), bar_top),
        Vec2::new(btn_sz, btn_sz),
    );

    let comm_resp = ui.interact(
        commercial_rect,
        egui::Id::NULL.with("ed_cap_text_effects_commercial_btn"),
        Sense::click(),
    );
    if comm_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let comm_bg = if fx_state.filter_open || comm_resp.hovered() {
        Color32::from_rgb(0x46, 0x46, 0x4A)
    } else if fx_state.commercial_only {
        Color32::from_rgb(0x1E, 0x35, 0x3A)
    } else {
        Color32::from_rgb(0x38, 0x38, 0x3C)
    };
    ui.painter()
        .rect_filled(commercial_rect, CornerRadius::same(4), comm_bg);
    let funnel_tint = if fx_state.commercial_only {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::WHITE
    };
    let funnel_r = Rect::from_center_size(commercial_rect.center().round(), Vec2::new(14.0, 10.0));
    ui.painter().image(
        editor_icons.filter_funnel_icon.id(),
        funnel_r,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        funnel_tint,
    );
    if comm_resp.clicked() {
        fx_state.filter_open = !fx_state.filter_open;
    }

    let exp_resp = ui.interact(
        expand_rect,
        egui::Id::NULL.with("ed_cap_text_effects_expand_btn"),
        Sense::click(),
    );
    if exp_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let exp_bg = if exp_resp.hovered() {
        Color32::from_rgb(0x46, 0x46, 0x4A)
    } else {
        Color32::from_rgb(0x38, 0x38, 0x3C)
    };
    ui.painter()
        .rect_filled(expand_rect, CornerRadius::same(4), exp_bg);
    paint_drawer_chevron(
        ui.painter(),
        expand_rect.center(),
        fx_state.categories_expanded,
        Color32::from_rgb(0xE8, 0xE8, 0xEE),
    );
    if exp_resp.clicked() {
        fx_state.categories_expanded = !fx_state.categories_expanded;
        fx_state.filter_open = false;
    }

    // Pill definitions (`TextFlowerThirdTabList.qml`: `[★]` is item 0 inside the scrollable/wrapping
    // flow so clicking `New Year🎆` smoothly scrolls `[★]` off-left, and expanding wraps neatly into
    // Row 1 (`[★]`, `Trending`, `Christmas 🎄`) + Row 2 (`New Year🎆`, `Classic`, `NEW`, `Hits`)).
    #[derive(Clone, Copy)]
    enum PillItem {
        Favorites,
        Category(TextEffectCategory),
    }
    let pill_items: [(PillItem, f32); 7] = [
        (PillItem::Favorites, 34.0),
        (PillItem::Category(TextEffectCategory::Trending), 72.0),
        (PillItem::Category(TextEffectCategory::Christmas), 96.0),
        (PillItem::Category(TextEffectCategory::NewYear), 90.0),
        (PillItem::Category(TextEffectCategory::Classic), 62.0),
        (PillItem::Category(TextEffectCategory::New), 50.0),
        (PillItem::Category(TextEffectCategory::Hits), 46.0),
    ];
    let pill_gap = 8.0;
    let strip_left = left_x;
    let strip_right = (commercial_rect.min.x - 10.0).round();

    let mut style_changed = false;
    let prev_caps_for_undo = if is_text {
        Some(state.caption_clips.clone())
    } else {
        None
    };

    let grid_top = if fx_state.categories_expanded {
        // Expanded 2-row flow (`0eb69bf7.png`): Row 1 stops left of `[funnel]`/`[▴]`, Row 2 uses full width.
        let mut px = strip_left;
        let mut py = bar_top;
        for (item, pw) in pill_items {
            let max_rx = if py <= bar_top + 1.0 { strip_right } else { right_x };
            if px + pw > max_rx && px > strip_left + 1.0 {
                px = strip_left;
                py += btn_sz + 10.0;
            }
            let pr = Rect::from_min_size(Pos2::new(px.round(), py.round()), Vec2::new(pw, btn_sz));
            let clicked = match item {
                PillItem::Favorites => paint_favorites_pill_in(ui, pr, pr, fx_state.favorites_only),
                PillItem::Category(cat) => paint_category_pill_in(
                    ui,
                    pr,
                    pr,
                    cat,
                    !fx_state.favorites_only && fx_state.active_category == cat,
                    cleartype_text,
                ),
            };
            if clicked {
                match item {
                    PillItem::Favorites => fx_state.favorites_only = true,
                    PillItem::Category(cat) => {
                        fx_state.active_category = cat;
                        fx_state.favorites_only = false;
                    }
                }
                fx_state.scroll_y = 0.0;
            }
            px += pw + pill_gap;
        }
        // Subtle horizontal divider ONLY when expanded (`TextFlowerThirdTabList.qml:357-366`).
        let exp_div_y = (py + btn_sz + 12.0).round();
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(left_x, exp_div_y), Vec2::new(inner_w, 1.0)),
            CornerRadius::ZERO,
            Color32::from_rgb(0x37, 0x37, 0x37),
        );
        exp_div_y + 12.0
    } else {
        let strip_w = (strip_right - strip_left).max(40.0);
        let strip_rect =
            Rect::from_min_size(Pos2::new(strip_left, bar_top), Vec2::new(strip_w, btn_sz));
        let total_w: f32 = pill_items.iter().map(|(_, w)| *w).sum::<f32>()
            + pill_gap * ((pill_items.len().saturating_sub(1)) as f32);
        let max_sx = (total_w - strip_w).max(0.0);

        if ui.rect_contains_pointer(strip_rect) && max_sx > 0.0 && !fx_state.filter_open {
            let dx = ui.input(|i| i.smooth_scroll_delta.x - i.smooth_scroll_delta.y * 0.5);
            fx_state.category_scroll_x = (fx_state.category_scroll_x - dx).clamp(0.0, max_sx);
        } else {
            fx_state.category_scroll_x = fx_state.category_scroll_x.clamp(0.0, max_sx);
        }

        let mut auto_scroll_target: Option<(f32, f32)> = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip_rect), |row_ui| {
            row_ui.set_clip_rect(strip_rect);
            let mut rel_x = 0.0_f32;
            for (item, pw) in pill_items {
                let px = strip_left + rel_x - fx_state.category_scroll_x;
                let pr = Rect::from_min_size(Pos2::new(px.round(), bar_top), Vec2::new(pw, btn_sz));
                if pr.max.x >= strip_rect.min.x && pr.min.x <= strip_rect.max.x {
                    let vis = pr.intersect(strip_rect);
                    let clicked = match item {
                        PillItem::Favorites => {
                            paint_favorites_pill_in(row_ui, pr, vis, fx_state.favorites_only)
                        }
                        PillItem::Category(cat) => paint_category_pill_in(
                            row_ui,
                            pr,
                            vis,
                            cat,
                            !fx_state.favorites_only && fx_state.active_category == cat,
                            cleartype_text,
                        ),
                    };
                    if clicked {
                        match item {
                            PillItem::Favorites => fx_state.favorites_only = true,
                            PillItem::Category(cat) => {
                                fx_state.active_category = cat;
                                fx_state.favorites_only = false;
                            }
                        }
                        fx_state.scroll_y = 0.0;
                        auto_scroll_target = Some((rel_x, rel_x + pw));
                    }
                }
                rel_x += pw + pill_gap;
            }
            // Soft edge fade gradients (`TextFlowerThirdTabList.qml:248-302`: 14px mask on clipped ends).
            if fx_state.category_scroll_x > 1.0 {
                paint_horizontal_fade_mask(
                    row_ui.painter(),
                    Rect::from_min_size(strip_rect.min, Vec2::new(14.0, btn_sz)),
                    panel_bg,
                    true,
                );
            }
            if fx_state.category_scroll_x < max_sx - 1.0 {
                paint_horizontal_fade_mask(
                    row_ui.painter(),
                    Rect::from_min_size(
                        Pos2::new(strip_rect.max.x - 16.0, strip_rect.min.y),
                        Vec2::new(16.0, btn_sz),
                    ),
                    panel_bg,
                    false,
                );
            }
        });

        // CapCut `scrollToCategoryButtonShow`: ensure newly clicked pill is fully visible.
        if let Some((start_w, end_w)) = auto_scroll_target {
            if start_w < fx_state.category_scroll_x {
                fx_state.category_scroll_x = start_w.clamp(0.0, max_sx);
            } else if end_w > fx_state.category_scroll_x + strip_w {
                fx_state.category_scroll_x = (end_w - strip_w).clamp(0.0, max_sx);
            }
        }
        (bar_top + btn_sz + 14.0).round()
    };

    // 3. Build filtered item list (live CapCut 1,016-effect catalog when installed; fallback `TEXT_EFFECT_PRESETS`).
    let live_opt = if cfg!(test) {
        Some(capcut_text_effects_catalog())
    } else {
        try_capcut_text_effects_catalog(ui.ctx())
    };
    let grid_rect = Rect::from_min_max(
        Pos2::new(main_rect.min.x, grid_top),
        Pos2::new(main_rect.max.x, (main_rect.max.y - 2.0).max(grid_top + 60.0)),
    );
    let Some(live_catalog) = live_opt else {
        let avail_grid_w = (right_x - left_x - 8.0).max(160.0);
        let (card_sz, col_gap, row_gap) = bubble_grid_metrics(avail_grid_w);
        let skel_rect = Rect::from_min_max(Pos2::new(left_x, grid_rect.min.y), grid_rect.max);
        paint_catalog_loading_skeleton_grid(ui, skel_rect, card_sz, card_sz, col_gap, row_gap, false);
        ui.ctx().data_mut(|d| d.insert_temp(st_id, fx_state));
        return;
    };
    let use_live_catalog = !live_catalog.is_empty();
    let q_lower = fx_state.search_query.trim().to_ascii_lowercase();
    let searching = !q_lower.is_empty();

    enum FxGridSlot {
        Clear,
        Live(&'static CapCutTextEffectEntry),
        Fallback(usize),
    }

    let mut grid_items: Vec<FxGridSlot> = Vec::new();
    let include_none = !fx_state.favorites_only && !searching && !fx_state.commercial_only;
    if use_live_catalog {
        let mut matched_live: Vec<&'static CapCutTextEffectEntry> = Vec::new();
        let mut seen_ids: HashSet<&'static str> = HashSet::new();
        for entry in live_catalog {
            if fx_state.commercial_only && !entry.commercial_free {
                continue;
            }
            if fx_state.favorites_only {
                if !state.is_text_effect_favorite(&entry.effect_id) {
                    continue;
                }
                if searching && !entry.title.to_ascii_lowercase().contains(&q_lower) {
                    continue;
                }
                if !seen_ids.insert(entry.effect_id.as_str()) {
                    continue;
                }
                matched_live.push(entry);
            } else if searching {
                if !entry.title.to_ascii_lowercase().contains(&q_lower) {
                    continue;
                }
                if !seen_ids.insert(entry.effect_id.as_str()) {
                    continue;
                }
                matched_live.push(entry);
            } else if entry.category == fx_state.active_category {
                matched_live.push(entry);
            }
        }
        if include_none && !matched_live.is_empty() {
            grid_items.push(FxGridSlot::Clear);
        }
        grid_items.extend(matched_live.into_iter().map(FxGridSlot::Live));
    } else {
        let cat_filter = if fx_state.favorites_only || searching {
            None
        } else {
            Some(fx_state.active_category)
        };
        let matches: Vec<(usize, &'static TextEffectSpec)> =
            text_effects_matching(cat_filter, &fx_state.search_query, fx_state.commercial_only)
                .into_iter()
                .filter(|(idx, _)| !fx_state.favorites_only || fx_state.favorites.contains(idx))
                .collect();
        if include_none && !matches.is_empty() {
            grid_items.push(FxGridSlot::Clear);
        }
        grid_items.extend(matches.into_iter().map(|(idx, _)| FxGridSlot::Fallback(idx)));
    }

    if fx_state.favorites_only && grid_items.is_empty() {
        paint_empty_favorites_state_with_icons(
            ui,
            grid_rect,
            Some(editor_icons),
            cleartype_text,
            panel_bg,
            "No favorites yet",
        );
    } else if grid_items.is_empty() {
        paint_empty_favorites_state_with_icons(
            ui,
            grid_rect,
            Some(editor_icons),
            cleartype_text,
            panel_bg,
            "No effects found",
        );
    } else {
        const COLS: usize = 4;
        let avail_grid_w = (right_x - left_x - 8.0).max(160.0);
        let (card_sz, col_gap, row_gap) = bubble_grid_metrics(avail_grid_w);
        let row_pitch = card_sz + row_gap;
        let total_rows = grid_items.len().div_ceil(COLS);
        let content_h = if total_rows == 0 {
            0.0
        } else {
            (total_rows as f32) * card_sz + ((total_rows - 1) as f32) * row_gap + 12.0
        };
        let max_scroll = (content_h - grid_rect.height()).max(0.0);
        let pointer_in_grid = ui.input(|i| {
            i.pointer
                .interact_pos()
                .or_else(|| i.pointer.latest_pos())
                .is_some_and(|p| grid_rect.contains(p))
        });
        if !fx_state.filter_open && pointer_in_grid && max_scroll > 0.0 {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.0 {
                fx_state.scroll_y -= dy;
            }
        }
        fx_state.scroll_y = fx_state.scroll_y.clamp(0.0, max_scroll);

        ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
            ui.set_clip_rect(grid_rect);
            for (slot_idx, item) in grid_items.iter().enumerate() {
                let r = slot_idx / COLS;
                let c = slot_idx % COLS;
                let cr = Rect::from_min_size(
                    Pos2::new(
                        (left_x + (c as f32) * (card_sz + col_gap)).round(),
                        (grid_rect.min.y + (r as f32) * row_pitch - fx_state.scroll_y).round(),
                    ),
                    Vec2::splat(card_sz),
                );
                if cr.max.y < grid_rect.min.y || cr.min.y > grid_rect.max.y {
                    continue;
                }
                let vis = cr.intersect(grid_rect);
                match item {
                    FxGridSlot::Clear => {
                        let resp = if vis.is_positive() && !fx_state.filter_open {
                            ui.interact(
                                vis,
                                egui::Id::NULL.with(("ed_cap_fx_card_none", slot_idx)),
                                Sense::click(),
                            )
                        } else {
                            ui.interact(
                                Rect::NOTHING,
                                egui::Id::NULL.with(("ed_cap_fx_card_none", slot_idx)),
                                Sense::hover(),
                            )
                        };
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        paint_clear_effect_card(
                            ui.painter(),
                            cr,
                            active_effect_idx.is_none() && active_asset_id.is_none(),
                            resp.hovered(),
                            editor_icons,
                        );
                        if resp.clicked() {
                            cur_style.reset_text_effect();
                            style_changed = true;
                        }
                    }
                    FxGridSlot::Live(entry) => {
                        let selected = active_asset_id.as_deref() == Some(entry.effect_id.as_str())
                            || (active_asset_id.is_none() && active_effect_idx == Some(entry.index));
                        let favorited = state.is_text_effect_favorite(&entry.effect_id);
                        let star_r = Rect::from_center_size(
                            Pos2::new((cr.max.x - 11.5).round(), (cr.max.y - 11.5).round()),
                            Vec2::splat(17.0),
                        );
                        let over_star = ui.input(|i| {
                            i.pointer.interact_pos().is_some_and(|p| star_r.contains(p))
                        });
                        let card_sense = if vis.is_positive() && !over_star && !fx_state.filter_open
                        {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let card_resp = ui.interact(
                            if vis.is_positive() { vis } else { Rect::NOTHING },
                            egui::Id::NULL.with(("ed_cap_fx_card_live", entry.index, slot_idx)),
                            card_sense,
                        );
                        let star_vis = star_r.intersect(grid_rect);
                        let star_resp = ui.interact(
                            if star_vis.is_positive() && !fx_state.filter_open {
                                star_vis
                            } else {
                                Rect::NOTHING
                            },
                            egui::Id::NULL.with(("ed_cap_fx_star_live", entry.index, slot_idx)),
                            if star_vis.is_positive() && !fx_state.filter_open {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let hovered = card_resp.hovered() || star_resp.hovered();
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }

                        paint_live_text_effect_card(
                            ui,
                            cr,
                            entry,
                            selected,
                            hovered,
                            favorited,
                            star_r,
                            editor_icons,
                        );

                        if star_resp.clicked() {
                            let _ = state.toggle_favorite_text_effect(&entry.effect_id);
                        } else if card_resp.clicked() {
                            fx_state.downloaded.insert(entry.index);
                            cur_style.apply_text_effect_asset(
                                Some(entry.index),
                                Some(entry.effect_id.clone()),
                            );
                            style_changed = true;
                        }
                    }
                    FxGridSlot::Fallback(spec_idx) => {
                        let spec = &TEXT_EFFECT_PRESETS[*spec_idx];
                        let selected =
                            active_asset_id.is_none() && active_effect_idx == Some(*spec_idx);
                        let favorited = fx_state.favorites.contains(spec_idx);
                        let star_r = Rect::from_center_size(
                            Pos2::new((cr.max.x - 11.5).round(), (cr.max.y - 11.5).round()),
                            Vec2::splat(17.0),
                        );
                        let over_star = ui.input(|i| {
                            i.pointer.interact_pos().is_some_and(|p| star_r.contains(p))
                        });
                        let card_sense = if vis.is_positive() && !over_star && !fx_state.filter_open
                        {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let card_resp = ui.interact(
                            if vis.is_positive() { vis } else { Rect::NOTHING },
                            egui::Id::NULL.with(("ed_cap_fx_card", *spec_idx, slot_idx)),
                            card_sense,
                        );
                        let star_vis = star_r.intersect(grid_rect);
                        let star_resp = ui.interact(
                            if star_vis.is_positive() && !fx_state.filter_open {
                                star_vis
                            } else {
                                Rect::NOTHING
                            },
                            egui::Id::NULL.with(("ed_cap_fx_star", *spec_idx, slot_idx)),
                            if star_vis.is_positive() && !fx_state.filter_open {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );

                        let hovered = card_resp.hovered() || star_resp.hovered();
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }

                        paint_fallback_text_effect_card(
                            ui,
                            cr,
                            spec,
                            selected,
                            hovered,
                            favorited,
                            star_r,
                            editor_icons,
                        );

                        if star_resp.clicked() {
                            let added = state.toggle_favorite_text_effect(spec.id);
                            if added {
                                fx_state.favorites.insert(*spec_idx);
                            } else {
                                fx_state.favorites.remove(spec_idx);
                            }
                        } else if card_resp.clicked() {
                            fx_state.downloaded.insert(*spec_idx);
                            cur_style.apply_text_effect(Some(*spec_idx));
                            style_changed = true;
                        }
                    }
                }
            }
        });

        // Vertical scrollbar thumb (`ScrollBar.vertical`, sleek 5px pill matching CapCut screenshots).
        if max_scroll > 0.5 {
            let track = Rect::from_min_size(
                Pos2::new(main_rect.max.x - 8.0, grid_rect.min.y + 4.0),
                Vec2::new(5.0, (grid_rect.height() - 10.0).max(24.0)),
            );
            let sb_resp = ui.interact(
                track.expand2(Vec2::new(3.0, 0.0)),
                egui::Id::NULL.with("ed_cap_fx_sb"),
                Sense::click_and_drag(),
            );
            let thumb_h = ((grid_rect.height() / content_h.max(1.0)) * track.height())
                .clamp(16.0, track.height());
            if sb_resp.dragged() {
                let travel = (track.height() - thumb_h).max(1.0);
                fx_state.scroll_y = (fx_state.scroll_y
                    + sb_resp.drag_delta().y * (max_scroll / travel))
                    .clamp(0.0, max_scroll);
            } else if sb_resp.clicked()
                && let Some(pos) = sb_resp.interact_pointer_pos()
            {
                let travel = (track.height() - thumb_h).max(1.0);
                let ratio = ((pos.y - track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                fx_state.scroll_y = ratio * max_scroll;
            }
            let ratio = (fx_state.scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track.min.y + (track.height() - thumb_h) * ratio;
            let sb_col = if sb_resp.hovered() || sb_resp.dragged() {
                Color32::from_rgb(0xA4, 0xA4, 0xAE)
            } else {
                Color32::from_rgb(0x88, 0x88, 0x90)
            };
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(track.min.x, thumb_y),
                    Vec2::new(track.width(), thumb_h),
                ),
                CornerRadius::same(2),
                sb_col,
            );
        }
    }

    // 4. Optional floating `All / Commercial` dropdown menu (`#2B2B2E`, `572207ca.png`).
    if fx_state.filter_open {
        show_effects_filter_popup(ui, commercial_rect, &mut fx_state, cleartype_text);
    } else {
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with("ed_cap_fx_filter_rect"), Rect::NOTHING);
        });
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, fx_state));
    if style_changed {
        if is_text {
            if let Some(clip) = state.selected_text_clip_mut() {
                clip.text_style = Some(cur_style);
            }
            if let Some(prev) = prev_caps_for_undo
                && prev != state.caption_clips
            {
                state.push_caption_undo_snapshot(prev);
            }
        } else {
            state.caption_style = cur_style;
        }
    }
}

fn show_effects_filter_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    fx_state: &mut TextEffectsUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let screen = ui.ctx().content_rect();
    let pop_w = 128.0;
    let pop_h = 74.0;
    let pop_x = (anchor.max.x - pop_w).clamp(
        screen.min.x + 6.0,
        (screen.max.x - pop_w - 6.0).max(screen.min.x + 6.0),
    );
    let pop_y = (anchor.max.y + 6.0).clamp(
        screen.min.y + 6.0,
        (screen.max.y - pop_h - 6.0).max(screen.min.y + 6.0),
    );
    let pop_pos = Pos2::new(pop_x.round(), pop_y.round());
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_fx_filter_rect"), pop_rect);
    });

    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        && !pop_rect.contains(pos)
        && !anchor.contains(pos)
    {
        close = true;
    }

    let pop_bg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
    egui::Area::new(egui::Id::NULL.with("ed_cap_fx_filter_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(6),
                pop_bg,
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
                StrokeKind::Inside,
            );
            for (row_idx, (is_comm, lbl)) in
                [(false, "All"), (true, "Commercial")].into_iter().enumerate()
            {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 5.0, rect.min.y + 5.0 + (row_idx as f32) * 32.0),
                    Vec2::new(pop_w - 10.0, 30.0),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_cap_fx_flt_opt", row_idx)),
                    Sense::click(),
                );
                let r_bg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let c = Color32::from_rgb(0x3A, 0x3A, 0x40);
                    ui.painter().rect_filled(rr, CornerRadius::same(4), c);
                    c
                } else {
                    pop_bg
                };
                if fx_state.commercial_only == is_comm {
                    let c = Pos2::new((rr.min.x + 15.0).round(), rr.center().y.round());
                    let st = Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN));
                    ui.painter().line_segment(
                        [Pos2::new(c.x - 3.6, c.y + 0.2), Pos2::new(c.x - 0.8, c.y + 3.0)],
                        st,
                    );
                    ui.painter().line_segment(
                        [Pos2::new(c.x - 0.8, c.y + 3.0), Pos2::new(c.x + 4.0, c.y - 2.6)],
                        st,
                    );
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rr.min.x + 30.0).round(), rr.center().y.round()),
                    lbl,
                    12.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xEC, 0xEC, 0xF0),
                    r_bg,
                );
                if resp.clicked() {
                    if fx_state.commercial_only != is_comm {
                        fx_state.commercial_only = is_comm;
                        fx_state.scroll_y = 0.0;
                    }
                    close = true;
                }
            }
        });

    if close {
        fx_state.filter_open = false;
    }
}

fn paint_horizontal_fade_mask(
    painter: &egui::Painter,
    rect: Rect,
    bg: Color32,
    opaque_on_left: bool,
) {
    let solid = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 248);
    let clear = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 0);
    let (left_c, right_c) = if opaque_on_left {
        (solid, clear)
    } else {
        (clear, solid)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left_c);
    mesh.colored_vertex(rect.right_top(), right_c);
    mesh.colored_vertex(rect.right_bottom(), right_c);
    mesh.colored_vertex(rect.left_bottom(), left_c);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_favorites_pill_in(
    ui: &mut egui::Ui,
    pr: Rect,
    hit: Rect,
    selected: bool,
) -> bool {
    let resp = ui.interact(
        hit,
        egui::Id::NULL.with("ed_cap_text_effects_favorites_btn"),
        if hit.is_positive() {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if selected {
        Color32::from_rgb(0x4B, 0x4B, 0x50)
    } else if resp.hovered() {
        Color32::from_rgb(0x3E, 0x3E, 0x42)
    } else {
        Color32::from_rgb(0x34, 0x34, 0x37)
    };
    ui.painter().rect_filled(pr, CornerRadius::same(12), bg);
    let star_col = if selected {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xD8, 0xD8, 0xDE)
    };
    paint_star_glyph(ui.painter(), pr.center(), 5.2, star_col, true);
    resp.clicked()
}

fn paint_category_pill_in(
    ui: &mut egui::Ui,
    pr: Rect,
    hit: Rect,
    cat: TextEffectCategory,
    selected: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let resp = ui.interact(
        hit,
        egui::Id::NULL.with(("ed_cap_fx_cat_pill", cat as u8)),
        if hit.is_positive() {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if selected {
        Color32::from_rgb(0x4B, 0x4B, 0x50)
    } else if resp.hovered() {
        Color32::from_rgb(0x3E, 0x3E, 0x42)
    } else {
        Color32::from_rgb(0x34, 0x34, 0x37)
    };
    ui.painter().rect_filled(pr, CornerRadius::same(12), bg);
    let txt_col = if selected {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xB4, 0xB4, 0xBC)
    };
    let text_center = if cat.badge_icon().is_some() {
        Pos2::new((pr.center().x - 7.0).round(), pr.center().y.round())
    } else {
        pr.center().round()
    };
    cleartype_text.paint_center_w(
        ui,
        text_center,
        cat.label(),
        11.5,
        if selected { CtWeight::Medium } else { CtWeight::Regular },
        txt_col,
        bg,
    );
    match cat {
        TextEffectCategory::Christmas => {
            // Layered green pine tree `🎄` with brown trunk, gold top star, and red/yellow ornaments.
            let tc = Pos2::new((pr.max.x - 14.0).round(), pr.center().y.round());
            ui.painter().rect_filled(
                Rect::from_center_size(Pos2::new(tc.x, tc.y + 4.4), Vec2::new(2.0, 2.2)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x8D, 0x5A, 0x32),
            );
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(tc.x, tc.y - 1.5),
                    Pos2::new(tc.x + 4.4, tc.y + 3.6),
                    Pos2::new(tc.x - 4.4, tc.y + 3.6),
                ],
                Color32::from_rgb(0x2E, 0xA0, 0x43),
                Stroke::NONE,
            ));
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(tc.x, tc.y - 4.8),
                    Pos2::new(tc.x + 3.4, tc.y + 0.5),
                    Pos2::new(tc.x - 3.4, tc.y + 0.5),
                ],
                Color32::from_rgb(0x3F, 0xBF, 0x56),
                Stroke::NONE,
            ));
            ui.painter().circle_filled(
                Pos2::new(tc.x, tc.y - 4.8),
                1.2,
                Color32::from_rgb(0xFF, 0xD4, 0x3B),
            );
            ui.painter().circle_filled(
                Pos2::new(tc.x - 1.3, tc.y + 1.8),
                1.0,
                Color32::from_rgb(0xEF, 0x44, 0x44),
            );
            ui.painter().circle_filled(
                Pos2::new(tc.x + 1.6, tc.y + 0.4),
                0.95,
                Color32::from_rgb(0xFF, 0xC1, 0x36),
            );
        }
        TextEffectCategory::NewYear => {
            // Indigo night-sky square `🎆` with golden radial firework burst (matches `6ffb150a.png`).
            let fc = Pos2::new((pr.max.x - 14.0).round(), pr.center().y.round());
            let box_r = Rect::from_center_size(fc, Vec2::splat(11.0));
            ui.painter().rect_filled(box_r, CornerRadius::same(2), Color32::from_rgb(0x48, 0x2F, 0x92));
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let ray_col = if i % 2 == 0 {
                    Color32::from_rgb(0xFF, 0xD2, 0x48)
                } else {
                    Color32::from_rgb(0xFF, 0x6A, 0xA8)
                };
                ui.painter().line_segment(
                    [fc, Pos2::new(fc.x + ang.cos() * 4.0, fc.y + ang.sin() * 4.0)],
                    Stroke::new(1.0, ray_col),
                );
            }
            ui.painter().circle_filled(fc, 1.8, Color32::from_rgb(0xFF, 0xF0, 0x9A));
        }
        _ => {}
    }
    resp.clicked()
}

fn paint_effect_card_frame(painter: &egui::Painter, cr: Rect, selected: bool, hovered: bool) {
    let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    painter.rect_filled(cr, CornerRadius::same(8), card_bg);
    let border = if selected {
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.2, Color32::from_rgb(0x92, 0x92, 0x9C))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x49, 0x49, 0x4D))
    };
    painter.rect_stroke(cr, CornerRadius::same(8), border, StrokeKind::Inside);
}

fn paint_clear_effect_card(
    painter: &egui::Painter,
    cr: Rect,
    selected: bool,
    hovered: bool,
    editor_icons: &EditorIconTextures,
) {
    paint_effect_card_frame(painter, cr, selected, hovered);
    let icon_r = Rect::from_center_size(cr.center().round(), Vec2::splat(24.0));
    let tint = if selected || hovered {
        Color32::from_rgb(0xE8, 0xE8, 0xEE)
    } else {
        Color32::from_rgb(0x92, 0x92, 0x9A)
    };
    painter.image(
        editor_icons.preset_style_none.id(),
        icon_r,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
}

fn paint_favorite_star_badge(painter: &egui::Painter, star_r: Rect, favorited: bool) {
    let c = star_r.center();
    painter.circle_filled(c, 8.2, Color32::from_rgba_unmultiplied(18, 18, 22, 198));
    let star_col = if favorited {
        Color32::from_rgb(0xFF, 0xCC, 0x38)
    } else {
        Color32::from_rgba_unmultiplied(244, 244, 248, 235)
    };
    paint_star_glyph(painter, c, 4.4, star_col, favorited);
}

#[allow(clippy::too_many_arguments)]
fn paint_live_text_effect_card(
    ui: &mut egui::Ui,
    cr: Rect,
    entry: &CapCutTextEffectEntry,
    selected: bool,
    hovered: bool,
    favorited: bool,
    star_r: Rect,
    editor_icons: &EditorIconTextures,
) {
    paint_effect_card_frame(ui.painter(), cr, selected, hovered);

    let thumb = with_text_effect_thumb_cache(ui.ctx(), |cache| {
        cache.get_or_request_thumb(ui.ctx(), entry)
    });
    if let Some((tex_id, [tw, th])) = thumb {
        let inner = cr.shrink(2.0);
        let ar = (tw.max(1) as f32) / (th.max(1) as f32);
        let (dw, dh) = if ar >= 1.0 {
            (inner.width(), (inner.width() / ar).min(inner.height()))
        } else {
            ((inner.height() * ar).min(inner.width()), inner.height())
        };
        let dst = Rect::from_center_size(inner.center(), Vec2::new(dw, dh));
        ui.painter().image(
            tex_id,
            dst,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        // Brief placeholder while background WIC finishes decoding the WebP thumbnail.
        let fallback_idx = entry.index % TEXT_EFFECT_PRESETS.len();
        paint_text_effect_art(ui.painter(), cr, &TEXT_EFFECT_PRESETS[fallback_idx]);
    }

    // Re-stroke active cyan border cleanly on top of edge-to-edge thumbnails.
    if selected {
        ui.painter().rect_stroke(
            cr,
            CornerRadius::same(8),
            Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
    }

    if entry.is_vip {
        let vip_r = Rect::from_min_size(
            Pos2::new((cr.min.x + 4.0).round(), (cr.min.y + 4.0).round()),
            Vec2::splat(13.0),
        );
        ui.painter().image(
            editor_icons.voiceover_vip_subscribed.id(),
            vip_r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    paint_favorite_star_badge(ui.painter(), star_r, favorited);
}

#[allow(clippy::too_many_arguments)]
fn paint_fallback_text_effect_card(
    ui: &mut egui::Ui,
    cr: Rect,
    spec: &TextEffectSpec,
    selected: bool,
    hovered: bool,
    favorited: bool,
    star_r: Rect,
    editor_icons: &EditorIconTextures,
) {
    paint_effect_card_frame(ui.painter(), cr, selected, hovered);
    paint_text_effect_art(ui.painter(), cr, spec);

    if spec.is_pro {
        let vip_r = Rect::from_min_size(
            Pos2::new((cr.min.x + 4.0).round(), (cr.min.y + 4.0).round()),
            Vec2::splat(13.0),
        );
        ui.painter().image(
            editor_icons.voiceover_vip_subscribed.id(),
            vip_r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    paint_favorite_star_badge(ui.painter(), star_r, favorited);
}

/// Single stroke ring or extruded shadow pass emitted behind foreground glyphs.
pub(super) struct EffectPass {
    pub offset: Vec2,
    pub ring_radius: f32,
    pub color: Color32,
}

/// Decorative sparkle star or particle orb anchored relative to the text bounding box.
pub(super) struct EffectOrnament {
    /// Normalized `(u, v)` offset relative to `(half_w, half_h)` around text center.
    pub norm_offset: Vec2,
    pub size: f32,
    pub color: Color32,
    pub is_star: bool,
}

/// Shared multi-layer rendering plan used by both `Text > Effects` card thumbnails and Player canvas.
pub(super) struct TextEffectRenderPlan {
    pub passes: Vec<EffectPass>,
    pub fill_color: Color32,
    pub ornaments: Vec<EffectOrnament>,
}

/// Builds the complete multi-layer pass + ornament plan for all 18 `TextEffectStyleKind` styles.
pub(super) fn text_effect_render_plan(
    spec: &TextEffectSpec,
    scale: f32,
    alpha_mul: f32,
) -> TextEffectRenderPlan {
    let mul_rgba = |[r, g, b, a]: [u8; 4], extra_alpha: f32| -> Color32 {
        let aa = ((a as f32) * alpha_mul * extra_alpha).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgba_unmultiplied(r, g, b, aa)
    };
    let s = scale.clamp(0.4, 8.0);
    let fill = mul_rgba(spec.fill_rgba, 1.0);
    let secondary = mul_rgba(spec.secondary_rgba, 1.0);
    let outline = mul_rgba(spec.outline_rgba, 1.0);
    let glow_soft = mul_rgba(spec.glow_rgba, 0.36);
    let glow_mid = mul_rgba(spec.glow_rgba, 0.56);
    let mut passes = Vec::with_capacity(6);
    let mut ornaments = Vec::new();

    match spec.kind {
        TextEffectStyleKind::GoldGlitter => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.6 * s, color: glow_soft });
            passes.push(EffectPass { offset: Vec2::new(1.2 * s, 1.5 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.1 * s, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(-0.88, -0.78), size: 4.2 * s, color: fill, is_star: true });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.88, -0.62), size: 3.4 * s, color: mul_rgba([255, 255, 255, 255], 1.0), is_star: true });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.22, 0.75), size: 2.8 * s, color: secondary, is_star: true });
        }
        TextEffectStyleKind::NeonChrome => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.0 * s, color: mul_rgba(spec.glow_rgba, 0.28) });
            passes.push(EffectPass { offset: Vec2::new(-1.8 * s, -1.2 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::new(1.8 * s, 1.2 * s), ring_radius: 0.0, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(-0.68, -0.84), size: 3.8 * s, color: outline, is_star: true });
        }
        TextEffectStyleKind::FireGlow => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.2 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.7 * s, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 0.9 * s, color: outline });
            for (u, v, sz) in [(-0.62, -0.92, 1.4), (0.0, -1.04, 1.1), (0.68, -0.86, 1.3)] {
                ornaments.push(EffectOrnament { norm_offset: Vec2::new(u, v), size: sz * s, color: outline, is_star: false });
            }
        }
        TextEffectStyleKind::RainbowPrism => {
            passes.push(EffectPass { offset: Vec2::new(1.6 * s, 1.8 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.6 * s, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 0.75 * s, color: fill });
        }
        TextEffectStyleKind::NeonGreen => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.1 * s, color: mul_rgba(spec.glow_rgba, 0.28) });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.6 * s, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 0.8 * s, color: outline });
        }
        TextEffectStyleKind::ComicBlueStar => {
            passes.push(EffectPass { offset: Vec2::new(2.0 * s, 2.2 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.3 * s, color: mul_rgba([255, 255, 255, 255], 1.0) });
            passes.push(EffectPass { offset: Vec2::new(0.0, 0.85 * s), ring_radius: 0.0, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.96, -0.64), size: 4.6 * s, color: mul_rgba(spec.glow_rgba, 0.95), is_star: true });
        }
        TextEffectStyleKind::CandyCane => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.2 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(1.2 * s, 1.5 * s), ring_radius: 0.0, color: secondary });
            for u in [-0.56_f32, 0.0, 0.56] {
                ornaments.push(EffectOrnament { norm_offset: Vec2::new(u, -0.82), size: 1.3 * s, color: mul_rgba([255, 255, 255, 255], 0.92), is_star: false });
            }
        }
        TextEffectStyleKind::SnowGold => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.4 * s, color: glow_soft });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.4 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(0.0, -0.75 * s), ring_radius: 0.0, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.0, -0.92), size: 3.4 * s, color: secondary, is_star: true });
        }
        TextEffectStyleKind::RubyFrost => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.8 * s, color: glow_soft });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.5 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 0.7 * s, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(-0.82, -0.78), size: 3.2 * s, color: mul_rgba([255, 255, 255, 255], 1.0), is_star: true });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.84, -0.70), size: 2.8 * s, color: secondary, is_star: true });
        }
        TextEffectStyleKind::SparkleGold => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.2 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.5 * s, color: secondary });
            passes.push(EffectPass { offset: Vec2::new(0.9 * s, 1.1 * s), ring_radius: 0.0, color: outline });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(-0.78, -0.85), size: 4.4 * s, color: mul_rgba([255, 248, 224, 255], 1.0), is_star: true });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.86, 0.42), size: 3.6 * s, color: secondary, is_star: true });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.18, -0.96), size: 1.3 * s, color: fill, is_star: false });
        }
        TextEffectStyleKind::FrostGlacier => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.9 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.6 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(-0.7 * s, -0.6 * s), ring_radius: 0.0, color: secondary });
            for (u, v, star) in [(-0.84, -0.64, true), (0.88, -0.74, true), (0.34, 0.80, false)] {
                ornaments.push(EffectOrnament { norm_offset: Vec2::new(u, v), size: (if star { 3.1 } else { 1.4 }) * s, color: mul_rgba([240, 250, 255, 255], 0.95), is_star: star });
            }
        }
        TextEffectStyleKind::GoldWhiteOutline => {
            passes.push(EffectPass { offset: Vec2::new(1.5 * s, 1.8 * s), ring_radius: 0.0, color: glow_soft });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.7 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(-0.5 * s, -0.5 * s), ring_radius: 0.0, color: secondary });
        }
        TextEffectStyleKind::CrimsonExtrude => {
            passes.push(EffectPass { offset: Vec2::new(2.2 * s, 2.4 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::new(1.2 * s, 1.3 * s), ring_radius: 0.0, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.2 * s, color: secondary });
        }
        TextEffectStyleKind::LimeSplash => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 2.5 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(1.4 * s, 1.6 * s), ring_radius: 0.0, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.0 * s, color: secondary });
            for (u, v, sz) in [(-0.92, -0.68, 2.0), (-0.72, 0.78, 1.5), (0.94, -0.56, 2.1), (0.82, 0.72, 1.6)] {
                ornaments.push(EffectOrnament { norm_offset: Vec2::new(u, v), size: sz * s, color: secondary, is_star: false });
            }
        }
        TextEffectStyleKind::CyberViolet => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.1 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::new(1.4 * s, 1.4 * s), ring_radius: 0.0, color: secondary });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.15 * s, color: outline });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(-0.88, -0.82), size: 3.2 * s, color: outline, is_star: true });
        }
        TextEffectStyleKind::BronzeBevel => {
            passes.push(EffectPass { offset: Vec2::new(1.8 * s, 2.0 * s), ring_radius: 0.0, color: secondary });
            passes.push(EffectPass { offset: Vec2::new(-0.9 * s, -0.9 * s), ring_radius: 0.0, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.0 * s, color: secondary });
        }
        TextEffectStyleKind::AcidLime => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.2 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.8 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 0.9 * s, color: secondary });
        }
        TextEffectStyleKind::PastelGlow => {
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 3.0 * s, color: glow_mid });
            passes.push(EffectPass { offset: Vec2::ZERO, ring_radius: 1.35 * s, color: outline });
            passes.push(EffectPass { offset: Vec2::new(0.8 * s, 1.0 * s), ring_radius: 0.0, color: secondary });
            ornaments.push(EffectOrnament { norm_offset: Vec2::new(0.86, -0.78), size: 3.2 * s, color: mul_rgba([255, 255, 255, 255], 0.95), is_star: true });
        }
    }

    let fg_color = if matches!(spec.kind, TextEffectStyleKind::RainbowPrism) {
        mul_rgba([255, 255, 255, 255], 1.0)
    } else {
        fill
    };
    TextEffectRenderPlan {
        passes,
        fill_color: fg_color,
        ornaments,
    }
}

/// Renders stylized `ART` preview artwork inside an effect card for all 18 `TextEffectStyleKind` styles.
pub(super) fn paint_text_effect_art(painter: &egui::Painter, cr: Rect, spec: &TextEffectSpec) {
    let center = Pos2::new(cr.center().x, cr.center().y - 3.0);
    let font = egui::FontId::new(
        (cr.height() * 0.34).clamp(15.0, 22.0),
        egui::FontFamily::Proportional,
    );
    let plan = text_effect_render_plan(spec, 1.0, 1.0);
    let half_w = (cr.width() * 0.28).max(12.0);
    let half_h = (cr.height() * 0.19).max(9.0);
    paint_centered_text_with_effect_plan(painter, center, Vec2::new(half_w, half_h), &font, "ART", &plan);
}

/// Paints `text` centered at `center` using all passes and ornaments from `plan`.
pub(super) fn paint_centered_text_with_effect_plan(
    painter: &egui::Painter,
    center: Pos2,
    half_extents: Vec2,
    font: &egui::FontId,
    text: &str,
    plan: &TextEffectRenderPlan,
) {
    for pass in &plan.passes {
        if pass.ring_radius > 0.05 {
            paint_text_ring(
                painter,
                center + pass.offset,
                font,
                text,
                pass.ring_radius,
                pass.color,
            );
        } else {
            paint_text_offset(painter, center, pass.offset, font, text, pass.color);
        }
    }
    painter.text(center, egui::Align2::CENTER_CENTER, text, font.clone(), plan.fill_color);

    for orn in &plan.ornaments {
        let pos = center
            + Vec2::new(
                orn.norm_offset.x * half_extents.x,
                orn.norm_offset.y * half_extents.y,
            );
        if orn.is_star {
            paint_diamond_sparkle(painter, pos, orn.size, orn.color);
        } else {
            painter.circle_filled(pos, orn.size, orn.color);
        }
    }
}

pub(super) fn paint_text_offset(
    painter: &egui::Painter,
    center: Pos2,
    offset: Vec2,
    font: &egui::FontId,
    text: &str,
    color: Color32,
) {
    painter.text(center + offset, egui::Align2::CENTER_CENTER, text, font.clone(), color);
}

pub(super) fn paint_text_ring(
    painter: &egui::Painter,
    center: Pos2,
    font: &egui::FontId,
    text: &str,
    radius: f32,
    color: Color32,
) {
    for (dx, dy) in [
        (-radius, 0.0),
        (radius, 0.0),
        (0.0, -radius),
        (0.0, radius),
        (-radius * 0.72, -radius * 0.72),
        (radius * 0.72, -radius * 0.72),
        (-radius * 0.72, radius * 0.72),
        (radius * 0.72, radius * 0.72),
    ] {
        painter.text(
            center + Vec2::new(dx, dy),
            egui::Align2::CENTER_CENTER,
            text,
            font.clone(),
            color,
        );
    }
}

pub(super) fn paint_diamond_sparkle(
    painter: &egui::Painter,
    c: Pos2,
    arm: f32,
    color: Color32,
) {
    let w = (arm * 0.28).max(0.8);
    let pts = vec![
        Pos2::new(c.x, c.y - arm),
        Pos2::new(c.x + w, c.y - w),
        Pos2::new(c.x + arm, c.y),
        Pos2::new(c.x + w, c.y + w),
        Pos2::new(c.x, c.y + arm),
        Pos2::new(c.x - w, c.y + w),
        Pos2::new(c.x - arm, c.y),
        Pos2::new(c.x - w, c.y - w),
    ];
    painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(0.8, color)));
    painter.add(egui::Shape::convex_polygon(
        vec![pts[0], pts[2], pts[4], pts[6]],
        color,
        Stroke::NONE,
    ));
}

pub(super) fn paint_pro_diamond(painter: &egui::Painter, c: Pos2) {
    let top = Pos2::new(c.x - 2.6, c.y - 3.0);
    let right_t = Pos2::new(c.x + 2.6, c.y - 3.0);
    let right_m = Pos2::new(c.x + 4.4, c.y - 0.6);
    let bot = Pos2::new(c.x, c.y + 4.0);
    let left_m = Pos2::new(c.x - 4.4, c.y - 0.6);
    painter.add(egui::Shape::convex_polygon(
        vec![top, right_t, right_m, bot, left_m],
        Color32::from_rgb(0x9A, 0x6A, 0xFF),
        Stroke::new(0.8, Color32::from_rgb(0xDF, 0xCA, 0xFF)),
    ));
}

pub(super) fn paint_download_badge(painter: &egui::Painter, c: Pos2) {
    let stroke = Stroke::new(1.2, Color32::from_rgba_unmultiplied(232, 232, 238, 220));
    painter.line_segment(
        [Pos2::new(c.x, c.y - 3.4), Pos2::new(c.x, c.y + 1.4)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x - 2.5, c.y - 0.8), Pos2::new(c.x, c.y + 1.7)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x + 2.5, c.y - 0.8), Pos2::new(c.x, c.y + 1.7)],
        stroke,
    );
    painter.line_segment(
        [Pos2::new(c.x - 3.2, c.y + 3.4), Pos2::new(c.x + 3.2, c.y + 3.4)],
        stroke,
    );
}

pub(super) fn paint_search_loupe(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
) {
    let c = Pos2::new(center.x - 1.0, center.y - 1.0);
    painter.circle_stroke(c, radius * 0.72, Stroke::new(1.3, color));
    let handle_dir = Vec2::new(0.707, 0.707);
    painter.line_segment(
        [c + handle_dir * (radius * 0.68), c + handle_dir * (radius * 1.45)],
        Stroke::new(1.4, color),
    );
}

pub(super) fn paint_commercial_funnel(painter: &egui::Painter, center: Pos2, color: Color32) {
    let pts = vec![
        Pos2::new(center.x - 5.2, center.y - 4.2),
        Pos2::new(center.x + 1.8, center.y - 4.2),
        Pos2::new(center.x - 0.8, center.y - 0.5),
        Pos2::new(center.x - 0.8, center.y + 4.4),
        Pos2::new(center.x - 2.6, center.y + 3.2),
        Pos2::new(center.x - 2.6, center.y - 0.5),
    ];
    painter.add(egui::Shape::closed_line(pts, Stroke::new(1.15, color)));
    // Small horizontal lines badge (`≡`) to the bottom-right of funnel matching CapCut 10.0 `f_039`.
    for row in 0..3 {
        let y = center.y + (row as f32 - 0.5) * 2.4;
        painter.line_segment(
            [Pos2::new(center.x + 1.6, y), Pos2::new(center.x + 5.2, y)],
            Stroke::new(1.15, color),
        );
    }
}

pub(super) fn paint_drawer_chevron(
    painter: &egui::Painter,
    center: Pos2,
    pointing_up: bool,
    color: Color32,
) {
    let sign = if pointing_up { -1.0 } else { 1.0 };
    let pts = vec![
        Pos2::new(center.x - 3.6, center.y - 1.8 * sign),
        Pos2::new(center.x + 3.6, center.y - 1.8 * sign),
        Pos2::new(center.x, center.y + 2.4 * sign),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub(super) fn paint_star_glyph(
    painter: &egui::Painter,
    center: Pos2,
    outer_r: f32,
    color: Color32,
    filled: bool,
) {
    let inner_r = outer_r * 0.45;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
        pts.push(Pos2::new(center.x + r * ang.cos(), center.y + r * ang.sin()));
    }
    if filled {
        painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.0, color)));
        for tri_i in 0..5 {
            let a = pts[(tri_i * 2) % 10];
            let b = pts[(tri_i * 2 + 1) % 10];
            let p = pts[(tri_i * 2 + 9) % 10];
            painter.add(egui::Shape::convex_polygon(
                vec![center, p, a, b],
                color,
                Stroke::NONE,
            ));
        }
    } else {
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.15, color)));
    }
}

pub(super) fn paint_empty_favorites_state(
    ui: &mut egui::Ui,
    body_rect: Rect,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    message: &str,
) {
    paint_empty_favorites_state_with_icons(ui, body_rect, None, cleartype_text, panel_bg, message);
}

pub(super) fn paint_empty_favorites_state_with_icons(
    ui: &mut egui::Ui,
    body_rect: Rect,
    editor_icons: Option<&EditorIconTextures>,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    message: &str,
) {
    let c = Pos2::new(body_rect.center().x, body_rect.center().y - 12.0);
    if let Some(icons) = editor_icons {
        let icon_r = Rect::from_center_size(Pos2::new(c.x.round(), (c.y - 10.0).round()), Vec2::splat(48.0));
        ui.painter().image(
            icons.text_collection_empty.id(),
            icon_r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let icon_col = Color32::from_rgb(0x62, 0x62, 0x6A);
        let box_r = Rect::from_center_size(Pos2::new(c.x, c.y - 10.0), Vec2::new(22.0, 20.0));
        ui.painter().rect_stroke(
            box_r,
            CornerRadius::same(3),
            Stroke::new(1.4, icon_col),
            StrokeKind::Inside,
        );
        ui.painter().line_segment(
            [
                Pos2::new(box_r.min.x + 1.0, box_r.min.y + 5.0),
                Pos2::new(box_r.max.x - 1.0, box_r.min.y + 5.0),
            ],
            Stroke::new(1.3, icon_col),
        );
        paint_star_glyph(
            ui.painter(),
            Pos2::new(c.x, box_r.center().y + 2.5),
            4.2,
            icon_col,
            true,
        );
    }
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(c.x.round(), (c.y + 22.0).round()),
        message,
        12.0,
        CtWeight::Regular,
        Color32::from_rgb(0x88, 0x88, 0x90),
        panel_bg,
    );
}
