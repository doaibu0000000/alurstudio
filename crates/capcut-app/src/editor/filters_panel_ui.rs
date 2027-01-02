//! CapCut `10.2.0.4372` Panel 1 `Filters` tab (`MediaMainTab::Filters`,
//! `NewFilterInspector.qml`, `OnlineEffectItemView.qml`, `FourthCategoryTabPanel.qml`):
//! Left navigation tree (`Favorites`, `Filters` [32 categories]), runtime local CapCut
//! `10.2.0.4372` WebP filter library with graceful built-in fallback, drag-to-timeline support,
//! live Player color-grade overlays, and right-hand Inspector Strength/Reset/Remove strip.

use capcut_core::editor::{
    EditorPalette, FilterCategoryAccent, FilterPanelMetrics, FilterTreeChild, FilterTreeGroup,
    FilterTreeSelection,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, FilterColorGradeKind, FilterItemSpec, all_filter_presets,
    filter_filters_catalog, find_filter_preset, infer_filter_grade_for_title,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::filter_catalog_win::{
    CapCutFilterEntry, CapCutFiltersCatalog, capcut_filters_catalog, try_capcut_filters_catalog,
    with_filter_texture_cache,
};
use super::filter_thumbs::paint_filter_raster_thumbnail;
use super::media_import;
use super::text_yours_ui::{
    CatalogProBadgeStyle, fit_label_ellipsis, fit_label_middle_ellipsis,
    paint_catalog_card_overlay_controls_styled, paint_commercial_filter_button_with_flag,
    paint_commercial_filter_popup, paint_empty_search_reset_cta_with_caption,
    paint_favorites_empty_with_cta, paint_fireworks_badge, paint_inspector_active_strip_frame,
    paint_inspector_close_x_button, paint_left_tree_scrollbar, paint_panel_search_box,
    paint_vertical_scroll_fade, update_grid_scroll, update_left_tree_scroll,
};
use super::{EditorIconTextures, EditorUiState, paint_small_chevron};

/// Drag-to-timeline payload initiated from `Filters` (`Filters`, `Favorites`)
/// (`OnlineEffectItemView.qml` `Drag.supportedActions: Qt.CopyAction`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FilterDragPayload {
    LiveCapCut {
        effect_id: String,
        title: String,
        intensity_pct: f32,
    },
    Builtin {
        id: &'static str,
        title: &'static str,
        intensity_pct: f32,
    },
}

impl FilterDragPayload {
    #[must_use]
    pub(super) fn label(&self) -> &str {
        match self {
            Self::LiveCapCut { title, .. } => title.as_str(),
            Self::Builtin { title, .. } => title,
        }
    }
}

/// Commits a dragged or clicked `Filters` card onto the Timeline at `drop_secs` (attaching to the
/// selected/overlapping visual clip or creating a standalone Filter adjustment layer with Undo/Redo).
pub(super) fn drop_filter_payload_on_timeline(
    payload: FilterDragPayload,
    drop_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> bool {
    let saved = media_import::local_time_hms();
    let (res, title) = match payload {
        FilterDragPayload::LiveCapCut {
            effect_id,
            title,
            intensity_pct,
        } => {
            let r = state.apply_named_filter_to_timeline(
                &effect_id,
                &title,
                intensity_pct,
                drop_secs,
                saved,
            );
            (r, title)
        }
        FilterDragPayload::Builtin {
            id,
            title,
            intensity_pct,
        } => {
            let r = state.apply_named_filter_to_timeline(
                id,
                title,
                intensity_pct,
                drop_secs,
                saved,
            );
            (r, title.to_owned())
        }
    };
    if let Some((_cid, spawned)) = res {
        let msg = if spawned {
            format!("Added filter layer: {title}")
        } else {
            format!("Applied filter: {title}")
        };
        ui_state.show_toast(msg, now);
        true
    } else {
        false
    }
}

/// Persistent ephemeral UI state for CapCut `10.2.0.4372` Panel 1 `Filters` tab.
#[derive(Clone, Default)]
pub(super) struct FiltersUiState {
    pub search_query: String,
    pub cat_scroll_y: f32,
    pub cat_commercial_only: bool,
    pub cat_filter_open: bool,
    pub fav_scroll_y: f32,
    pub fav_commercial_only: bool,
    pub fav_filter_open: bool,
    pub last_selected_cat: Option<FilterTreeChild>,
    pub selected_preview_id: Option<String>,
    pub last_synced_clip_id: Option<u64>,
    pub last_synced_preset_id: Option<String>,
    /// Allows unit tests to opt into the live CapCut `10.2.0.4372` `rp.db` + WIC filter catalog;
    /// deterministic slot-index UI tests leave this `false`.
    #[allow(dead_code)]
    pub enable_live_capcut_in_test: bool,
}

/// Temp storage ID for `FiltersUiState` (used by editor & deterministic UI tests).
pub(super) fn filters_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_filters_ui_state")
}

