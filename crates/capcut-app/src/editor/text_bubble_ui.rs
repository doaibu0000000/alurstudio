//! CapCut 10.0 `Text > Bubble` Inspector subtab (`text_bubble_ui.rs`).
//!
//! Renders the right-aligned `All` / `Commercial` filter pill & `#2B2B2E` dropdown, scrollable
//! 4-column Bubble card grid (`⊘` Clear + 37 `TEXT_BUBBLE_PRESETS` cards), per-card `[↓]` download
//! indicator & tracking, cyan active outline, and smooth vertical scrollbar.

use std::collections::HashSet;

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{BubbleShapeKind, EditorWorkspaceState, TEXT_BUBBLE_PRESETS, TextBubbleSpec};

use super::bubble_catalog_win::{
    CapCutBubbleEntry, capcut_bubble_catalog, paint_catalog_loading_skeleton_grid,
    try_capcut_bubble_catalog, with_bubble_texture_cache,
};
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

/// Persistent `Text > Bubble` subtab state (`downloaded` preset indices, `Commercial` filter, popup).
#[derive(Default, Clone)]
struct BubbleUiState {
    commercial_only: bool,
    filter_open: bool,
    scroll_y: f32,
    downloaded: HashSet<usize>,
}

/// Computes exact CapCut 10.0 `BubbleSettingSubView.qml` 4-column grid `(card_sz, col_gap, row_gap)`
/// (`itemWidth: 62`, `itemHeight: 62`, `itemColSpacing: 16`, `itemRowSpacing: 16`, gracefully
/// scaled when the Inspector dock is narrower than `4*62 + 3*16 = 296px`).
pub(super) fn bubble_grid_metrics(avail_w: f32) -> (f32, f32, f32) {
    const COLS: f32 = 4.0;
    const TARGET_CARD: f32 = 62.0;
    const TARGET_GAP: f32 = 16.0;
    if avail_w >= TARGET_CARD * COLS + TARGET_GAP * (COLS - 1.0) {
        (TARGET_CARD, TARGET_GAP, TARGET_GAP)
    } else if avail_w >= TARGET_CARD * COLS + 6.0 * (COLS - 1.0) {
        let gap = ((avail_w - TARGET_CARD * COLS) / (COLS - 1.0)).floor().clamp(6.0, TARGET_GAP);
        (TARGET_CARD, gap, TARGET_GAP)
    } else {
        let gap = 8.0_f32;
        let card = ((avail_w - gap * (COLS - 1.0)) / COLS).floor().clamp(42.0, TARGET_CARD);
        (card, gap, 12.0)
    }
}

