//! CapCut Desktop 10.0 `Media > Library` (`OnlineMediaPanelView.qml` + `OnlineMediaGridView.qml`
//! + `OnlineMediaInfoView.qml`) and synced `Media > Yours > Favorites` panel UI.
//!
//! Features 1:1 CapCut parity:
//! - All 9 `Media > Library` categories (`Trending`, `Christmas&New Year`, `Green Screen`,
//!   `Background`, `Intro&End`, `Transitions`, `Scenery`, `Atmosphere`, `Life`)
//! - Live `24px` search bar (`"People are searching people"`) + `[funnel v]` (`All` / `Commercial`)
//! - Scrollable section heading + fixed `120×80` (`3:2`) card grid (`16px` col gap, `12px` row gap)
//! - Exact CapCut `Image.PreserveAspectFit` on `#3B3B3B` `r=8` cards (edge-to-edge `3:2` photos,
//!   `6px` `#3B3B3B` letterbox on `16:9` videos, `#3B3B3B` pillarbox on `9:16` portrait media)
//! - Top-left VIP gem badge, top-right drop-shadowed white `10px` Video `MM:SS` duration text
//!   (`OnlineMediaInfoView.qml:27-50`, no opaque box), flush-right `6px` `#828282` scrollbar
//! - Hover yellow vertical scrub axis (`#F2C921`), bottom-right `[☆]/[★]` golden-yellow favorite
//!   toggle synced live with `Media > Yours > Favorites`, and cyan `[+]` Add-to-Track button
//! - Full drag-to-timeline with cyan-bordered landscape drag preview, dark teal `#0D5B63`
//!   Timeline drop preview, immediate full-resolution Player render, and background video
//!   filmstrip/waveform enrichment.

use std::sync::atomic::{AtomicU64, Ordering};

use capcut_core::editor::{EditorPalette, MediaAssetKind, MediaTreeChild, MediaTreeGroup};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
};
use ::timeline::EditorWorkspaceState;

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::media_import::{self, MediaImportEvent};

use super::bubble_catalog_win::paint_catalog_loading_skeleton_grid;
use super::font_preview_wic::decode_image_rgba_fitted;
use super::media_library_catalog_win::{
    capcut_library_catalog, decode_library_thumbnail_rgba, try_capcut_library_catalog,
    with_library_thumb_cache, CapCutLibraryEntry,
};
use super::media_panel::{
    compute_rounded_vline_y_inset, paint_rounded_corner_spandrel_mask, MEDIA_PREVIEW_AXIS_COLOR,
};
use super::text_effects_ui::paint_star_glyph;
use super::{paint_lv_menu_surface, EditorUiState, MediaDragCandidate};

/// Ephemeral drag snapshot visual metadata for CapCut `OnlineMediaInfoView.qml` landscape card drag.
#[derive(Debug, Clone, Copy)]
pub struct LibraryDragVisual {
    pub size: Vec2,
    pub is_vip: bool,
    pub is_fav: bool,
}

/// Persistent ephemeral UI state for `Media > Library` and `Media > Yours > Favorites`.
#[derive(Clone, Default)]
pub(super) struct MediaLibraryUiState {
    pub query: String,
    pub commercial_only: bool,
    pub filter_popup_open: bool,
    pub scroll_y: f32,
    pub last_category: Option<MediaTreeChild>,
    pub favorites_scroll_y: f32,
}

/// Temp egui storage ID for `MediaLibraryUiState` (also usable by deterministic UI tests).
pub(super) fn media_library_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_media_library_ui_state")
}

/// High-bit synthetic job ID space so Library video enrichment never collides with `media_import`.
static NEXT_LIBRARY_ENRICH_JOB_ID: AtomicU64 = AtomicU64::new(0x4000_0000_0000_0001);

