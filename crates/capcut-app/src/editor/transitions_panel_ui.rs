//! CapCut `10.2.0.4372` Panel 1 `Transitions` tab (`MediaMainTab::Transitions`,
//! `NewTransitionInspector2.qml`, `OnlineEffectItemView.qml`, `FourthCategoryTabPanel.qml`):
//! Left navigation tree (`Favorites`, `Transitions` [18 categories with `Haidudu`]),
//! runtime local CapCut `10.2.0.4372` WebP/aWebP transition library with graceful built-in fallback,
//! drag-to-timeline support, Timeline cut-boundary bowtie badge, and live Player transition overlay.

use capcut_core::editor::{
    EditorPalette, TransitionPanelMetrics, TransitionTreeChild, TransitionTreeGroup,
    TransitionTreeSelection,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, TRANSITION_CATALOG, TransitionItemSpec, TransitionShaderKind,
    filter_transitions_catalog, find_transition_preset, infer_transition_visual_for_title,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::media_import;
use super::text_yours_ui::{
    CatalogProBadgeStyle, fit_label_ellipsis, fit_label_middle_ellipsis,
    paint_catalog_card_overlay_controls_styled, paint_commercial_filter_button_with_flag,
    paint_commercial_filter_popup, paint_empty_search_reset_cta_with_caption,
    paint_favorites_empty_with_cta, paint_fireworks_badge, paint_left_tree_scrollbar,
    paint_panel_search_box, paint_vertical_scroll_fade, update_grid_scroll,
    update_left_tree_scroll,
};
use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::transition_catalog_win::{
    CapCutTransitionEntry, CapCutTransitionsCatalog, capcut_transitions_catalog,
    try_capcut_transitions_catalog, with_transition_texture_cache,
};
use super::{EditorIconTextures, EditorUiState, paint_small_chevron};

/// Drag-to-timeline payload initiated from `Transitions` (`Transitions`, `Favorites`)
/// (`OnlineEffectItemView.qml` `Drag.supportedActions: Qt.CopyAction`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TransitionDragPayload {
    LiveCapCut {
        effect_id: String,
        title: String,
        duration_secs: f64,
    },
    Builtin {
        id: &'static str,
        title: &'static str,
        duration_secs: f64,
    },
}

impl TransitionDragPayload {
    #[must_use]
    pub(super) fn label(&self) -> &str {
        match self {
            Self::LiveCapCut { title, .. } => title.as_str(),
            Self::Builtin { title, .. } => title,
        }
    }
}

/// Commits a dragged or clicked `Transitions` card onto the nearest clip cut boundary on Timeline
/// at `drop_secs` with full Undo/Redo support.
pub(super) fn drop_transition_payload_on_timeline(
    payload: TransitionDragPayload,
    drop_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> bool {
    let saved = media_import::local_time_hms();
    let (res, title) = match payload {
        TransitionDragPayload::LiveCapCut {
            effect_id,
            title,
            duration_secs,
        } => {
            let r = state.apply_named_transition_to_timeline(
                &effect_id,
                &title,
                duration_secs,
                drop_secs,
                saved,
            );
            (r, title)
        }
        TransitionDragPayload::Builtin {
            id,
            title,
            duration_secs,
        } => {
            let r = state.apply_named_transition_to_timeline(
                id,
                title,
                duration_secs,
                drop_secs,
                saved,
            );
            (r, title.to_owned())
        }
    };
    if res.is_some() {
        ui_state.show_toast(format!("Applied transition: {title}"), now);
        true
    } else {
        ui_state.show_toast("Add video clips to apply transition", now);
        false
    }
}

/// Persistent ephemeral UI state for CapCut `10.2.0.4372` Panel 1 `Transitions` tab.
#[derive(Clone, Default)]
pub(super) struct TransitionsUiState {
    pub search_query: String,
    pub fav_commercial_only: bool,
    pub fav_filter_open: bool,
    pub fav_scroll_y: f32,
    pub cat_commercial_only: bool,
    pub cat_filter_open: bool,
    pub cat_scroll_y: f32,
    pub last_selected_cat: Option<TransitionTreeChild>,
    pub selected_preview_id: Option<String>,
    /// Allows unit tests to opt into the live CapCut `10.2.0.4372` `rp.db` + WIC transition catalog;
    /// deterministic slot-index UI tests leave this `false`.
    #[allow(dead_code)]
    pub enable_live_capcut_in_test: bool,
}

/// Temp storage ID for `TransitionsUiState` (used by editor & deterministic UI tests).
pub(super) fn transitions_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_transitions_ui_state")
}

