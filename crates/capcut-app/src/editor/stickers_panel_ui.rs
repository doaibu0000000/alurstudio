//! CapCut `10.2.0.4372` Panel 1 `Stickers` tab (`MediaMainTab::Stickers`, `StickerInspector.qml`,
//! `SingleCategoryPanel.qml`, `FourthCategoryTabPanel.qml`, `FundamentalShapeGridView.qml`,
//! `GiphyPanel.qml`, `OnlineResourceInfoView.qml`):
//! Left navigation tree (`Yours`, `Stickers` [35 categories], `Shapes`, `GIPHY`),
//! runtime local CapCut `10.2.0.4372` WebP sticker library with graceful built-in fallback,
//! and drag-to-timeline support.

use std::path::PathBuf;

use capcut_core::editor::{
    EditorPalette, StickerCategoryAccent, StickerPanelMetrics, StickerTreeChild, StickerTreeGroup,
    StickerTreeSelection,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use timeline::{
    AI_STICKER_SHOWCASE_PROMPTS, AiStickerStyle, EditorWorkspaceState, GIPHY_CATALOG,
    SHAPE_CATALOG, STICKER_CATALOG, StickerCatalogKind, StickerItemSpec, StickerVisualMotif,
    filter_sticker_catalog,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::media_import;
use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::sticker_catalog_win::{
    CapCutStickerCatalog, CapCutStickerEntry, capcut_sticker_catalog, ensure_capcut_sticker_png,
    try_capcut_sticker_catalog, with_sticker_anim_cache, with_sticker_texture_cache,
};
use super::sticker_raster::{
    ensure_sticker_png, insert_shape_to_overlay_track, insert_sticker_png_to_overlay_track,
    insert_sticker_png_to_overlay_track_with_meta, paint_sticker_card_artwork,
};
use super::text_yours_ui::{
    fit_label_ellipsis, paint_brand_empty_space_panel, paint_catalog_card_overlay_controls,
    paint_commercial_filter_button_with_flag, paint_commercial_filter_popup,
    paint_empty_search_reset_cta_with_caption, paint_favorites_empty_with_cta,
    paint_panel_search_box, paint_vertical_scroll_fade, update_grid_scroll,
};
use super::{paint_small_chevron, EditorIconTextures, EditorUiState};

/// Live Player card-preview state triggered by hovering (`Preview axis (S)`) or single-clicking
/// a sticker in Panel 1 (`Previewing — Stickers`, overlaid live on the active Player video frame).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StickerPreviewState {
    pub id: String,
    pub title: String,
    pub pro: bool,
    pub thumb_path: Option<PathBuf>,
    pub anim_path: Option<PathBuf>,
    pub builtin_motif: Option<(StickerVisualMotif, [u8; 3])>,
    pub started_at: f64,
    pub duration_secs: f64,
    /// When `Some(secs)`, driven directly by pointer hover X (`OnlineResourceInfoView.qml` +
    /// `Preview axis (S)` yellow `previewLine` scrub); when `None`, loops automatically from `started_at`.
    pub scrub_secs: Option<f64>,
}

/// Drag-to-timeline payload initiated from `Stickers`, `Shapes`, `GIPHY`, or `Yours > Favorites`
/// (`OnlineResourceInfoView.qml` `Drag.supportedActions: Qt.CopyAction`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum StickerDragPayload {
    LiveCapCut {
        effect_id: String,
        title: String,
        thumb_path: PathBuf,
        anim_path: Option<PathBuf>,
        duration_secs: f64,
    },
    Builtin {
        id: &'static str,
        title: &'static str,
        motif: StickerVisualMotif,
        accent_rgb: [u8; 3],
        duration_secs: f64,
    },
}

impl StickerDragPayload {
    #[must_use]
    pub(super) fn label(&self) -> &str {
        match self {
            Self::LiveCapCut { title, .. } => title.as_str(),
            Self::Builtin { title, .. } => title,
        }
    }
}

/// Commits a dragged `Stickers` / `Shapes` / `GIPHY` / `Favorites` card onto the Timeline
/// overlay track (`track_index >= 1`) at `drop_secs`.
pub(super) fn drop_sticker_payload_on_timeline(
    payload: StickerDragPayload,
    drop_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> bool {
    match payload {
        StickerDragPayload::LiveCapCut {
            effect_id,
            title,
            thumb_path,
            anim_path,
            duration_secs,
        } => {
            state.mark_sticker_downloaded(&effect_id);
            if let Some((png_path, w, h)) = ensure_capcut_sticker_png(&effect_id, &thumb_path) {
                let fname = format!("{title}.png");
                let anim_str = anim_path.map(|p| p.to_string_lossy().replace('\\', "/"));
                let thumb_str = Some(thumb_path.to_string_lossy().replace('\\', "/"));
                return insert_sticker_png_to_overlay_track_with_meta(
                    state,
                    ui_state,
                    png_path,
                    fname,
                    duration_secs,
                    w,
                    h,
                    drop_secs,
                    &title,
                    Some(effect_id),
                    anim_str,
                    thumb_str,
                    now,
                );
            }
            false
        }
        StickerDragPayload::Builtin {
            id,
            title,
            motif,
            accent_rgb,
            duration_secs,
        } => {
            state.mark_sticker_downloaded(id);
            if let StickerVisualMotif::ShapeOutline(shape_kind) = motif {
                return insert_shape_to_overlay_track(
                    state,
                    ui_state,
                    id,
                    title,
                    shape_kind,
                    duration_secs,
                    drop_secs,
                    now,
                );
            }
            if let Some((png_path, w, h)) = ensure_sticker_png(id, motif, accent_rgb) {
                let fname = format!("{title}.png");
                return insert_sticker_png_to_overlay_track_with_meta(
                    state,
                    ui_state,
                    png_path,
                    fname,
                    duration_secs,
                    w,
                    h,
                    drop_secs,
                    title,
                    Some(id.to_owned()),
                    None,
                    None,
                    now,
                );
            }
            false
        }
    }
}

/// Persistent ephemeral UI state for CapCut `10.2.0.4372` Panel 1 `Stickers` tab.
#[derive(Clone, Default)]
pub(super) struct StickersUiState {
    pub commercial_only: bool,
    pub filter_popup_open: bool,
    pub fav_search: String,
    pub fav_scroll_y: f32,
    pub cat_search: String,
    pub cat_commercial_only: bool,
    pub cat_filter_open: bool,
    pub cat_scroll_y: f32,
    pub cat_overscroll_down: f32,
    pub cat_overscroll_up: f32,
    pub cat_overscroll_at: f64,
    pub cat_scroll_to_bottom_once: bool,
    pub cat_vscroll_drag_offset: Option<f32>,
    pub last_cat_child: Option<StickerTreeChild>,
    pub last_synced_tree_nav: Option<StickerTreeSelection>,
    pub shapes_scroll_y: f32,
    pub giphy_search: String,
    pub giphy_scroll_y: f32,
    pub ai_prompt: String,
    pub ai_showcase_idx: usize,
    pub ai_style: AiStickerStyle,
    pub ai_adjust_open: bool,
    pub ai_scroll_y: f32,
    pub brand_refresh_count: u32,
    pub no_access_modal_open: bool,
    pub selected_preview_id: Option<String>,
    /// Allows unit tests to explicitly enable live local CapCut `10.2.0.4372` cache rendering
    /// while keeping legacy slot-coordinate E2E tests 100% deterministic across machines.
    pub enable_live_capcut_in_test: bool,
}

enum StickerCatalogSource {
    Loading,
    Live(&'static CapCutStickerCatalog),
    Builtin,
}

fn resolve_sticker_catalog_source(
    ctx: &egui::Context,
    sst: &StickersUiState,
) -> StickerCatalogSource {
    if cfg!(test) {
        if sst.enable_live_capcut_in_test {
            let live = capcut_sticker_catalog();
            if !live.is_empty() {
                return StickerCatalogSource::Live(live);
            }
        }
        return StickerCatalogSource::Builtin;
    }
    match try_capcut_sticker_catalog(ctx) {
        None => StickerCatalogSource::Loading,
        Some(live) if !live.is_empty() => StickerCatalogSource::Live(live),
        Some(_) => StickerCatalogSource::Builtin,
    }
}

/// Temp storage ID for `StickersUiState` (used by editor & deterministic UI tests).
pub(super) fn stickers_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_stickers_ui_state")
}

fn paint_sticker_category_accent(
    painter: &egui::Painter,
    anchor: Pos2,
    accent: StickerCategoryAccent,
    pill_scale: f32,
) {
    match accent {
        StickerCategoryAccent::None => {}
        StickerCategoryAccent::NewPill([r, g, b]) => {
            let nr = Rect::from_center_size(
                Pos2::new(anchor.x + 5.0, anchor.y),
                Vec2::new(16.0 * pill_scale, 9.0 * pill_scale),
            );
            painter.rect_filled(nr, CornerRadius::same(2), Color32::from_rgb(r, g, b));
            painter.text(
                nr.center(),
                Align2::CENTER_CENTER,
                "NEW",
                FontId::new(6.0 * pill_scale, FontFamily::Proportional),
                Color32::from_rgb(0x0B, 0x18, 0x1A),
            );
        }
        StickerCategoryAccent::ChristmasTree([r, g, b]) => {
            let green = Color32::from_rgb(r, g, b);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(anchor.x, anchor.y - 5.5),
                    Pos2::new(anchor.x + 4.2, anchor.y - 0.5),
                    Pos2::new(anchor.x - 4.2, anchor.y - 0.5),
                ],
                green,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(anchor.x, anchor.y - 2.5),
                    Pos2::new(anchor.x + 5.0, anchor.y + 3.0),
                    Pos2::new(anchor.x - 5.0, anchor.y + 3.0),
                ],
                green,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(anchor.x, anchor.y + 4.2), Vec2::new(2.2, 2.2)),
                CornerRadius::ZERO,
                Color32::from_rgb(138, 86, 48),
            );
        }
        StickerCategoryAccent::VisionPalette([r, g, b]) => {
            painter.circle_filled(anchor, 5.2, Color32::from_rgb(232, 212, 186));
            painter.circle_filled(Pos2::new(anchor.x - 1.8, anchor.y - 1.6), 1.3, Color32::from_rgb(r, g, b));
            painter.circle_filled(Pos2::new(anchor.x + 1.8, anchor.y - 1.6), 1.3, Color32::from_rgb(56, 198, 224));
            painter.circle_filled(Pos2::new(anchor.x + 1.6, anchor.y + 1.6), 1.3, Color32::from_rgb(246, 202, 68));
            painter.circle_filled(Pos2::new(anchor.x - 1.6, anchor.y + 1.8), 1.2, Color32::from_rgb(46, 46, 52));
        }
        StickerCategoryAccent::Dot([r, g, b]) => {
            painter.circle_filled(anchor, 3.2 * pill_scale, Color32::from_rgb(r, g, b));
        }
    }
}