/// Renders CapCut 10.0 `Media > Library` right-hand content pane (`OnlineMediaPanelView.qml`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_media_library_panel(
    ui: &mut egui::Ui,
    inner: Rect,
    category: MediaTreeChild,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let st_id = media_library_ui_state_id();
    let mut lst = ui
        .ctx()
        .data(|d| d.get_temp::<MediaLibraryUiState>(st_id))
        .unwrap_or_default();

    if lst.last_category != Some(category) {
        lst.last_category = Some(category);
        lst.scroll_y = 0.0;
        lst.filter_popup_open = false;
    }

    // Exact CapCut 10.0 `OnlineMediaPanelView.qml:61-94`: `topMargin: 12`, `height: 24`, `8px` gap.
    let top_y = inner.min.y.round();
    let bar_h = 24.0_f32;

    // 1. Right `[funnel v]` filter button (`All` / `Commercial`).
    let flt_rect = Rect::from_min_size(
        Pos2::new((inner.max.x - 32.0).round(), top_y),
        Vec2::new(32.0, bar_h),
    );

    // 2. Left Search input (`"People are searching people"`).
    let search_max_x = (flt_rect.min.x - 8.0).max(inner.min.x + 80.0);
    let search_rect = Rect::from_min_size(
        Pos2::new(inner.min.x.round(), top_y),
        Vec2::new((search_max_x - inner.min.x).max(60.0).round(), bar_h),
    );
    paint_library_search_box(
        ui,
        search_rect,
        &mut lst.query,
        "People are searching people",
        editor_icons,
        cleartype_text,
        uv,
    );

    // 3. Filter catalog entries for current category (or cross-category search when typing).
    let q_trimmed = lst.query.trim().to_ascii_lowercase();
    let heading_label = if q_trimmed.is_empty() {
        category.label()
    } else {
        "Search results"
    };

    let catalog_opt = if cfg!(test) {
        Some(capcut_library_catalog())
    } else {
        try_capcut_library_catalog(ui.ctx())
    };

    // 4. Scrollable viewport (`OnlineMediaPanelView.qml:319` `anchors.topMargin: 4`), extending
    //    flush to the right/bottom panel edges so CapCut's `6px` scrollbar sits at `rightMargin: 2`
    //    and the category heading scrolls naturally off the top when scrolling down.
    let grid_rect = Rect::from_min_max(
        Pos2::new(inner.min.x, (search_rect.max.y + 4.0).round()),
        Pos2::new(inner.max.x + 10.0, inner.max.y + 10.0),
    );
    if let Some(catalog) = catalog_opt {
        let source_slice: &[CapCutLibraryEntry] = if q_trimmed.is_empty() {
            catalog.entries_for(category)
        } else {
            catalog.all_unique()
        };
        let filtered: Vec<&CapCutLibraryEntry> = source_slice
            .iter()
            .filter(|e| !lst.commercial_only || e.commercial_free)
            .filter(|e| {
                q_trimmed.is_empty()
                    || e.title.to_ascii_lowercase().contains(&q_trimmed)
                    || e.category.label().to_ascii_lowercase().contains(&q_trimmed)
            })
            .collect();

        if filtered.is_empty() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner.min.x.round(), (grid_rect.min.y + 14.0).round()),
                heading_label,
                11.5,
                CtWeight::Regular,
                Color32::from_rgb(0xD4, 0xD4, 0xDA),
                panel_bg,
            );
            let empty_msg = if !q_trimmed.is_empty() {
                "No matching videos or photos"
            } else if lst.commercial_only {
                "No commercial items in this category"
            } else {
                "No items in this category yet"
            };
            cleartype_text.paint_center_w(
                ui,
                grid_rect.center().round(),
                empty_msg,
                11.5,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_MUTED),
                panel_bg,
            );
        } else {
            show_library_card_grid(
                ui,
                grid_rect,
                Some(heading_label),
                &filtered,
                &mut lst.scroll_y,
                lst.filter_popup_open,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
                "ed_lib_grid",
            );
        }
    } else {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(inner.min.x.round(), (grid_rect.min.y + 14.0).round()),
            heading_label,
            11.5,
            CtWeight::Regular,
            Color32::from_rgb(0xD4, 0xD4, 0xDA),
            panel_bg,
        );
        let (_, card_w, card_h, col_gap, row_gap) = compute_library_grid_metrics(grid_rect.width());
        let skel_rect = Rect::from_min_max(
            Pos2::new(grid_rect.min.x, (grid_rect.min.y + LIBRARY_HEADING_BLOCK_H).round()),
            grid_rect.max,
        );
        paint_catalog_loading_skeleton_grid(ui, skel_rect, card_w, card_h, col_gap, row_gap, false);
    }

    // 6. Funnel button + floating `All / Commercial` dropdown painted last so it sits above cards.
    paint_commercial_filter_button_and_popup(
        ui,
        flt_rect,
        &mut lst.filter_popup_open,
        &mut lst.commercial_only,
        &mut ui_state.media_click_over_popup,
        editor_icons,
        cleartype_text,
        uv,
        "ed_lib_flt",
    );

    ui.ctx().data_mut(|d| d.insert_temp(st_id, lst));
}

/// Renders CapCut 10.0 `Media > Yours > Favorites` (`media_1797918510436_1041220b.png`), synced
/// live with starred items from `Media > Library` plus the top-right `[funnel v]` (`All / Commercial`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_media_favorites_panel(
    ui: &mut egui::Ui,
    inner: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let st_id = media_library_ui_state_id();
    let mut lst = ui
        .ctx()
        .data(|d| d.get_temp::<MediaLibraryUiState>(st_id))
        .unwrap_or_default();

    let flt_rect = Rect::from_min_size(
        Pos2::new((inner.max.x - 32.0).round(), inner.min.y.round()),
        Vec2::new(32.0, 24.0),
    );

    let grid_rect = Rect::from_min_max(
        Pos2::new(inner.min.x, (flt_rect.max.y + 8.0).round()),
        Pos2::new(inner.max.x + 10.0, inner.max.y + 10.0),
    );

    let (fav_entries, fav_loading): (Vec<&CapCutLibraryEntry>, bool) =
        if state.favorite_library_ids.is_empty() {
            (Vec::new(), false)
        } else {
            let catalog_opt = if cfg!(test) {
                Some(capcut_library_catalog())
            } else {
                try_capcut_library_catalog(ui.ctx())
            };
            match catalog_opt {
                Some(catalog) => (
                    catalog
                        .all_unique()
                        .iter()
                        .filter(|e| state.is_library_item_favorite(&e.effect_id))
                        .filter(|e| !ui_state.favorites_filter_commercial || e.commercial_free)
                        .collect(),
                    false,
                ),
                None => (Vec::new(), true),
            }
        };

    if fav_loading {
        let (_, card_w, card_h, col_gap, row_gap) = compute_library_grid_metrics(grid_rect.width());
        paint_catalog_loading_skeleton_grid(ui, grid_rect, card_w, card_h, col_gap, row_gap, false);
    } else if fav_entries.is_empty() {
        // Exact CapCut 10.0 `NewLoadTipPanel.qml:258-389`: `topMargin: 80` below `menuBar` (clamped
        // cleanly for short panels), `48×48` icon, `4px` gap to `SubtitleRegular11` grey + cyan link.
        let icon_top = (grid_rect.min.y + 64.0)
            .min((grid_rect.center().y - 34.0).max(grid_rect.min.y + 16.0))
            .round();
        let muted_fg = Color32::from_rgb(0x8E, 0x8E, 0x94);
        let cyan_fg = rgb(EditorPalette::BRAND_CYAN);
        if ui_state.favorites_filter_commercial {
            ui.painter().image(
                editor_icons.media_common_empty.id(),
                Rect::from_min_size(
                    Pos2::new((inner.center().x - 22.0).round(), icon_top),
                    Vec2::splat(44.0),
                ),
                uv,
                Color32::WHITE,
            );
            let text_y = (icon_top + 44.0 + 14.0).round();
            let prefix = "No commercial materials. ";
            let link = "Show all";
            let pw = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, panel_bg);
            let lw = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Regular, cyan_fg, panel_bg);
            let start_x = (inner.center().x - (pw + lw) * 0.5).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(start_x, text_y),
                prefix,
                11.0,
                CtWeight::Regular,
                muted_fg,
                panel_bg,
            );
            let link_rect = Rect::from_min_size(
                Pos2::new((start_x + pw).round(), (text_y - 8.0).round()),
                Vec2::new(lw, 16.0),
            );
            let link_resp = ui.interact(link_rect, egui::Id::NULL.with("ed_fav_show_all"), Sense::click());
            if link_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((start_x + pw).round(), text_y),
                link,
                11.0,
                CtWeight::Regular,
                cyan_fg,
                panel_bg,
            );
            if link_resp.clicked() {
                ui_state.favorites_filter_commercial = false;
            }
        } else {
            ui.painter().image(
                editor_icons.favorites_empty_box.id(),
                Rect::from_min_size(
                    Pos2::new((inner.center().x - 20.0).round(), icon_top),
                    Vec2::new(40.0, 34.0),
                ),
                uv,
                Color32::WHITE,
            );
            let text_y = (icon_top + 34.0 + 14.0).round();
            let prefix = "Your favorite items will appear here. ";
            let link = "Go to Library";
            let pw = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, panel_bg);
            let lw = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Regular, cyan_fg, panel_bg);
            let start_x = (inner.center().x - (pw + lw) * 0.5).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(start_x, text_y),
                prefix,
                11.0,
                CtWeight::Regular,
                muted_fg,
                panel_bg,
            );
            let link_rect = Rect::from_min_size(
                Pos2::new((start_x + pw).round(), (text_y - 8.0).round()),
                Vec2::new(lw, 16.0),
            );
            let link_resp = ui.interact(link_rect, egui::Id::NULL.with("ed_fav_go_lib"), Sense::click());
            if link_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((start_x + pw).round(), text_y),
                link,
                11.0,
                CtWeight::Regular,
                cyan_fg,
                panel_bg,
            );
            if link_resp.clicked() {
                if !state.is_group_expanded(MediaTreeGroup::Library) {
                    state.toggle_group(MediaTreeGroup::Library);
                }
                state.selected_tree_child = MediaTreeChild::Trending;
            }
        }
    } else {
        show_library_card_grid(
            ui,
            grid_rect,
            None,
            &fav_entries,
            &mut lst.favorites_scroll_y,
            ui_state.favorites_filter_open,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
            "ed_fav_lib_grid",
        );
    }

    paint_commercial_filter_button_and_popup(
        ui,
        flt_rect,
        &mut ui_state.favorites_filter_open,
        &mut ui_state.favorites_filter_commercial,
        &mut ui_state.media_click_over_popup,
        editor_icons,
        cleartype_text,
        uv,
        "ed_fav_flt",
    );

    ui.ctx().data_mut(|d| d.insert_temp(st_id, lst));
}