/// Clipped left-tree row hit-test helper shared between group and child entries.
fn interact_clipped_tree_row(
    ui: &mut egui::Ui,
    row_rect: Rect,
    clip_rect: Rect,
    id: egui::Id,
) -> egui::Response {
    let hit = row_rect.intersect(clip_rect);
    let resp = if hit.is_positive() {
        ui.interact(hit, id, Sense::click())
    } else {
        ui.interact(Rect::NOTHING, id, Sense::hover())
    };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Renders CapCut `10.2.0.4372` Panel 1 `Filters` left navigation tree (`Favorites`, `Filters`).
pub(super) fn show_filters_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let mut tree_row_count: usize = 0;
    for &g in FilterTreeGroup::ALL {
        tree_row_count += 1;
        if state.is_filter_group_expanded(g) {
            tree_row_count += g.children().len();
        }
    }
    let (tree_content_h, tree_max_scroll) = update_left_tree_scroll(
        ui,
        tree_rect,
        tree_row_count,
        &mut ui_state.filter_tree_scroll_y,
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + FilterPanelMetrics::TREE_TOP_PADDING
            - ui_state.filter_tree_scroll_y)
            .round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for &group in FilterTreeGroup::ALL {
            let expanded = state.is_filter_group_expanded(group);
            let group_rect = Rect::from_min_size(
                Pos2::new(row_x, y),
                Vec2::new(row_w, FilterPanelMetrics::TREE_ROW_HEIGHT),
            );
            let resp = interact_clipped_tree_row(
                ui,
                group_rect,
                tree_rect,
                egui::Id::NULL.with(("ed_flt_grp", group as usize)),
            );
            if resp.clicked() {
                state.click_filter_group(group);
            }
            let group_bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter()
                .rect_filled(group_rect, CornerRadius::same(4), group_bg);
            let is_group_active = state.is_filter_group_active(group);
            let text_fg = if is_group_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            let weight = if is_group_active {
                CtWeight::Medium
            } else {
                CtWeight::Regular
            };
            let right_reserve = if group.has_children() { 22.0 } else { 10.0 };
            let max_lbl_w = (group_rect.width() - right_reserve).max(24.0);
            let disp_lbl = fit_label_ellipsis(
                ui,
                cleartype_text,
                group.label(),
                FilterPanelMetrics::TREE_FONT_SIZE,
                weight,
                text_fg,
                group_bg,
                max_lbl_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                &disp_lbl,
                FilterPanelMetrics::TREE_FONT_SIZE,
                weight,
                text_fg,
                group_bg,
            );

            if group.has_children() {
                paint_small_chevron(
                    ui.painter(),
                    Pos2::new(group_rect.max.x - 11.0, group_rect.center().y.round()),
                    expanded,
                    if is_group_active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0xB8, 0xB8, 0xBE)
                    },
                );
            }

            y += FilterPanelMetrics::TREE_ROW_PITCH;

            if expanded {
                for &child in group.children() {
                    let child_rect = Rect::from_min_size(
                        Pos2::new(row_x, y),
                        Vec2::new(row_w, FilterPanelMetrics::TREE_ROW_HEIGHT),
                    );
                    let cresp = interact_clipped_tree_row(
                        ui,
                        child_rect,
                        tree_rect,
                        egui::Id::NULL.with(("ed_flt_child", child as usize)),
                    );
                    let selected =
                        state.selected_filter_nav == FilterTreeSelection::Category(child);
                    if cresp.clicked() {
                        state.select_filter_child(child);
                    }
                    let cbg = if selected {
                        let c = if cresp.hovered() {
                            Color32::from_rgb(0x45, 0x45, 0x48)
                        } else {
                            rgb(EditorPalette::TREE_ACTIVE_BG)
                        };
                        ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                        c
                    } else if cresp.hovered() {
                        let c = Color32::from_rgb(0x2E, 0x2E, 0x32);
                        ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                        c
                    } else {
                        panel_bg
                    };
                    let cfg = if selected {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        rgb(EditorPalette::TEXT_PRIMARY)
                    };
                    let cweight = if selected {
                        CtWeight::Medium
                    } else {
                        CtWeight::Regular
                    };
                    let accent = child.category_accent();
                    let has_accent = !matches!(accent, FilterCategoryAccent::None);
                    let right_pad = if has_accent { 20.0 } else { 10.0 };
                    let cmax_w = (child_rect.width() - 8.0 - right_pad).max(24.0);
                    let cdisp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        child.label(),
                        FilterPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                        cmax_w,
                    );
                    let txt_w = cleartype_text.measure_width(
                        ui,
                        &cdisp,
                        FilterPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                        &cdisp,
                        FilterPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    if has_accent {
                        let badge_x =
                            (child_rect.min.x + 8.0 + txt_w + 8.0).min(child_rect.max.x - 12.0);
                        paint_filter_category_accent(
                            ui.painter(),
                            Pos2::new(badge_x, child_rect.center().y.round()),
                            accent,
                        );
                    }
                    y += FilterPanelMetrics::TREE_ROW_PITCH;
                }
            }
        }

        if tree_max_scroll > 0.0 && ui_state.filter_tree_scroll_y < tree_max_scroll - 0.5 {
            let fade_start = (tree_rect.max.y - 12.0).max(tree_rect.min.y);
            paint_vertical_scroll_fade(
                ui.painter(),
                tree_rect.min.x,
                tree_rect.max.x,
                fade_start,
                tree_rect.max.y,
                5,
                230.0,
                panel_bg,
            );
        }

        if ui.rect_contains_pointer(tree_rect) || ui_state.filter_tree_scroll_y > 0.5 {
            paint_left_tree_scrollbar(
                ui,
                tree_rect,
                tree_content_h,
                tree_max_scroll,
                ui_state.filter_tree_scroll_y,
            );
        }
    });
}