/// Renders CapCut `10.2.0.4372` Panel 1 `Transitions` left navigation tree (`Favorites`, `Transitions`).
pub(super) fn show_transitions_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let mut tree_row_count: usize = 0;
    for &g in TransitionTreeGroup::ALL {
        tree_row_count += 1;
        if state.is_transition_group_expanded(g) {
            tree_row_count += g.children().len();
        }
    }
    let (tree_content_h, tree_max_scroll) = update_left_tree_scroll(
        ui,
        tree_rect,
        tree_row_count,
        &mut ui_state.transition_tree_scroll_y,
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + TransitionPanelMetrics::TREE_TOP_PADDING
            - ui_state.transition_tree_scroll_y)
            .round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for &group in TransitionTreeGroup::ALL {
            let expanded = state.is_transition_group_expanded(group);
            let group_rect = Rect::from_min_size(
                Pos2::new(row_x, y),
                Vec2::new(row_w, TransitionPanelMetrics::TREE_ROW_HEIGHT),
            );
            let hit = group_rect.intersect(tree_rect);
            let resp = if hit.is_positive() {
                ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_tr_grp", group as usize)),
                    Sense::click(),
                )
            } else {
                ui.interact(
                    Rect::NOTHING,
                    egui::Id::NULL.with(("ed_tr_grp", group as usize)),
                    Sense::hover(),
                )
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.click_transition_group(group);
            }
            let group_bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter()
                .rect_filled(group_rect, CornerRadius::same(4), group_bg);
            let is_group_active = state.is_transition_group_active(group);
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
                TransitionPanelMetrics::TREE_FONT_SIZE,
                weight,
                text_fg,
                group_bg,
                max_lbl_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                &disp_lbl,
                TransitionPanelMetrics::TREE_FONT_SIZE,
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

            y += TransitionPanelMetrics::TREE_ROW_PITCH;

            if expanded {
                for &child in group.children() {
                    let child_rect = Rect::from_min_size(
                        Pos2::new(row_x, y),
                        Vec2::new(row_w, TransitionPanelMetrics::TREE_ROW_HEIGHT),
                    );
                    let chit = child_rect.intersect(tree_rect);
                    let cresp = if chit.is_positive() {
                        ui.interact(
                            chit,
                            egui::Id::NULL.with(("ed_tr_child", child as usize)),
                            Sense::click(),
                        )
                    } else {
                        ui.interact(
                            Rect::NOTHING,
                            egui::Id::NULL.with(("ed_tr_child", child as usize)),
                            Sense::hover(),
                        )
                    };
                    let selected = state.selected_transition_nav
                        == TransitionTreeSelection::Category(child);
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        state.select_transition_child(child);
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
                        rgb(EditorPalette::TEXT_SECONDARY)
                    };
                    let cweight = if selected {
                        CtWeight::Medium
                    } else {
                        CtWeight::Regular
                    };
                    let has_accent = child.category_accent_rgb().is_some();
                    let right_pad = if has_accent { 20.0 } else { 10.0 };
                    let cmax_w = (child_rect.width() - 8.0 - right_pad).max(24.0);
                    let cdisp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        child.label(),
                        TransitionPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                        cmax_w,
                    );
                    let txt_w = cleartype_text.measure_width(
                        ui,
                        &cdisp,
                        TransitionPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                        &cdisp,
                        TransitionPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    if let Some([r, g, b]) = child.category_accent_rgb() {
                        let badge_x = (child_rect.min.x + 8.0 + txt_w + 6.0)
                            .min(child_rect.max.x - 12.0);
                        let cy = child_rect.center().y.round();
                        if child == TransitionTreeChild::New {
                            let nr = Rect::from_center_size(
                                Pos2::new(badge_x + 4.0, cy),
                                Vec2::new(16.0, 9.0),
                            );
                            ui.painter().rect_filled(
                                nr,
                                CornerRadius::same(2),
                                Color32::from_rgb(r, g, b),
                            );
                            ui.painter().text(
                                nr.center(),
                                Align2::CENTER_CENTER,
                                "NEW",
                                FontId::new(6.0, FontFamily::Proportional),
                                Color32::from_rgb(0x0B, 0x18, 0x1A),
                            );
                        } else if child == TransitionTreeChild::NewYear {
                            paint_fireworks_badge(ui.painter(), Pos2::new(badge_x + 1.0, cy));
                        } else {
                            ui.painter().circle_filled(
                                Pos2::new(badge_x, cy),
                                3.2,
                                Color32::from_rgb(r, g, b),
                            );
                        }
                    }
                    y += TransitionPanelMetrics::TREE_ROW_PITCH;
                }
            }
        }

        if tree_max_scroll > 0.5 && ui_state.transition_tree_scroll_y + 1.0 < tree_max_scroll {
            let fade_top = (tree_rect.max.y - TransitionPanelMetrics::TREE_SCROLL_FADE_HEIGHT)
                .max(tree_rect.min.y);
            paint_vertical_scroll_fade(
                ui.painter(),
                tree_rect.min.x,
                tree_rect.max.x,
                fade_top,
                tree_rect.max.y,
                6,
                245.0,
                panel_bg,
            );
        }
        paint_left_tree_scrollbar(
            ui,
            tree_rect,
            tree_content_h,
            tree_max_scroll,
            ui_state.transition_tree_scroll_y,
        );
    });
}