/// Exact CapCut 10.0 `OnlineMediaPanelView.qml:322-323` card dimensions & spacing
/// (`itemWidth: 120`, `itemHeight: 80`, `16px` horizontal gap, `12px` vertical gap).
pub(super) const LIBRARY_CARD_W: f32 = 120.0;
pub(super) const LIBRARY_CARD_H: f32 = 80.0;
pub(super) const LIBRARY_COL_GAP: f32 = 16.0;
pub(super) const LIBRARY_ROW_GAP: f32 = 12.0;
pub(super) const LIBRARY_HEADING_BLOCK_H: f32 = 33.0;
pub(super) const LIBRARY_CARD_BACKING_BG: Color32 = Color32::from_rgb(0x3B, 0x3B, 0x3B);

/// Computes grid `(cols, card_w, card_h, col_gap, row_gap)` matching CapCut 10.0
/// `OnlineMediaPanelView.qml` (`120×80` fixed `3:2` cards, `16px` col gap, `12px` row gap;
/// 2 columns at standard pane width, automatically expanding to 3+ columns when widened).
#[must_use]
pub(super) fn compute_library_grid_metrics(grid_w: f32) -> (usize, f32, f32, f32, f32) {
    let col_gap = LIBRARY_COL_GAP;
    let row_gap = LIBRARY_ROW_GAP;
    let usable_w = (grid_w - 12.0).max(88.0);
    if usable_w < LIBRARY_CARD_W {
        let card_w = usable_w.floor().max(80.0);
        let card_h = (card_w * LIBRARY_CARD_H / LIBRARY_CARD_W).round().max(54.0);
        (1, card_w, card_h, col_gap, row_gap)
    } else {
        let cols = (((usable_w + col_gap) / (LIBRARY_CARD_W + col_gap)).floor() as usize).clamp(1, 8);
        (cols, LIBRARY_CARD_W, LIBRARY_CARD_H, col_gap, row_gap)
    }
}

/// Computes exact CapCut `Image.PreserveAspectFit` destination rect centered inside `card_rect`:
/// - `3:2` (`1.50`) photos fill `120×80` edge-to-edge cleanly
/// - `16:9` (`1.78`) videos center with crisp `~6px` `#3B3B3B` top & bottom letterbox strips
/// - `9:16` / `2:3` portrait media centers with crisp `#3B3B3B` left & right pillarboxes.
#[must_use]
pub(super) fn compute_aspect_fit_rect(card_rect: Rect, tex_size: Vec2) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || !card_rect.is_positive() {
        return card_rect;
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let card_aspect = card_rect.width() / card_rect.height().max(1.0);
    if (tex_aspect - card_aspect).abs() < 0.02 {
        return card_rect;
    }
    let (fit_w, fit_h) = if tex_aspect > card_aspect {
        let w = card_rect.width();
        let h = (w / tex_aspect).round().clamp(14.0, card_rect.height());
        (w, h)
    } else {
        let h = card_rect.height();
        let w = (h * tex_aspect).round().clamp(14.0, card_rect.width());
        (w, h)
    };
    let min_x = (card_rect.center().x - fit_w * 0.5).round();
    let min_y = (card_rect.center().y - fit_h * 0.5).round();
    Rect::from_min_size(Pos2::new(min_x, min_y), Vec2::new(fit_w, fit_h))
}