/// Paints crisp CapCut 10.0 vector tree suffix glyphs beside `Christmas` (`🎄`) and `New Year` (`🎇`).
fn paint_filter_category_accent(
    painter: &egui::Painter,
    center: Pos2,
    accent: FilterCategoryAccent,
) {
    match accent {
        FilterCategoryAccent::None => {}
        FilterCategoryAccent::ChristmasTree => {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, center.y + 4.4), Vec2::new(2.2, 2.6)),
                CornerRadius::ZERO,
                Color32::from_rgb(138, 86, 48),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(center.x, center.y - 5.4),
                    Pos2::new(center.x - 2.8, center.y - 1.8),
                    Pos2::new(center.x + 2.8, center.y - 1.8),
                ],
                Color32::from_rgb(80, 202, 104),
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(center.x, center.y - 3.3),
                    Pos2::new(center.x - 3.8, center.y + 0.6),
                    Pos2::new(center.x + 3.8, center.y + 0.6),
                ],
                Color32::from_rgb(60, 178, 82),
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(center.x, center.y - 1.2),
                    Pos2::new(center.x - 4.7, center.y + 3.3),
                    Pos2::new(center.x + 4.7, center.y + 3.3),
                ],
                Color32::from_rgb(46, 150, 66),
                Stroke::NONE,
            ));
            painter.circle_filled(
                Pos2::new(center.x, center.y - 5.5),
                1.2,
                Color32::from_rgb(250, 210, 66),
            );
            painter.circle_filled(
                Pos2::new(center.x - 1.6, center.y + 0.1),
                0.9,
                Color32::from_rgb(236, 88, 88),
            );
            painter.circle_filled(
                Pos2::new(center.x + 1.8, center.y + 1.8),
                0.9,
                Color32::from_rgb(246, 200, 70),
            );
        }
        FilterCategoryAccent::Fireworks => {
            paint_fireworks_badge(painter, center);
        }
    }
}

#[derive(Clone, Copy)]
enum FilterGridEntry<'a> {
    Live(&'a CapCutFilterEntry),
    Builtin(&'static FilterItemSpec),
}

impl<'a> FilterGridEntry<'a> {
    fn id(self) -> &'a str {
        match self {
            Self::Live(e) => e.effect_id.as_str(),
            Self::Builtin(s) => s.id,
        }
    }

    fn title(self) -> &'a str {
        match self {
            Self::Live(e) => e.title.as_str(),
            Self::Builtin(s) => s.title,
        }
    }

    fn pro(self) -> bool {
        match self {
            Self::Live(e) => e.pro,
            Self::Builtin(s) => s.pro,
        }
    }

    fn to_drag_payload(self) -> FilterDragPayload {
        match self {
            Self::Live(e) => FilterDragPayload::LiveCapCut {
                effect_id: e.effect_id.clone(),
                title: e.title.clone(),
                intensity_pct: e.default_intensity_pct,
            },
            Self::Builtin(s) => FilterDragPayload::Builtin {
                id: s.id,
                title: s.title,
                intensity_pct: s.default_intensity_pct,
            },
        }
    }
}

fn next_filter_category(child: FilterTreeChild) -> Option<FilterTreeChild> {
    let list = FilterTreeGroup::Filters.children();
    let idx = list.iter().position(|&c| c == child)?;
    list.get(idx + 1).copied()
}

/// Top-level content dispatcher for CapCut `10.2.0.4372` Panel 1 `Filters` tab.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_filters_panel_content(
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
    let id = filters_ui_state_id();
    let mut flt_ui = ui
        .ctx()
        .data(|d| d.get_temp::<FiltersUiState>(id))
        .unwrap_or_default();

    let clip_id_now = state.selected_timeline_clip().map(|c| c.id);
    let clip_flt_now = state
        .selected_timeline_clip()
        .and_then(|c| c.meta.active_filter.as_ref().map(|f| f.preset_id.clone()));
    if clip_id_now != flt_ui.last_synced_clip_id || clip_flt_now != flt_ui.last_synced_preset_id {
        flt_ui.selected_preview_id = clip_flt_now.clone();
        flt_ui.last_synced_clip_id = clip_id_now;
        flt_ui.last_synced_preset_id = clip_flt_now;
    }

    let selection = state.selected_filter_nav;
    let catalog_src = resolve_filters_catalog_source(ui.ctx(), &flt_ui);
    let pad_x = 12.0_f32;
    let top_y = (content_rect.min.y + FilterPanelMetrics::PANEL_TOP_PADDING).round();
    let body = Rect::from_min_max(
        Pos2::new((content_rect.min.x + pad_x).round(), top_y),
        Pos2::new(
            (content_rect.max.x - pad_x).round(),
            (content_rect.max.y - 8.0).max(top_y + 120.0),
        ),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        ui.set_clip_rect(content_rect);
        match selection {
            FilterTreeSelection::Favorites => {
                show_filters_favorites_view(
                    ui,
                    body,
                    catalog_src,
                    state,
                    ui_state,
                    &mut flt_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                );
            }
            FilterTreeSelection::Category(child) => {
                if flt_ui.last_selected_cat != Some(child) {
                    flt_ui.cat_scroll_y = 0.0;
                    flt_ui.last_selected_cat = Some(child);
                }
                if let Some(next_cat) = show_filters_category_browser(
                    ui,
                    body,
                    content_rect.max.y - 8.0,
                    child,
                    catalog_src,
                    state,
                    ui_state,
                    &mut flt_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                ) {
                    state.select_filter_child(next_cat);
                    flt_ui.cat_scroll_y = 0.0;
                    flt_ui.last_selected_cat = Some(next_cat);
                }
            }
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, flt_ui));
}

