//! CapCut `10.2.0.4372` Panel 1 `Effects` tab (`MediaMainTab::Effects`, `EffectInspector.qml`,
//! `OnlineEffectItemView.qml`, `SingleCategoryPanel.qml`, `FourthCategoryTabPanel.qml`):
//! Left navigation tree (`Favorites`, `Video effects` [28 categories], `Body effects` [17 categories]),
//! runtime local CapCut `10.2.0.4372` WebP/aWebP effect library with graceful built-in fallback,
//! drag-to-timeline support, live Player FX overlays, and right-hand Inspector active-FX strip.

use capcut_core::editor::{
    EditorPalette, EffectPanelMetrics, EffectsCategoryAccent, EffectsTreeChild, EffectsTreeGroup,
    EffectsTreeSelection,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, EffectItemSpec, EffectVisualMotif, EffectsCatalogKind,
    all_effect_presets, filter_effects_catalog, infer_effect_visual_spec_for_title,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::effect_catalog_win::{
    CapCutEffectEntry, CapCutEffectsCatalog, capcut_effects_catalog, try_capcut_effects_catalog,
    with_effect_texture_cache,
};
use super::effect_thumbs::paint_effect_raster_thumbnail;

use super::media_import;
use super::text_yours_ui::{
    fit_label_ellipsis, fit_label_middle_ellipsis, paint_catalog_card_overlay_controls_styled,
    paint_commercial_filter_button_with_flag, paint_commercial_filter_popup,
    paint_empty_search_reset_cta_with_caption, paint_favorites_empty_with_cta, paint_fireworks_badge,
    paint_inspector_active_strip_frame, paint_inspector_close_x_button, paint_panel_search_box,
    paint_sparkle_icon, paint_vertical_scroll_fade, update_grid_scroll, CatalogProBadgeStyle,
};
use super::{paint_small_chevron, EditorIconTextures, EditorUiState};

/// Drag-to-timeline payload initiated from `Effects` (`Video effects`, `Body effects`, `Favorites`)
/// (`OnlineEffectItemView.qml` `Drag.supportedActions: Qt.CopyAction`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum EffectDragPayload {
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

impl EffectDragPayload {
    #[must_use]
    pub(super) fn label(&self) -> &str {
        match self {
            Self::LiveCapCut { title, .. } => title.as_str(),
            Self::Builtin { title, .. } => title,
        }
    }
}

/// Commits a dragged `Effects` card onto the Timeline at `drop_secs` (attaching to the selected or
/// overlapping clip, or spawning a standalone FX overlay clip at `drop_secs` with full Undo/Redo).
pub(super) fn drop_effect_payload_on_timeline(
    payload: EffectDragPayload,
    drop_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> bool {
    let saved = media_import::local_time_hms();
    let (res, title) = match payload {
        EffectDragPayload::LiveCapCut {
            effect_id,
            title,
            duration_secs,
        } => {
            let r = state.apply_named_effect_to_timeline(
                &effect_id,
                &title,
                duration_secs,
                None,
                drop_secs,
                saved,
            );
            (r, title)
        }
        EffectDragPayload::Builtin {
            id,
            title,
            duration_secs,
        } => {
            let r = state.apply_named_effect_to_timeline(
                id,
                title,
                duration_secs,
                None,
                drop_secs,
                saved,
            );
            (r, title.to_owned())
        }
    };
    if let Some((_clip_id, spawned_overlay)) = res {
        let msg = if spawned_overlay {
            format!("Added FX: {title}")
        } else {
            format!("Applied effect: {title}")
        };
        ui_state.show_toast(msg, now);
        true
    } else {
        false
    }
}

/// Persistent ephemeral UI state for CapCut `10.2.0.4372` Panel 1 `Effects` tab.
#[derive(Clone, Default)]
pub(super) struct EffectsUiState {
    pub search_query: String,
    pub fav_search: String,
    pub fav_kind_tab: usize,
    pub fav_scroll_y: f32,
    pub fav_commercial_only: bool,
    pub fav_filter_open: bool,
    pub video_commercial_only: bool,
    pub video_filter_open: bool,
    pub video_scroll_y: f32,
    pub last_video_child: Option<EffectsTreeChild>,
    pub body_commercial_only: bool,
    pub body_filter_open: bool,
    pub body_scroll_y: f32,
    pub last_body_child: Option<EffectsTreeChild>,
    pub selected_preview_id: Option<String>,
    pub last_synced_clip_id: Option<u64>,
    pub last_synced_fx_title: Option<String>,
    /// Allows unit tests to explicitly enable live local CapCut `10.2.0.4372` cache rendering
    /// while keeping legacy slot-coordinate E2E tests 100% deterministic across machines.
    pub enable_live_capcut_in_test: bool,
}

#[derive(Clone, Copy)]
enum EffectsCatalogSource {
    Loading,
    Live(&'static CapCutEffectsCatalog),
    Builtin,
}

fn resolve_effects_catalog_source(
    ctx: &egui::Context,
    fx_ui: &EffectsUiState,
) -> EffectsCatalogSource {
    if cfg!(test) {
        if fx_ui.enable_live_capcut_in_test {
            let live = capcut_effects_catalog();
            if !live.is_empty() {
                return EffectsCatalogSource::Live(live);
            }
        }
        return EffectsCatalogSource::Builtin;
    }
    match try_capcut_effects_catalog(ctx) {
        None => EffectsCatalogSource::Loading,
        Some(live) if !live.is_empty() => EffectsCatalogSource::Live(live),
        Some(_) => EffectsCatalogSource::Builtin,
    }
}

/// Temp storage ID for `EffectsUiState` (used by editor & deterministic UI tests).
pub(super) fn effects_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_effects_ui_state")
}

/// Renders CapCut 10.0 Panel 1 `Effects` left navigation tree (`Favorites`, `Video effects`, `Body effects`).
pub(super) fn show_effects_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let mut tree_row_count: usize = 0;
    for &g in EffectsTreeGroup::ALL {
        tree_row_count += 1;
        if state.is_effects_group_expanded(g) {
            tree_row_count += g.children().len();
        }
    }
    let tree_content_h = EffectPanelMetrics::TREE_TOP_PADDING
        + (tree_row_count as f32) * EffectPanelMetrics::TREE_ROW_PITCH
        + 8.0;
    let tree_max_scroll = (tree_content_h - tree_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            ui_state.effects_tree_scroll_y =
                (ui_state.effects_tree_scroll_y - dy).clamp(0.0, tree_max_scroll);
        }
    } else {
        ui_state.effects_tree_scroll_y = ui_state.effects_tree_scroll_y.clamp(0.0, tree_max_scroll);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);
        let sticky_body_y = (tree_rect.max.y - EffectPanelMetrics::TREE_ROW_HEIGHT - 8.0).round();
        let pin_body_group = tree_max_scroll > 0.0
            && !state.is_effects_group_expanded(EffectsTreeGroup::BodyEffects);
        let list_clip_rect = if pin_body_group {
            Rect::from_min_max(tree_rect.min, Pos2::new(tree_rect.max.x, sticky_body_y - 2.0))
        } else {
            tree_rect
        };
        let mut y = (tree_rect.min.y + EffectPanelMetrics::TREE_TOP_PADDING
            - ui_state.effects_tree_scroll_y)
            .round();

        for &group in EffectsTreeGroup::ALL {
            let is_sticky_body = pin_body_group && group == EffectsTreeGroup::BodyEffects;
            let row_y = if is_sticky_body { sticky_body_y } else { y };
            let active_clip = if is_sticky_body { tree_rect } else { list_clip_rect };
            let expanded = state.is_effects_group_expanded(group);
            let group_rect = Rect::from_min_size(
                Pos2::new(row_x, row_y),
                Vec2::new(row_w, EffectPanelMetrics::TREE_ROW_HEIGHT),
            );
            let hit = group_rect.intersect(active_clip);
            let resp = if hit.is_positive() {
                ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_fx_grp", group as usize)),
                    Sense::click(),
                )
            } else {
                ui.interact(
                    Rect::NOTHING,
                    egui::Id::NULL.with(("ed_fx_grp", group as usize)),
                    Sense::hover(),
                )
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.click_effects_group(group);
            }
            if is_sticky_body {
                let fade_top = (sticky_body_y - EffectPanelMetrics::TREE_SCROLL_FADE_HEIGHT)
                    .max(tree_rect.min.y);
                paint_vertical_scroll_fade(
                    ui.painter(),
                    tree_rect.min.x,
                    tree_rect.max.x,
                    fade_top,
                    sticky_body_y,
                    6,
                    245.0,
                    panel_bg,
                );
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        Pos2::new(tree_rect.min.x, sticky_body_y - 2.0),
                        tree_rect.max,
                    ),
                    CornerRadius::ZERO,
                    panel_bg,
                );
            }
            let group_bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter()
                .rect_filled(group_rect, CornerRadius::same(4), group_bg);
            let is_group_active = state.is_effects_group_active(group);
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
                EffectPanelMetrics::TREE_FONT_SIZE,
                weight,
                text_fg,
                group_bg,
                max_lbl_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                &disp_lbl,
                EffectPanelMetrics::TREE_FONT_SIZE,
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

            if !is_sticky_body {
                y += EffectPanelMetrics::TREE_ROW_PITCH;
            }

            if expanded {
                for &child in group.children() {
                    let child_rect = Rect::from_min_size(
                        Pos2::new(row_x, y),
                        Vec2::new(row_w, EffectPanelMetrics::TREE_ROW_HEIGHT),
                    );
                    let chit = child_rect.intersect(list_clip_rect);
                    let cresp = if chit.is_positive() {
                        ui.interact(
                            chit,
                            egui::Id::NULL.with(("ed_fx_child", child as usize)),
                            Sense::click(),
                        )
                    } else {
                        ui.interact(
                            Rect::NOTHING,
                            egui::Id::NULL.with(("ed_fx_child", child as usize)),
                            Sense::hover(),
                        )
                    };
                    let selected =
                        state.selected_effects_nav == EffectsTreeSelection::GroupChild(group, child);
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        state.select_effects_child(group, child);
                    }
                    let cbg = if cresp.hovered() {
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
                    let cy = child_rect.center().y.round();
                    let prefix_w = if matches!(accent, EffectsCategoryAccent::SparklePrefix) {
                        13.0
                    } else {
                        0.0
                    };
                    let suffix_pad = if matches!(
                        accent,
                        EffectsCategoryAccent::FireworksSuffix | EffectsCategoryAccent::ProGemSuffix
                    ) {
                        20.0
                    } else {
                        10.0
                    };
                    let label_x = child_rect.min.x + 8.0 + prefix_w;
                    let cmax_w = (child_rect.width() - 8.0 - prefix_w - suffix_pad).max(24.0);
                    let cdisp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        child.label(),
                        EffectPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                        cmax_w,
                    );
                    let txt_w = cleartype_text.measure_width(
                        ui,
                        &cdisp,
                        EffectPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    if matches!(accent, EffectsCategoryAccent::SparklePrefix) {
                        paint_sparkle_icon(
                            ui.painter(),
                            Pos2::new(child_rect.min.x + 12.5, cy),
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(label_x, cy),
                        &cdisp,
                        EffectPanelMetrics::TREE_FONT_SIZE,
                        cweight,
                        cfg,
                        cbg,
                    );
                    match accent {
                        EffectsCategoryAccent::FireworksSuffix => {
                            let badge_x =
                                (label_x + txt_w + 8.0).min(child_rect.max.x - 12.0);
                            paint_fireworks_badge(ui.painter(), Pos2::new(badge_x, cy));
                        }
                        EffectsCategoryAccent::ProGemSuffix => {
                            let badge_x =
                                (label_x + txt_w + 8.0).min(child_rect.max.x - 12.0);
                            ui.painter().circle_filled(
                                Pos2::new(badge_x, cy),
                                3.4,
                                Color32::from_rgb(168, 116, 244),
                            );
                        }
                        EffectsCategoryAccent::None | EffectsCategoryAccent::SparklePrefix => {}
                    }
                    y += EffectPanelMetrics::TREE_ROW_PITCH;
                }
            }
        }

        if tree_max_scroll > 0.0 {
            let track_top = tree_rect.min.y + EffectPanelMetrics::TREE_TOP_PADDING;
            let track_bot = if pin_body_group {
                sticky_body_y - 6.0
            } else {
                tree_rect.max.y - 8.0
            };
            let track_h = (track_bot - track_top).max(24.0);
            let thumb_h = (track_h * (tree_rect.height() / tree_content_h)).max(36.0);
            let ratio = ui_state.effects_tree_scroll_y / tree_max_scroll;
            let ty = track_top + (track_h - thumb_h) * ratio;
            let sb = Rect::from_min_size(
                Pos2::new(tree_rect.max.x - 6.5, ty.round()),
                Vec2::new(5.0, thumb_h.round()),
            );
            ui.painter()
                .rect_filled(sb, CornerRadius::same(3), Color32::from_rgb(0x6C, 0x6C, 0x72));
        }
    });
}