#[derive(Clone, Copy)]
enum TransitionGridEntry<'a> {
    Live(&'a CapCutTransitionEntry),
    Builtin(&'static TransitionItemSpec),
}

impl<'a> TransitionGridEntry<'a> {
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

    fn to_drag_payload(self) -> TransitionDragPayload {
        match self {
            Self::Live(e) => TransitionDragPayload::LiveCapCut {
                effect_id: e.effect_id.clone(),
                title: e.title.clone(),
                duration_secs: e.default_duration_secs,
            },
            Self::Builtin(s) => TransitionDragPayload::Builtin {
                id: s.id,
                title: s.title,
                duration_secs: s.default_duration_secs,
            },
        }
    }
}

fn next_transition_category(child: TransitionTreeChild) -> Option<TransitionTreeChild> {
    let list = TransitionTreeGroup::Transitions.children();
    let idx = list.iter().position(|&c| c == child)?;
    list.get(idx + 1).copied()
}

/// Top-level content dispatcher for CapCut `10.2.0.4372` Panel 1 `Transitions` tab.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_transitions_panel_content(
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
    let id = transitions_ui_state_id();
    let mut tr_ui = ui
        .ctx()
        .data(|d| d.get_temp::<TransitionsUiState>(id))
        .unwrap_or_default();

    let selection = state.selected_transition_nav;
    let catalog_src = resolve_transitions_catalog_source(ui.ctx(), &tr_ui);
    let body = content_rect.shrink2(Vec2::new(14.0, 12.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        ui.set_clip_rect(content_rect);
        match selection {
            TransitionTreeSelection::Favorites => {
                show_transitions_favorites_view(
                    ui,
                    body,
                    catalog_src,
                    state,
                    ui_state,
                    &mut tr_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                );
            }
            TransitionTreeSelection::Category(child) => {
                if tr_ui.last_selected_cat != Some(child) {
                    tr_ui.cat_scroll_y = 0.0;
                    tr_ui.last_selected_cat = Some(child);
                }
                if let Some(next_cat) = show_transitions_category_browser(
                    ui,
                    body,
                    content_rect.max.y - 8.0,
                    child,
                    catalog_src,
                    state,
                    ui_state,
                    &mut tr_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                ) {
                    state.select_transition_child(next_cat);
                    tr_ui.cat_scroll_y = 0.0;
                    tr_ui.last_selected_cat = Some(next_cat);
                }
            }
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, tr_ui));
}

#[derive(Clone, Copy)]
enum TransitionsCatalogSource {
    Loading,
    Live(&'static CapCutTransitionsCatalog),
    Builtin,
}

fn resolve_transitions_catalog_source(
    ctx: &egui::Context,
    tr_ui: &TransitionsUiState,
) -> TransitionsCatalogSource {
    if cfg!(test) {
        if tr_ui.enable_live_capcut_in_test {
            let live = capcut_transitions_catalog();
            if !live.is_empty() {
                return TransitionsCatalogSource::Live(live);
            }
        }
        return TransitionsCatalogSource::Builtin;
    }
    match try_capcut_transitions_catalog(ctx) {
        None => TransitionsCatalogSource::Loading,
        Some(live) if !live.is_empty() => TransitionsCatalogSource::Live(live),
        Some(_) => TransitionsCatalogSource::Builtin,
    }
}

#[allow(clippy::too_many_arguments)]
fn show_transitions_category_browser(
    ui: &mut egui::Ui,
    body: Rect,
    bottom_y: f32,
    child: TransitionTreeChild,
    catalog_src: TransitionsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    tr_ui: &mut TransitionsUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) -> Option<TransitionTreeChild> {
    let search_r = Rect::from_min_size(
        body.min,
        Vec2::new(body.width(), TransitionPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut tr_ui.search_query,
        TransitionPanelMetrics::SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        "ed_tr_cat_search",
    );

    let q = tr_ui.search_query.trim().to_owned();
    let searching = !q.is_empty();
    let mut entries: Vec<TransitionGridEntry<'_>> = Vec::new();
    match catalog_src {
        TransitionsCatalogSource::Loading => {}
        TransitionsCatalogSource::Live(live) => {
            if searching {
                for e in live.search(&q, tr_ui.cat_commercial_only) {
                    entries.push(TransitionGridEntry::Live(e));
                }
                if entries.is_empty() {
                    for s in filter_transitions_catalog(None, &q, tr_ui.cat_commercial_only) {
                        entries.push(TransitionGridEntry::Builtin(s));
                    }
                }
            } else {
                let live_cat_all = live.items_for_category(child, false);
                if !live_cat_all.is_empty() {
                    for e in live.items_for_category(child, tr_ui.cat_commercial_only) {
                        entries.push(TransitionGridEntry::Live(e));
                    }
                } else {
                    for s in filter_transitions_catalog(Some(child), "", tr_ui.cat_commercial_only) {
                        entries.push(TransitionGridEntry::Builtin(s));
                    }
                }
            }
        }
        TransitionsCatalogSource::Builtin => {
            let category_filter = if searching { None } else { Some(child) };
            for s in filter_transitions_catalog(category_filter, &q, tr_ui.cat_commercial_only) {
                entries.push(TransitionGridEntry::Builtin(s));
            }
        }
    }

    let header_top = (search_r.max.y + 8.0).round();
    let heading_y = header_top + 12.0;
    let heading_txt = if !searching {
        child.label().to_owned()
    } else if matches!(catalog_src, TransitionsCatalogSource::Loading) {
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

    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        body.max.x,
        header_top,
        tr_ui.cat_commercial_only,
        &mut tr_ui.cat_filter_open,
        "ed_tr_cat_flt_btn",
    );
    if tr_ui.cat_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut tr_ui.cat_commercial_only,
            &mut tr_ui.cat_filter_open,
            cleartype_text,
            "ed_tr_cat_flt_pop",
        );
    }

    let grid_r = Rect::from_min_max(
        Pos2::new(body.min.x, header_top + 30.0),
        Pos2::new(body.max.x, bottom_y),
    );
    if !grid_r.is_positive() {
        return None;
    }

    if matches!(catalog_src, TransitionsCatalogSource::Loading) {
        let gap = TransitionPanelMetrics::CARD_GAP;
        let card_w = (((grid_r.width() - gap * 2.0) / 3.0).floor()).clamp(
            TransitionPanelMetrics::CARD_MIN_SIZE,
            TransitionPanelMetrics::CARD_MAX_SIZE,
        );
        paint_catalog_loading_skeleton_grid(ui, grid_r, card_w, card_w, gap, 6.0, true);
        return None;
    }

    if entries.is_empty() {
        if paint_empty_search_reset_cta_with_caption(
            ui,
            grid_r,
            Some(TransitionPanelMetrics::EMPTY_NO_RESULTS),
            "Clear search & filters",
            egui::Id::NULL.with(("ed_tr_cat_empty_reset", child as usize)),
            cleartype_text,
            panel_bg,
        ) {
            tr_ui.search_query.clear();
            tr_ui.cat_commercial_only = false;
            tr_ui.cat_scroll_y = 0.0;
        }
        None
    } else {
        let footer_cfg = (!searching).then_some(next_transition_category(child));
        let (clicked_id, next_cat) = paint_transition_entry_grid(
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
            &mut tr_ui.cat_scroll_y,
            tr_ui.selected_preview_id.as_deref(),
            footer_cfg,
            "ed_tr_cat_grid",
        );
        if let Some(id) = clicked_id {
            tr_ui.selected_preview_id = Some(id);
        }
        next_cat
    }
}

#[allow(clippy::too_many_arguments)]
fn show_transitions_favorites_view(
    ui: &mut egui::Ui,
    body: Rect,
    catalog_src: TransitionsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    tr_ui: &mut TransitionsUiState,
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
        tr_ui.fav_commercial_only,
        &mut tr_ui.fav_filter_open,
        "ed_tr_fav_flt_btn",
    );
    if tr_ui.fav_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut tr_ui.fav_commercial_only,
            &mut tr_ui.fav_filter_open,
            cleartype_text,
            "ed_tr_fav_flt_pop",
        );
    }

    let mut fav_entries: Vec<TransitionGridEntry<'_>> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    if let TransitionsCatalogSource::Live(live) = catalog_src {
        for e in &live.all {
            if state.is_transition_favorite(&e.effect_id)
                && (!tr_ui.fav_commercial_only || e.commercial_free)
                && seen.insert(e.effect_id.as_str())
            {
                fav_entries.push(TransitionGridEntry::Live(e));
            }
        }
    }
    for spec in TRANSITION_CATALOG {
        if state.is_transition_favorite(spec.id)
            && (!tr_ui.fav_commercial_only || spec.commercial_free)
            && seen.insert(spec.id)
        {
            fav_entries.push(TransitionGridEntry::Builtin(spec));
        }
    }

    if matches!(catalog_src, TransitionsCatalogSource::Loading)
        && !state.favorite_transition_ids.is_empty()
        && fav_entries.is_empty()
    {
        let list_r = Rect::from_min_max(Pos2::new(body.min.x, body.min.y + 30.0), body.max);
        if list_r.is_positive() {
            let gap = TransitionPanelMetrics::CARD_GAP;
            let card_w = (((list_r.width() - gap * 2.0) / 3.0).floor()).clamp(
                TransitionPanelMetrics::CARD_MIN_SIZE,
                TransitionPanelMetrics::CARD_MAX_SIZE,
            );
            paint_catalog_loading_skeleton_grid(ui, list_r, card_w, card_w, gap, 6.0, true);
        }
        return;
    }

    if fav_entries.is_empty() {
        if paint_favorites_empty_with_cta(
            ui,
            body,
            cleartype_text,
            panel_bg,
            "View transitions",
            "ed_tr_fav_cta",
        ) {
            state.select_transition_child(TransitionTreeChild::Trending);
        }
    } else {
        let list_r = Rect::from_min_max(Pos2::new(body.min.x, body.min.y + 30.0), body.max);
        if list_r.is_positive() {
            let (clicked_id, _) = paint_transition_entry_grid(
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
                &mut tr_ui.fav_scroll_y,
                tr_ui.selected_preview_id.as_deref(),
                None,
                "ed_tr_fav_grid",
            );
            if let Some(id) = clicked_id {
                tr_ui.selected_preview_id = Some(id);
            }
        }
    }
}