/// Renders the full CapCut 10.0 `Text > Bubble` subtab body inside `main_rect`
/// (`BubbleSettingSubView.qml` + `BubbleItemInfoView.qml` + `CommercialFilterButton`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_bubble_subtab(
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

    let st_id = egui::Id::NULL.with("ed_cap_bubble_ui_state");
    let mut b_state = ui
        .ctx()
        .data(|d| d.get_temp::<BubbleUiState>(st_id))
        .unwrap_or_default();

    let mut cur_style = if is_text {
        state
            .selected_text_clip()
            .map(|c| c.effective_style(&state.caption_style).clone())
            .unwrap_or_else(::timeline::CaptionClip::default_text_style)
    } else {
        state.caption_style.clone()
    };
    let active_idx = cur_style.bubble_style_index;
    let active_asset_id = cur_style.bubble_asset_id.clone();

    // 1. Hairline below `Basic | Bubble | Effects` (`#373737`) + top-right `All / Commercial` pill
    //    (`BubbleSettingSubView.qml:18-30`: `topMargin: 12`, `rightMargin: 12`, `filterBtn_expand.svg`).
    let div_y = (sub_bar_bottom + 12.0).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, div_y), Vec2::new(inner_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );

    let filter_lbl = if b_state.commercial_only {
        "Commercial"
    } else {
        "All"
    };
    let filter_w = if b_state.commercial_only { 96.0 } else { 48.0 };
    let filter_rect = Rect::from_min_size(
        Pos2::new((right_x - filter_w).round(), (div_y + 12.0).round()),
        Vec2::new(filter_w, 24.0),
    );
    let f_resp = ui.interact(
        filter_rect,
        egui::Id::NULL.with("ed_cap_bubble_filter_btn"),
        Sense::click(),
    );
    let f_bg = if f_resp.hovered() || b_state.filter_open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x46, 0x46, 0x4A)
    } else {
        Color32::from_rgb(0x38, 0x38, 0x3C)
    };
    ui.painter().rect_filled(filter_rect, CornerRadius::same(4), f_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((filter_rect.min.x + 8.0).round(), filter_rect.center().y.round()),
        filter_lbl,
        11.5,
        CtWeight::Medium,
        Color32::from_rgb(0xE8, 0xE8, 0xEE),
        f_bg,
    );
    let funnel_r = Rect::from_center_size(
        Pos2::new((filter_rect.max.x - 13.0).round(), filter_rect.center().y.round()),
        Vec2::new(14.0, 10.0),
    );
    ui.painter().image(
        editor_icons.filter_funnel_icon.id(),
        funnel_r,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    if f_resp.clicked() {
        b_state.filter_open = !b_state.filter_open;
    }

    // 2. Scrollable 4-column Bubble card grid (`BubbleSettingSubView.qml:32-50`: `topMargin: 12`,
    //    `itemWidth: 62`, `itemHeight: 62`, `itemColSpacing: 16`, `itemRowSpacing: 16`).
    let grid_rect = Rect::from_min_max(
        Pos2::new(main_rect.min.x, (filter_rect.max.y + 12.0).round()),
        main_rect.max,
    );
    const COLS: usize = 4;
    let avail_grid_w = (right_x - left_x - 8.0).max(160.0);
    let (card_sz, col_gap, row_gap) = bubble_grid_metrics(avail_grid_w);
    let row_pitch = card_sz + row_gap;

    let live_opt = if cfg!(test) {
        Some(capcut_bubble_catalog())
    } else {
        try_capcut_bubble_catalog(ui.ctx())
    };
    let Some(live_catalog) = live_opt else {
        let skel_rect = Rect::from_min_max(Pos2::new(left_x, grid_rect.min.y), grid_rect.max);
        paint_catalog_loading_skeleton_grid(ui, skel_rect, card_sz, card_sz, col_gap, row_gap, false);
        ui.ctx().data_mut(|d| d.insert_temp(st_id, b_state));
        return;
    };
    let use_live_catalog = !live_catalog.is_empty();

    enum GridSlot {
        Clear,
        Live(&'static CapCutBubbleEntry),
        Fallback(usize),
    }

    let mut items: Vec<GridSlot> = Vec::with_capacity(
        1 + if use_live_catalog {
            live_catalog.len()
        } else {
            TEXT_BUBBLE_PRESETS.len()
        },
    );
    if !b_state.commercial_only {
        items.push(GridSlot::Clear);
    }
    if use_live_catalog {
        for entry in live_catalog {
            if !b_state.commercial_only || entry.commercial_free {
                items.push(GridSlot::Live(entry));
            }
        }
    } else {
        for (idx, spec) in TEXT_BUBBLE_PRESETS.iter().enumerate() {
            if !b_state.commercial_only || spec.commercial_free {
                items.push(GridSlot::Fallback(idx));
            }
        }
    }

    let rows = items.len().div_ceil(COLS);
    let content_h = (rows as f32) * card_sz + (rows.saturating_sub(1) as f32) * row_gap + 12.0;
    let max_scroll = (content_h - grid_rect.height()).max(0.0);

    let pointer_in_grid = ui.input(|i| {
        i.pointer
            .interact_pos()
            .or_else(|| i.pointer.latest_pos())
            .is_some_and(|p| grid_rect.contains(p))
    });
    if !b_state.filter_open && pointer_in_grid && max_scroll > 0.0 {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.0 {
            b_state.scroll_y -= dy;
        }
    }
    b_state.scroll_y = b_state.scroll_y.clamp(0.0, max_scroll);
    let mut style_changed = false;
    let prev_caps_for_undo = if is_text {
        Some(state.caption_clips.clone())
    } else {
        None
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
        ui.set_clip_rect(grid_rect);
        for (slot_idx, item) in items.iter().enumerate() {
            let r = slot_idx / COLS;
            let c = slot_idx % COLS;
            let cr = Rect::from_min_size(
                Pos2::new(
                    (left_x + (c as f32) * (card_sz + col_gap)).round(),
                    (grid_rect.min.y + (r as f32) * row_pitch - b_state.scroll_y).round(),
                ),
                Vec2::splat(card_sz),
            );
            if cr.max.y < grid_rect.min.y || cr.min.y > grid_rect.max.y {
                continue;
            }
            let vis = cr.intersect(grid_rect);
            let resp = if vis.is_positive() && !b_state.filter_open {
                ui.interact(vis, egui::Id::NULL.with(("ed_cap_bubble_card", slot_idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_cap_bubble_card", slot_idx)), Sense::hover())
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            match item {
                GridSlot::Clear => {
                    let selected = active_idx.is_none() && active_asset_id.is_none();
                    paint_clear_bubble_card(ui.painter(), cr, selected, resp.hovered(), editor_icons);
                    if resp.clicked() {
                        cur_style.reset_bubble();
                        style_changed = true;
                    }
                }
                GridSlot::Live(entry) => {
                    let selected = active_asset_id.as_deref() == Some(entry.effect_id.as_str())
                        || (active_asset_id.is_none() && active_idx == Some(entry.index));
                    paint_live_capcut_bubble_card(ui, cr, entry, selected, resp.hovered());
                    if resp.clicked() {
                        b_state.downloaded.insert(entry.index);
                        cur_style.apply_bubble_asset(Some(entry.index), Some(entry.effect_id.clone()));
                        style_changed = true;
                    }
                }
                GridSlot::Fallback(spec_idx) => {
                    let spec = &TEXT_BUBBLE_PRESETS[*spec_idx];
                    let selected = active_asset_id.is_none() && active_idx == Some(*spec_idx);
                    paint_bubble_card_preview(ui, cr, spec, selected, resp.hovered(), true);
                    if resp.clicked() {
                        b_state.downloaded.insert(*spec_idx);
                        cur_style.apply_bubble_style(Some(*spec_idx));
                        style_changed = true;
                    }
                }
            }
        }
    });

    // Right scrollbar thumb (`ScrollBar.vertical`, sleek 5px pill matching `4ab3a9ef.png` & `7ca564ae.png`).
    if max_scroll > 0.5 {
        let track = Rect::from_min_size(
            Pos2::new(main_rect.max.x - 8.0, grid_rect.min.y + 4.0),
            Vec2::new(5.0, (grid_rect.height() - 10.0).max(24.0)),
        );
        let sb_resp = ui.interact(
            track.expand2(Vec2::new(3.0, 0.0)),
            egui::Id::NULL.with("ed_cap_bubble_sb"),
            Sense::click_and_drag(),
        );
        let thumb_h =
            ((grid_rect.height() / content_h.max(1.0)) * track.height()).clamp(24.0, track.height());
        if sb_resp.dragged() {
            let travel = (track.height() - thumb_h).max(1.0);
            b_state.scroll_y = (b_state.scroll_y + sb_resp.drag_delta().y * (max_scroll / travel))
                .clamp(0.0, max_scroll);
        } else if sb_resp.clicked()
            && let Some(pos) = sb_resp.interact_pointer_pos()
        {
            let travel = (track.height() - thumb_h).max(1.0);
            let ratio = ((pos.y - track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
            b_state.scroll_y = ratio * max_scroll;
        }
        let ratio = (b_state.scroll_y / max_scroll).clamp(0.0, 1.0);
        let thumb_y = track.min.y + (track.height() - thumb_h) * ratio;
        let sb_col = if sb_resp.hovered() || sb_resp.dragged() {
            Color32::from_rgb(0xA4, 0xA4, 0xAE)
        } else {
            Color32::from_rgb(0x88, 0x88, 0x90)
        };
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(track.min.x, thumb_y), Vec2::new(track.width(), thumb_h)),
            CornerRadius::same(2),
            sb_col,
        );
    }

    // 3. Optional floating `All / Commercial` dropdown menu (`#2B2B2E`, `74d0de68.png`).
    if b_state.filter_open {
        show_bubble_filter_popup(ui, filter_rect, &mut b_state, cleartype_text);
    } else {
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with("ed_cap_bubble_filter_rect"), Rect::NOTHING);
        });
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, b_state));
    let _ = panel_bg;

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

fn show_bubble_filter_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    b_state: &mut BubbleUiState,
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
        d.insert_temp(egui::Id::NULL.with("ed_cap_bubble_filter_rect"), pop_rect);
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
    egui::Area::new(egui::Id::NULL.with("ed_cap_bubble_filter_pop"))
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
            for (row_idx, (is_comm, lbl)) in [(false, "All"), (true, "Commercial")].into_iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 5.0, rect.min.y + 5.0 + (row_idx as f32) * 32.0),
                    Vec2::new(pop_w - 10.0, 30.0),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_cap_bubble_flt_opt", row_idx)),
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
                if b_state.commercial_only == is_comm {
                    let c = Pos2::new((rr.min.x + 15.0).round(), rr.center().y.round());
                    let st = Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN));
                    ui.painter().line_segment([Pos2::new(c.x - 3.6, c.y + 0.2), Pos2::new(c.x - 0.8, c.y + 3.0)], st);
                    ui.painter().line_segment([Pos2::new(c.x - 0.8, c.y + 3.0), Pos2::new(c.x + 4.0, c.y - 2.6)], st);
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
                    if b_state.commercial_only != is_comm {
                        b_state.commercial_only = is_comm;
                        b_state.scroll_y = 0.0;
                    }
                    close = true;
                }
            }
        });

    if close {
        b_state.filter_open = false;
    }
}