/// Top-level content dispatcher for CapCut 10.0 Panel 1 `Effects` tab.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_effects_panel_content(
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
    let id = effects_ui_state_id();
    let mut fx_ui = ui
        .ctx()
        .data(|d| d.get_temp::<EffectsUiState>(id))
        .unwrap_or_default();
    let catalog_src = resolve_effects_catalog_source(ui.ctx(), &fx_ui);
    sync_effects_preview_selection_with_selected_clip(state, &mut fx_ui, catalog_src);

    let selection = state.selected_effects_nav;
    let body = Rect::from_min_max(
        Pos2::new(
            content_rect.min.x + 14.0,
            content_rect.min.y + EffectPanelMetrics::PANEL_TOP_PADDING,
        ),
        Pos2::new(content_rect.max.x - 14.0, content_rect.max.y - 12.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        ui.set_clip_rect(content_rect);
        match selection {
            EffectsTreeSelection::Favorites => {
                show_effects_favorites_view(
                    ui,
                    body,
                    catalog_src,
                    state,
                    ui_state,
                    &mut fx_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                );
            }
            EffectsTreeSelection::GroupChild(EffectsTreeGroup::VideoEffects, child) => {
                show_video_effects_browser(
                    ui,
                    body,
                    content_rect.max.y - 8.0,
                    child,
                    catalog_src,
                    state,
                    ui_state,
                    &mut fx_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                );
            }
            EffectsTreeSelection::GroupChild(EffectsTreeGroup::BodyEffects, child) => {
                show_body_effects_browser(
                    ui,
                    body,
                    content_rect.max.y - 8.0,
                    child,
                    catalog_src,
                    state,
                    ui_state,
                    &mut fx_ui,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                );
            }
            EffectsTreeSelection::GroupChild(EffectsTreeGroup::Favorites, _) => {}
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, fx_ui));
}