#[allow(clippy::too_many_arguments)]
fn show_library_card_grid(
    ui: &mut egui::Ui,
    grid_rect: Rect,
    section_heading: Option<&str>,
    entries: &[&CapCutLibraryEntry],
    scroll_y: &mut f32,
    popup_open: bool,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    id_prefix: &'static str,
) {
    if !grid_rect.is_positive() {
        return;
    }

    let heading_block_h = if section_heading.is_some() {
        LIBRARY_HEADING_BLOCK_H
    } else {
        0.0
    };
    let (cols, card_w, card_h, col_gap, row_gap) = compute_library_grid_metrics(grid_rect.width());
    let rows = entries.len().div_ceil(cols);
    let content_h = if rows == 0 {
        heading_block_h
    } else {
        heading_block_h + (rows as f32) * card_h + ((rows - 1) as f32) * row_gap + 14.0
    };
    let max_scroll = (content_h - grid_rect.height()).max(0.0);

    if !popup_open && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grid_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = (*scroll_y).clamp(0.0, max_scroll);
    }

    let mut pending_add: Option<(&CapCutLibraryEntry, Option<TextureHandle>)> = None;
    let mut pending_toggle_fav: Option<String> = None;
    let mut pending_drag: Option<(&CapCutLibraryEntry, Option<TextureHandle>, Pos2, Vec2, bool)> = None;
    let mut pending_tooltip: Option<(Pos2, &'static str)> = None;

    let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());

    let grid_ctx = ui.ctx().clone();
    ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
        ui.set_clip_rect(grid_rect);

        if let Some(heading_label) = section_heading {
            let hy = (grid_rect.min.y + 14.0 - *scroll_y).round();
            if hy > grid_rect.min.y - 20.0 && hy < grid_rect.max.y + 20.0 {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(grid_rect.min.x.round(), hy),
                    heading_label,
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xD4, 0xD4, 0xDA),
                    panel_bg,
                );
            }
        }

        with_library_thumb_cache(&grid_ctx, |thumb_cache| {
            for (idx, &entry) in entries.iter().enumerate() {
                let row = idx / cols;
                let col = idx % cols;
                let x = (grid_rect.min.x + (col as f32) * (card_w + col_gap)).round();
                let y = (grid_rect.min.y + heading_block_h + (row as f32) * (card_h + row_gap)
                    - *scroll_y)
                    .round();
                let card_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));

                // Skip cards completely outside the visible scroll viewport.
                if card_rect.max.y < grid_rect.min.y - 24.0
                    || card_rect.min.y > grid_rect.max.y + 24.0
                {
                    continue;
                }

                let thumb_tex = thumb_cache.get_or_request(ui.ctx(), entry);
                let is_fav = state.is_library_item_favorite(&entry.effect_id);

                // Bottom-right `[☆/★]` + cyan `[+]` overlay circles (`22×22`, `6px` gap, `5px` inset).
                let add_rect = Rect::from_min_size(
                    Pos2::new((card_rect.max.x - 5.0 - 22.0).round(), (card_rect.max.y - 5.0 - 22.0).round()),
                    Vec2::splat(22.0),
                );
                let star_rect = Rect::from_min_size(
                    Pos2::new((add_rect.min.x - 6.0 - 22.0).round(), add_rect.min.y),
                    Vec2::splat(22.0),
                );

                let card_vis = card_rect.intersect(grid_rect);
                let star_vis = star_rect.intersect(grid_rect);
                let add_vis = add_rect.intersect(grid_rect);

                let over_star = pointer_pos.is_some_and(|p| star_vis.is_positive() && star_vis.contains(p));
                let over_add = pointer_pos.is_some_and(|p| add_vis.is_positive() && add_vis.contains(p));

                let card_sense = if card_vis.is_positive() && !popup_open && !over_star && !over_add {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                };
                let card_resp = ui.interact(
                    if card_vis.is_positive() { card_vis } else { Rect::NOTHING },
                    egui::Id::NULL.with((id_prefix, "card", entry.effect_id.as_str(), idx)),
                    card_sense,
                );
                let star_resp = ui.interact(
                    if star_vis.is_positive() && !popup_open { star_vis } else { Rect::NOTHING },
                    egui::Id::NULL.with((id_prefix, "star", entry.effect_id.as_str(), idx)),
                    if star_vis.is_positive() && !popup_open { Sense::click() } else { Sense::hover() },
                );
                let add_resp = ui.interact(
                    if add_vis.is_positive() && !popup_open { add_vis } else { Rect::NOTHING },
                    egui::Id::NULL.with((id_prefix, "add", entry.effect_id.as_str(), idx)),
                    if add_vis.is_positive() && !popup_open { Sense::click() } else { Sense::hover() },
                );

                let card_hovered = !popup_open
                    && ui_state.dragging_media_id.is_none()
                    && (card_resp.hovered() || star_resp.hovered() || add_resp.hovered());
                if card_hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                // 1. Paint card surface + media artwork (`#3B3B3B` `r=8` backing, `Image.PreserveAspectFit`).
                paint_library_card_artwork(
                    ui,
                    card_rect,
                    entry,
                    thumb_tex.as_ref(),
                    panel_bg,
                    cleartype_text,
                );

                // 2. Top-left VIP gem badge (`editor_icons.voiceover_vip_subscribed`, `14×14`).
                if entry.is_vip {
                    let vip_rect = Rect::from_min_size(
                        Pos2::new((card_rect.min.x + 5.0).round(), (card_rect.min.y + 5.0).round()),
                        Vec2::splat(14.0),
                    );
                    ui.painter().image(
                        editor_icons.voiceover_vip_subscribed.id(),
                        vip_rect,
                        uv,
                        Color32::WHITE,
                    );
                }

                // 3. Top-right Video duration text (`OnlineMediaInfoView.qml:17-50`: `LVFont.OverlineRegular10`,
                //    `topMargin: 4`, `rightMargin: 8`, crisp white with soft transparent DropShadow, NO box).
                if entry.kind == MediaAssetKind::Video {
                    let dur_str = entry.format_duration_badge();
                    let dur_pos = Pos2::new(
                        (card_rect.max.x - 6.0).round(),
                        (card_rect.min.y + 4.0).round(),
                    );
                    let dur_font = FontId::new(10.0, FontFamily::Proportional);
                    let shadow_col = Color32::from_rgba_unmultiplied(0, 0, 0, 128);
                    for (dx, dy) in [(-0.8_f32, 0.0_f32), (0.8, 0.0), (0.0, -0.8), (0.0, 0.8), (0.0, 1.0)] {
                        ui.painter().text(
                            Pos2::new(dur_pos.x + dx, dur_pos.y + dy),
                            Align2::RIGHT_TOP,
                            &dur_str,
                            dur_font.clone(),
                            shadow_col,
                        );
                    }
                    ui.painter().text(
                        dur_pos,
                        Align2::RIGHT_TOP,
                        &dur_str,
                        dur_font,
                        Color32::WHITE,
                    );
                }

                // 4. Hover overlay: CapCut yellow vertical preview line (`#F2C921`) + `[☆/★]` + cyan `[+]`.
                if card_hovered {
                    if let Some(p) = pointer_pos
                        && card_rect.contains(p)
                    {
                        let line_x = p.x.clamp(card_rect.min.x + 1.5, card_rect.max.x - 1.5);
                        let y_inset = compute_rounded_vline_y_inset(card_rect, line_x, 8.0);
                        ui.painter().vline(
                            line_x,
                            (card_rect.min.y + y_inset)..=(card_rect.max.y - y_inset),
                            Stroke::new(1.5, MEDIA_PREVIEW_AXIS_COLOR),
                        );
                    }

                    // Bottom-right `[☆]` / `[★]` favorite toggle button (`22×22` dark circle).
                    let star_bg = if star_resp.hovered() {
                        Color32::from_rgba_unmultiplied(44, 44, 50, 235)
                    } else {
                        Color32::from_rgba_unmultiplied(24, 24, 28, 215)
                    };
                    ui.painter().circle_filled(star_rect.center(), 11.0, star_bg);
                    paint_star_glyph(
                        ui.painter(),
                        star_rect.center(),
                        if is_fav { 5.7 } else { 5.3 },
                        if is_fav {
                            Color32::from_rgb(0xFF, 0xD2, 0x2E)
                        } else {
                            Color32::WHITE
                        },
                        is_fav,
                    );

                    // Bottom-right `[+]` Add-to-Track button (`22×22` cyan circle).
                    let add_bg = if add_resp.hovered() {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_rect.center(), 11.0, add_bg);
                    ui.painter().image(
                        editor_icons.media_card_add.id(),
                        Rect::from_center_size(add_rect.center(), Vec2::splat(18.0)),
                        uv,
                        Color32::WHITE,
                    );

                    if add_resp.hovered() {
                        pending_tooltip = Some((
                            Pos2::new(add_rect.center().x, add_rect.max.y + 6.0),
                            "Add to track",
                        ));
                    } else if star_resp.hovered() {
                        pending_tooltip = Some((
                            Pos2::new(star_rect.center().x, star_rect.max.y + 6.0),
                            if is_fav { "Remove from favorites" } else { "Favorite" },
                        ));
                    }
                }

                // 5. Actions: star toggle, `+` / double-click add-to-track, or press-to-drag.
                if star_resp.clicked() {
                    pending_toggle_fav = Some(entry.effect_id.clone());
                } else if add_resp.clicked() || card_resp.double_clicked() {
                    pending_add = Some((entry, thumb_tex));
                } else if !popup_open
                    && primary_pressed
                    && let Some(p) = pointer_pos
                    && card_vis.contains(p)
                    && !star_rect.contains(p)
                    && !add_rect.contains(p)
                {
                    pending_drag = Some((entry, thumb_tex, p, card_rect.size(), is_fav));
                }
            }
        });

        // Slim vertical scrollbar along right edge when grid overflows.
        paint_library_grid_scrollbar(ui, grid_rect, content_h, max_scroll, scroll_y, id_prefix);
    });

    if let Some(effect_id) = pending_toggle_fav {
        state.toggle_favorite_library_item(&effect_id);
    }
    if let Some((entry, thumb_tex)) = pending_add {
        add_library_entry_to_timeline(entry, thumb_tex, state, ui_state, ui.ctx(), now);
    }
    if let Some((entry, thumb_tex, press_pos, card_size, is_fav)) = pending_drag {
        let media_id = ensure_library_asset_in_workspace(
            entry,
            thumb_tex,
            state,
            ui_state,
            ui.ctx(),
        );
        ui_state.media_drag_candidate = Some(MediaDragCandidate {
            media_id,
            press_pos,
        });
        ui_state.dragging_library_card = Some(LibraryDragVisual {
            size: card_size,
            is_vip: entry.is_vip,
            is_fav,
        });
        ui_state.dragging_audio_row = None;
    }

    if let Some((anchor, label)) = pending_tooltip {
        paint_small_dark_tooltip(ui, anchor, label, cleartype_text);
    }
}