#[derive(Clone, Copy)]
enum FiltersCatalogSource {
    Loading,
    Live(&'static CapCutFiltersCatalog),
    Builtin,
}

fn resolve_filters_catalog_source(
    ctx: &egui::Context,
    flt_ui: &FiltersUiState,
) -> FiltersCatalogSource {
    if cfg!(test) {
        if flt_ui.enable_live_capcut_in_test {
            let live = capcut_filters_catalog();
            if !live.is_empty() {
                return FiltersCatalogSource::Live(live);
            }
        }
        return FiltersCatalogSource::Builtin;
    }
    match try_capcut_filters_catalog(ctx) {
        None => FiltersCatalogSource::Loading,
        Some(live) if !live.is_empty() => FiltersCatalogSource::Live(live),
        Some(_) => FiltersCatalogSource::Builtin,
    }
}

#[allow(clippy::too_many_arguments)]
fn show_filters_category_browser(
    ui: &mut egui::Ui,
    body: Rect,
    bottom_y: f32,
    child: FilterTreeChild,
    catalog_src: FiltersCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    flt_ui: &mut FiltersUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) -> Option<FilterTreeChild> {
    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        body.max.x,
        body.min.y,
        flt_ui.cat_commercial_only,
        &mut flt_ui.cat_filter_open,
        "ed_flt_cat_flt_btn",
    );
    let search_w = (flt_r.min.x - 6.0 - body.min.x).max(80.0);
    let search_r = Rect::from_min_size(
        body.min,
        Vec2::new(search_w, FilterPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut flt_ui.search_query,
        FilterPanelMetrics::SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        "ed_flt_cat_search",
    );
    if flt_ui.cat_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut flt_ui.cat_commercial_only,
            &mut flt_ui.cat_filter_open,
            cleartype_text,
            "ed_flt_cat_flt_pop",
        );
    }

    let q = flt_ui.search_query.trim().to_owned();
    let searching = !q.is_empty();
    let mut entries: Vec<FilterGridEntry<'_>> = Vec::new();
    match catalog_src {
        FiltersCatalogSource::Loading => {}
        FiltersCatalogSource::Live(live) => {
            if searching {
                for e in live.search(&q, flt_ui.cat_commercial_only) {
                    entries.push(FilterGridEntry::Live(e));
                }
                if entries.is_empty() {
                    for s in filter_filters_catalog(None, &q, flt_ui.cat_commercial_only) {
                        entries.push(FilterGridEntry::Builtin(s));
                    }
                }
            } else {
                let live_cat_all = live.items_for_category(child, false);
                if !live_cat_all.is_empty() {
                    for e in live.items_for_category(child, flt_ui.cat_commercial_only) {
                        entries.push(FilterGridEntry::Live(e));
                    }
                } else {
                    for s in filter_filters_catalog(Some(child), "", flt_ui.cat_commercial_only) {
                        entries.push(FilterGridEntry::Builtin(s));
                    }
                }
            }
        }
        FiltersCatalogSource::Builtin => {
            let category_filter = if searching { None } else { Some(child) };
            for s in filter_filters_catalog(category_filter, &q, flt_ui.cat_commercial_only) {
                entries.push(FilterGridEntry::Builtin(s));
            }
        }
    }

    let grid_top_y = if !searching {
        (search_r.max.y + FilterPanelMetrics::GRID_TOP_SPACING).round()
    } else {
        let heading_y = (search_r.max.y + 14.0).round();
        let heading_txt = if matches!(catalog_src, FiltersCatalogSource::Loading) {
            format!("Search \"{q}\"")
        } else {
            format!("Search \"{q}\" ({})", entries.len())
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(body.min.x, heading_y),
            &heading_txt,
            12.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
        (heading_y + 14.0).round()
    };

    let grid_r = Rect::from_min_max(
        Pos2::new(body.min.x, grid_top_y),
        Pos2::new(search_r.max.x.max(body.min.x + 80.0), bottom_y),
    );
    if !grid_r.is_positive() {
        return None;
    }

    if matches!(catalog_src, FiltersCatalogSource::Loading) {
        let gap = FilterPanelMetrics::GRID_ALIGNED_GAP;
        let card_w = (((grid_r.width() - gap * 2.0) / 3.0).floor())
            .clamp(FilterPanelMetrics::CARD_MIN_SIZE, FilterPanelMetrics::CARD_MAX_SIZE);
        let card_h = (card_w * FilterPanelMetrics::CARD_HEIGHT_RATIO).round();
        paint_catalog_loading_skeleton_grid(
            ui,
            grid_r,
            card_w,
            card_h,
            gap,
            FilterPanelMetrics::CARD_ROW_SPACING,
            true,
        );
        return None;
    }

    if entries.is_empty() {
        if paint_empty_search_reset_cta_with_caption(
            ui,
            grid_r,
            Some(FilterPanelMetrics::EMPTY_NO_RESULTS),
            "Clear search & filters",
            egui::Id::NULL.with(("ed_flt_cat_empty_reset", child as usize)),
            cleartype_text,
            panel_bg,
        ) {
            flt_ui.search_query.clear();
            flt_ui.cat_commercial_only = false;
            flt_ui.cat_scroll_y = 0.0;
        }
        None
    } else {
        let footer_cfg = (!searching).then_some(next_filter_category(child));
        let (clicked_id, next_cat) = paint_filter_entry_grid(
            ui,
            grid_r,
            &entries,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
            &mut flt_ui.cat_scroll_y,
            flt_ui.selected_preview_id.as_deref(),
            footer_cfg,
            "ed_flt_cat_grid",
        );
        if let Some(id) = clicked_id {
            flt_ui.selected_preview_id = Some(id);
        }
        next_cat
    }
}