/// Renders the `Effects > Video effects` category grid with search bar, `Commercial` filter,
/// empty-filter reset CTA, live CapCut 10.2 WebP cards, and drag-to-timeline.
#[allow(clippy::too_many_arguments)]
fn show_video_effects_browser(
    ui: &mut egui::Ui,
    body: Rect,
    bottom_y: f32,
    child: EffectsTreeChild,
    catalog_src: EffectsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    fx_ui: &mut EffectsUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    if fx_ui.last_video_child != Some(child) {
        fx_ui.last_video_child = Some(child);
        fx_ui.video_scroll_y = 0.0;
    }
    if let Some(next_child) = show_effects_catalog_browser(
        ui,
        body,
        bottom_y,
        EffectsCatalogKind::Video,
        child,
        catalog_src,
        state,
        ui_state,
        &mut fx_ui.search_query,
        &mut fx_ui.video_commercial_only,
        &mut fx_ui.video_filter_open,
        &mut fx_ui.video_scroll_y,
        &mut fx_ui.selected_preview_id,
        editor_icons,
        cleartype_text,
        panel_bg,
        uv,
        now,
        "ed_fx_video_search",
        "ed_fx_video_flt_btn",
        "ed_fx_video_flt_pop",
        "ed_fx_video_grid",
    ) {
        state.select_effects_child(EffectsTreeGroup::VideoEffects, next_child);
        fx_ui.last_video_child = Some(next_child);
        fx_ui.video_scroll_y = 0.0;
    }
}

/// Renders the `Effects > Body effects` category grid (`Trending` .. `Selfie` .. `Image`)
/// via the shared CapCut category browser with Commercial filter, live WebP cards, and drag-to-timeline.
#[allow(clippy::too_many_arguments)]
fn show_body_effects_browser(
    ui: &mut egui::Ui,
    body: Rect,
    bottom_y: f32,
    child: EffectsTreeChild,
    catalog_src: EffectsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    fx_ui: &mut EffectsUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    if fx_ui.last_body_child != Some(child) {
        fx_ui.last_body_child = Some(child);
        fx_ui.body_scroll_y = 0.0;
    }
    if let Some(next_child) = show_effects_catalog_browser(
        ui,
        body,
        bottom_y,
        EffectsCatalogKind::Body,
        child,
        catalog_src,
        state,
        ui_state,
        &mut fx_ui.search_query,
        &mut fx_ui.body_commercial_only,
        &mut fx_ui.body_filter_open,
        &mut fx_ui.body_scroll_y,
        &mut fx_ui.selected_preview_id,
        editor_icons,
        cleartype_text,
        panel_bg,
        uv,
        now,
        "ed_fx_body_search",
        "ed_fx_body_flt_btn",
        "ed_fx_body_flt_pop",
        "ed_fx_body_grid",
    ) {
        state.select_effects_child(EffectsTreeGroup::BodyEffects, next_child);
        fx_ui.last_body_child = Some(next_child);
        fx_ui.body_scroll_y = 0.0;
    }
}