fn paint_stickers_group_row(
    ui: &mut egui::Ui,
    clip_rect: Rect,
    group_rect: Rect,
    group: StickerTreeGroup,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let expanded = state.is_sticker_group_expanded(group);
    let hit = group_rect.intersect(clip_rect);
    let resp = if hit.is_positive() {
        ui.interact(hit, egui::Id::NULL.with(("ed_stk_grp", group as usize)), Sense::click())
    } else {
        ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_stk_grp", group as usize)), Sense::hover())
    };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.clicked() {
        state.click_sticker_group(group);
    }
    let is_group_active = state.is_sticker_group_active(group);
    let group_bg = if resp.hovered() {
        Color32::from_rgb(0x40, 0x40, 0x45)
    } else if is_group_active {
        Color32::from_rgb(0x30, 0x30, 0x34)
    } else {
        rgb(EditorPalette::TREE_GROUP_BG)
    };
    ui.painter().rect_filled(group_rect, CornerRadius::same(4), group_bg);
    let text_fg = if is_group_active {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        rgb(EditorPalette::TEXT_PRIMARY)
    };
    let weight = if is_group_active { CtWeight::Medium } else { CtWeight::Regular };
    let right_reserve = if group.has_children() { 22.0 } else { 10.0 };
    let max_lbl_w = (group_rect.width() - right_reserve).max(24.0);
    let disp_lbl = fit_label_ellipsis(ui, cleartype_text, group.label(), 11.0, weight, text_fg, group_bg, max_lbl_w);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
        &disp_lbl,
        11.0,
        weight,
        text_fg,
        group_bg,
    );
    if disp_lbl != group.label() {
        resp.on_hover_text(group.label());
    }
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
}

/// Renders CapCut 10.0 Panel 1 `Stickers` left navigation tree (`Yours`, `Stickers`, `Shapes`, `GIPHY`).
pub(super) fn show_stickers_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    if state.selected_sticker_nav.is_hidden_in_sticker_tree() {
        state.selected_sticker_nav = StickerTreeSelection::default();
    }
    let mut tree_row_count: usize = 0;
    let mut shapes_natural_row_idx: usize = 0;
    let mut selected_row_idx: Option<usize> = None;
    for g in StickerTreeGroup::ALL {
        if g.is_footer_docked() {
            shapes_natural_row_idx = tree_row_count;
        }
        tree_row_count += 1;
        if state.is_sticker_group_expanded(g) {
            for &ch in g.children() {
                if state.selected_sticker_nav == StickerTreeSelection::GroupChild(g, ch) {
                    selected_row_idx = Some(tree_row_count);
                }
                tree_row_count += 1;
            }
        }
    }
    let tree_content_h = 15.0 + (tree_row_count as f32) * 32.0 + 8.0;
    let tree_max_scroll = (tree_content_h - tree_rect.height()).max(0.0);

    // Keep the newly active category row visible inside the left tree whenever overscroll or
    // programmatic navigation advances categories (`SingleCategoryPanel.qml` `scrollToTab`).
    let st_id = stickers_ui_state_id();
    let last_synced_nav = ui
        .ctx()
        .data(|d| d.get_temp::<StickersUiState>(st_id))
        .and_then(|s| s.last_synced_tree_nav);
    if last_synced_nav != Some(state.selected_sticker_nav) {
        if let Some(sel_idx) = selected_row_idx {
            let row_top_content =
                StickerPanelMetrics::TREE_TOP_PADDING + (sel_idx as f32) * StickerPanelMetrics::TREE_ROW_PITCH;
            let row_bot_content = row_top_content + 28.0;
            let visible_h = (tree_rect.height() - 34.0).max(40.0);
            if row_top_content < ui_state.sticker_tree_scroll_y + 8.0 {
                ui_state.sticker_tree_scroll_y = (row_top_content - 8.0).clamp(0.0, tree_max_scroll);
            } else if row_bot_content > ui_state.sticker_tree_scroll_y + visible_h {
                ui_state.sticker_tree_scroll_y =
                    (row_bot_content - visible_h + 4.0).clamp(0.0, tree_max_scroll);
            }
        }
        ui.ctx().data_mut(|d| {
            let mut s = d.get_temp::<StickersUiState>(st_id).unwrap_or_default();
            s.last_synced_tree_nav = Some(state.selected_sticker_nav);
            d.insert_temp(st_id, s);
        });
    }
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            ui_state.sticker_tree_scroll_y =
                (ui_state.sticker_tree_scroll_y - dy).clamp(0.0, tree_max_scroll);
        }
    } else {
        ui_state.sticker_tree_scroll_y = ui_state.sticker_tree_scroll_y.clamp(0.0, tree_max_scroll);
    }

    let sticky_row_top = (tree_rect.max.y - 30.0).round();
    let shapes_natural_y = (tree_rect.min.y
        + StickerPanelMetrics::TREE_TOP_PADDING
        + (shapes_natural_row_idx as f32) * StickerPanelMetrics::TREE_ROW_PITCH
        - ui_state.sticker_tree_scroll_y)
        .round();
    let shapes_docked = shapes_natural_y > sticky_row_top;
    let scroll_clip = if shapes_docked {
        Rect::from_min_max(tree_rect.min, Pos2::new(tree_rect.max.x, (sticky_row_top - 4.0).max(tree_rect.min.y + 40.0)))
    } else {
        tree_rect
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);
        let mut y = (tree_rect.min.y + StickerPanelMetrics::TREE_TOP_PADDING
            - ui_state.sticker_tree_scroll_y)
            .round();

        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_clip), |ui| {
            ui.set_clip_rect(scroll_clip);
            for group in StickerTreeGroup::ALL {
                let expanded = state.is_sticker_group_expanded(group);
                if !(group.is_footer_docked() && shapes_docked) {
                    let group_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                    paint_stickers_group_row(ui, scroll_clip, group_rect, group, state, cleartype_text);
                }
                y += 32.0;

                if expanded {
                    for &child in group.children() {
                        let child_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                        let chit = child_rect.intersect(scroll_clip);
                        let cresp = if chit.is_positive() {
                            ui.interact(chit, egui::Id::NULL.with(("ed_stk_child", child as usize)), Sense::click())
                        } else {
                            ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_stk_child", child as usize)), Sense::hover())
                        };
                        let selected =
                            state.selected_sticker_nav == StickerTreeSelection::GroupChild(group, child);
                        if cresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if cresp.clicked() {
                            state.select_sticker_child(group, child);
                        }
                        // CapCut 10.0 left tree keeps the selected child borderless on panel_bg
                        // (pure cyan label without an opaque grey box) and only fills on hover.
                        let cbg = if cresp.hovered() {
                            let c = if selected {
                                Color32::from_rgb(0x30, 0x30, 0x34)
                            } else {
                                Color32::from_rgb(0x28, 0x28, 0x2C)
                            };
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
                        let cweight = if selected { CtWeight::Medium } else { CtWeight::Regular };
                        let accent = child.category_accent();
                        let has_accent = !matches!(accent, StickerCategoryAccent::None);
                        let right_pad = if has_accent { 20.0 } else { 10.0 };
                        let cmax_w = (child_rect.width() - 8.0 - right_pad).max(24.0);
                        let cdisp = fit_label_ellipsis(ui, cleartype_text, child.label(), 11.0, cweight, cfg, cbg, cmax_w);
                        let txt_w = cleartype_text.measure_width(ui, &cdisp, 11.0, cweight, cfg, cbg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                            &cdisp,
                            11.0,
                            cweight,
                            cfg,
                            cbg,
                        );
                        if cdisp != child.label() {
                            cresp.on_hover_text(child.label());
                        }
                        if has_accent {
                            let badge_x = (child_rect.min.x + 8.0 + txt_w + 8.0).min(child_rect.max.x - 12.0);
                            paint_sticker_category_accent(
                                ui.painter(),
                                Pos2::new(badge_x, child_rect.center().y.round()),
                                accent,
                                1.0,
                            );
                        }
                        y += 32.0;
                    }
                }
            }
        });

        if shapes_docked {
            let footer_top = (sticky_row_top - 4.0).max(tree_rect.min.y);
            // Soft vertical alpha ramp above the sticky Shapes footer so clipped
            // scrolling category labels (e.g. Butterbear) fade cleanly into panel_bg.
            let fade_start = (footer_top - 16.0).max(tree_rect.min.y);
            paint_vertical_scroll_fade(
                ui.painter(),
                tree_rect.min.x,
                tree_rect.max.x,
                fade_start,
                footer_top,
                6,
                245.0,
                panel_bg,
            );
            let footer_bg_r = Rect::from_min_max(
                Pos2::new(tree_rect.min.x, footer_top),
                tree_rect.max,
            );
            ui.painter().rect_filled(footer_bg_r, CornerRadius::ZERO, panel_bg);
            let docked_r = Rect::from_min_size(Pos2::new(row_x, sticky_row_top), Vec2::new(row_w, 24.0));
            paint_stickers_group_row(
                ui,
                tree_rect,
                docked_r,
                StickerTreeGroup::Shapes,
                state,
                cleartype_text,
            );
        }

        if tree_max_scroll > 0.0 {
            let track_top = tree_rect.min.y + 8.0;
            let track_bot = if shapes_docked { sticky_row_top - 8.0 } else { tree_rect.max.y - 8.0 };
            let track_h = (track_bot - track_top).max(20.0);
            let thumb_h = (track_h * (tree_rect.height() / tree_content_h)).max(20.0);
            let ratio = ui_state.sticker_tree_scroll_y / tree_max_scroll;
            let ty = track_top + (track_h - thumb_h) * ratio;
            let sb = Rect::from_min_size(Pos2::new(tree_rect.max.x - 4.0, ty), Vec2::new(2.5, thumb_h));
            ui.painter()
                .rect_filled(sb, CornerRadius::same(2), Color32::from_rgb(0x4C, 0x4C, 0x52));
        }
    });
}