fn paint_bubble_card_frame(painter: &egui::Painter, cr: Rect, selected: bool, hovered: bool) {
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

fn paint_clear_bubble_card(
    painter: &egui::Painter,
    cr: Rect,
    selected: bool,
    hovered: bool,
    editor_icons: &EditorIconTextures,
) {
    paint_bubble_card_frame(painter, cr, selected, hovered);
    let icon_r = Rect::from_center_size(cr.center().round(), Vec2::splat(24.0));
    painter.image(
        editor_icons.preset_style_none.id(),
        icon_r,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::from_rgb(0xA6, 0xA6, 0xAC),
    );
}

fn paint_live_capcut_bubble_card(
    ui: &mut egui::Ui,
    cr: Rect,
    entry: &CapCutBubbleEntry,
    selected: bool,
    hovered: bool,
) {
    let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    ui.painter().rect_filled(cr, CornerRadius::same(8), card_bg);

    let tex_opt = entry.thumb_path.as_deref().and_then(|p| {
        with_bubble_texture_cache(ui.ctx(), |cache| {
            cache.get_or_request_thumb(ui.ctx(), &entry.effect_id, p)
        })
    });
    if let Some((tex, [tw, th])) = tex_opt {
        let pad = 4.0_f32;
        let max_w = (cr.width() - pad * 2.0).max(16.0);
        let max_h = (cr.height() - pad * 2.0).max(16.0);
        let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
        let (dw, dh) = if aspect >= max_w / max_h {
            (max_w, (max_w / aspect).max(4.0))
        } else {
            ((max_h * aspect).max(4.0), max_h)
        };
        let img_r = Rect::from_center_size(cr.center(), Vec2::new(dw, dh));
        ui.painter().image(
            tex.id(),
            img_r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else if let Some(spec) = TEXT_BUBBLE_PRESETS.get(entry.index % TEXT_BUBBLE_PRESETS.len()) {
        let inner = cr.shrink2(Vec2::new(9.0, 12.0));
        paint_bubble_shape(ui.painter(), inner, spec, 0.0, inner.center(), 0.72);
    }

    let border = if selected {
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.2, Color32::from_rgb(0x92, 0x92, 0x9C))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x49, 0x49, 0x4D))
    };
    ui.painter()
        .rect_stroke(cr, CornerRadius::same(8), border, StrokeKind::Inside);
}