#[derive(Clone, Copy)]
enum EffectGridEntry<'a> {
    Live(&'a CapCutEffectEntry),
    Builtin(&'static EffectItemSpec),
}

impl EffectGridEntry<'_> {
    fn id(&self) -> &str {
        match self {
            Self::Live(e) => e.effect_id.as_str(),
            Self::Builtin(s) => s.id,
        }
    }

    fn title(&self) -> &str {
        match self {
            Self::Live(e) => e.title.as_str(),
            Self::Builtin(s) => s.title,
        }
    }

    fn pro(&self) -> bool {
        match self {
            Self::Live(e) => e.pro,
            Self::Builtin(s) => s.pro,
        }
    }

    fn to_drag_payload(&self) -> EffectDragPayload {
        match self {
            Self::Live(e) => EffectDragPayload::LiveCapCut {
                effect_id: e.effect_id.clone(),
                title: e.title.clone(),
                duration_secs: e.default_duration_secs,
            },
            Self::Builtin(s) => EffectDragPayload::Builtin {
                id: s.id,
                title: s.title,
                duration_secs: s.default_duration_secs,
            },
        }
    }
}

fn next_effect_category(kind: EffectsCatalogKind, child: EffectsTreeChild) -> Option<EffectsTreeChild> {
    let cats = match kind {
        EffectsCatalogKind::Video => EffectsTreeGroup::VideoEffects.children(),
        EffectsCatalogKind::Body => EffectsTreeGroup::BodyEffects.children(),
    };
    let idx = cats.iter().position(|&c| c == child)?;
    cats.get(idx + 1).copied()
}