/// Shared 3-column CapCut `10.2.0.4372` `Transitions` thumbnail grid supporting real WIC-decoded
/// WebP/aWebP thumbnails, built-in fallback cards, `Pro` soft-periwinkle diamond badge, bottom-right
/// `☆/★` favorite star beside cyan `[+]` / `[⬇]`, drag-to-timeline, and `Next:` category footer.
#[allow(clippy::too_many_arguments)]
fn paint_transition_entry_grid(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[TransitionGridEntry<'_>],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_id: Option<&str>,
    next_category_footer: Option<Option<TransitionTreeChild>>,
    id_salt: &'static str,
) -> (Option<String>, Option<TransitionTreeChild>) {
    let gap = TransitionPanelMetrics::CARD_GAP;
    let title_h = TransitionPanelMetrics::CARD_TITLE_HEIGHT;
    let cols = 3usize;
    let card_w = (((body_r.width() - gap * ((cols - 1) as f32)) / (cols as f32)).floor()).clamp(
        TransitionPanelMetrics::CARD_MIN_SIZE,
        TransitionPanelMetrics::CARD_MAX_SIZE,
    );
    let row_pitch = card_w + title_h + 6.0;
    let rows = items.len().div_ceil(cols);
    let footer_h = if next_category_footer.is_some() { 32.0 } else { 0.0 };
    let total_h = (rows as f32) * row_pitch + footer_h + 4.0;
    let max_scroll = (total_h - body_r.height()).max(0.0);
    update_grid_scroll(ui, body_r, total_h, scroll_y);

    let mut preview_clicked: Option<String> = None;
    let mut toggle_fav_id: Option<String> = None;
    let mut apply_payload: Option<TransitionDragPayload> = None;
    let mut advance_category: Option<TransitionTreeChild> = None;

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
                Vec2::splat(card_w),
            );
            if thumb_r.max.y < body_r.min.y - row_pitch || thumb_r.min.y > body_r.max.y + row_pitch
            {
                continue;
            }
            let title_r = Rect::from_min_size(
                Pos2::new(
                    thumb_r.min.x,
                    thumb_r.max.y + TransitionPanelMetrics::CARD_TITLE_TOP_GAP,
                ),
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
            let tid = entry.id();
            let is_selected = selected_id == Some(tid);

            match entry {
                TransitionGridEntry::Live(live_t) => {
                    let tex = with_transition_texture_cache(ui.ctx(), |cache| {
                        cache.get_or_request_thumb(ui.ctx(), &live_t.effect_id, &live_t.thumb_path)
                    });
                    if let Some(tex) = tex {
                        ui.painter().image(tex.id(), thumb_r, uv, Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(
                            thumb_r,
                            CornerRadius::same(TransitionPanelMetrics::CARD_CORNER_RADIUS),
                            Color32::from_rgb(0x2D, 0x2D, 0x31),
                        );
                    }
                    // Subtle `OnlineEffectItemView.qml:202` `Alpha8W_White_008` outer contour.
                    if !hovered && !is_selected {
                        ui.painter().rect_stroke(
                            thumb_r,
                            CornerRadius::same(TransitionPanelMetrics::CARD_CORNER_RADIUS),
                            Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                            StrokeKind::Inside,
                        );
                    }
                }
                TransitionGridEntry::Builtin(spec) => {
                    paint_transition_thumbnail(ui.painter(), thumb_r, spec);
                }
            }

            if hovered || is_selected {
                ui.painter().rect_stroke(
                    thumb_r,
                    CornerRadius::same(TransitionPanelMetrics::CARD_CORNER_RADIUS),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }

            let is_fav = state.is_transition_favorite(tid);
            let downloaded = state.is_transition_downloaded(tid);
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
                TransitionPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
                card_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(title_r.min.x, title_r.center().y.round()),
                &title_disp,
                TransitionPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
            );

            if card_resp.dragged()
                && ui_state.dragging_transition_item.is_none()
                && card_resp.drag_delta().length() > 4.0
            {
                ui_state.dragging_transition_item = Some(entry.to_drag_payload());
                preview_clicked = Some(tid.to_owned());
            } else if star_resp.clicked() {
                toggle_fav_id = Some(tid.to_owned());
            } else if act_resp.clicked() || card_resp.double_clicked() {
                apply_payload = Some(entry.to_drag_payload());
                preview_clicked = Some(tid.to_owned());
            } else if card_resp.clicked() {
                state.mark_transition_downloaded(tid);
                preview_clicked = Some(tid.to_owned());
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
                        TransitionPanelMetrics::NO_MORE_RESULTS,
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x6E, 0x6E, 0x76),
                        panel_bg,
                    );
                }
            }
        }

        if max_scroll > 0.5 && *scroll_y + 1.0 < max_scroll {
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

    if let Some(fav_id) = toggle_fav_id {
        state.toggle_favorite_transition(&fav_id);
    } else if let Some(payload) = apply_payload {
        let playhead = state.timeline_playhead_secs;
        drop_transition_payload_on_timeline(payload, playhead, state, ui_state, now);
    }

    (preview_clicked, advance_category)
}