/// Paints the thumbnail image (`Image.PreserveAspectFit` on `#3B3B3B` `r=8` card) or calm
/// `#3B3B3B` loading surface / procedural fallback inside `card_rect`.
pub(super) fn paint_library_card_artwork(
    ui: &mut egui::Ui,
    card_rect: Rect,
    entry: &CapCutLibraryEntry,
    thumb_tex: Option<&TextureHandle>,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(8), LIBRARY_CARD_BACKING_BG);

    if let Some(tex) = thumb_tex {
        paint_fitted_or_covered_texture(ui, card_rect, tex, 8, panel_bg);
    } else if !entry.has_local_visual() {
        let [c0, c1] = entry.fallback_colors;
        let top_col = Color32::from_rgb(c0[0], c0[1], c0[2]);
        let bot_col = Color32::from_rgb(c1[0], c1[1], c1[2]);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(card_rect.left_top(), top_col);
        mesh.colored_vertex(card_rect.right_top(), top_col);
        mesh.colored_vertex(card_rect.right_bottom(), bot_col);
        mesh.colored_vertex(card_rect.left_bottom(), bot_col);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
        paint_rounded_corner_spandrel_mask(ui.painter(), card_rect, 8.0, panel_bg);

        let max_w = (card_rect.width() - 16.0).max(40.0);
        let disp = super::text_yours_ui::fit_label_ellipsis(
            ui,
            cleartype_text,
            &entry.title,
            10.5,
            CtWeight::Medium,
            Color32::from_rgb(0xF0, 0xF0, 0xF5),
            top_col,
            max_w,
        );
        cleartype_text.paint_center_w(
            ui,
            card_rect.center().round(),
            &disp,
            10.5,
            CtWeight::Medium,
            Color32::from_rgb(0xF0, 0xF0, 0xF5),
            top_col,
        );
    }
}