#[allow(clippy::too_many_arguments)]
fn show_effects_catalog_browser(
    ui: &mut egui::Ui,
    body: Rect,
    bottom_y: f32,
    kind: EffectsCatalogKind,
    child: EffectsTreeChild,
    catalog_src: EffectsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    search_query: &mut String,
    commercial_only: &mut bool,
    filter_open: &mut bool,
    scroll_y: &mut f32,
    selected_preview_id: &mut Option<String>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    search_salt: &'static str,
    filter_btn_salt: &'static str,
    filter_pop_salt: &'static str,
    grid_salt: &'static str,
) -> Option<EffectsTreeChild> {
    let search_r = Rect::from_min_size(
        body.min,
        Vec2::new(body.width(), EffectPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    paint_panel_search_box(
        ui,
        search_r,
        search_query,
        EffectPanelMetrics::SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        search_salt,
    );

    let q = search_query.trim().to_owned();
    let searching = !q.is_empty();
    let mut entries: Vec<EffectGridEntry<'_>> = Vec::new();
    match catalog_src {
        EffectsCatalogSource::Loading => {}
        EffectsCatalogSource::Live(live) => {
            if searching {
                for e in live.search(kind, &q, *commercial_only) {
                    entries.push(EffectGridEntry::Live(e));
                }
                if entries.is_empty() {
                    for s in filter_effects_catalog(Some(kind), None, &q, *commercial_only) {
                        entries.push(EffectGridEntry::Builtin(s));
                    }
                }
            } else {
                let live_cat_all = live.items_for_category(child, false);
                if !live_cat_all.is_empty() {
                    for e in live.items_for_category(child, *commercial_only) {
                        entries.push(EffectGridEntry::Live(e));
                    }
                } else {
                    for s in filter_effects_catalog(Some(kind), Some(child), "", *commercial_only) {
                        entries.push(EffectGridEntry::Builtin(s));
                    }
                }
            }
        }
        EffectsCatalogSource::Builtin => {
            let category_filter = if searching { None } else { Some(child) };
            for s in filter_effects_catalog(Some(kind), category_filter, &q, *commercial_only) {
                entries.push(EffectGridEntry::Builtin(s));
            }
        }
    }

    let header_top = (search_r.max.y + EffectPanelMetrics::GRID_TOP_SPACING).round();
    let heading_y = (header_top + 11.0).round();
    let heading_txt = if !searching {
        child.label().to_owned()
    } else if matches!(catalog_src, EffectsCatalogSource::Loading) {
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
        *commercial_only,
        filter_open,
        filter_btn_salt,
    );
    if *filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            commercial_only,
            filter_open,
            cleartype_text,
            filter_pop_salt,
        );
    }

    let grid_right = (body.max.x - EffectPanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(body.min.x + 220.0)
        .min(body.max.x);
    let grid_r = Rect::from_min_max(
        Pos2::new(body.min.x, (header_top + 26.0).round()),
        Pos2::new(grid_right, bottom_y),
    );
    if !grid_r.is_positive() {
        return None;
    }

    if matches!(catalog_src, EffectsCatalogSource::Loading) {
        let gap = EffectPanelMetrics::GRID_ALIGNED_GAP;
        let card_w = (((grid_r.width() - gap * 2.0) / 3.0).floor())
            .clamp(EffectPanelMetrics::CARD_MIN_SIZE, EffectPanelMetrics::CARD_MAX_SIZE);
        let card_h = (card_w * EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
        paint_catalog_loading_skeleton_grid(
            ui,
            grid_r,
            card_w,
            card_h,
            gap,
            EffectPanelMetrics::CARD_ROW_SPACING,
            true,
        );
        return None;
    }

    if entries.is_empty() {
        if paint_empty_search_reset_cta_with_caption(
            ui,
            grid_r,
            Some(EffectPanelMetrics::EMPTY_NO_RESULTS),
            "Clear search & filters",
            egui::Id::NULL.with((grid_salt, "empty_reset")),
            cleartype_text,
            panel_bg,
        ) {
            search_query.clear();
            *commercial_only = false;
            *scroll_y = 0.0;
        }
        None
    } else {
        let footer_cfg = (!searching).then_some(next_effect_category(kind, child));
        let (clicked_id, next_cat) = paint_effect_entry_grid(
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
            scroll_y,
            selected_preview_id.as_deref(),
            footer_cfg,
            grid_salt,
        );
        if let Some(id) = clicked_id {
            *selected_preview_id = Some(id);
        }
        next_cat
    }
}

#[allow(clippy::too_many_arguments)]
fn show_effects_favorites_view(
    ui: &mut egui::Ui,
    body: Rect,
    catalog_src: EffectsCatalogSource,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    fx_ui: &mut EffectsUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let pill_y = body.min.y;
    let mut px = body.min.x;
    for (idx, label) in [(0usize, "Video effects"), (1usize, "Body effects")] {
        let pill_r = Rect::from_min_size(Pos2::new(px, pill_y), Vec2::new(92.0, 24.0));
        let presp = ui.interact(
            pill_r,
            egui::Id::NULL.with(("ed_fx_fav_pill", idx)),
            Sense::click(),
        );
        if presp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if presp.clicked() {
            fx_ui.fav_kind_tab = idx;
            fx_ui.fav_scroll_y = 0.0;
        }
        let active = fx_ui.fav_kind_tab == idx;
        let bg = if active {
            Color32::from_rgb(0x36, 0x38, 0x3E)
        } else if presp.hovered() {
            Color32::from_rgb(0x2A, 0x2C, 0x31)
        } else {
            Color32::from_rgb(0x23, 0x25, 0x29)
        };
        let fg = if active {
            rgb(EditorPalette::TEXT_PRIMARY)
        } else {
            rgb(EditorPalette::TEXT_SECONDARY)
        };
        ui.painter().rect_filled(pill_r, CornerRadius::same(12), bg);
        cleartype_text.paint_center_w(
            ui,
            pill_r.center(),
            label,
            10.5,
            if active { CtWeight::Medium } else { CtWeight::Regular },
            fg,
            bg,
        );
        px += 100.0;
    }

    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        body.max.x,
        pill_y,
        fx_ui.fav_commercial_only,
        &mut fx_ui.fav_filter_open,
        "ed_fx_fav_flt_btn",
    );
    // CapCut `10.2.0.4372` `FourthCategoryTabPanel.qml` (`EffectInspector.qml:486`):
    // inline `"Search for effects"` box between the pills and Commercial filter when space allows.
    let fav_search_w = flt_r.min.x - 6.0 - px;
    if fav_search_w >= 86.0 {
        let fav_search_r = Rect::from_min_size(
            Pos2::new(px, pill_y),
            Vec2::new(fav_search_w, EffectPanelMetrics::SEARCH_BOX_HEIGHT),
        );
        paint_panel_search_box(
            ui,
            fav_search_r,
            &mut fx_ui.fav_search,
            EffectPanelMetrics::SEARCH_PLACEHOLDER,
            editor_icons.media_bar_search.id(),
            cleartype_text,
            uv,
            "ed_fx_fav_search",
        );
    }

    if fx_ui.fav_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut fx_ui.fav_commercial_only,
            &mut fx_ui.fav_filter_open,
            cleartype_text,
            "ed_fx_fav_flt_pop",
        );
    }

    let list_r = Rect::from_min_max(Pos2::new(body.min.x, pill_y + 34.0), body.max);
    let target_kind = if fx_ui.fav_kind_tab == 1 {
        EffectsCatalogKind::Body
    } else {
        EffectsCatalogKind::Video
    };
    let q = fx_ui.fav_search.trim().to_ascii_lowercase();
    let mut fav_entries: Vec<EffectGridEntry<'_>> = Vec::new();
    if let EffectsCatalogSource::Live(live) = catalog_src {
        for fid in &state.favorite_effect_ids {
            if let Some(entry) = live.find_by_id(fid)
                && entry.kind == target_kind
                && (!fx_ui.fav_commercial_only || entry.commercial_free)
                && (q.is_empty()
                    || entry.title.to_ascii_lowercase().contains(&q)
                    || entry.category_keywords.contains(&q))
            {
                fav_entries.push(EffectGridEntry::Live(entry));
            }
        }
    }
    for spec in all_effect_presets() {
        if spec.kind == target_kind
            && state.is_effect_favorite(spec.id)
            && (!fx_ui.fav_commercial_only || spec.commercial_free)
            && (q.is_empty()
                || spec.title.to_ascii_lowercase().contains(&q)
                || spec.keywords.contains(q.as_str()))
        {
            fav_entries.push(EffectGridEntry::Builtin(spec));
        }
    }

    if matches!(catalog_src, EffectsCatalogSource::Loading)
        && !state.favorite_effect_ids.is_empty()
        && fav_entries.is_empty()
        && list_r.is_positive()
    {
        let gap = EffectPanelMetrics::GRID_ALIGNED_GAP;
        let card_w = (((list_r.width() - gap * 2.0) / 3.0).floor())
            .clamp(EffectPanelMetrics::CARD_MIN_SIZE, EffectPanelMetrics::CARD_MAX_SIZE);
        let card_h = (card_w * EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
        paint_catalog_loading_skeleton_grid(
            ui,
            list_r,
            card_w,
            card_h,
            gap,
            EffectPanelMetrics::CARD_ROW_SPACING,
            true,
        );
        return;
    }

    if fav_entries.is_empty() {
        if !q.is_empty() || fx_ui.fav_commercial_only {
            if paint_empty_search_reset_cta_with_caption(
                ui,
                list_r,
                Some(EffectPanelMetrics::EMPTY_NO_RESULTS),
                "Clear search & filters",
                egui::Id::NULL.with("ed_fx_fav_empty_reset"),
                cleartype_text,
                panel_bg,
            ) {
                fx_ui.fav_search.clear();
                fx_ui.fav_commercial_only = false;
            }
        } else {
            let cta_lbl = if fx_ui.fav_kind_tab == 1 {
                "View body effects"
            } else {
                "View video effects"
            };
            if paint_favorites_empty_with_cta(
                ui,
                list_r,
                cleartype_text,
                panel_bg,
                cta_lbl,
                "ed_fx_fav_cta",
            ) {
                if fx_ui.fav_kind_tab == 1 {
                    state.select_effects_child(
                        EffectsTreeGroup::BodyEffects,
                        EffectsTreeChild::BodyTrending,
                    );
                } else {
                    state.select_effects_child(
                        EffectsTreeGroup::VideoEffects,
                        EffectsTreeChild::VideoTrending,
                    );
                }
            }
        }
    } else if list_r.is_positive() {
        let (clicked_id, _) = paint_effect_entry_grid(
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
            &mut fx_ui.fav_scroll_y,
            fx_ui.selected_preview_id.as_deref(),
            None,
            "ed_fx_fav_grid",
        );
        if let Some(id) = clicked_id {
            fx_ui.selected_preview_id = Some(id);
        }
    }
}