/// Paints stylized procedural thumbnail artwork matching CapCut `TransitionShaderKind` when local
/// CapCut Desktop transition cache thumbnails are unavailable.
fn paint_transition_thumbnail(painter: &egui::Painter, rect: Rect, spec: &TransitionItemSpec) {
    let [br, bg_c, bb] = spec.bg_rgb;
    let [ar, ag, ab] = spec.accent_rgb;
    let base = Color32::from_rgb(br, bg_c, bb);
    let accent = Color32::from_rgb(ar, ag, ab);
    painter.rect_filled(
        rect,
        CornerRadius::same(TransitionPanelMetrics::CARD_CORNER_RADIUS),
        base,
    );

    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let r = w * 0.24;

    match spec.shader {
        TransitionShaderKind::CardSpin
        | TransitionShaderKind::PolaroidTilt
        | TransitionShaderKind::ZipFlip => {
            let inner = rect.shrink2(Vec2::new(w * 0.16, h * 0.14));
            painter.rect_filled(inner, CornerRadius::same(4), accent);
            painter.rect_stroke(
                inner.translate(Vec2::new(3.0, -3.0)),
                CornerRadius::same(4),
                Stroke::new(1.2, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
        TransitionShaderKind::InterlaceFade | TransitionShaderKind::CrossMix => {
            for row in [-0.25, -0.05, 0.15] {
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(c.x, c.y + h * row),
                        Vec2::new(w * 0.78, 5.0),
                    ),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(ar, ag, ab, 170),
                );
            }
        }
        TransitionShaderKind::PullIn | TransitionShaderKind::CameraZoom => {
            painter.circle_stroke(c, r * 1.15, Stroke::new(1.5, accent));
            painter.circle_stroke(c, r * 0.72, Stroke::new(1.3, Color32::WHITE));
            painter.circle_filled(c, r * 0.30, accent);
        }
        TransitionShaderKind::SplitSlide
        | TransitionShaderKind::GrayoutSwipe
        | TransitionShaderKind::SlashWipe => {
            painter.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(c.x, rect.max.y)),
                CornerRadius {
                    nw: TransitionPanelMetrics::CARD_CORNER_RADIUS,
                    sw: TransitionPanelMetrics::CARD_CORNER_RADIUS,
                    ne: 0,
                    se: 0,
                },
                Color32::from_rgba_unmultiplied(ar, ag, ab, 170),
            );
            painter.line_segment(
                [Pos2::new(c.x, rect.min.y + 4.0), Pos2::new(c.x, rect.max.y - 4.0)],
                Stroke::new(1.6, Color32::WHITE),
            );
        }
        TransitionShaderKind::LightFlash | TransitionShaderKind::ShadowOut => {
            painter.circle_filled(
                c,
                r * 1.25,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 110),
            );
            painter.circle_filled(c, r * 0.55, accent);
        }
        TransitionShaderKind::Tunnel3d | TransitionShaderKind::SwirlWarp => {
            for k in 1..=3 {
                let rad = r * (0.45 * k as f32);
                painter.circle_stroke(c, rad, Stroke::new(1.3, accent));
            }
        }
        TransitionShaderKind::BlurMorph => {
            painter.circle_filled(
                c,
                r * 1.15,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 85),
            );
            painter.circle_filled(
                Pos2::new(c.x + 5.0, c.y - 3.0),
                r * 0.75,
                Color32::from_rgba_unmultiplied(255, 255, 255, 95),
            );
        }
        TransitionShaderKind::GlitchWeave => {
            for (dy, dx, col) in [
                (-0.20, -4.0, Color32::from_rgb(0, 224, 240)),
                (0.0, 5.0, Color32::from_rgb(246, 78, 138)),
                (0.20, -2.0, accent),
            ] {
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(c.x + dx, c.y + h * dy),
                        Vec2::new(w * 0.65, 5.0),
                    ),
                    CornerRadius::same(2),
                    col,
                );
            }
        }
        TransitionShaderKind::RadialMask => {
            painter.circle_filled(c, r * 1.05, Color32::from_rgb(28, 30, 38));
            painter.circle_filled(c, r * 0.78, accent);
        }
    }

    // Bottom vignette for action controls.
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(rect.min.x, rect.max.y - 24.0), rect.max),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: TransitionPanelMetrics::CARD_CORNER_RADIUS,
            se: TransitionPanelMetrics::CARD_CORNER_RADIUS,
        },
        Color32::from_rgba_unmultiplied(10, 10, 14, 72),
    );
}