#[allow(clippy::too_many_arguments)]
fn show_filters_favorites_view(
    ui: &mut egui::Ui,
    body: Rect,
    catalog_src: FiltersCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    flt_ui: &mut FiltersUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        body.max.x,
        body.min.y,
        flt_ui.fav_commercial_only,
        &mut flt_ui.fav_filter_open,
        "ed_flt_fav_flt_btn",
    );
    if flt_ui.fav_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut flt_ui.fav_commercial_only,
            &mut flt_ui.fav_filter_open,
            cleartype_text,
            "ed_flt_fav_flt_pop",
        );
    }

    let mut fav_entries: Vec<FilterGridEntry<'_>> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    if let FiltersCatalogSource::Live(live) = catalog_src {
        for e in &live.all {
            if state.is_filter_favorite(&e.effect_id)
                && (!flt_ui.fav_commercial_only || e.commercial_free)
                && seen.insert(e.effect_id.as_str())
            {
                fav_entries.push(FilterGridEntry::Live(e));
            }
        }
    }
    for spec in all_filter_presets() {
        if state.is_filter_favorite(spec.id)
            && (!flt_ui.fav_commercial_only || spec.commercial_free)
            && seen.insert(spec.id)
        {
            fav_entries.push(FilterGridEntry::Builtin(spec));
        }
    }

    if matches!(catalog_src, FiltersCatalogSource::Loading)
        && !state.favorite_filter_ids.is_empty()
        && fav_entries.is_empty()
    {
        let list_max_x =
            (body.max.x - FilterPanelMetrics::CARD_GRID_RIGHT_GAP).max(body.min.x + 80.0);
        let list_r = Rect::from_min_max(
            Pos2::new(body.min.x, body.min.y + 30.0),
            Pos2::new(list_max_x, body.max.y),
        );
        if list_r.is_positive() {
            let gap = FilterPanelMetrics::GRID_ALIGNED_GAP;
            let card_w = (((list_r.width() - gap * 2.0) / 3.0).floor())
                .clamp(FilterPanelMetrics::CARD_MIN_SIZE, FilterPanelMetrics::CARD_MAX_SIZE);
            let card_h = (card_w * FilterPanelMetrics::CARD_HEIGHT_RATIO).round();
            paint_catalog_loading_skeleton_grid(
                ui,
                list_r,
                card_w,
                card_h,
                gap,
                FilterPanelMetrics::CARD_ROW_SPACING,
                true,
            );
        }
        return;
    }

    if fav_entries.is_empty() {
        if paint_favorites_empty_with_cta(
            ui,
            body,
            cleartype_text,
            panel_bg,
            "View filters",
            "ed_flt_fav_cta",
        ) {
            state.select_filter_child(FilterTreeChild::Featured);
        }
    } else {
        let list_max_x =
            (body.max.x - FilterPanelMetrics::CARD_GRID_RIGHT_GAP).max(body.min.x + 80.0);
        let list_r = Rect::from_min_max(
            Pos2::new(body.min.x, body.min.y + 30.0),
            Pos2::new(list_max_x, body.max.y),
        );
        if list_r.is_positive() {
            let (clicked_id, _) = paint_filter_entry_grid(
                ui,
                list_r,
                &fav_entries,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
                &mut flt_ui.fav_scroll_y,
                flt_ui.selected_preview_id.as_deref(),
                None,
                "ed_flt_fav_grid",
            );
            if let Some(id) = clicked_id {
                flt_ui.selected_preview_id = Some(id);
            }
        }
    }
}