/// Synchronizes the `Effects` card grid preview highlight when the selected timeline clip's
/// primary active effect changes.
fn sync_effects_preview_selection_with_selected_clip(
    state: &EditorWorkspaceState,
    fx_ui: &mut EffectsUiState,
    catalog_src: EffectsCatalogSource,
) {
    if matches!(catalog_src, EffectsCatalogSource::Loading) {
        return;
    }
    let cur = state.selected_timeline_clip().and_then(|c| {
        c.meta
            .active_effects
            .iter()
            .rev()
            .find(|title| !title.starts_with("Sticker:"))
            .map(|title| (c.id, title.clone()))
    });
    match cur {
        Some((clip_id, fx_title)) => {
            if fx_ui.last_synced_clip_id != Some(clip_id)
                || fx_ui.last_synced_fx_title.as_deref() != Some(fx_title.as_str())
            {
                if let EffectsCatalogSource::Live(live_cat) = catalog_src
                    && let Some(live) = live_cat
                        .all
                        .iter()
                        .find(|e| e.title.eq_ignore_ascii_case(&fx_title))
                {
                    fx_ui.selected_preview_id = Some(live.effect_id.clone());
                } else if let Some(spec) =
                    all_effect_presets().find(|spec| spec.title.eq_ignore_ascii_case(&fx_title))
                {
                    fx_ui.selected_preview_id = Some(spec.id.to_owned());
                }
                fx_ui.last_synced_clip_id = Some(clip_id);
                fx_ui.last_synced_fx_title = Some(fx_title);
            }
        }
        None => {
            if fx_ui.last_synced_clip_id.is_some() {
                fx_ui.last_synced_clip_id = None;
                fx_ui.last_synced_fx_title = None;
            }
        }
    }
}