fn paint_bubble_card_preview(
    ui: &mut egui::Ui,
    cr: Rect,
    spec: &TextBubbleSpec,
    selected: bool,
    hovered: bool,
    downloaded: bool,
) {
    let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    ui.painter().rect_filled(cr, CornerRadius::same(8), card_bg);

    let inner = match spec.shape {
        BubbleShapeKind::WashiTape
        | BubbleShapeKind::HighlightRibbon
        | BubbleShapeKind::GradientBar
        | BubbleShapeKind::StickyBanner
        | BubbleShapeKind::ArrowBanner => cr.shrink2(Vec2::new(6.0, 20.0)),
        BubbleShapeKind::BrushUnderline | BubbleShapeKind::BracketCallout => {
            cr.shrink2(Vec2::new(7.0, 16.0))
        }
        _ => cr.shrink2(Vec2::new(8.0, 10.0)),
    };
    paint_bubble_shape(ui.painter(), inner, spec, 0.0, inner.center(), 1.0);

    let txt_col = Color32::from_rgba_unmultiplied(
        spec.text_rgba[0],
        spec.text_rgba[1],
        spec.text_rgba[2],
        spec.text_rgba[3],
    );
    let gal = ui.painter().layout(
        spec.preview_text.to_owned(),
        egui::FontId::new(8.2, egui::FontFamily::Proportional),
        txt_col,
        (inner.width() - 6.0).max(20.0),
    );
    let tpos = Pos2::new(
        (inner.center().x - gal.size().x * 0.5).round(),
        (inner.center().y - gal.size().y * 0.5).round(),
    );
    ui.painter().galley(tpos, gal, Color32::TRANSPARENT);

    if !downloaded {
        paint_card_download_badge(ui.painter(), cr);
    }

    let border = if selected {
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.2, Color32::from_rgb(0x92, 0x92, 0x9C))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x49, 0x49, 0x4D))
    };
    ui.painter()
        .rect_stroke(cr, CornerRadius::same(8), border, StrokeKind::Inside);
}