/// Shared 3-column CapCut `10.2.0.4372` `Filters` thumbnail grid supporting real WIC-decoded
/// WebP thumbnails, built-in fallback scenes, `Pro` badge, bottom-right `☆/★` favorite toggle
/// beside `[⬇]` / `[+]`, drag-to-timeline, and `Next:` category footer.
#[allow(clippy::too_many_arguments)]
fn paint_filter_entry_grid(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[FilterGridEntry<'_>],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_id: Option<&str>,
    next_category_footer: Option<Option<FilterTreeChild>>,
    id_salt: &'static str,
) -> (Option<String>, Option<FilterTreeChild>) {
    let gap = FilterPanelMetrics::GRID_ALIGNED_GAP;
    let title_h = FilterPanelMetrics::CARD_TITLE_HEIGHT;
    let cols = 3usize;
    let card_w = (((body_r.width() - gap * ((cols - 1) as f32)) / (cols as f32)).floor())
        .clamp(FilterPanelMetrics::CARD_MIN_SIZE, FilterPanelMetrics::CARD_MAX_SIZE);
    let card_h = (card_w * FilterPanelMetrics::CARD_HEIGHT_RATIO).round();
    let row_pitch = card_h + title_h + FilterPanelMetrics::CARD_ROW_SPACING;
    let rows = items.len().div_ceil(cols);
    let footer_h = if next_category_footer.is_some() { 32.0 } else { 0.0 };
    let total_h = (rows as f32) * row_pitch + footer_h + 4.0;
    let max_scroll = (total_h - body_r.height()).max(0.0);
    update_grid_scroll(ui, body_r, total_h, scroll_y);

    let mut preview_clicked: Option<String> = None;
    let mut toggle_fav_id: Option<String> = None;
    let mut apply_payload: Option<FilterDragPayload> = None;
    let mut advance_category: Option<FilterTreeChild> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
        ui.set_clip_rect(body_r);
        let grid_top = (body_r.min.y - *scroll_y).round();

        for (idx, &entry) in items.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let thumb_r = Rect::from_min_size(
                Pos2::new(
                    (body_r.min.x + (col as f32) * (card_w + gap)).round(),
                    (grid_top + (row as f32) * row_pitch).round(),
                ),
                Vec2::new(card_w, card_h),
            );
            if thumb_r.max.y < body_r.min.y - row_pitch || thumb_r.min.y > body_r.max.y + row_pitch
            {
                continue;
            }
            let title_r = Rect::from_min_size(
                Pos2::new(thumb_r.min.x, thumb_r.max.y + FilterPanelMetrics::CARD_TITLE_TOP_GAP),
                Vec2::new(card_w, 16.0),
            );
            // Exact `OnlineEffectItemView.qml:468,524`: `+`/`⬇` at `(rightMargin: 4, bottomMargin: 4)`,
            // Favorite star at `(rightMargin: 26, bottomMargin: 4)`.
            let act_r = Rect::from_min_size(
                Pos2::new((thumb_r.max.x - 22.0).round(), (thumb_r.max.y - 22.0).round()),
                Vec2::splat(18.0),
            );
            let star_r = Rect::from_min_size(
                Pos2::new((act_r.min.x - 22.0).round(), (thumb_r.max.y - 22.0).round()),
                Vec2::splat(18.0),
            );

            let card_resp = ui.interact(
                thumb_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "card", idx)),
                Sense::click_and_drag(),
            );
            let act_resp = ui.interact(
                act_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "act", idx)),
                Sense::click(),
            );
            let star_resp = ui.interact(
                star_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "star", idx)),
                Sense::click(),
            );

            let hovered = card_resp.hovered() || act_resp.hovered() || star_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let fid = entry.id();
            let is_selected = selected_id == Some(fid);

            match entry {
                FilterGridEntry::Live(live_f) => {
                    let tex = with_filter_texture_cache(ui.ctx(), |cache| {
                        cache.get_or_request_thumb(ui.ctx(), &live_f.effect_id, &live_f.thumb_path)
                    });
                    if let Some(tex) = tex {
                        ui.painter().image(tex.id(), thumb_r, uv, Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(
                            thumb_r,
                            CornerRadius::same(FilterPanelMetrics::CARD_CORNER_RADIUS),
                            Color32::from_rgb(0x2D, 0x2D, 0x31),
                        );
                    }
                    if !hovered && !is_selected {
                        ui.painter().rect_stroke(
                            thumb_r,
                            CornerRadius::same(FilterPanelMetrics::CARD_CORNER_RADIUS),
                            Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                            StrokeKind::Inside,
                        );
                    }
                }
                FilterGridEntry::Builtin(spec) => {
                    paint_filter_raster_thumbnail(ui, thumb_r, spec, uv);
                }
            }

            if hovered || is_selected {
                ui.painter().rect_stroke(
                    thumb_r,
                    CornerRadius::same(FilterPanelMetrics::CARD_CORNER_RADIUS),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }

            let is_fav = state.is_filter_favorite(fid);
            let downloaded = state.is_filter_downloaded(fid);
            paint_catalog_card_overlay_controls_styled(
                ui.painter(),
                thumb_r,
                star_r,
                act_r,
                editor_icons,
                uv,
                entry.pro(),
                CatalogProBadgeStyle::SoftPeriwinkle,
                true,
                is_fav,
                downloaded,
                hovered,
                is_selected,
                act_resp.hovered(),
            );

            let title_fg = if is_selected {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_SECONDARY)
            };
            let title_disp = fit_label_middle_ellipsis(
                ui,
                cleartype_text,
                entry.title(),
                FilterPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
                card_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(title_r.min.x, title_r.center().y.round()),
                &title_disp,
                FilterPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
            );

            if card_resp.dragged()
                && ui_state.dragging_filter_item.is_none()
                && card_resp.drag_delta().length() > 4.0
            {
                ui_state.dragging_filter_item = Some(entry.to_drag_payload());
                preview_clicked = Some(fid.to_owned());
            } else if star_resp.clicked() {
                toggle_fav_id = Some(fid.to_owned());
            } else if act_resp.clicked() || card_resp.double_clicked() {
                apply_payload = Some(entry.to_drag_payload());
                preview_clicked = Some(fid.to_owned());
            } else if card_resp.clicked() {
                state.mark_filter_downloaded(fid);
                preview_clicked = Some(fid.to_owned());
            }

            star_resp.on_hover_text(if is_fav {
                "Remove from Favorites"
            } else {
                "Add to Favorites"
            });
            act_resp.on_hover_text("Add to track");
        }

        // CapCut `10.2.0.4372` `LoadOnDemandPanel` bottom footer (`Next: <category> >` / `No more results`).
        if let Some(next_cat) = next_category_footer {
            let fy = (grid_top + (rows as f32) * row_pitch + 2.0).round();
            let fr = Rect::from_min_size(
                Pos2::new(body_r.min.x, fy),
                Vec2::new(body_r.width(), 24.0),
            );
            if fr.max.y >= body_r.min.y && fr.min.y <= body_r.max.y {
                if let Some(next_c) = next_cat {
                    let fresp = ui.interact(
                        fr.intersect(body_r),
                        egui::Id::NULL.with((id_salt, "next_cat")),
                        Sense::click(),
                    );
                    let lbl = format!("Next: {} >", next_c.label());
                    let fg = if fresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0x8A, 0x8A, 0x94)
                    };
                    cleartype_text.paint_center_w(
                        ui,
                        fr.center(),
                        &lbl,
                        10.5,
                        CtWeight::Regular,
                        fg,
                        panel_bg,
                    );
                    if fresp.clicked() {
                        advance_category = Some(next_c);
                    }
                } else {
                    cleartype_text.paint_center_w(
                        ui,
                        fr.center(),
                        FilterPanelMetrics::NO_MORE_RESULTS,
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x6E, 0x6E, 0x76),
                        panel_bg,
                    );
                }
            }
        }

        if max_scroll > 0.0 && *scroll_y < max_scroll - 0.5 {
            let fade_start = (body_r.max.y - 10.0).max(body_r.min.y);
            paint_vertical_scroll_fade(
                ui.painter(),
                body_r.min.x,
                body_r.max.x,
                fade_start,
                body_r.max.y,
                4,
                196.0,
                panel_bg,
            );
        }
    });

    paint_filters_grid_scrollbar(ui, body_r, total_h, max_scroll, *scroll_y);

    if let Some(fav_id) = toggle_fav_id {
        state.toggle_favorite_filter(&fav_id);
    } else if let Some(payload) = apply_payload {
        let playhead = state.timeline_playhead_secs;
        drop_filter_payload_on_timeline(payload, playhead, state, ui_state, now);
    }

    (preview_clicked, advance_category)
}