/// Shared 3-column CapCut `10.2.0.4372` `Effects` thumbnail grid (`OnlineEffectItemView.qml`):
/// live WebP/aWebP card artwork + built-in fallback, title row, `Pro` badge, bottom-right `☆/★`
/// favorite toggle (`rightMargin: 26, bottomMargin: 4`), `[⬇]` / cyan `[+]` apply trigger,
/// drag-to-timeline, and `SingleCategoryPanel.qml` next-category footer.
#[allow(clippy::too_many_arguments)]
fn paint_effect_entry_grid<'a>(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[EffectGridEntry<'a>],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_id: Option<&str>,
    next_category_footer: Option<Option<EffectsTreeChild>>,
    id_salt: &'static str,
) -> (Option<String>, Option<EffectsTreeChild>) {
    let gap = EffectPanelMetrics::GRID_ALIGNED_GAP;
    let cols = 3usize;
    let card_w = (((body_r.width() - gap * ((cols - 1) as f32)) / (cols as f32)).floor()).clamp(
        EffectPanelMetrics::CARD_MIN_SIZE,
        EffectPanelMetrics::CARD_MAX_SIZE,
    );
    let card_h = (card_w * EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
    let row_pitch = card_h
        + EffectPanelMetrics::CARD_TITLE_TOP_GAP
        + EffectPanelMetrics::CARD_TITLE_HEIGHT
        + EffectPanelMetrics::CARD_ROW_SPACING;
    let rows = items.len().div_ceil(cols);
    let footer_h = if next_category_footer.is_some() { 32.0 } else { 0.0 };
    let total_h = (rows as f32) * row_pitch + footer_h + 4.0;
    let max_scroll = (total_h - body_r.height()).max(0.0);
    update_grid_scroll(ui, body_r, total_h, scroll_y);

    let mut preview_clicked: Option<String> = None;
    let mut toggle_fav_id: Option<String> = None;
    let mut apply_payload: Option<EffectDragPayload> = None;
    let mut advance_category: Option<EffectsTreeChild> = None;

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
            if thumb_r.max.y < body_r.min.y - row_pitch || thumb_r.min.y > body_r.max.y + row_pitch {
                continue;
            }
            let title_r = Rect::from_min_size(
                Pos2::new(
                    thumb_r.min.x,
                    thumb_r.max.y + EffectPanelMetrics::CARD_TITLE_TOP_GAP,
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
            let eid = entry.id();
            let is_selected = selected_id == Some(eid);

            match entry {
                EffectGridEntry::Live(live_e) => {
                    let tex = with_effect_texture_cache(ui.ctx(), |cache| {
                        cache.get_or_request_thumb(ui.ctx(), &live_e.effect_id, &live_e.thumb_path)
                    });
                    if let Some(tex) = tex {
                        ui.painter().image(tex.id(), thumb_r, uv, Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(
                            thumb_r,
                            CornerRadius::same(EffectPanelMetrics::CARD_CORNER_RADIUS),
                            Color32::from_rgb(0x2D, 0x2D, 0x31),
                        );
                    }
                    // Subtle `OnlineEffectItemView.qml:202` `Alpha8W_White_008` outer contour.
                    if !hovered && !is_selected {
                        ui.painter().rect_stroke(
                            thumb_r,
                            CornerRadius::same(EffectPanelMetrics::CARD_CORNER_RADIUS),
                            Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                            StrokeKind::Inside,
                        );
                    }
                }
                EffectGridEntry::Builtin(spec) => {
                    paint_effect_raster_thumbnail(ui, thumb_r, spec, uv);
                }
            }

            if hovered || is_selected {
                ui.painter().rect_stroke(
                    thumb_r,
                    CornerRadius::same(EffectPanelMetrics::CARD_CORNER_RADIUS),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }

            let is_fav = state.is_effect_favorite(eid);
            let downloaded = state.is_effect_downloaded(eid);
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
                EffectPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
                card_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(title_r.min.x, title_r.center().y.round()),
                &title_disp,
                EffectPanelMetrics::CARD_CAPTION_FONT_SIZE,
                CtWeight::Regular,
                title_fg,
                panel_bg,
            );

            if card_resp.dragged()
                && ui_state.dragging_effect_item.is_none()
                && card_resp.drag_delta().length() > 4.0
            {
                ui_state.dragging_effect_item = Some(entry.to_drag_payload());
                preview_clicked = Some(eid.to_owned());
            } else if star_resp.clicked() {
                toggle_fav_id = Some(eid.to_owned());
            } else if act_resp.clicked() || card_resp.double_clicked() {
                apply_payload = Some(entry.to_drag_payload());
                preview_clicked = Some(eid.to_owned());
            } else if card_resp.clicked() {
                state.mark_effect_downloaded(eid);
                preview_clicked = Some(eid.to_owned());
            }

            star_resp.on_hover_text(if is_fav {
                "Remove from Favorites"
            } else {
                "Add to Favorites"
            });
            act_resp.on_hover_text("Add to track");
        }

        // Exact CapCut `10.2.0.4372` `SingleCategoryPanel.qml` bottom footer (`Next` / `No more results`).
        if let Some(next_cat) = next_category_footer {
            let fy = (grid_top + (rows as f32) * row_pitch + 2.0).round();
            let fr = Rect::from_min_size(Pos2::new(body_r.min.x, fy), Vec2::new(body_r.width(), 24.0));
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
                    cleartype_text.paint_center_w(ui, fr.center(), &lbl, 10.5, CtWeight::Regular, fg, panel_bg);
                    if fresp.clicked() {
                        advance_category = Some(next_c);
                    }
                } else {
                    cleartype_text.paint_center_w(
                        ui,
                        fr.center(),
                        EffectPanelMetrics::NO_MORE_RESULTS,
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

    if max_scroll > 0.0 && (ui.rect_contains_pointer(body_r) || *scroll_y > 0.5) {
        let track_h = (body_r.height() - 12.0).max(20.0);
        let thumb_h = (track_h * (body_r.height() / total_h)).max(20.0);
        let ratio = (*scroll_y / max_scroll).clamp(0.0, 1.0);
        let ty = body_r.min.y + 6.0 + (track_h - thumb_h) * ratio;
        let sb = Rect::from_min_size(Pos2::new(body_r.max.x + 6.0, ty), Vec2::new(3.0, thumb_h));
        ui.painter()
            .rect_filled(sb, CornerRadius::same(2), Color32::from_rgb(0x4C, 0x4C, 0x52));
    }

    if let Some(fid) = toggle_fav_id {
        state.toggle_favorite_effect(&fid);
    } else if let Some(payload) = apply_payload {
        let playhead = state.timeline_playhead_secs;
        let _ = drop_effect_payload_on_timeline(payload, playhead, state, ui_state, now);
    }

    (preview_clicked, advance_category)
}

/// Renders live Player viewport shader/tint overlays and subtle FX badge for active `Effects`
/// presets attached to visible Timeline clips at `playhead_secs`.
pub(super) fn paint_player_active_fx_overlay(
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
    let mut active_labels: Vec<String> = Vec::new();
    for (clip, _asset) in state.active_visible_video_clips_at(playhead_secs) {
        for label in &clip.meta.active_effects {
            if label.starts_with("Sticker:") {
                continue;
            }
            if !active_labels.iter().any(|existing| existing == label) {
                active_labels.push(label.clone());
            }
        }
    }
    if active_labels.is_empty() {
        return;
    }

    for label in &active_labels {
        if let Some(spec) = all_effect_presets().find(|s| s.title == label) {
            paint_player_effect_motif_parts(
                canvas_painter,
                base_rect,
                playhead_secs,
                spec.motif,
                spec.accent_rgb,
            );
        } else {
            let (motif, accent_rgb) = infer_effect_visual_spec_for_title(label);
            paint_player_effect_motif_parts(
                canvas_painter,
                base_rect,
                playhead_secs,
                motif,
                accent_rgb,
            );
        }
    }

    let badge_label = if active_labels.len() == 1 {
        format!("FX: {}", active_labels[0])
    } else {
        format!("FX: {} +{}", active_labels[0], active_labels.len() - 1)
    };
    let pill_bg = Color32::from_rgba_unmultiplied(16, 20, 26, 210);
    let fg = rgb(EditorPalette::BRAND_CYAN);
    let tw = cleartype_text.measure_width(ui, &badge_label, 10.0, CtWeight::Medium, fg, pill_bg);
    let badge_r = Rect::from_min_size(
        Pos2::new(base_rect.min.x + 8.0, base_rect.min.y + 8.0),
        Vec2::new((tw + 14.0).min(base_rect.width() - 16.0).max(40.0), 18.0),
    );
    canvas_painter.rect_filled(badge_r, CornerRadius::same(4), pill_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(badge_r.min.x + 7.0, badge_r.center().y.round()),
        &badge_label,
        10.0,
        CtWeight::Medium,
        fg,
        pill_bg,
    );
}

/// Paints motif-specific live viewport shader/overlay feedback for an active Timeline effect.
fn paint_player_effect_motif_parts(
    painter: &egui::Painter,
    rect: Rect,
    playhead_secs: f64,
    motif: EffectVisualMotif,
    accent_rgb: [u8; 3],
) {
    let [ar, ag, ab] = accent_rgb;
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let pulse = ((playhead_secs * 2.5).sin() as f32) * 0.5 + 0.5;

    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(ar, ag, ab, 20),
    );
    painter.rect_stroke(
        rect.shrink(1.5),
        CornerRadius::same(2),
        Stroke::new(1.4, Color32::from_rgba_unmultiplied(ar, ag, ab, 110)),
        StrokeKind::Inside,
    );

    match motif {
        EffectVisualMotif::GlitchTapePortrait
        | EffectVisualMotif::RainbowErrorGlitch
        | EffectVisualMotif::GlitchScanlines
        | EffectVisualMotif::HallucinationSplit => {
            let cyan_edge = Color32::from_rgba_unmultiplied(0, 224, 240, 115);
            let mag_edge = Color32::from_rgba_unmultiplied(244, 68, 148, 115);
            painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(2.2, cyan_edge));
            painter.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(2.2, mag_edge));
            for i in 0..4 {
                let fy = rect.min.y + h * (0.20 + (i as f32) * 0.19);
                let bw = w * (0.35 + ((i % 2) as f32) * 0.25);
                let bx = rect.min.x + w * ((i as f32) * 0.14);
                let band_col = if matches!(motif, EffectVisualMotif::RainbowErrorGlitch) && i >= 2 {
                    Color32::from_rgba_unmultiplied(88, 255, 96, 84)
                } else {
                    Color32::from_rgba_unmultiplied(ar, ag, ab, 68)
                };
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(bx, fy), Vec2::new(bw, 3.0)),
                    CornerRadius::same(1),
                    band_col,
                );
            }
        }
        EffectVisualMotif::DotGridHalftone | EffectVisualMotif::ComicHalftone => {
            let dot_col = Color32::from_rgba_unmultiplied(ar, ag, ab, 72);
            for gx in [-0.42, -0.34, 0.34, 0.42] {
                for gy in [-0.36, -0.24, 0.24, 0.36] {
                    painter.circle_filled(
                        Pos2::new(c.x + w * gx, c.y + h * gy),
                        2.6,
                        dot_col,
                    );
                }
            }
        }
        EffectVisualMotif::GoldSparks
        | EffectVisualMotif::NeonSparkle
        | EffectVisualMotif::SuperpowersEnergy => {
            let spark_a = (130.0 + pulse * 95.0) as u8;
            let sp_col = Color32::from_rgba_unmultiplied(ar, ag, ab, spark_a);
            for (sx, sy, sr) in [
                (-0.36, -0.28, 3.0),
                (0.35, -0.30, 3.4),
                (-0.30, 0.28, 2.6),
                (0.38, 0.26, 3.2),
            ] {
                let p = Pos2::new(c.x + w * sx, c.y + h * sy);
                painter.circle_filled(p, sr * 2.1, Color32::from_rgba_unmultiplied(ar, ag, ab, 42));
                painter.circle_filled(p, sr, sp_col);
            }
        }
        EffectVisualMotif::EarthZoom
        | EffectVisualMotif::Zoom3d
        | EffectVisualMotif::AutoVelocity => {
            let rad = w.min(h) * (0.34 + pulse * 0.04);
            painter.circle_stroke(
                c,
                rad,
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(ar, ag, ab, 76)),
            );
            for (dx0, dy0, dx1, dy1) in [(-0.46, -0.42, -0.30, -0.26), (0.46, 0.42, 0.30, 0.26)] {
                painter.line_segment(
                    [Pos2::new(c.x + w * dx0, c.y + h * dy0), Pos2::new(c.x + w * dx1, c.y + h * dy1)],
                    Stroke::new(1.4, Color32::from_rgba_unmultiplied(ar, ag, ab, 108)),
                );
            }
        }
        EffectVisualMotif::PinkBandSplit
        | EffectVisualMotif::ClockCloneSplit
        | EffectVisualMotif::RecolorSlash => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(w, 6.0)),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 76),
            );
        }
        _ => {
            painter.circle_stroke(
                c,
                w.min(h) * 0.38,
                Stroke::new(1.4, Color32::from_rgba_unmultiplied(ar, ag, ab, 58)),
            );
        }
    }
}