/// Renders a texture into `rect` matching CapCut 10.0 `OnlineMediaInfoView.qml` (`Image.PreserveAspectFit`):
/// centers the full uncropped texture inside the `#3B3B3B` `r=8` card so `3:2` photos fill
/// edge-to-edge, `16:9` videos display crisp `~6px` top/bottom `#3B3B3B` letterbox strips, and
/// `9:16`/`2:3` portrait media displays crisp `#3B3B3B` left/right pillarboxes.
pub(super) fn paint_fitted_or_covered_texture(
    ui: &mut egui::Ui,
    rect: Rect,
    tex: &TextureHandle,
    radius: u8,
    corner_mask_bg: Color32,
) {
    let ts = tex.resolution_vec2();
    if ts.x <= 0.0 || ts.y <= 0.0 || !rect.is_positive() {
        return;
    }
    let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let fit_rect = compute_aspect_fit_rect(rect, ts);
    egui::Image::from_texture((tex.id(), fit_rect.size()))
        .uv(full_uv)
        .paint_at(ui, fit_rect);
    paint_rounded_corner_spandrel_mask(ui.painter(), rect, radius as f32, corner_mask_bg);
}

/// Ensures a `Media > Library` item is registered in `state.imported_media` (deduplicated by path)
/// with an immediately uploaded GPU texture and (for real plain videos) parallel background
/// filmstrip, waveform, and metadata enrichment — WITHOUT leaving `Media > Library` or Favorites.
pub(super) fn ensure_library_asset_in_workspace(
    entry: &CapCutLibraryEntry,
    cached_thumb: Option<TextureHandle>,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) -> u64 {
    let path_str = match (&entry.media_path, &entry.cover_path) {
        (Some(p), _) => p.to_string_lossy().into_owned(),
        (None, Some(cov)) => cov.to_string_lossy().into_owned(),
        (None, None) => format!("alurstudio://library/{}", entry.effect_id),
    };

    if let Some(existing_id) = state.find_imported_media_by_path(&path_str) {
        if !ui_state.media_textures.contains_key(&existing_id)
            && let Some(tex) = cached_thumb
        {
            ui_state.media_textures.insert(existing_id, tex);
        }
        return existing_id;
    }

    let mut width = entry.width;
    let mut height = entry.height;
    let mut initial_image: Option<ColorImage> = None;
    let effective_kind = if entry.media_path.is_some() {
        entry.kind
    } else if entry.cover_path.is_some() {
        MediaAssetKind::Photo
    } else {
        entry.kind
    };

    if let Some(ref p) = entry.media_path {
        match entry.kind {
            MediaAssetKind::Photo => {
                if let Some(decoded) = decode_image_rgba_fitted(p, 1440) {
                    width = decoded.width as u32;
                    height = decoded.height as u32;
                    initial_image = Some(ColorImage::from_rgba_unmultiplied(
                        [decoded.width, decoded.height],
                        &decoded.rgba,
                    ));
                } else if let Some(frame) = media::extract_shell_thumbnail(p, false) {
                    width = frame.width;
                    height = frame.height;
                    initial_image =
                        Some(ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba));
                }
            }
            MediaAssetKind::Video if cached_thumb.is_none() => {
                if let Some((w, h, rgba)) = decode_library_thumbnail_rgba(
                    entry.cover_path.as_deref(),
                    Some(p.as_path()),
                    MediaAssetKind::Video,
                    640,
                ) {
                    initial_image = Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba));
                }
            }
            _ => {}
        }
    } else if let Some(ref cov) = entry.cover_path {
        if let Some((w, h, rgba)) =
            decode_library_thumbnail_rgba(Some(cov.as_path()), None, MediaAssetKind::Photo, 1440)
        {
            width = w as u32;
            height = h as u32;
            initial_image = Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba));
        }
    } else {
        // Headless/non-CapCut fallback: synthesize a clean gradient bitmap so Player & Timeline render crisply.
        let [c0, c1] = entry.fallback_colors;
        let w = 320usize;
        let h = 180usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let t = y as f32 / (h - 1) as f32;
            let r = (c0[0] as f32 + (c1[0] as f32 - c0[0] as f32) * t).round() as u8;
            let g = (c0[1] as f32 + (c1[1] as f32 - c0[1] as f32) * t).round() as u8;
            let b = (c0[2] as f32 + (c1[2] as f32 - c0[2] as f32) * t).round() as u8;
            for _ in 0..w {
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        width = w as u32;
        height = h as u32;
        initial_image = Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba));
    }

    let saved_hms = media_import::local_time_hms();
    let (media_id, _is_new) = state.upsert_imported_media(
        path_str,
        entry.title.clone(),
        effective_kind,
        entry.duration_secs,
        width,
        height,
        entry.fps,
        saved_hms,
    );

    if let Some(img) = initial_image {
        let tex = ctx.load_texture(
            format!("ed_media_thumb_{media_id}"),
            img,
            TextureOptions::LINEAR,
        );
        ui_state.media_textures.insert(media_id, tex);
    } else if let Some(tex) = cached_thumb {
        ui_state.media_textures.insert(media_id, tex);
    }

    // For real Video stock files, spawn silent Stage-2 background enrichment (frame-0 upgrade,
    // 8-tile filmstrip, audio waveform, ffprobe fallback) using `media_import_jobs` so Timeline
    // filmstrip and waveform populate automatically without switching away from Library!
    if entry.kind == MediaAssetKind::Video
        && let Some(ref video_path) = entry.media_path
    {
        let job_id = NEXT_LIBRARY_ENRICH_JOB_ID.fetch_add(1, Ordering::Relaxed);
        ui_state.media_import_jobs.insert(job_id, media_id);
        let tx = ui_state.media_import_sender();
        let ctx_bg = ctx.clone();
        let path_bg = video_path.clone();
        let init_dur = entry.duration_secs;
        let init_w = width;
        let init_h = height;

        std::thread::spawn(move || {
            let mut dur = init_dur;
            let mut w = init_w;
            let mut h = init_h;
            if dur <= 0.05 || w == 0 || h == 0 {
                let (pd, pw, ph, pfps) = media::probe_with_ffprobe(&path_bg);
                if pd > 0.05 {
                    dur = pd;
                }
                if pw > 0 && ph > 0 {
                    w = pw;
                    h = ph;
                }
                let final_fps = if pfps.is_finite() && pfps >= 1.0 { pfps } else { 30.0 };
                let _ = tx.send(MediaImportEvent::Metadata {
                    job_id,
                    duration_secs: if dur > 0.05 { dur } else { 5.0 },
                    width: w,
                    height: h,
                    fps: final_fps,
                });
                ctx_bg.request_repaint();
            }
            if let Some(frame) = media::decode_video_frame_fast(&path_bg, w.max(640), h.max(360)) {
                let img = ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba);
                let _ = tx.send(MediaImportEvent::PreviewFrame { job_id, image: img });
                ctx_bg.request_repaint();
            }
            let film_dur = if dur > 0.05 { dur } else { 5.0 };
            if let Some(strip) = media::decode_video_filmstrip(&path_bg, film_dur) {
                let img = ColorImage::from_rgba_unmultiplied(strip.dimensions(), &strip.rgba);
                let _ = tx.send(MediaImportEvent::Filmstrip { job_id, image: img });
                ctx_bg.request_repaint();
            }
            if let Some(atlas) = media::decode_video_timeline_atlas(&path_bg, film_dur) {
                let img = ColorImage::from_rgba_unmultiplied(atlas.dimensions(), &atlas.rgba);
                let _ = tx.send(MediaImportEvent::TimelineAtlas { job_id, image: img });
                ctx_bg.request_repaint();
            }
            let peaks = audio::extract_audio_waveform_peaks(&path_bg);
            if !peaks.is_empty() {
                let _ = tx.send(MediaImportEvent::Waveform { job_id, peaks });
                ctx_bg.request_repaint();
            }
        });
    }

    media_id
}