fn paint_filters_grid_scrollbar(
    ui: &egui::Ui,
    body_r: Rect,
    total_h: f32,
    max_scroll: f32,
    scroll_y: f32,
) {
    if max_scroll <= 0.0 || (!ui.rect_contains_pointer(body_r) && scroll_y <= 0.5) {
        return;
    }
    let track_h = (body_r.height() - 12.0).max(20.0);
    let thumb_h = (track_h * (body_r.height() / total_h)).max(20.0);
    let ratio = (scroll_y / max_scroll).clamp(0.0, 1.0);
    let ty = body_r.min.y + 6.0 + (track_h - thumb_h) * ratio;
    let sb = Rect::from_min_size(Pos2::new(body_r.max.x + 4.0, ty), Vec2::new(3.0, thumb_h));
    ui.painter()
        .rect_filled(sb, CornerRadius::same(2), Color32::from_rgb(0x4C, 0x4C, 0x52));
}

/// Renders live color-grade tint/vignette/contrast wash and `FLT` pill on the Player
/// preview when an active clip at `playhead_secs` carries `ClipExtendedMeta::active_filter`.
pub(super) fn paint_player_active_filter_overlay(
    ui: &mut egui::Ui,
    canvas_painter: &egui::Painter,
    base_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !base_rect.is_positive() {
        return;
    }
    let mut active: Option<(String, f32, FilterColorGradeKind, [u8; 3])> = None;
    for (clip, _asset) in state.active_visible_video_clips_at(playhead_secs) {
        if let Some(flt) = &clip.meta.active_filter {
            let (grade, tint) = if let Some(spec) = find_filter_preset(&flt.preset_id) {
                (spec.grade, spec.tint_rgb)
            } else {
                infer_filter_grade_for_title(&flt.title)
            };
            active = Some((flt.title.clone(), flt.intensity_pct, grade, tint));
        }
    }
    let Some((title, intensity_pct, grade, [tr, tg, tb])) = active else {
        return;
    };

    let norm = (intensity_pct / 100.0).clamp(0.0, 1.0);
    if norm <= 0.001 {
        return;
    }
    let tint_a = (48.0 * norm).round().max(10.0) as u8;
    let edge_a = (72.0 * norm).round().max(14.0) as u8;

    match grade {
        FilterColorGradeKind::Monochrome | FilterColorGradeKind::DigitalNoir => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(112, 114, 120, tint_a),
            );
            canvas_painter.rect_stroke(
                base_rect.shrink(1.0),
                CornerRadius::ZERO,
                Stroke::new(3.0, Color32::from_rgba_unmultiplied(12, 12, 16, edge_a)),
                StrokeKind::Inside,
            );
        }
        FilterColorGradeKind::WarmSun
        | FilterColorGradeKind::WarmCream
        | FilterColorGradeKind::VintageGrain
        | FilterColorGradeKind::RetroCcd => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(tr, tg, tb, tint_a),
            );
            let warm_band = Rect::from_min_max(
                base_rect.min,
                Pos2::new(base_rect.max.x, base_rect.min.y + base_rect.height() * 0.28),
            );
            canvas_painter.rect_filled(
                warm_band,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(248, 206, 132, (tint_a / 2).max(8)),
            );
        }
        FilterColorGradeKind::LowKeyStark | FilterColorGradeKind::NightNeon => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(tr, tg, tb, (tint_a / 2).max(10)),
            );
            canvas_painter.rect_stroke(
                base_rect.shrink(2.0),
                CornerRadius::ZERO,
                Stroke::new(4.0, Color32::from_rgba_unmultiplied(8, 12, 22, edge_a)),
                StrokeKind::Inside,
            );
        }
        FilterColorGradeKind::TealFilm | FilterColorGradeKind::CoolMint => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(tr, tg, tb, (tint_a / 2).max(10)),
            );
            let bottom_shadow = Rect::from_min_max(
                Pos2::new(base_rect.min.x, base_rect.min.y + base_rect.height() * 0.58),
                base_rect.max,
            );
            canvas_painter.rect_filled(
                bottom_shadow,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(18, 56, 62, (tint_a / 2).max(10)),
            );
        }
        FilterColorGradeKind::VibrantPop => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(tr, tg, tb, tint_a),
            );
            canvas_painter.circle_filled(
                base_rect.center(),
                base_rect.width().min(base_rect.height()) * 0.34,
                Color32::from_rgba_unmultiplied(255, 240, 210, (tint_a / 3).max(6)),
            );
        }
        FilterColorGradeKind::Early2000s | FilterColorGradeKind::FlashStudio => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(tr, tg, tb, (tint_a / 2).max(10)),
            );
            canvas_painter.circle_filled(
                Pos2::new(
                    base_rect.center().x - base_rect.width() * 0.14,
                    base_rect.center().y - base_rect.height() * 0.12,
                ),
                base_rect.width().min(base_rect.height()) * 0.30,
                Color32::from_rgba_unmultiplied(255, 244, 250, (tint_a / 2).max(10)),
            );
            canvas_painter.rect_stroke(
                base_rect.shrink(1.0),
                CornerRadius::ZERO,
                Stroke::new(3.0, Color32::from_rgba_unmultiplied(20, 22, 34, (edge_a / 2).max(10))),
                StrokeKind::Inside,
            );
        }
    }

    let badge = format!("FLT: {} {}%", title, intensity_pct.round() as i32);
    let pill_bg = Color32::from_rgba_unmultiplied(16, 20, 26, 215);
    let fg = rgb(EditorPalette::BRAND_CYAN);
    let tw = cleartype_text.measure_width(ui, &badge, 10.0, CtWeight::Medium, fg, pill_bg);
    let badge_w = (tw + 14.0).min(base_rect.width() - 16.0).max(40.0);
    let badge_r = Rect::from_min_size(
        Pos2::new(
            (base_rect.max.x - badge_w - 8.0).max(base_rect.min.x + 8.0),
            base_rect.min.y + 8.0,
        ),
        Vec2::new(badge_w, 18.0),
    );
    canvas_painter.rect_filled(badge_r, CornerRadius::same(4), pill_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(badge_r.min.x + 7.0, badge_r.center().y.round()),
        &badge,
        10.0,
        CtWeight::Medium,
        fg,
        pill_bg,
    );
}