/// Renders an inline `Active FX` strip inside the right-hand Inspector when the selected clip
/// has attached `Effects`, allowing one-click per-effect removal (`×`) with undo/redo.
pub(crate) fn render_active_effects_inspector_strip(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> Rect {
    let Some((clip_id, effects)) = state.selected_timeline_clip().and_then(|c| {
        let non_sticker: Vec<String> = c
            .meta
            .active_effects
            .iter()
            .filter(|e| !e.starts_with("Sticker:"))
            .cloned()
            .collect();
        if non_sticker.is_empty() {
            None
        } else {
            Some((c.id, non_sticker))
        }
    }) else {
        return body_rect;
    };
    if body_rect.height() < 56.0 {
        return body_rect;
    }

    let (card_r, _card_bg, tag_w) =
        paint_inspector_active_strip_frame(ui, cleartype_text, body_rect, 36.0, "Effects", None);
    let row_y = card_r.center().y.round();

    let mut px = (card_r.min.x + 10.0 + tag_w + 8.0).round();
    let max_x = card_r.max.x - 8.0;
    let mut remove_title: Option<String> = None;

    for (idx, title) in effects.iter().enumerate() {
        let avail_w = max_x - px;
        if avail_w < 44.0 {
            break;
        }
        let chip_txt_max = (avail_w - 24.0).max(16.0);
        let disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            title,
            10.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            Color32::from_rgb(0x3A, 0x3B, 0x42),
            chip_txt_max,
        );
        let tw = cleartype_text.measure_width(
            ui,
            &disp,
            10.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            Color32::from_rgb(0x3A, 0x3B, 0x42),
        );
        let pill_w = (tw + 24.0).min(avail_w).round();
        let pill_r = Rect::from_min_size(Pos2::new(px, (row_y - 10.0).round()), Vec2::new(pill_w, 20.0));
        let pill_bg = Color32::from_rgb(0x3A, 0x3B, 0x42);
        ui.painter().rect_filled(pill_r, CornerRadius::same(10), pill_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(pill_r.min.x + 8.0, row_y),
            &disp,
            10.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            pill_bg,
        );
        let rm_r = Rect::from_min_size(
            Pos2::new((pill_r.max.x - 16.0).round(), (row_y - 7.0).round()),
            Vec2::splat(14.0),
        );
        let rm_resp = paint_inspector_close_x_button(
            ui,
            rm_r,
            egui::Id::NULL.with(("ed_insp_fx_remove", idx)),
            2.5,
            1.2,
        );
        if rm_resp.clicked() {
            remove_title = Some(title.clone());
        }
        px += pill_w + 6.0;
    }

    if let Some(title) = remove_title {
        state.remove_effect_from_clip(clip_id, &title);
    }

    let _ = panel_bg;
    Rect::from_min_max(Pos2::new(body_rect.min.x, (card_r.max.y + 4.0).round()), body_rect.max)
}