/// Inserts a `Media > Library` stock video or photo directly onto the Timeline (triggered by `[+]`
/// or card double-click), auto-zooming if the Timeline was empty and displaying immediately in Player.
pub(super) fn add_library_entry_to_timeline(
    entry: &CapCutLibraryEntry,
    cached_thumb: Option<TextureHandle>,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) -> Option<u64> {
    let media_id = ensure_library_asset_in_workspace(entry, cached_thumb, state, ui_state, ctx);
    let was_empty = state.timeline_clips.is_empty();
    let saved_hms = media_import::local_time_hms();
    let clip_id = state.add_media_to_timeline(media_id, 0.0, 1.0, saved_hms)?;
    if was_empty {
        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
        ui_state.timeline_scroll_x = 0.0;
    }
    state.clear_media_selection();
    ui_state.reset_player_cache();
    ui_state.show_toast(format!("Added \"{}\" to track", entry.title), now);
    Some(clip_id)
}

#[allow(clippy::too_many_arguments)]
fn paint_library_search_box(
    ui: &mut egui::Ui,
    search_rect: Rect,
    query: &mut String,
    placeholder: &str,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
    let border = Color32::from_rgb(0x32, 0x32, 0x34);
    ui.painter().rect(
        search_rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let icon_rect = Rect::from_center_size(
        Pos2::new((search_rect.min.x + 13.0).round(), search_rect.center().y.round()),
        Vec2::splat(13.0),
    );
    ui.painter().image(
        editor_icons.media_bar_search.id(),
        icon_rect,
        uv,
        Color32::from_rgb(0x78, 0x78, 0x80),
    );

    let is_empty = query.is_empty();
    let clear_r = Rect::from_center_size(
        Pos2::new((search_rect.max.x - 12.0).round(), search_rect.center().y.round()),
        Vec2::splat(16.0),
    );
    let edit_max_x = if is_empty {
        search_rect.max.x - 8.0
    } else {
        clear_r.min.x - 4.0
    };

    if is_empty {
        let hint_col = Color32::from_rgb(0x74, 0x74, 0x7C);
        let max_w = (edit_max_x - (search_rect.min.x + 25.0)).max(24.0);
        let disp = super::text_yours_ui::fit_label_ellipsis(
            ui,
            cleartype_text,
            placeholder,
            11.0,
            CtWeight::Regular,
            hint_col,
            bg,
            max_w,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((search_rect.min.x + 25.0).round(), search_rect.center().y.round()),
            &disp,
            11.0,
            CtWeight::Regular,
            hint_col,
            bg,
        );
    }

    let edit_r = Rect::from_min_max(
        Pos2::new((search_rect.min.x + 22.0).round(), (search_rect.min.y + 3.0).round()),
        Pos2::new(edit_max_x.max(search_rect.min.x + 30.0), (search_rect.max.y - 2.0).round()),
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
                .id_salt("ed_media_lib_search_input")
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::WHITE)
                .frame(egui::Frame::NONE),
        );
    });

    if !is_empty {
        let clr_resp = ui.interact(
            clear_r,
            egui::Id::NULL.with("ed_media_lib_search_clear"),
            Sense::click(),
        );
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cc = clear_r.center();
        let cst = Stroke::new(
            1.35,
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

/// Shared CapCut 10.0 `[funnel v]` (`All` / `Commercial`) button and dark rounded popup menu
/// matching `media_1797918484633_938e5276.png` 1:1.
#[allow(clippy::too_many_arguments)]
fn paint_commercial_filter_button_and_popup(
    ui: &mut egui::Ui,
    flt_rect: Rect,
    popup_open: &mut bool,
    commercial_only: &mut bool,
    click_over_popup: &mut bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    id_prefix: &'static str,
) {
    let flt_resp = ui.interact(
        flt_rect,
        egui::Id::NULL.with((id_prefix, "btn")),
        Sense::click(),
    );
    if flt_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if flt_resp.hovered() || *popup_open {
        ui.painter().rect_filled(
            flt_rect,
            CornerRadius::same(4),
            Color32::from_rgb(0x3B, 0x3B, 0x3F),
        );
    }
    let funnel_tint = if *commercial_only {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::WHITE
    };
    ui.painter().image(
        editor_icons.filter_funnel_bars.id(),
        Rect::from_min_size(
            Pos2::new((flt_rect.min.x + 4.0).round(), (flt_rect.center().y - 8.0).round()),
            Vec2::splat(16.0),
        ),
        uv,
        funnel_tint,
    );
    let arrow_tex = if *popup_open {
        editor_icons.menu_arrow_up.id()
    } else {
        editor_icons.menu_arrow_down.id()
    };
    ui.painter().image(
        arrow_tex,
        Rect::from_min_size(
            Pos2::new((flt_rect.max.x - 10.0).round(), (flt_rect.center().y - 2.5).round()),
            Vec2::new(7.0, 5.0),
        ),
        uv,
        if *commercial_only {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0xB8, 0xB8, 0xC0)
        },
    );
    if flt_resp.clicked() {
        *popup_open = !*popup_open;
    }

    if *popup_open {
        let pop_w = 122.0_f32;
        let pop_h = 74.0_f32;
        let pop_pos = Pos2::new(
            (flt_rect.max.x - pop_w).round(),
            (flt_rect.max.y + 6.0).round(),
        );
        let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
        if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
            *click_over_popup = true;
        }
        let mut close_flt = ui.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Area::new(egui::Id::NULL.with((id_prefix, "popup")))
            .order(egui::Order::Tooltip)
            .fixed_pos(pop_pos)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
                let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                paint_lv_menu_surface(ui.painter(), rect, 8);
                for (idx, (label, is_comm)) in [("All", false), ("Commercial", true)].into_iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(rect.min.x + 5.0, rect.min.y + 8.0 + (idx as f32) * 29.0),
                        Vec2::new(rect.width() - 10.0, 28.0),
                    );
                    let resp = ui.interact(
                        row,
                        egui::Id::NULL.with((id_prefix, "opt", idx)),
                        Sense::click(),
                    );
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let h = Color32::from_rgb(0x46, 0x46, 0x4A);
                        ui.painter().rect_filled(row, CornerRadius::same(4), h);
                        h
                    } else {
                        menu_bg
                    };
                    if *commercial_only == is_comm {
                        ui.painter().image(
                            editor_icons.menu_check_cyan.id(),
                            Rect::from_min_size(
                                Pos2::new(rect.min.x + 5.0, (row.center().y - 14.0).round()),
                                Vec2::splat(28.0),
                            ),
                            uv,
                            Color32::WHITE,
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((row.min.x + 30.0).round(), row.center().y.round()),
                        label,
                        12.0,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        rbg,
                    );
                    if resp.clicked() {
                        *commercial_only = is_comm;
                        close_flt = true;
                    }
                }
            });
        let click_away = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_rect.contains(p) && !flt_rect.contains(p))
        });
        if close_flt || click_away {
            *popup_open = false;
        }
    }
}