/// Renders an inline active-filter strength/reset/remove card above the Adjust inspector
/// whenever the selected timeline clip carries `ClipExtendedMeta::active_filter`.
/// Returns the remaining `body_rect` for subsequent adjustment controls.
pub(crate) fn render_active_filter_inspector_strip(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> Rect {
    let Some((clip_id, preset_id, title, intensity_pct)) = state
        .selected_timeline_clip()
        .and_then(|c| {
            c.meta
                .active_filter
                .as_ref()
                .map(|f| (c.id, f.preset_id.clone(), f.title.clone(), f.intensity_pct))
        })
    else {
        return body_rect;
    };
    if body_rect.height() < 70.0 {
        return body_rect;
    }

    let (card_r, card_bg, tag_w) = paint_inspector_active_strip_frame(
        ui,
        cleartype_text,
        body_rect,
        54.0,
        "Filter",
        Some(16.0),
    );

    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let row1_y = (card_r.min.y + 16.0).round();

    let rm_r = Rect::from_min_size(
        Pos2::new((card_r.max.x - 24.0).round(), (row1_y - 9.0).round()),
        Vec2::splat(18.0),
    );
    let rm_resp = paint_inspector_close_x_button(
        ui,
        rm_r,
        egui::Id::NULL.with("ed_insp_flt_remove"),
        3.5,
        1.3,
    );

    let rst_r = Rect::from_min_size(
        Pos2::new((rm_r.min.x - 42.0).round(), (row1_y - 9.0).round()),
        Vec2::new(38.0, 18.0),
    );
    let rst_resp = ui.interact(rst_r, egui::Id::NULL.with("ed_insp_flt_reset"), Sense::click());
    if rst_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let rst_col = if rst_resp.hovered() {
        cyan
    } else {
        rgb(EditorPalette::TEXT_SECONDARY)
    };
    cleartype_text.paint_center_w(
        ui,
        rst_r.center().round(),
        "Reset",
        10.0,
        CtWeight::Regular,
        rst_col,
        card_bg,
    );

    let title_x = (card_r.min.x + 10.0 + tag_w + 8.0).round();
    let max_title_w = (rst_r.min.x - 6.0 - title_x).max(24.0);
    let title_disp = fit_label_ellipsis(
        ui,
        cleartype_text,
        &title,
        11.0,
        CtWeight::Medium,
        rgb(EditorPalette::TEXT_PRIMARY),
        card_bg,
        max_title_w,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(title_x, row1_y),
        &title_disp,
        11.0,
        CtWeight::Medium,
        rgb(EditorPalette::TEXT_PRIMARY),
        card_bg,
    );

    let row2_y = (card_r.max.y - 14.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 10.0, row2_y),
        "Strength",
        10.5,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_SECONDARY),
        card_bg,
    );
    let pct_label = format!("{}%", intensity_pct.round() as i32);
    let pct_w = cleartype_text.measure_width(
        ui,
        &pct_label,
        10.5,
        CtWeight::Medium,
        rgb(EditorPalette::TEXT_PRIMARY),
        card_bg,
    );
    let pct_x = (card_r.max.x - 10.0 - pct_w).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(pct_x, row2_y),
        &pct_label,
        10.5,
        CtWeight::Medium,
        rgb(EditorPalette::TEXT_PRIMARY),
        card_bg,
    );

    let track_r = Rect::from_min_max(
        Pos2::new((card_r.min.x + 62.0).round(), row2_y - 2.0),
        Pos2::new((card_r.max.x - 46.0).max(card_r.min.x + 92.0), row2_y + 2.0),
    );
    let hit_r = track_r.expand2(Vec2::new(4.0, 8.0));
    let sresp = ui.interact(
        hit_r,
        egui::Id::NULL.with("ed_insp_flt_strength"),
        Sense::click_and_drag(),
    );
    if sresp.hovered() || sresp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let norm = (intensity_pct / 100.0).clamp(0.0, 1.0);
    let knob_x = track_r.min.x + track_r.width() * norm;
    ui.painter()
        .rect_filled(track_r, CornerRadius::same(2), Color32::from_rgb(0x46, 0x46, 0x4C));
    let fill_r = Rect::from_min_max(track_r.min, Pos2::new(knob_x, track_r.max.y));
    if fill_r.width() > 0.5 {
        ui.painter().rect_filled(fill_r, CornerRadius::same(2), cyan);
    }
    ui.painter()
        .circle_filled(Pos2::new(knob_x, track_r.center().y), 5.5, Color32::WHITE);

    if (sresp.clicked() || sresp.dragged()) && sresp.interact_pointer_pos().is_some() {
        if let Some(pos) = sresp.interact_pointer_pos() {
            let new_norm = ((pos.x - track_r.min.x) / track_r.width().max(1.0)).clamp(0.0, 1.0);
            state.set_clip_filter_intensity(clip_id, (new_norm * 100.0).round());
        }
    } else if rst_resp.clicked() {
        let def = find_filter_preset(&preset_id).map_or(80.0, |s| s.default_intensity_pct);
        state.set_clip_filter_intensity(clip_id, def);
    } else if rm_resp.clicked() {
        state.remove_clip_filter(clip_id);
    }

    let _ = panel_bg;
    Rect::from_min_max(Pos2::new(body_rect.min.x, (card_r.max.y + 4.0).round()), body_rect.max)
}