/// Renders the active Panel 1 `Stickers` view corresponding to `state.selected_sticker_nav`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_stickers_panel_content(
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
    let st_id = stickers_ui_state_id();
    let mut sst = ui
        .ctx()
        .data(|d| d.get_temp::<StickersUiState>(st_id))
        .unwrap_or_default();
    ui_state.hover_preview_sticker = None;

    match state.selected_sticker_nav {
        StickerTreeSelection::GroupChild(StickerTreeGroup::Yours, StickerTreeChild::Favorites) => {
            show_stickers_yours_favorites_panel(
                ui,
                content_rect,
                &mut sst,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        StickerTreeSelection::GroupChild(
            StickerTreeGroup::Yours,
            StickerTreeChild::BrandStickers,
        ) => {
            show_stickers_brand_panel(
                ui,
                content_rect,
                &mut sst,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
            );
        }
        StickerTreeSelection::GroupChild(
            StickerTreeGroup::Stickers,
            StickerTreeChild::StickersAiGenerated,
        ) => {
            show_stickers_ai_generated_panel(
                ui,
                content_rect,
                &mut sst,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                uv,
                now,
            );
        }
        StickerTreeSelection::GroupChild(StickerTreeGroup::Stickers, child) => {
            show_stickers_category_panel(
                ui,
                content_rect,
                &mut sst,
                child,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        StickerTreeSelection::Shapes => {
            show_stickers_shapes_panel(
                ui,
                content_rect,
                &mut sst,
                state,
                ui_state,
                editor_icons,
                uv,
                now,
            );
        }
        StickerTreeSelection::GroupChild(StickerTreeGroup::Giphy, child) => {
            show_stickers_giphy_panel(
                ui,
                content_rect,
                &mut sst,
                child,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        StickerTreeSelection::GroupChild(_, child) => {
            let preview_r = Rect::from_center_size(
                Pos2::new(content_rect.center().x, content_rect.center().y - 18.0),
                Vec2::splat(64.0),
            );
            paint_sticker_card_artwork(
                ui.painter(),
                preview_r,
                StickerVisualMotif::PanahArrow,
                [0, 224, 232],
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(content_rect.center().x, content_rect.center().y + 32.0),
                child.label(),
                12.0,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_SECONDARY),
                panel_bg,
            );
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, sst));
}

#[derive(Clone, Copy)]
enum StickerGridEntry<'a> {
    Live(&'a CapCutStickerEntry),
    Builtin(&'static StickerItemSpec),
}

impl StickerGridEntry<'_> {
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

    fn to_drag_payload(&self) -> StickerDragPayload {
        match self {
            Self::Live(e) => StickerDragPayload::LiveCapCut {
                effect_id: e.effect_id.clone(),
                title: e.title.clone(),
                thumb_path: e.thumb_path.clone(),
                anim_path: e.anim_path.clone(),
                duration_secs: e.default_duration_secs,
            },
            Self::Builtin(s) => StickerDragPayload::Builtin {
                id: s.id,
                title: s.title,
                motif: s.motif,
                accent_rgb: s.accent_rgb,
                duration_secs: s.default_duration_secs,
            },
        }
    }

    fn to_preview_state(&self, now: f64) -> StickerPreviewState {
        match self {
            Self::Live(e) => StickerPreviewState {
                id: e.effect_id.clone(),
                title: e.title.clone(),
                pro: e.pro,
                thumb_path: Some(e.thumb_path.clone()),
                anim_path: e.anim_path.clone(),
                builtin_motif: None,
                started_at: now,
                duration_secs: e.default_duration_secs.max(1.0),
                scrub_secs: None,
            },
            Self::Builtin(s) => StickerPreviewState {
                id: s.id.to_owned(),
                title: s.title.to_owned(),
                pro: s.pro,
                thumb_path: None,
                anim_path: None,
                builtin_motif: Some((s.motif, s.accent_rgb)),
                started_at: now,
                duration_secs: s.default_duration_secs.max(1.0),
                scrub_secs: None,
            },
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_sticker_entries_with_selection<'a>(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[StickerGridEntry<'a>],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: Option<&mut ClearTypeTextCache>,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_preview_id: &mut Option<String>,
    allow_star: bool,
    id_salt: &'static str,
) {
    let preview = selected_preview_id.clone();
    let (clicked, _) = paint_sticker_entry_grid(
        ui,
        body_r,
        body_r.max.x + 12.0,
        items,
        state,
        ui_state,
        editor_icons,
        cleartype_text,
        panel_bg,
        uv,
        now,
        scroll_y,
        preview.as_deref(),
        allow_star,
        None,
        None,
        id_salt,
    );
    if clicked.is_some() {
        *selected_preview_id = clicked;
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_sticker_grid_with_selection(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[&'static StickerItemSpec],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_preview_id: &mut Option<String>,
    allow_star: bool,
    id_salt: &'static str,
) {
    let entries: Vec<StickerGridEntry<'_>> = items.iter().copied().map(StickerGridEntry::Builtin).collect();
    paint_sticker_entries_with_selection(
        ui,
        body_r,
        &entries,
        state,
        ui_state,
        editor_icons,
        None,
        rgb(EditorPalette::PANEL_BG),
        uv,
        now,
        scroll_y,
        selected_preview_id,
        allow_star,
        id_salt,
    );
}

fn cycle_ai_showcase_prompt(sst: &mut StickersUiState) {
    if !AI_STICKER_SHOWCASE_PROMPTS.is_empty() {
        let idx = sst.ai_showcase_idx % AI_STICKER_SHOWCASE_PROMPTS.len();
        sst.ai_prompt = AI_STICKER_SHOWCASE_PROMPTS[idx].to_owned();
        sst.ai_showcase_idx = sst.ai_showcase_idx.wrapping_add(1);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_yours_favorites_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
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
    let top_y = (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round();

    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        right_x,
        top_y,
        sst.commercial_only,
        &mut sst.filter_popup_open,
        "ed_stk_fav_filter_btn",
    );
    // CapCut `10.2.0.4372` `FourthCategoryTabPanel.qml` (`StickerInspector.qml:642`):
    // `searchDefaultShowText: "Search for stickers"` sits beside the Commercial filter button.
    let search_r = Rect::from_min_max(
        Pos2::new(left_x, top_y),
        Pos2::new(
            (flt_r.min.x - 6.0).max(left_x + 90.0),
            top_y + StickerPanelMetrics::SEARCH_BOX_HEIGHT,
        ),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut sst.fav_search,
        StickerPanelMetrics::SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        "ed_stk_fav_search",
    );

    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 32.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 90.0)),
    );

    let q = sst.fav_search.trim().to_ascii_lowercase();
    let mut fav_entries: Vec<StickerGridEntry<'_>> = Vec::new();
    if let StickerCatalogSource::Live(live) = resolve_sticker_catalog_source(ui.ctx(), sst) {
        for fid in &state.favorite_sticker_ids {
            if let Some(entry) = live.find_by_id(fid) {
                let com_ok = !sst.commercial_only || entry.commercial_free;
                let q_ok = q.is_empty()
                    || entry.title.to_ascii_lowercase().contains(&q)
                    || entry.category_keywords.contains(&q);
                if com_ok && q_ok {
                    fav_entries.push(StickerGridEntry::Live(entry));
                }
            }
        }
    }
    for s in STICKER_CATALOG
        .iter()
        .chain(SHAPE_CATALOG.iter())
        .chain(GIPHY_CATALOG.iter())
    {
        if state.is_sticker_favorite(s.id)
            && (!sst.commercial_only || s.commercial_free)
            && (q.is_empty()
                || s.title.to_ascii_lowercase().contains(&q)
                || s.keywords.to_ascii_lowercase().contains(&q))
        {
            fav_entries.push(StickerGridEntry::Builtin(s));
        }
    }

    if fav_entries.is_empty() {
        if !q.is_empty() || sst.commercial_only {
            if paint_empty_search_reset_cta_with_caption(
                ui,
                body_r,
                Some(StickerPanelMetrics::EMPTY_NO_CONTENT),
                "Clear search & filters",
                egui::Id::NULL.with("ed_stk_fav_empty_reset"),
                cleartype_text,
                panel_bg,
            ) {
                sst.fav_search.clear();
                sst.commercial_only = false;
            }
        } else if paint_favorites_empty_with_cta(
            ui,
            body_r,
            cleartype_text,
            panel_bg,
            "View stickers",
            "ed_stk_fav_view_stickers",
        ) {
            state.select_sticker_child(
                StickerTreeGroup::Stickers,
                StickerTreeChild::StickersTrending,
            );
        }
    } else {
        paint_sticker_entries_with_selection(
            ui,
            body_r,
            &fav_entries,
            state,
            ui_state,
            editor_icons,
            Some(cleartype_text),
            panel_bg,
            uv,
            now,
            &mut sst.fav_scroll_y,
            &mut sst.selected_preview_id,
            true,
            "ed_stk_fav_grid",
        );
    }

    if sst.filter_popup_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut sst.commercial_only,
            &mut sst.filter_popup_open,
            cleartype_text,
            "ed_stk_fav_filter_popup",
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_brand_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    paint_brand_empty_space_panel(
        ui,
        content_rect,
        &state.brand_space_name,
        ui_state,
        cleartype_text,
        panel_bg,
        &mut sst.brand_refresh_count,
        &mut sst.no_access_modal_open,
        "Brand stickers synced",
        "ed_stk_brand",
        now,
    );
}

/// Continuous category overscroll threshold (`SingleCategoryPanel.qml`, `t_38_5` -> `t_40_8`):
/// scrolling ~2 wheel notches past the bottom/top edge advances cleanly to the next/previous category.
const STICKER_OVERSCROLL_SWITCH_THRESHOLD_PX: f32 = 64.0;
const STICKER_OVERSCROLL_IDLE_RESET_SECS: f64 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StickerCategorySwitch {
    Next(StickerTreeChild),
    Prev(StickerTreeChild),
}

struct StickerGridScrollSection<'a> {
    heading: &'a str,
    accent: StickerCategoryAccent,
}

struct StickerGridContinuousNav<'a> {
    prev_cat: Option<StickerTreeChild>,
    next_cat: Option<StickerTreeChild>,
    overscroll_down: &'a mut f32,
    overscroll_up: &'a mut f32,
    overscroll_at: &'a mut f64,
    scroll_to_bottom_once: &'a mut bool,
    vscroll_drag_offset: &'a mut Option<f32>,
}

/// CapCut `10.2.0.4372` `loading_more.gif` (`15×11.5px`) dual oscillating cyan/pink dots painted
/// directly above `"Keep scrolling to view more"` during overscroll (`t_17_0`, `t_38_5`, `t_40_5`).
fn paint_capcut_loading_dots(painter: &egui::Painter, center: Pos2, now: f64) {
    let phase = (now * 6.0).sin() as f32;
    let dx = 3.4 * phase;
    let r_cyan = 2.75 + 0.35 * phase;
    let r_pink = 2.75 - 0.35 * phase;
    let cyan = Color32::from_rgb(0x00, 0xE5, 0xEE);
    let pink = Color32::from_rgb(0xFE, 0x2C, 0x55);
    if phase >= 0.0 {
        painter.circle_filled(Pos2::new(center.x - dx, center.y), r_pink, pink);
        painter.circle_filled(Pos2::new(center.x + dx, center.y), r_cyan, cyan);
    } else {
        painter.circle_filled(Pos2::new(center.x + dx, center.y), r_cyan, cyan);
        painter.circle_filled(Pos2::new(center.x - dx, center.y), r_pink, pink);
    }
}

fn next_sticker_category(child: StickerTreeChild) -> Option<StickerTreeChild> {
    let cats = StickerTreeGroup::Stickers.children();
    let idx = cats.iter().position(|&c| c == child)?;
    cats.get(idx + 1).copied()
}

fn prev_sticker_category(child: StickerTreeChild) -> Option<StickerTreeChild> {
    let cats = StickerTreeGroup::Stickers.children();
    let idx = cats.iter().position(|&c| c == child)?;
    idx.checked_sub(1).and_then(|p| cats.get(p).copied())
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_category_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
    child: StickerTreeChild,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    if sst.last_cat_child != Some(child) {
        sst.last_cat_child = Some(child);
        if !sst.cat_scroll_to_bottom_once {
            sst.cat_scroll_y = 0.0;
        }
        sst.cat_overscroll_down = 0.0;
        sst.cat_overscroll_up = 0.0;
    }

    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round();

    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        right_x,
        top_y,
        sst.cat_commercial_only,
        &mut sst.cat_filter_open,
        "ed_stk_cat_filter_btn",
    );
    let search_r = Rect::from_min_max(
        Pos2::new(left_x, top_y),
        Pos2::new(
            (flt_r.min.x - 6.0).max(left_x + 90.0),
            top_y + StickerPanelMetrics::SEARCH_BOX_HEIGHT,
        ),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut sst.cat_search,
        StickerPanelMetrics::SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        "ed_stk_cat_search",
    );

    let searching = !sst.cat_search.trim().is_empty();
    let heading = if !searching {
        child.label().to_owned()
    } else {
        format!("Results ({})", sst.cat_search.trim())
    };
    let section_accent = if searching {
        StickerCategoryAccent::None
    } else {
        child.category_accent()
    };

    let mut entries: Vec<StickerGridEntry<'_>> = Vec::new();
    let catalog_src = resolve_sticker_catalog_source(ui.ctx(), sst);
    let loading_live = matches!(catalog_src, StickerCatalogSource::Loading);
    match catalog_src {
        StickerCatalogSource::Loading => {}
        StickerCatalogSource::Live(live) => {
            if searching {
                for e in live.search(&sst.cat_search, sst.cat_commercial_only) {
                    entries.push(StickerGridEntry::Live(e));
                }
                if entries.is_empty() {
                    for s in filter_sticker_catalog(
                        StickerCatalogKind::Sticker,
                        Some(child),
                        &sst.cat_search,
                        sst.cat_commercial_only,
                    ) {
                        entries.push(StickerGridEntry::Builtin(s));
                    }
                }
            } else {
                let live_cat_all = live.items_for_category(child, false);
                if !live_cat_all.is_empty() {
                    for e in live.items_for_category(child, sst.cat_commercial_only) {
                        entries.push(StickerGridEntry::Live(e));
                    }
                } else {
                    // Gracefully fall back to built-in stickers for categories not yet cached in rp.db.
                    for s in filter_sticker_catalog(
                        StickerCatalogKind::Sticker,
                        Some(child),
                        "",
                        sst.cat_commercial_only,
                    ) {
                        entries.push(StickerGridEntry::Builtin(s));
                    }
                }
            }
        }
        StickerCatalogSource::Builtin => {
            for s in filter_sticker_catalog(
                StickerCatalogKind::Sticker,
                Some(child),
                &sst.cat_search,
                sst.cat_commercial_only,
            ) {
                entries.push(StickerGridEntry::Builtin(s));
            }
        }
    }

    // CapCut `10.2.0.4372` `SingleCategoryPanel.qml` (`t_2_5` -> `t_37_0` -> `t_42_5`):
    // scrollable grid starts directly below search box (`top_y + 30.0`) with the `22px` section
    // heading (`Trending` / `Christmas`) scrolling cleanly out of view as the user scrolls down,
    // keeping Row 0 anchored at exact `top_y + 52.0` when `scroll_y == 0.0`.
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 30.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 110.0)),
    );
    if loading_live {
        let skel_r = Rect::from_min_max(
            Pos2::new(body_r.min.x, (body_r.min.y + 22.0).round()),
            body_r.max,
        );
        paint_catalog_loading_skeleton_grid(ui, skel_r, 82.0, 82.0, 8.0, 8.0, false);
    } else if entries.is_empty() {
        if paint_empty_search_reset_cta_with_caption(
            ui,
            body_r,
            Some(StickerPanelMetrics::EMPTY_NO_CONTENT),
            "Clear search & filters",
            egui::Id::NULL.with("ed_stk_cat_empty_reset"),
            cleartype_text,
            panel_bg,
        ) {
            sst.cat_search.clear();
            sst.cat_commercial_only = false;
        }
    } else {
        let preview = sst.selected_preview_id.clone();
        let continuous_nav = (!searching).then(|| StickerGridContinuousNav {
            prev_cat: prev_sticker_category(child),
            next_cat: next_sticker_category(child),
            overscroll_down: &mut sst.cat_overscroll_down,
            overscroll_up: &mut sst.cat_overscroll_up,
            overscroll_at: &mut sst.cat_overscroll_at,
            scroll_to_bottom_once: &mut sst.cat_scroll_to_bottom_once,
            vscroll_drag_offset: &mut sst.cat_vscroll_drag_offset,
        });
        let (clicked, cat_switch) = paint_sticker_entry_grid(
            ui,
            body_r,
            content_rect.max.x,
            &entries,
            state,
            ui_state,
            editor_icons,
            Some(cleartype_text),
            panel_bg,
            uv,
            now,
            &mut sst.cat_scroll_y,
            preview.as_deref(),
            true,
            Some(StickerGridScrollSection {
                heading: &heading,
                accent: section_accent,
            }),
            continuous_nav,
            "ed_stk_cat_grid",
        );
        if clicked.is_some() {
            sst.selected_preview_id = clicked;
        }
        if let Some(sw) = cat_switch {
            match sw {
                StickerCategorySwitch::Next(next_child) => {
                    state.select_sticker_child(StickerTreeGroup::Stickers, next_child);
                    sst.last_cat_child = Some(next_child);
                    sst.cat_scroll_y = 0.0;
                    sst.cat_scroll_to_bottom_once = false;
                    sst.cat_overscroll_down = 0.0;
                    sst.cat_overscroll_up = 0.0;
                }
                StickerCategorySwitch::Prev(prev_child) => {
                    state.select_sticker_child(StickerTreeGroup::Stickers, prev_child);
                    sst.last_cat_child = Some(prev_child);
                    sst.cat_scroll_to_bottom_once = true;
                    sst.cat_overscroll_down = 0.0;
                    sst.cat_overscroll_up = 0.0;
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if sst.cat_filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut sst.cat_commercial_only,
            &mut sst.cat_filter_open,
            cleartype_text,
            "ed_stk_cat_filter_popup",
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_shapes_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    uv: Rect,
    now: f64,
) {
    let body_r = Rect::from_min_max(
        Pos2::new(
            (content_rect.min.x + 12.0).round(),
            (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round(),
        ),
        Pos2::new(
            (content_rect.max.x - 12.0).round(),
            (content_rect.max.y - 6.0).max(content_rect.min.y + 90.0),
        ),
    );
    let items: Vec<&'static StickerItemSpec> = SHAPE_CATALOG.iter().collect();
    paint_sticker_grid_with_selection(
        ui,
        body_r,
        &items,
        state,
        ui_state,
        editor_icons,
        uv,
        now,
        &mut sst.shapes_scroll_y,
        &mut sst.selected_preview_id,
        false,
        "ed_stk_shapes_grid",
    );
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_giphy_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
    child: StickerTreeChild,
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
    let top_y = (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round();

    let search_r = Rect::from_min_max(
        Pos2::new(left_x, top_y),
        Pos2::new(right_x, top_y + StickerPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut sst.giphy_search,
        StickerPanelMetrics::GIPHY_SEARCH_PLACEHOLDER,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        "ed_stk_giphy_search",
    );

    let items = filter_sticker_catalog(StickerCatalogKind::Giphy, Some(child), &sst.giphy_search, false);
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 34.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 100.0)),
    );
    if items.is_empty() {
        if paint_empty_search_reset_cta_with_caption(
            ui,
            body_r,
            Some(StickerPanelMetrics::EMPTY_NO_CONTENT),
            "Clear search",
            egui::Id::NULL.with("ed_stk_giphy_empty_reset"),
            cleartype_text,
            panel_bg,
        ) {
            sst.giphy_search.clear();
        }
    } else {
        paint_sticker_grid_with_selection(
            ui,
            body_r,
            &items,
            state,
            ui_state,
            editor_icons,
            uv,
            now,
            &mut sst.giphy_scroll_y,
            &mut sst.selected_preview_id,
            false,
            "ed_stk_giphy_grid",
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_stickers_ai_generated_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    sst: &mut StickersUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    now: f64,
) {
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let card_w = (right_x - left_x).max(160.0);
    let top_y = (content_rect.min.y + StickerPanelMetrics::PANEL_TOP_PADDING).round();

    let card_h = 204.0_f32;
    let card_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(card_w, card_h));
    let card_bg = Color32::from_rgb(0x23, 0x24, 0x2A);
    ui.painter().rect(
        card_r,
        CornerRadius::same(10),
        card_bg,
        Stroke::new(1.0, Color32::from_rgb(0x32, 0x34, 0x3D)),
        StrokeKind::Inside,
    );

    let art_c = Pos2::new((card_r.max.x - 42.0).round(), (card_r.min.y + 32.0).round());
    ui.painter()
        .circle_filled(art_c, 26.0, Color32::from_rgba_unmultiplied(180, 62, 168, 52));
    ui.painter().circle_stroke(
        Pos2::new(art_c.x - 6.0, art_c.y + 4.0),
        18.0,
        Stroke::new(2.0, Color32::from_rgb(0x00, 0xD4, 0xE6)),
    );
    ui.painter().circle_stroke(
        Pos2::new(art_c.x + 8.0, art_c.y - 4.0),
        14.0,
        Stroke::new(1.6, Color32::from_rgb(0xE8, 0x56, 0xC4)),
    );

    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let hey_w = cleartype_text.measure_width(ui, "Hey!", 13.5, CtWeight::SemiBold, cyan, card_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 12.0, card_r.min.y + 18.0),
        "Hey!",
        13.5,
        CtWeight::SemiBold,
        cyan,
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 12.0 + hey_w + 5.0, card_r.min.y + 18.0),
        "It's time to",
        13.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 12.0, card_r.min.y + 37.0),
        "create materials with prompt.",
        13.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );

    let sub_y = card_r.min.y + 64.0;
    let show_r = Rect::from_min_size(Pos2::new((card_r.max.x - 90.0).round(), sub_y - 10.0), Vec2::new(78.0, 20.0));
    let sub_max_w = (show_r.min.x - (card_r.min.x + 12.0) - 6.0).max(40.0);
    let sub_disp = fit_label_ellipsis(
        ui,
        cleartype_text,
        "Describe the sticker you want to generate",
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0xB8, 0xB8, 0xC4),
        card_bg,
        sub_max_w,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 12.0, sub_y),
        &sub_disp,
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0xB8, 0xB8, 0xC4),
        card_bg,
    );
    let show_resp = ui.interact(show_r, egui::Id::NULL.with("ed_stk_ai_showcase_btn"), Sense::click());
    if show_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let show_col = if show_resp.hovered() {
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        cyan
    };
    cleartype_text.paint_center_w(
        ui,
        show_r.center(),
        "✦ Showcase >",
        10.5,
        CtWeight::Medium,
        show_col,
        card_bg,
    );
    if show_resp.clicked() {
        cycle_ai_showcase_prompt(sst);
    }

    let box_r = Rect::from_min_size(
        Pos2::new(card_r.min.x + 12.0, card_r.min.y + 80.0),
        Vec2::new(card_w - 24.0, 58.0),
    );
    let box_bg = Color32::from_rgb(0x16, 0x16, 0x1A);
    ui.painter().rect(
        box_r,
        CornerRadius::same(6),
        box_bg,
        Stroke::new(1.0, Color32::from_rgb(0x2F, 0x30, 0x38)),
        StrokeKind::Inside,
    );
    let shuf_r = Rect::from_min_size(
        Pos2::new((box_r.max.x - 24.0).round(), (box_r.max.y - 24.0).round()),
        Vec2::splat(18.0),
    );
    if sst.ai_prompt.is_empty() {
        let hint_disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            "a cupcake with a cherry on top",
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0x74, 0x76, 0x7C),
            box_bg,
            (box_r.width() - 36.0).max(40.0),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(box_r.min.x + 8.0, box_r.min.y + 15.0),
            &hint_disp,
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0x74, 0x76, 0x7C),
            box_bg,
        );
    }
    let edit_r = Rect::from_min_max(
        Pos2::new(box_r.min.x + 6.0, box_r.min.y + 5.0),
        Pos2::new((shuf_r.min.x - 4.0).max(box_r.min.x + 40.0), box_r.max.y - 5.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
        let mut visuals = ui.style().visuals.clone();
        visuals.extreme_bg_color = Color32::TRANSPARENT;
        visuals.selection.stroke = Stroke::NONE;
        *ui.visuals_mut() = visuals;
        ui.add_sized(
            edit_r.size(),
            egui::TextEdit::multiline(&mut sst.ai_prompt)
                .id_salt("ed_stk_ai_prompt_input")
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::WHITE)
                .frame(egui::Frame::NONE),
        );
    });
    let shuf_resp = ui.interact(shuf_r, egui::Id::NULL.with("ed_stk_ai_shuffle_btn"), Sense::click());
    if shuf_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().text(
        shuf_r.center(),
        Align2::CENTER_CENTER,
        "⇄",
        FontId::new(12.0, FontFamily::Proportional),
        if shuf_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xA4, 0xA4, 0xB2) },
    );
    if shuf_resp.clicked() {
        cycle_ai_showcase_prompt(sst);
    }

    let cred_y = card_r.min.y + 150.0;
    let has_prompt = !sst.ai_prompt.trim().is_empty();
    let needed = if has_prompt { 4u32 } else { 0u32 };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 12.0, cred_y),
        &format!("Credits needed ✦ {needed}"),
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0xA4, 0xA4, 0xB0),
        card_bg,
    );
    let left_lbl = format!("Credits left {} >", state.credits_balance);
    let left_w = cleartype_text.measure_width(
        ui,
        &left_lbl,
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0xA4, 0xA4, 0xB0),
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((card_r.max.x - 12.0 - left_w).round(), cred_y),
        &left_lbl,
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0xA4, 0xA4, 0xB0),
        card_bg,
    );

    let adj_r = Rect::from_min_size(Pos2::new(card_r.min.x + 12.0, card_r.min.y + 166.0), Vec2::new(78.0, 26.0));
    let adj_resp = ui.interact(adj_r, egui::Id::NULL.with("ed_stk_ai_adjust_btn"), Sense::click());
    if adj_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let adj_bg = if sst.ai_adjust_open {
        Color32::from_rgb(0x46, 0x46, 0x50)
    } else if adj_resp.hovered() {
        Color32::from_rgb(0x3D, 0x3D, 0x44)
    } else {
        Color32::from_rgb(0x32, 0x32, 0x38)
    };
    ui.painter().rect_filled(adj_r, CornerRadius::same(6), adj_bg);
    cleartype_text.paint_center_w(
        ui,
        adj_r.center(),
        "≡ Adjust",
        11.0,
        CtWeight::Medium,
        Color32::WHITE,
        adj_bg,
    );
    if adj_resp.clicked() {
        sst.ai_adjust_open = !sst.ai_adjust_open;
    }

    let gen_r = Rect::from_min_size(Pos2::new((card_r.max.x - 94.0).round(), card_r.min.y + 166.0), Vec2::new(82.0, 26.0));
    let gen_resp = ui.interact(gen_r, egui::Id::NULL.with("ed_stk_ai_generate_btn"), Sense::click());
    if gen_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let gen_bg = if has_prompt {
        if gen_resp.hovered() {
            Color32::from_rgb(0xEC, 0xEC, 0xF0)
        } else {
            Color32::WHITE
        }
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xCE)
    };
    ui.painter().rect_filled(gen_r, CornerRadius::same(6), gen_bg);
    cleartype_text.paint_center_w(
        ui,
        gen_r.center(),
        "Generate",
        11.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0x14, 0x14, 0x18),
        gen_bg,
    );
    if gen_resp.clicked() {
        if state.credits_balance < 4 {
            ui_state.show_toast("Insufficient AI sticker credits", now);
        } else {
            let prompt = if has_prompt {
                sst.ai_prompt.trim().to_owned()
            } else {
                AI_STICKER_SHOWCASE_PROMPTS[0].to_owned()
            };
            let motif = if prompt.to_ascii_lowercase().contains("cupcake") {
                StickerVisualMotif::CupcakeCherry
            } else if prompt.to_ascii_lowercase().contains("arrow") {
                StickerVisualMotif::PanahArrow
            } else {
                StickerVisualMotif::HeartSparkle
            };
            let idx = state.next_generated_sticker_id;
            if let Some((png_path, w, h)) =
                ensure_sticker_png(&format!("ai_stk_{idx}"), motif, sst.ai_style.accent_rgb())
            {
                let short = if prompt.chars().count() > 24 {
                    let s: String = prompt.chars().take(21).collect();
                    format!("{s}...")
                } else {
                    prompt.clone()
                };
                let ts = media_import::local_time_hms();
                state.credits_balance = state.credits_balance.saturating_sub(4);
                state.add_generated_sticker_entry(
                    prompt,
                    short.clone(),
                    sst.ai_style,
                    png_path.clone(),
                    ts,
                );
                insert_sticker_png_to_overlay_track(
                    state,
                    ui_state,
                    png_path,
                    format!("{short}.png"),
                    3.0,
                    w,
                    h,
                    &short,
                    now,
                );
            }
        }
    }

    if sst.ai_adjust_open {
        let pop_w = 160.0_f32;
        let pop_h = 118.0_f32;
        let pop_r = Rect::from_min_size(Pos2::new(adj_r.min.x, adj_r.max.y + 4.0), Vec2::new(pop_w, pop_h));
        let pop_bg = Color32::from_rgb(0x28, 0x28, 0x2D);
        egui::Area::new(egui::Id::NULL.with("ed_stk_ai_adjust_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pop_r.min)
            .show(ui.ctx(), |ui| {
                ui.painter().rect(
                    pop_r,
                    CornerRadius::same(8),
                    pop_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                    StrokeKind::Inside,
                );
                for (sidx, &style) in AiStickerStyle::ALL.iter().enumerate() {
                    let sr = Rect::from_min_size(
                        Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (sidx as f32) * 26.5),
                        Vec2::new(pop_w - 12.0, 24.0),
                    );
                    let resp = ui.interact(sr, egui::Id::NULL.with(("ed_stk_ai_style", sidx)), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let active = sst.ai_style == style;
                    let rbg = if resp.hovered() { Color32::from_rgb(0x34, 0x34, 0x3A) } else { pop_bg };
                    if resp.hovered() {
                        ui.painter().rect_filled(sr, CornerRadius::same(5), rbg);
                    }
                    let [ar, ag, ab] = style.accent_rgb();
                    ui.painter().circle_filled(Pos2::new(sr.min.x + 12.0, sr.center().y), 4.0, Color32::from_rgb(ar, ag, ab));
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(sr.min.x + 24.0, sr.center().y),
                        style.label(),
                        11.0,
                        if active { CtWeight::SemiBold } else { CtWeight::Regular },
                        if active { cyan } else { Color32::WHITE },
                        rbg,
                    );
                    if resp.clicked() {
                        sst.ai_style = style;
                        sst.ai_adjust_open = false;
                    }
                }
            });
    }

    let gen_entries = state.generated_stickers.clone();
    if !gen_entries.is_empty() {
        let hist_r = Rect::from_min_max(
            Pos2::new(left_x, (card_r.max.y + 10.0).round()),
            Pos2::new(right_x, (content_rect.max.y - 6.0).max(card_r.max.y + 60.0)),
        );
        let row_pitch = 48.0_f32;
        update_grid_scroll(ui, hist_r, (gen_entries.len() as f32) * row_pitch, &mut sst.ai_scroll_y);

        let mut reinsert: Option<(String, String)> = None;
        let mut del_id: Option<String> = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(hist_r), |ui| {
            ui.set_clip_rect(hist_r);
            let mut ry = (hist_r.min.y - sst.ai_scroll_y).round();
            for (idx, entry) in gen_entries.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(left_x, ry), Vec2::new(card_w, 42.0));
                let del_r = Rect::from_min_size(Pos2::new(rr.max.x - 24.0, rr.center().y - 9.0), Vec2::splat(18.0));
                let add_r = Rect::from_min_size(Pos2::new(del_r.min.x - 24.0, rr.center().y - 9.0), Vec2::splat(18.0));
                let add_resp = ui.interact(add_r.intersect(hist_r), egui::Id::NULL.with(("ed_stk_ai_add", idx)), Sense::click());
                let del_resp = ui.interact(del_r.intersect(hist_r), egui::Id::NULL.with(("ed_stk_ai_del", idx)), Sense::click());
                let rbg = Color32::from_rgb(0x25, 0x25, 0x2A);
                ui.painter().rect_filled(rr, CornerRadius::same(6), rbg);
                paint_sticker_card_artwork(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(rr.min.x + 6.0, rr.min.y + 5.0), Vec2::splat(32.0)),
                    StickerVisualMotif::CupcakeCherry,
                    entry.style.accent_rgb(),
                );
                let tx = rr.min.x + 44.0;
                let max_w = (add_r.min.x - tx - 6.0).max(32.0);
                let t_disp = fit_label_ellipsis(ui, cleartype_text, &entry.title, 10.5, CtWeight::Medium, Color32::WHITE, rbg, max_w);
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, rr.min.y + 14.0), &t_disp, 10.5, CtWeight::Medium, Color32::WHITE, rbg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, rr.min.y + 29.0), entry.style.label(), 9.5, CtWeight::Regular, Color32::from_rgb(0x90, 0x90, 0x9C), rbg);
                ui.painter().circle_filled(add_r.center(), 8.5, if add_resp.hovered() { rgb(EditorPalette::BRAND_CYAN_HOVER) } else { cyan });
                ui.painter().image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);
                let dc = del_r.center();
                let dst = Stroke::new(1.3, if del_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0x94, 0x94, 0xA0) });
                ui.painter().line_segment([Pos2::new(dc.x - 3.0, dc.y - 3.0), Pos2::new(dc.x + 3.0, dc.y + 3.0)], dst);
                ui.painter().line_segment([Pos2::new(dc.x + 3.0, dc.y - 3.0), Pos2::new(dc.x - 3.0, dc.y + 3.0)], dst);
                if add_resp.clicked() {
                    reinsert = Some((entry.png_path.clone(), entry.title.clone()));
                } else if del_resp.clicked() {
                    del_id = Some(entry.id.clone());
                }
                ry += row_pitch;
            }
        });
        if let Some((path, title)) = reinsert {
            insert_sticker_png_to_overlay_track(state, ui_state, path, format!("{title}.png"), 3.0, 160, 160, &title, now);
        } else if let Some(id) = del_id {
            state.remove_generated_sticker_entry(&id);
        }
    }
}