/// Renders one CapCut 10.0 `Text > Bubble` vector shape inside `box_rect`, rotated by
/// `rotation_deg` around `pivot` and scaled in alpha by `opacity_mul`.
pub(super) fn paint_bubble_shape(
    painter: &egui::Painter,
    box_rect: Rect,
    spec: &TextBubbleSpec,
    rotation_deg: f32,
    pivot: Pos2,
    opacity_mul: f32,
) {
    let mul_a = |a: u8| -> u8 { ((a as f32) * opacity_mul).round().clamp(0.0, 255.0) as u8 };
    let fill = Color32::from_rgba_unmultiplied(
        spec.fill_rgba[0],
        spec.fill_rgba[1],
        spec.fill_rgba[2],
        mul_a(spec.fill_rgba[3]),
    );
    let acc = Color32::from_rgba_unmultiplied(
        spec.accent_rgba[0],
        spec.accent_rgba[1],
        spec.accent_rgba[2],
        mul_a(spec.accent_rgba[3]),
    );
    let stroke_w = (box_rect.height().min(box_rect.width()) * 0.036).clamp(1.1, 2.6);
    let ang = rotation_deg.to_radians();
    let (sa, ca) = ang.sin_cos();
    let is_rot = rotation_deg.abs() >= 1e-4;
    let xf = |p: Pos2| -> Pos2 {
        if !is_rot {
            return p;
        }
        let d = p - pivot;
        Pos2::new(pivot.x + d.x * ca - d.y * sa, pivot.y + d.x * sa + d.y * ca)
    };
    let fill_poly = |pts: Vec<Pos2>, bg: Color32, stroke: Stroke| {
        let mut xpts: Vec<Pos2> = pts.into_iter().map(&xf).collect();
        if stroke.width > 0.0 && xpts.len() >= 3 {
            let outline = xpts.clone();
            painter.add(egui::Shape::convex_polygon(xpts.split_off(0), bg, Stroke::NONE));
            painter.add(egui::Shape::closed_line(outline, stroke));
        } else if xpts.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(xpts, bg, Stroke::NONE));
        }
    };
    let rect_poly = |r: Rect| -> Vec<Pos2> {
        vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
    };
    let rounded_pts = |r: Rect, rad: f32| -> Vec<Pos2> {
        let rx = rad.min(r.width() * 0.5).min(r.height() * 0.5);
        if rx < 1.0 {
            return rect_poly(r);
        }
        let mut pts = Vec::with_capacity(20);
        let corners = [
            (Pos2::new(r.max.x - rx, r.min.y + rx), -std::f32::consts::FRAC_PI_2, 0.0),
            (Pos2::new(r.max.x - rx, r.max.y - rx), 0.0, std::f32::consts::FRAC_PI_2),
            (Pos2::new(r.min.x + rx, r.max.y - rx), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
            (Pos2::new(r.min.x + rx, r.min.y + rx), std::f32::consts::PI, std::f32::consts::PI * 1.5),
        ];
        for (cc, a0, a1) in corners {
            for s in 0..=4 {
                let a = a0 + (a1 - a0) * (s as f32 / 4.0);
                pts.push(Pos2::new(cc.x + rx * a.cos(), cc.y + rx * a.sin()));
            }
        }
        pts
    };

    match spec.shape {
        BubbleShapeKind::NotepadTorn => {
            let mut pts = vec![box_rect.left_top(), box_rect.right_top()];
            let segs = 6usize;
            for i in (0..=segs).rev() {
                let t = i as f32 / segs as f32;
                let x = box_rect.min.x + box_rect.width() * t;
                let dy = if i % 2 == 1 { -2.5 } else { 0.5 };
                pts.push(Pos2::new(x, box_rect.max.y + dy));
            }
            fill_poly(pts, fill, Stroke::new(stroke_w, acc));
            let hdr_y = box_rect.min.y + box_rect.height() * 0.20;
            painter.line_segment(
                [xf(Pos2::new(box_rect.min.x + 2.0, hdr_y)), xf(Pos2::new(box_rect.max.x - 2.0, hdr_y))],
                Stroke::new(stroke_w * 0.85, acc),
            );
        }
        BubbleShapeKind::DottedOval | BubbleShapeKind::DottedThought => {
            let pts = rounded_pts(box_rect, box_rect.height() * 0.44);
            fill_poly(pts.clone(), fill, Stroke::new(stroke_w, acc));
            for p in pts.iter().step_by(2) {
                painter.circle_filled(xf(*p), stroke_w * 0.9, acc);
            }
            if matches!(spec.shape, BubbleShapeKind::DottedThought) {
                let bx = box_rect.left() + box_rect.width() * 0.24;
                let by = box_rect.bottom();
                painter.circle_filled(xf(Pos2::new(bx, by + 2.5)), stroke_w * 1.4, fill);
                painter.circle_filled(xf(Pos2::new(bx - 3.5, by + 5.8)), stroke_w * 0.9, fill);
            }
        }
        BubbleShapeKind::ComicOvalTail => {
            let pts = rounded_pts(box_rect, box_rect.height() * 0.42);
            fill_poly(pts, fill, Stroke::new(stroke_w, acc));
            let tx = box_rect.left() + box_rect.width() * 0.28;
            let ty = box_rect.bottom();
            let tail = vec![
                Pos2::new(tx - 2.0, ty - 1.5),
                Pos2::new(tx - 7.0, ty + 5.5),
                Pos2::new(tx + 5.0, ty - 1.5),
            ];
            fill_poly(tail, fill, Stroke::new(stroke_w * 0.9, acc));
        }
        BubbleShapeKind::FluffyCloud => {
            let cx = box_rect.center().x;
            let cy = box_rect.center().y;
            let rx = box_rect.width() * 0.42;
            let ry = box_rect.height() * 0.36;
            fill_poly(rounded_pts(box_rect.shrink2(Vec2::new(4.0, 4.0)), ry), fill, Stroke::new(stroke_w, acc));
            for (ox, oy, pr) in [
                (-rx * 0.65, -ry * 0.35, ry * 0.56),
                (0.0, -ry * 0.62, ry * 0.64),
                (rx * 0.65, -ry * 0.35, ry * 0.56),
                (-rx * 0.78, ry * 0.28, ry * 0.48),
                (rx * 0.78, ry * 0.28, ry * 0.48),
            ] {
                painter.circle_filled(xf(Pos2::new(cx + ox, cy + oy)), pr.max(3.5), fill);
            }
        }
        BubbleShapeKind::OvalBurst => {
            let r_outer = box_rect;
            let pts = rounded_pts(r_outer, r_outer.height() * 0.48);
            fill_poly(pts, fill, Stroke::new(stroke_w * 1.4, acc));
        }
        BubbleShapeKind::SpikyBurst => {
            let c = box_rect.center();
            let rx = box_rect.width() * 0.56;
            let ry = box_rect.height() * 0.54;
            let n = 14usize;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let a = (i as f32) * std::f32::consts::TAU / (n as f32);
                let s = if i % 2 == 0 { 1.0 } else { 0.72 };
                pts.push(Pos2::new(c.x + rx * s * a.cos(), c.y + ry * s * a.sin()));
            }
            let xpts: Vec<Pos2> = pts.iter().map(|p| xf(*p)).collect();
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(xf(c), fill);
            for &p in &xpts {
                mesh.colored_vertex(p, fill);
            }
            for i in 0..n as u32 {
                mesh.add_triangle(0, i + 1, ((i + 1) % (n as u32)) + 1);
            }
            painter.add(egui::Shape::mesh(mesh));
            painter.add(egui::Shape::closed_line(xpts, Stroke::new(stroke_w, acc)));
        }
        BubbleShapeKind::ChatPill => {
            fill_poly(rounded_pts(box_rect, box_rect.height() * 0.48), fill, Stroke::new(stroke_w * 0.85, acc));
            let dot = xf(Pos2::new(box_rect.max.x - 6.0, box_rect.center().y));
            painter.circle_filled(dot, (stroke_w * 1.1).clamp(1.5, 3.0), acc);
        }
        BubbleShapeKind::WashiTape => {
            let mut pts = Vec::with_capacity(10);
            pts.push(Pos2::new(box_rect.min.x + 3.0, box_rect.min.y));
            pts.push(Pos2::new(box_rect.max.x - 2.0, box_rect.min.y));
            pts.push(Pos2::new(box_rect.max.x, box_rect.min.y + box_rect.height() * 0.35));
            pts.push(Pos2::new(box_rect.max.x - 3.5, box_rect.center().y));
            pts.push(Pos2::new(box_rect.max.x, box_rect.max.y));
            pts.push(Pos2::new(box_rect.min.x + 2.0, box_rect.max.y));
            pts.push(Pos2::new(box_rect.min.x - 1.5, box_rect.center().y));
            fill_poly(pts, fill, Stroke::new(stroke_w * 0.8, acc));
        }
        BubbleShapeKind::StickyBanner => {
            fill_poly(rounded_pts(box_rect, 4.0), fill, Stroke::new(stroke_w * 0.9, acc));
            let ribbon = Rect::from_min_size(
                Pos2::new(box_rect.min.x + box_rect.width() * 0.14, box_rect.min.y - 2.5),
                Vec2::new(box_rect.width() * 0.72, (box_rect.height() * 0.24).clamp(3.0, 9.0)),
            );
            fill_poly(rounded_pts(ribbon, 2.0), acc, Stroke::NONE);
        }
        BubbleShapeKind::ChecklistPad | BubbleShapeKind::StudyPlanCard => {
            fill_poly(rounded_pts(box_rect, 5.0), fill, Stroke::new(stroke_w, acc));
            for line_i in 1..=2 {
                let ly = box_rect.min.y + box_rect.height() * (0.28 + (line_i as f32) * 0.24);
                painter.line_segment(
                    [
                        xf(Pos2::new(box_rect.min.x + 5.0, ly)),
                        xf(Pos2::new(box_rect.max.x - 5.0, ly)),
                    ],
                    Stroke::new(stroke_w * 0.65, acc),
                );
            }
            if matches!(spec.shape, BubbleShapeKind::StudyPlanCard) {
                let chk = Rect::from_min_size(
                    Pos2::new(box_rect.min.x + 5.0, box_rect.center().y - 3.5),
                    Vec2::splat(7.0),
                );
                fill_poly(rect_poly(chk), acc, Stroke::NONE);
            }
        }
        BubbleShapeKind::GiftTag => {
            let cut = (box_rect.width().min(box_rect.height()) * 0.24).clamp(4.0, 14.0);
            let pts = vec![
                Pos2::new(box_rect.min.x + cut, box_rect.min.y),
                Pos2::new(box_rect.max.x - cut, box_rect.min.y),
                Pos2::new(box_rect.max.x, box_rect.min.y + cut),
                box_rect.right_bottom(),
                box_rect.left_bottom(),
                Pos2::new(box_rect.min.x, box_rect.min.y + cut),
            ];
            fill_poly(pts, fill, Stroke::new(stroke_w, acc));
            painter.circle_filled(
                xf(Pos2::new(box_rect.center().x, box_rect.min.y + cut * 0.65)),
                (cut * 0.28).max(1.8),
                acc,
            );
        }
        BubbleShapeKind::WarningNote => {
            fill_poly(rounded_pts(box_rect, 6.0), fill, Stroke::new(stroke_w, acc));
            let dot_y = box_rect.min.y + 4.5;
            for dx in [-box_rect.width() * 0.34, box_rect.width() * 0.34] {
                painter.circle_filled(xf(Pos2::new(box_rect.center().x + dx, dot_y)), 1.8, acc);
            }
        }
        BubbleShapeKind::ChalkHeart => {
            fill_poly(rounded_pts(box_rect, 8.0), fill, Stroke::new(stroke_w, acc));
        }
        BubbleShapeKind::ChalkFrame | BubbleShapeKind::NeonFrame => {
            fill_poly(rounded_pts(box_rect, 4.0), fill, Stroke::new(stroke_w * 1.15, acc));
            fill_poly(
                rounded_pts(box_rect.shrink(3.5), 2.5),
                Color32::TRANSPARENT,
                Stroke::new(stroke_w * 0.75, acc),
            );
        }
        BubbleShapeKind::HighlightRibbon => {
            let skew = (box_rect.height() * 0.28).clamp(4.0, 12.0);
            let pts = vec![
                Pos2::new(box_rect.min.x + skew, box_rect.min.y),
                Pos2::new(box_rect.max.x, box_rect.min.y),
                Pos2::new(box_rect.max.x - skew, box_rect.max.y),
                Pos2::new(box_rect.min.x, box_rect.max.y),
            ];
            fill_poly(pts, fill, Stroke::NONE);
        }
        BubbleShapeKind::ArrowBanner => {
            let tip = (box_rect.height() * 0.38).clamp(4.0, 14.0);
            let pts = vec![
                Pos2::new(box_rect.min.x + tip, box_rect.min.y),
                Pos2::new(box_rect.max.x - tip, box_rect.min.y),
                Pos2::new(box_rect.max.x, box_rect.center().y),
                Pos2::new(box_rect.max.x - tip, box_rect.max.y),
                Pos2::new(box_rect.min.x + tip, box_rect.max.y),
                Pos2::new(box_rect.min.x, box_rect.center().y),
            ];
            fill_poly(pts, fill, Stroke::new(stroke_w, acc));
        }
        BubbleShapeKind::BrushUnderline => {
            let smear = Rect::from_min_max(
                Pos2::new(box_rect.min.x + 2.0, box_rect.center().y - box_rect.height() * 0.24),
                Pos2::new(box_rect.max.x - 2.0, box_rect.center().y + box_rect.height() * 0.24),
            );
            fill_poly(rounded_pts(smear, smear.height() * 0.45), fill, Stroke::NONE);
            let y_arc = box_rect.max.y - 3.0;
            painter.line_segment(
                [xf(Pos2::new(box_rect.min.x + 8.0, y_arc)), xf(Pos2::new(box_rect.max.x - 8.0, y_arc))],
                Stroke::new(stroke_w * 0.9, acc),
            );
        }
        BubbleShapeKind::BracketCallout => {
            let b = (box_rect.height() * 0.32).clamp(4.0, 12.0);
            let st = Stroke::new(stroke_w, acc);
            let lt = box_rect.left_top();
            let lb = box_rect.left_bottom();
            let rt = box_rect.right_top();
            let rb = box_rect.right_bottom();
            painter.line_segment([xf(Pos2::new(lt.x + b, lt.y)), xf(lt)], st);
            painter.line_segment([xf(lt), xf(lb)], st);
            painter.line_segment([xf(lb), xf(Pos2::new(lb.x + b, lb.y))], st);
            painter.line_segment([xf(Pos2::new(rt.x - b, rt.y)), xf(rt)], st);
            painter.line_segment([xf(rt), xf(rb)], st);
            painter.line_segment([xf(rb), xf(Pos2::new(rb.x - b, rb.y))], st);
        }
        BubbleShapeKind::PostageStamp => {
            fill_poly(rounded_pts(box_rect, 2.0), fill, Stroke::new(stroke_w, acc));
            let steps = 5;
            for i in 1..steps {
                let x = box_rect.min.x + box_rect.width() * (i as f32 / steps as f32);
                painter.circle_filled(xf(Pos2::new(x, box_rect.min.y)), stroke_w * 0.9, acc);
                painter.circle_filled(xf(Pos2::new(x, box_rect.max.y)), stroke_w * 0.9, acc);
            }
        }
        BubbleShapeKind::GradientBar => {
            let left_col = Color32::from_rgba_unmultiplied(
                spec.fill_rgba[0],
                spec.fill_rgba[1],
                spec.fill_rgba[2],
                mul_a(225),
            );
            let right_col = Color32::from_rgba_unmultiplied(
                spec.accent_rgba[0],
                spec.accent_rgba[1],
                spec.accent_rgba[2],
                mul_a(42),
            );
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(xf(box_rect.left_top()), left_col);
            mesh.colored_vertex(xf(box_rect.right_top()), right_col);
            mesh.colored_vertex(xf(box_rect.right_bottom()), right_col);
            mesh.colored_vertex(xf(box_rect.left_bottom()), left_col);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
        }
    }
}

fn paint_card_download_badge(painter: &egui::Painter, cr: Rect) {
    let c = Pos2::new(cr.max.x - 10.0, cr.max.y - 10.0);
    painter.circle(
        c,
        6.5,
        Color32::from_rgba_unmultiplied(0x16, 0x16, 0x1A, 220),
        Stroke::new(1.0, Color32::from_rgb(0x4E, 0x4E, 0x56)),
    );
    let st = Stroke::new(1.15, Color32::from_rgb(0xD8, 0xD8, 0xE2));
    painter.line_segment([Pos2::new(c.x, c.y - 2.6), Pos2::new(c.x, c.y + 1.8)], st);
    painter.line_segment([Pos2::new(c.x - 2.0, c.y - 0.2), Pos2::new(c.x, c.y + 2.0)], st);
    painter.line_segment([Pos2::new(c.x + 2.0, c.y - 0.2), Pos2::new(c.x, c.y + 2.0)], st);
    painter.line_segment([Pos2::new(c.x - 2.6, c.y + 3.0), Pos2::new(c.x + 2.6, c.y + 3.0)], st);
}