/// Paints the CapCut 10.0 Timeline cut-boundary transition badge (`14x14` dark rounded box
/// with cyan border + inward bow-tie triangles) at the left edge of a clip segment.
pub(super) fn paint_timeline_transition_bowtie(painter: &egui::Painter, center: Pos2) {
    let badge = Rect::from_center_size(center, Vec2::splat(14.0));
    painter.rect_filled(badge, CornerRadius::same(3), Color32::from_rgb(0x1C, 0x20, 0x24));
    painter.rect_stroke(
        badge,
        CornerRadius::same(3),
        Stroke::new(1.1, rgb(EditorPalette::BRAND_CYAN)),
        StrokeKind::Inside,
    );
    let left_tri = vec![
        Pos2::new(center.x - 4.0, center.y - 3.5),
        Pos2::new(center.x - 4.0, center.y + 3.5),
        Pos2::new(center.x - 0.5, center.y),
    ];
    let right_tri = vec![
        Pos2::new(center.x + 4.0, center.y - 3.5),
        Pos2::new(center.x + 4.0, center.y + 3.5),
        Pos2::new(center.x + 0.5, center.y),
    ];
    painter.add(egui::Shape::convex_polygon(
        left_tri,
        Color32::WHITE,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        right_tri,
        Color32::WHITE,
        Stroke::NONE,
    ));
}