/// Shared 3-column sticker/shape/GIPHY card grid used across `Yours > Favorites`,
/// `Stickers` categories, `Shapes`, and `GIPHY`, supporting live CapCut `10.2.0.4372` WebP
/// thumbnails (`OnlineResourceInfoView.qml`), built-in vector fallbacks, drag-to-timeline,
/// and `SingleCategoryPanel.qml` next-category footer navigation.
#[allow(clippy::too_many_arguments)]
fn paint_sticker_entry_grid<'a>(
    ui: &mut egui::Ui,
    body_r: Rect,
    scrollbar_right_x: f32,
    items: &[StickerGridEntry<'a>],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    mut cleartype_text: Option<&mut ClearTypeTextCache>,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    selected_id: Option<&str>,
    allow_star: bool,
    section_header: Option<StickerGridScrollSection<'_>>,
    mut continuous_nav: Option<StickerGridContinuousNav<'_>>,
    id_salt: &'static str,
) -> (Option<String>, Option<StickerCategorySwitch>) {
    let gap = StickerPanelMetrics::CARD_GAP;
    let cols = 3usize;
    let card_size = (((body_r.width() - gap * ((cols - 1) as f32)) / (cols as f32)).floor())
        .clamp(StickerPanelMetrics::CARD_MIN_SIZE, StickerPanelMetrics::CARD_MAX_SIZE);
    let rows = items.len().div_ceil(cols);
    let header_h = if section_header.is_some() { 22.0 } else { 0.0 };
    let footer_h = if continuous_nav.is_some() { 44.0 } else { 0.0 };
    let total_h = header_h + (rows as f32) * (card_size + gap) + footer_h + 4.0;
    let max_s = (total_h - body_r.height()).max(0.0);

    if let Some(ref mut nav) = continuous_nav
        && *nav.scroll_to_bottom_once
    {
        *scroll_y = max_s;
        *nav.scroll_to_bottom_once = false;
    }

    let mut cat_switch: Option<StickerCategorySwitch> = None;
    let mut scrollbar_interacting = false;

    // Interactive CapCut right-edge slim vertical scrollbar (`4px` rounded pill, `t_2_5` / `t_37_0` / `t_42_5`).
    if max_s > 0.5 && body_r.height() > 28.0 {
        let track_top = (body_r.min.y + 4.0).round();
        let track_bot = (body_r.max.y - 4.0).max(track_top + 20.0).round();
        let track_h = (track_bot - track_top).max(20.0);
        let ratio = (body_r.height() / total_h.max(1.0)).clamp(0.08, 0.95);
        let thumb_h = (track_h * ratio).max(24.0).min(track_h).round();
        let travel = (track_h - thumb_h).max(1.0);
        let sb_x = (scrollbar_right_x - 6.0).max(body_r.max.x + 1.0).round();
        let thumb_y = (track_top + (*scroll_y / max_s).clamp(0.0, 1.0) * travel).round();
        let thumb_vis = Rect::from_min_size(Pos2::new(sb_x, thumb_y), Vec2::new(4.0, thumb_h));
        let sb_hit = Rect::from_min_max(
            Pos2::new(sb_x - 3.0, track_top),
            Pos2::new(sb_x + 7.0, track_bot),
        );
        let sb_resp = ui.interact(
            sb_hit,
            egui::Id::NULL.with((id_salt, "vscroll")),
            Sense::click_and_drag(),
        );
        let sb_down = sb_resp.is_pointer_button_down_on() || sb_resp.dragged();
        if let Some(ref mut nav) = continuous_nav {
            if sb_down && nav.vscroll_drag_offset.is_none() {
                if let Some(p) = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| sb_resp.interact_pointer_pos())
                {
                    *nav.vscroll_drag_offset = if thumb_vis.contains(p) {
                        Some(p.y - thumb_vis.min.y)
                    } else {
                        Some(thumb_h * 0.5)
                    };
                }
            }
            if sb_down || sb_resp.clicked() {
                scrollbar_interacting = true;
                let grab = nav.vscroll_drag_offset.unwrap_or(thumb_h * 0.5);
                if let Some(p) = sb_resp
                    .interact_pointer_pos()
                    .or_else(|| ui.input(|i| i.pointer.latest_pos()))
                {
                    let frac = ((p.y - grab - track_top) / travel).clamp(0.0, 1.0);
                    *scroll_y = (frac * max_s).clamp(0.0, max_s);
                    *nav.overscroll_down = 0.0;
                    *nav.overscroll_up = 0.0;
                }
            }
            if sb_resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                *nav.vscroll_drag_offset = None;
            }
        } else if sb_down || sb_resp.clicked() {
            scrollbar_interacting = true;
            if let Some(p) = sb_resp
                .interact_pointer_pos()
                .or_else(|| ui.input(|i| i.pointer.latest_pos()))
            {
                let frac = ((p.y - thumb_h * 0.5 - track_top) / travel).clamp(0.0, 1.0);
                *scroll_y = (frac * max_s).clamp(0.0, max_s);
            }
        }
        let new_thumb_y = (track_top + (*scroll_y / max_s).clamp(0.0, 1.0) * travel).round();
        let final_thumb = Rect::from_min_size(Pos2::new(sb_x, new_thumb_y), Vec2::new(4.0, thumb_h));
        let sb_col = if sb_resp.hovered() || scrollbar_interacting {
            Color32::from_rgb(0x74, 0x74, 0x7C)
        } else {
            Color32::from_rgb(0x52, 0x52, 0x59)
        };
        ui.painter().rect_filled(final_thumb, CornerRadius::same(2), sb_col);
    }

    // Wheel scroll + CapCut `10.2.0.4372` `SingleCategoryPanel.qml` overscroll category switch.
    if !scrollbar_interacting {
        if let Some(ref mut nav) = continuous_nav {
            let mut scrolled = false;
            if ui.rect_contains_pointer(body_r) {
                let dy = ui.input(|i| i.smooth_scroll_delta.y);
                if dy < -0.1 {
                    scrolled = true;
                    if *scroll_y >= max_s - 0.5 {
                        if let Some(next_c) = nav.next_cat {
                            *nav.overscroll_down += -dy;
                            *nav.overscroll_up = 0.0;
                            *nav.overscroll_at = now;
                            if *nav.overscroll_down >= STICKER_OVERSCROLL_SWITCH_THRESHOLD_PX {
                                cat_switch = Some(StickerCategorySwitch::Next(next_c));
                            } else if !cfg!(test) {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                            }
                        }
                    } else {
                        *scroll_y = (*scroll_y - dy * 0.85).clamp(0.0, max_s);
                        *nav.overscroll_down = 0.0;
                        *nav.overscroll_up = 0.0;
                    }
                } else if dy > 0.1 {
                    scrolled = true;
                    if *scroll_y <= 0.5 {
                        if let Some(prev_c) = nav.prev_cat {
                            *nav.overscroll_up += dy;
                            *nav.overscroll_down = 0.0;
                            *nav.overscroll_at = now;
                            if *nav.overscroll_up >= STICKER_OVERSCROLL_SWITCH_THRESHOLD_PX {
                                cat_switch = Some(StickerCategorySwitch::Prev(prev_c));
                            } else if !cfg!(test) {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                            }
                        }
                    } else {
                        *scroll_y = (*scroll_y - dy * 0.85).clamp(0.0, max_s);
                        *nav.overscroll_down = 0.0;
                        *nav.overscroll_up = 0.0;
                    }
                }
            }
            if !scrolled
                && now > 0.0
                && (*nav.overscroll_down > 0.0 || *nav.overscroll_up > 0.0)
                && (now - *nav.overscroll_at) > STICKER_OVERSCROLL_IDLE_RESET_SECS
            {
                *nav.overscroll_down = 0.0;
                *nav.overscroll_up = 0.0;
            }
            *scroll_y = scroll_y.clamp(0.0, max_s);
        } else {
            update_grid_scroll(ui, body_r, total_h, scroll_y);
        }
    }

    let pull_up_px = continuous_nav
        .as_ref()
        .filter(|n| n.prev_cat.is_some() && *n.overscroll_up > 0.5)
        .map_or(0.0, |n| (*n.overscroll_up * 0.45).clamp(0.0, 28.0).round());
    let pulling_down = continuous_nav
        .as_ref()
        .is_some_and(|n| n.next_cat.is_some() && *n.overscroll_down > 0.5);

    let mut preview_clicked: Option<String> = None;
    let mut preview_state_clicked: Option<StickerPreviewState> = None;
    let mut toggle_fav_id: Option<String> = None;
    let mut insert_entry: Option<StickerDragPayload> = None;
    let tile_bg = {
        let [br, bg_c, bb] = StickerPanelMetrics::CARD_TILE_RGB;
        Color32::from_rgb(br, bg_c, bb)
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
        ui.set_clip_rect(body_r);

        if pull_up_px > 2.0 {
            paint_capcut_loading_dots(
                ui.painter(),
                Pos2::new(body_r.center().x, body_r.min.y + 7.0),
                now,
            );
            if let Some(ct) = cleartype_text.as_deref_mut() {
                ct.paint_center_w(
                    ui,
                    Pos2::new(body_r.center().x, body_r.min.y + 20.0),
                    "Keep scrolling to view more",
                    10.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x7D, 0x7D, 0x85),
                    panel_bg,
                );
            }
        }

        let content_top = (body_r.min.y + pull_up_px - *scroll_y).round();
        if let Some(sec) = section_header {
            let head_y = (content_top + 6.0).round();
            if head_y + 12.0 >= body_r.min.y && head_y - 12.0 <= body_r.max.y {
                if let Some(ct) = cleartype_text.as_deref_mut() {
                    let head_fg = Color32::from_rgb(0xD8, 0xD8, 0xE0);
                    let head_w =
                        ct.measure_width(ui, sec.heading, 11.5, CtWeight::Medium, head_fg, panel_bg);
                    ct.paint_left_center_w(
                        ui,
                        Pos2::new(body_r.min.x, head_y),
                        sec.heading,
                        11.5,
                        CtWeight::Medium,
                        head_fg,
                        panel_bg,
                    );
                    if !matches!(sec.accent, StickerCategoryAccent::None) {
                        paint_sticker_category_accent(
                            ui.painter(),
                            Pos2::new(body_r.min.x + head_w + 10.0, head_y),
                            sec.accent,
                            1.12,
                        );
                    }
                }
            }
        }
        let grid_top = (content_top + header_h).round();

        for (idx, &entry) in items.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let cr = Rect::from_min_size(
                Pos2::new(
                    (body_r.min.x + (col as f32) * (card_size + gap)).round(),
                    (grid_top + (row as f32) * (card_size + gap)).round(),
                ),
                Vec2::splat(card_size),
            );
            if cr.max.y < body_r.min.y - card_size || cr.min.y > body_r.max.y + card_size {
                continue;
            }
            let act_r = Rect::from_min_size(
                Pos2::new((cr.max.x - 22.0).round(), (cr.max.y - 22.0).round()),
                Vec2::splat(18.0),
            );
            let star_r = Rect::from_min_size(
                Pos2::new((act_r.min.x - 22.0).round(), (cr.max.y - 22.0).round()),
                Vec2::splat(18.0),
            );

            let card_vis = cr.intersect(body_r);
            let card_resp = ui.interact(
                card_vis,
                egui::Id::NULL.with((id_salt, "card", idx)),
                Sense::click_and_drag(),
            );
            let act_resp = ui.interact(
                act_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "act", idx)),
                Sense::click(),
            );
            let star_resp = if allow_star {
                Some(ui.interact(
                    star_r.intersect(body_r),
                    egui::Id::NULL.with((id_salt, "star", idx)),
                    Sense::click(),
                ))
            } else {
                None
            };

            let hovered = card_resp.hovered()
                || act_resp.hovered()
                || star_resp.as_ref().is_some_and(egui::Response::hovered);
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let eid = entry.id();
            let hover_scrub_frac = if hovered && ui_state.dragging_sticker_item.is_none() {
                ui.input(|i| i.pointer.hover_pos())
                    .map(|p| ((p.x - cr.min.x) / cr.width().max(1.0)).clamp(0.0, 1.0))
            } else {
                None
            };
            let hover_preview_active = hover_scrub_frac.is_some() && state.timeline.preview_axis;
            let active_preview_elapsed = ui_state
                .previewing_sticker
                .as_ref()
                .filter(|p| p.id == eid)
                .map(|p| (now - p.started_at).max(0.0));
            let is_custom_shape_card = matches!(
                entry,
                StickerGridEntry::Builtin(spec)
                    if matches!(
                        spec.motif,
                        StickerVisualMotif::ShapeOutline(::timeline::StickerShapeKind::AnchorBox)
                    )
            );
            let card_anim_elapsed = if let Some(frac) = hover_scrub_frac {
                let dur = match entry {
                    StickerGridEntry::Live(e) => e.default_duration_secs.max(1.0),
                    StickerGridEntry::Builtin(s) => s.default_duration_secs.max(1.0),
                };
                if state.timeline.preview_axis && !is_custom_shape_card {
                    let scrub_t = f64::from(frac) * dur;
                    let mut hp = entry.to_preview_state(now);
                    hp.scrub_secs = Some(scrub_t);
                    ui_state.hover_preview_sticker = Some(hp);
                    Some(scrub_t)
                } else {
                    Some(now.max(0.0))
                }
            } else {
                active_preview_elapsed
            };
            let is_shape_card = matches!(
                entry,
                StickerGridEntry::Builtin(spec)
                    if matches!(spec.motif, StickerVisualMotif::ShapeOutline(_))
            );
            let is_selected = selected_id == Some(eid) || active_preview_elapsed.is_some();
            // Exact CapCut `10.2.0.4372` `FundamentalShapeInfoView.qml`: `LVColor.Fill_Background_Level5` (`#3B3B3B`).
            let card_bg = if is_shape_card {
                Color32::from_rgb(0x3B, 0x3B, 0x3B)
            } else {
                tile_bg
            };
            ui.painter().rect_filled(
                cr,
                CornerRadius::same(StickerPanelMetrics::CARD_CORNER_RADIUS),
                card_bg,
            );

            let art_r = cr.shrink(StickerPanelMetrics::CARD_ART_INSET);
            match entry {
                StickerGridEntry::Live(live_e) => {
                    let animated_tex = card_anim_elapsed.and_then(|elapsed| {
                        let anim_p = live_e.anim_path.as_deref()?;
                        let res = with_sticker_anim_cache(ui.ctx(), |ac| {
                            ac.sample_frame(ui.ctx(), &live_e.effect_id, anim_p, elapsed)
                        });
                        if let Some((tex, sz, is_multi)) = res {
                            if is_multi && hovered && !state.timeline.preview_axis && !cfg!(test) {
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_millis(33));
                            }
                            Some((tex, sz))
                        } else {
                            None
                        }
                    });
                    let thumb = animated_tex.or_else(|| {
                        with_sticker_texture_cache(ui.ctx(), |cache| {
                            cache.get_or_request_thumb(
                                ui.ctx(),
                                &live_e.effect_id,
                                &live_e.thumb_path,
                            )
                        })
                    });
                    if let Some((tex, [tw, th])) = thumb {
                        // Exact `OnlineResourceInfoView.qml` `Image.PreserveAspectFit`.
                        let aw = art_r.width().max(1.0);
                        let ah = art_r.height().max(1.0);
                        let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
                        let (dw, dh) = if aspect >= aw / ah {
                            (aw, (aw / aspect).max(1.0))
                        } else {
                            ((ah * aspect).max(1.0), ah)
                        };
                        let dst = Rect::from_center_size(art_r.center(), Vec2::new(dw, dh));
                        ui.painter().image(tex.id(), dst, uv, Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(
                            art_r.shrink(8.0),
                            CornerRadius::same(6),
                            Color32::from_rgb(0x36, 0x36, 0x3C),
                        );
                    }
                }
                StickerGridEntry::Builtin(spec) => {
                    paint_sticker_card_artwork(ui.painter(), art_r, spec.motif, spec.accent_rgb);
                }
            }

            // CapCut `10.2.0.4372` yellow `#F2C921` vertical `previewLine`:
            // tracks hover pointer X live (`frame_002.png`), or sweeps smoothly while click-previewing (`frame_006.png`).
            if hover_preview_active
                && let Some(frac) = hover_scrub_frac
            {
                let sweep_x = (cr.min.x + cr.width() * frac).clamp(cr.min.x + 1.5, cr.max.x - 1.5);
                ui.painter().vline(
                    sweep_x.round(),
                    (cr.min.y + 1.5)..=(cr.max.y - 1.5),
                    Stroke::new(1.5, Color32::from_rgb(0xF2, 0xC9, 0x21)),
                );
            } else if let Some(elapsed) = active_preview_elapsed {
                let dur = ui_state
                    .previewing_sticker
                    .as_ref()
                    .map_or(3.0, |p| p.duration_secs.max(0.5));
                let frac = ((elapsed % dur) / dur) as f32;
                let sweep_x = (cr.min.x + cr.width() * frac).clamp(cr.min.x + 1.5, cr.max.x - 1.5);
                ui.painter().vline(
                    sweep_x.round(),
                    (cr.min.y + 1.5)..=(cr.max.y - 1.5),
                    Stroke::new(1.5, Color32::from_rgb(0xF2, 0xC9, 0x21)),
                );
                if !cfg!(test) && ui.input(|i| i.focused) {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(33));
                }
            }

            let border_stroke = if is_selected {
                Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN))
            } else if hovered {
                Stroke::new(1.0, Color32::from_rgb(0x4C, 0x4C, 0x54))
            } else {
                Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x38))
            };
            ui.painter().rect_stroke(
                cr,
                CornerRadius::same(StickerPanelMetrics::CARD_CORNER_RADIUS),
                border_stroke,
                StrokeKind::Inside,
            );

            let is_fav = state.is_sticker_favorite(eid);
            let downloaded = state.is_sticker_downloaded(eid);
            if is_shape_card {
                // Fundamental Shapes are built-in local vectors (never show a `↓` download circle
                // at rest; paint the cyan `+` quick-add button cleanly on hover/select).
                if hovered || is_selected {
                    let bcol = if act_resp.hovered() {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(act_r.center(), 9.0, bcol);
                    ui.painter().image(editor_icons.media_card_add.id(), act_r, uv, Color32::WHITE);
                }
            } else {
                paint_catalog_card_overlay_controls(
                    ui.painter(),
                    cr,
                    star_r,
                    act_r,
                    editor_icons,
                    uv,
                    entry.pro(),
                    allow_star,
                    is_fav,
                    downloaded,
                    hovered,
                    is_selected,
                    act_resp.hovered(),
                );
            }

            if card_resp.dragged()
                && ui_state.dragging_sticker_item.is_none()
                && card_resp.drag_delta().length() > 4.0
            {
                ui_state.hover_preview_sticker = None;
                ui_state.previewing_sticker = None;
                ui_state.dragging_sticker_item = Some(entry.to_drag_payload());
                preview_clicked = Some(eid.to_owned());
            } else if star_resp.as_ref().is_some_and(egui::Response::clicked) {
                toggle_fav_id = Some(eid.to_owned());
            } else if act_resp.clicked() || card_resp.double_clicked() {
                ui_state.hover_preview_sticker = None;
                ui_state.previewing_sticker = None;
                insert_entry = Some(entry.to_drag_payload());
                preview_clicked = Some(eid.to_owned());
            } else if card_resp.clicked() {
                preview_clicked = Some(eid.to_owned());
                preview_state_clicked = Some(entry.to_preview_state(now));
            }

            if let Some(sr) = star_resp {
                sr.on_hover_text(if is_fav { "Remove from Favorites" } else { "Add to Favorites" });
            }
            act_resp.on_hover_text("Add to track");
            card_resp.on_hover_text(if entry.pro() {
                format!("{} (Pro)", entry.title())
            } else {
                entry.title().to_owned()
            });
        }

        // Exact CapCut `10.2.0.4372` `SingleCategoryPanel.qml` bottom footer:
        // `loading_more.gif` (`15×11.5px`) dual cyan/pink dots + `"Keep scrolling to view more"`
        // (`pc_material_scroll_next`, `LVFont.OverlineRegular10`, `LVColor.Grey1`), or
        // `"No more results"` (`pc_no_more`) on the last category (`t_38_5`, `t_40_5`, `en.po`).
        if let Some(ref nav) = continuous_nav {
            let fy = (grid_top + (rows as f32) * (card_size + gap) + 4.0).round();
            let fr = Rect::from_min_size(Pos2::new(body_r.min.x, fy), Vec2::new(body_r.width(), 38.0));
            if fr.max.y >= body_r.min.y && fr.min.y <= body_r.max.y {
                if let Some(next_c) = nav.next_cat {
                    let fresp = ui.interact(
                        fr.intersect(body_r),
                        egui::Id::NULL.with((id_salt, "next_cat")),
                        Sense::click(),
                    );
                    let show_dots = pulling_down;
                    if show_dots {
                        paint_capcut_loading_dots(
                            ui.painter(),
                            Pos2::new(fr.center().x, fy + 8.0),
                            now,
                        );
                    }
                    let text_y = if show_dots { fy + 24.0 } else { fy + 16.0 };
                    let fg = if fresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0x7D, 0x7D, 0x85)
                    };
                    if let Some(ct) = cleartype_text.as_deref_mut() {
                        ct.paint_center_w(
                            ui,
                            Pos2::new(fr.center().x, text_y),
                            "Keep scrolling to view more",
                            10.0,
                            CtWeight::Regular,
                            fg,
                            panel_bg,
                        );
                    }
                    if fresp.clicked() && cat_switch.is_none() {
                        cat_switch = Some(StickerCategorySwitch::Next(next_c));
                    }
                } else if let Some(ct) = cleartype_text.as_deref_mut() {
                    ct.paint_center_w(
                        ui,
                        Pos2::new(fr.center().x, fy + 16.0),
                        "No more results",
                        10.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0x6E, 0x6E, 0x76),
                        panel_bg,
                    );
                }
            }
        }
    });

    if let Some(fid) = toggle_fav_id {
        state.toggle_favorite_sticker(&fid);
    } else if let Some(payload) = insert_entry {
        let playhead = state.timeline_playhead_secs;
        let _ = drop_sticker_payload_on_timeline(payload, playhead, state, ui_state, now);
    } else if let Some(preview_st) = preview_state_clicked {
        state.is_playing = false;
        state.selected_media_id = None;
        ui_state.previewing_sticker = Some(preview_st);
    }

    (preview_clicked, cat_switch)
}