/// Exact CapCut 10.0 `VECollectionView.qml` flush-right `6px` rounded scrollbar (`#828282`,
/// `r=3`, `min_thumb_h: 25px`) matching all 18 `Media > Library` screenshots 1:1.
fn paint_library_grid_scrollbar(
    ui: &mut egui::Ui,
    grid_rect: Rect,
    content_h: f32,
    max_scroll: f32,
    scroll_y: &mut f32,
    id_prefix: &'static str,
) {
    if max_scroll <= 0.5 || content_h <= grid_rect.height() {
        return;
    }
    let track_top = grid_rect.min.y + 2.0;
    let track_h = (grid_rect.height() - 4.0).max(25.0);
    let thumb_h = (track_h * (grid_rect.height() / content_h)).clamp(25.0, track_h);
    let ratio = (*scroll_y / max_scroll).clamp(0.0, 1.0);
    let thumb_y = track_top + (track_h - thumb_h) * ratio;
    let thumb_rect = Rect::from_min_size(
        Pos2::new((grid_rect.max.x - 6.0).round(), thumb_y.round()),
        Vec2::new(6.0, thumb_h.round()),
    );
    let hit_rect = Rect::from_min_size(
        Pos2::new(grid_rect.max.x - 10.0, track_top),
        Vec2::new(10.0, track_h),
    );
    let resp = ui.interact(hit_rect, egui::Id::NULL.with((id_prefix, "sb")), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Default);
    }
    if (resp.dragged() || resp.clicked())
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
    {
        let usable = (track_h - thumb_h).max(1.0);
        let new_ratio = ((p.y - track_top - thumb_h * 0.5) / usable).clamp(0.0, 1.0);
        *scroll_y = new_ratio * max_scroll;
    }
    let col = if resp.hovered() || resp.dragged() {
        Color32::from_rgb(0x9E, 0x9E, 0xA6)
    } else {
        Color32::from_rgb(0x82, 0x82, 0x82)
    };
    ui.painter().rect_filled(thumb_rect, CornerRadius::same(3), col);
}

pub(super) fn paint_small_dark_tooltip(
    ui: &mut egui::Ui,
    anchor: Pos2,
    text: &str,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
    let tip_w =
        cleartype_text.measure_width(ui, text, 10.0, CtWeight::Regular, Color32::WHITE, tip_bg)
            + 12.0;
    let screen = ui.ctx().content_rect();
    let tip_x = (anchor.x - tip_w * 0.5)
        .clamp(screen.min.x + 4.0, (screen.max.x - tip_w - 4.0).max(screen.min.x + 4.0))
        .round();
    let tip_y = anchor.y.min(screen.max.y - 24.0).round();
    let tip_rect = Rect::from_min_size(Pos2::new(tip_x, tip_y), Vec2::new(tip_w.round(), 20.0));
    let tip_layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("ed_media_lib_tip"));
    ui.scope_builder(
        egui::UiBuilder::new().layer_id(tip_layer).max_rect(tip_rect),
        |ui| {
            ui.set_clip_rect(tip_rect);
            ui.painter().rect(
                tip_rect,
                CornerRadius::same(4),
                tip_bg,
                Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                tip_rect.center(),
                text,
                10.0,
                CtWeight::Regular,
                Color32::WHITE,
                tip_bg,
            );
        },
    );
}