/// Renders animated CapCut `10.2.0.4372` cut transition overlays and status badge in the Player
/// viewport whenever `playhead_secs` falls inside a clip's active `in_transition` window.
pub(super) fn paint_player_active_transition_overlay(
    ui: &egui::Ui,
    canvas_painter: &egui::Painter,
    base_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !base_rect.is_positive() {
        return;
    }
    let mut active: Option<(String, TransitionShaderKind, [u8; 3], f32)> = None;
    for (clip, _asset) in state.active_visible_video_clips_at(playhead_secs) {
        if let Some((tr, progress)) = clip.transition_progress_at(playhead_secs) {
            let (shader, accent) = if let Some(spec) = find_transition_preset(&tr.preset_id) {
                (spec.shader, spec.accent_rgb)
            } else {
                infer_transition_visual_for_title(&tr.title)
            };
            active = Some((tr.title.clone(), shader, accent, progress));
        }
    }
    let Some((title, shader, [ar, ag, ab], progress)) = active else {
        return;
    };

    let ease = 1.0 - (progress * 2.0 - 1.0).abs(); // peaks at mid-cut t = 0.5
    let alpha = (ease * 130.0).round() as u8;
    let w = base_rect.width();
    let h = base_rect.height();

    match shader {
        TransitionShaderKind::LightFlash | TransitionShaderKind::ShadowOut => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(ar, ag, ab, alpha),
            );
        }
        TransitionShaderKind::SplitSlide
        | TransitionShaderKind::GrayoutSwipe
        | TransitionShaderKind::SlashWipe => {
            let wipe_x = base_rect.min.x + w * progress;
            let bar_r = Rect::from_min_max(
                Pos2::new((wipe_x - 14.0).max(base_rect.min.x), base_rect.min.y),
                Pos2::new((wipe_x + 14.0).min(base_rect.max.x), base_rect.max.y),
            );
            canvas_painter.rect_filled(
                bar_r,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(ar, ag, ab, alpha.max(60)),
            );
            canvas_painter.line_segment(
                [Pos2::new(wipe_x, base_rect.min.y), Pos2::new(wipe_x, base_rect.max.y)],
                Stroke::new(2.0, Color32::WHITE),
            );
        }
        TransitionShaderKind::GlitchWeave => {
            for k in 0..4 {
                let fy = base_rect.min.y + h * (0.18 + k as f32 * 0.20);
                let col = if k % 2 == 0 {
                    Color32::from_rgba_unmultiplied(0, 224, 240, alpha.max(64))
                } else {
                    Color32::from_rgba_unmultiplied(246, 78, 138, alpha.max(64))
                };
                canvas_painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(base_rect.min.x, fy),
                        Vec2::new(w, 8.0 * ease + 2.0),
                    ),
                    CornerRadius::ZERO,
                    col,
                );
            }
        }
        TransitionShaderKind::RadialMask => {
            let rad = (w.min(h) * 0.48) * (1.0 - progress).max(0.08);
            canvas_painter.circle_stroke(
                base_rect.center(),
                rad,
                Stroke::new(3.0, Color32::from_rgba_unmultiplied(ar, ag, ab, 190)),
            );
        }
        _ => {
            canvas_painter.rect_filled(
                base_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(ar, ag, ab, (alpha / 2).max(20)),
            );
            canvas_painter.rect_stroke(
                base_rect.shrink(3.0 * ease + 1.0),
                CornerRadius::same(2),
                Stroke::new(1.8, Color32::from_rgba_unmultiplied(ar, ag, ab, 165)),
                StrokeKind::Inside,
            );
        }
    }

    let badge = format!("TR: {} {}%", title, (progress * 100.0).round() as i32);
    let pill_bg = Color32::from_rgba_unmultiplied(16, 20, 26, 215);
    let fg = rgb(EditorPalette::BRAND_CYAN);
    let tw = cleartype_text.measure_width(ui, &badge, 10.0, CtWeight::Medium, fg, pill_bg);
    let badge_r = Rect::from_min_size(
        Pos2::new(
            base_rect.min.x + 8.0,
            (base_rect.max.y - 26.0).max(base_rect.min.y + 8.0),
        ),
        Vec2::new((tw + 14.0).min(base_rect.width() - 16.0).max(40.0), 18.0),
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
