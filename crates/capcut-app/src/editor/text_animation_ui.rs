//! CapCut 10.0 `Animation` Inspector tab (`In | Out | Loop`).
//!
//! Renders the `In | Out | Loop` segmented bar, `People are searching Typewriter` search box,
//! `[★]` Favorites & `[All]` pills (plus `"No favorites yet"` empty state), 4-column `ABC123`
//! animation gallery grid, and contextual `Duration` slider.

use std::collections::HashSet;

use capcut_core::editor::{EditorPalette, TextAnimationPanelMetrics};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, TEXT_ANIMATION_PRESETS, TextAnimationCardVisual, TextAnimationKind,
    TextAnimationMotion, TextAnimationSpec, text_animations_matching,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::text_effects_ui::{
    paint_diamond_sparkle, paint_download_badge, paint_empty_favorites_state, paint_search_loupe,
    paint_star_glyph,
};
use super::EditorIconTextures;

/// Temp storage ID for `TextAnimationUiState` (exposed for deterministic Inspector UI tests).
pub(super) fn text_animation_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_cap_text_animation_ui_state")
}

/// Temp storage ID for Sticker `Animation` (`In | Out | Loop`) Inspector tab UI state
/// (`StickerAnimationSettingSubView.qml`).
pub(crate) fn sticker_animation_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_cap_sticker_animation_ui_state")
}

/// Renders CapCut `10.2.0.4372` `StickerAnimationSettingSubView.qml` (`In` / `Out` / `Loop` +
/// search + `[★] / [All]` + 4-column visual motion cards + bottom `36px` `Duration` / `Speed`
/// slider bar) wired live to all selected sticker clips' `ClipStickerSpec`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_sticker_animation_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let pad_x = 14.0;
    let left_x = (body_rect.min.x + pad_x).round();
    let right_x = (body_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(160.0);

    let st_id = sticker_animation_ui_state_id();
    let mut anim_st = ui
        .ctx()
        .data(|d| d.get_temp::<TextAnimationUiState>(st_id))
        .unwrap_or_default();

    // 1. Exact CapCut `StickerAnimationSettingSubView.qml` `In` | `Out` | `Loop` segmented bar.
    let sub_bar = Rect::from_min_size(
        Pos2::new(left_x, (body_rect.min.y + 12.0).round()),
        Vec2::new(inner_w, TextAnimationPanelMetrics::SUBTAB_HEIGHT),
    );
    ui.painter()
        .rect_filled(sub_bar, CornerRadius::same(6), Color32::from_rgb(0x24, 0x24, 0x27));
    let seg_w = sub_bar.width() / (TextAnimationKind::ALL.len() as f32);
    for (idx, &kind) in TextAnimationKind::ALL.iter().enumerate() {
        let seg_x0 = (sub_bar.min.x + (idx as f32) * seg_w).round();
        let seg_x1 = if idx + 1 == TextAnimationKind::ALL.len() {
            sub_bar.max.x
        } else {
            (sub_bar.min.x + ((idx + 1) as f32) * seg_w).round()
        };
        let seg_r = Rect::from_min_max(Pos2::new(seg_x0, sub_bar.min.y), Pos2::new(seg_x1, sub_bar.max.y));
        let resp = ui.interact(
            seg_r,
            egui::Id::NULL.with(("ed_stk_anim_subtab", idx)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let selected = anim_st.active_kind == kind;
        let bg = if selected {
            Color32::from_rgb(0x3E, 0x3E, 0x44)
        } else if resp.hovered() {
            Color32::from_rgb(0x2C, 0x2C, 0x30)
        } else {
            Color32::from_rgb(0x24, 0x24, 0x27)
        };
        if selected || resp.hovered() {
            ui.painter()
                .rect_filled(seg_r.shrink(1.0), CornerRadius::same(5), bg);
        }
        cleartype_text.paint_center_w(
            ui,
            seg_r.center().round(),
            kind.label(),
            11.0,
            if selected { CtWeight::Medium } else { CtWeight::Regular },
            if selected {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xB4, 0xB4, 0xBC)
            },
            bg,
        );
        if resp.clicked() {
            anim_st.active_kind = kind;
            anim_st.scroll_y = 0.0;
        }
    }

    // 2. Search bar + divider + `[★]` / `[All]` pills.
    let search_rect = Rect::from_min_size(
        Pos2::new(left_x, (sub_bar.max.y + 10.0).round()),
        Vec2::new(inner_w, TextAnimationPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    ui.painter().rect(
        search_rect,
        CornerRadius::same(6),
        Color32::from_rgb(0x1D, 0x1D, 0x20),
        Stroke::new(1.0, Color32::from_rgb(0x32, 0x32, 0x36)),
        StrokeKind::Inside,
    );
    paint_search_loupe(
        ui.painter(),
        Pos2::new((search_rect.min.x + 14.0).round(), search_rect.center().y.round()),
        5.0,
        Color32::from_rgb(0x7C, 0x7C, 0x84),
    );
    let has_query = !anim_st.search_query.is_empty();
    let edit_r = Rect::from_min_max(
        Pos2::new(search_rect.min.x + 25.0, search_rect.min.y + 4.0),
        Pos2::new(
            search_rect.max.x - if has_query { 22.0 } else { 8.0 },
            search_rect.max.y - 4.0,
        ),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |sub_ui| {
        sub_ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.hovered.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.active.bg_fill = Color32::TRANSPARENT;
        sub_ui.add_sized(
            edit_r.size(),
            egui::TextEdit::singleline(&mut anim_st.search_query)
                .id(egui::Id::NULL.with("ed_stk_anim_search_input"))
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.5))
                .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEE))
                .hint_text(
                    egui::RichText::new("Search sticker animations")
                        .size(11.0)
                        .color(Color32::from_rgb(0x72, 0x72, 0x7A)),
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
            egui::Id::NULL.with("ed_stk_anim_search_clear"),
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
            anim_st.search_query.clear();
        }
    }

    let div_y = (search_rect.max.y + 6.0).round();
    ui.painter().line_segment(
        [Pos2::new(left_x, div_y), Pos2::new(right_x, div_y)],
        Stroke::new(1.0, Color32::from_rgb(0x2D, 0x2D, 0x32)),
    );

    let bar_top = (search_rect.max.y + 12.0).round();
    let pill_h = TextAnimationPanelMetrics::FILTER_PILL_HEIGHT;
    let fav_rect = Rect::from_min_size(Pos2::new(left_x, bar_top), Vec2::new(30.0, pill_h));
    let fav_resp = ui.interact(
        fav_rect,
        egui::Id::NULL.with("ed_stk_anim_favorites_btn"),
        Sense::click(),
    );
    if fav_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fav_bg = if anim_st.favorites_only {
        Color32::from_rgb(0x46, 0x46, 0x4D)
    } else if fav_resp.hovered() {
        Color32::from_rgb(0x35, 0x35, 0x3B)
    } else {
        Color32::from_rgb(0x2D, 0x2D, 0x32)
    };
    ui.painter()
        .rect_filled(fav_rect, CornerRadius::same(12), fav_bg);
    if anim_st.favorites_only {
        ui.painter().rect_stroke(
            fav_rect,
            CornerRadius::same(12),
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
    }
    paint_star_glyph(
        ui.painter(),
        fav_rect.center(),
        5.4,
        if anim_st.favorites_only {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0xD8, 0xD8, 0xE0)
        },
        true,
    );
    if fav_resp.clicked() {
        anim_st.favorites_only = true;
    }

    let all_rect = Rect::from_min_size(
        Pos2::new(
            (fav_rect.max.x + TextAnimationPanelMetrics::FILTER_PILL_GAP).round(),
            bar_top,
        ),
        Vec2::new(40.0, pill_h),
    );
    let all_resp = ui.interact(
        all_rect,
        egui::Id::NULL.with("ed_stk_anim_all_btn"),
        Sense::click(),
    );
    if all_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let all_selected = !anim_st.favorites_only;
    let all_bg = if all_selected {
        Color32::from_rgb(0x46, 0x46, 0x4D)
    } else if all_resp.hovered() {
        Color32::from_rgb(0x35, 0x35, 0x3A)
    } else {
        Color32::from_rgb(0x2A, 0x2A, 0x2F)
    };
    ui.painter()
        .rect_filled(all_rect, CornerRadius::same(12), all_bg);
    cleartype_text.paint_center_w(
        ui,
        all_rect.center().round(),
        "All",
        11.0,
        if all_selected { CtWeight::Medium } else { CtWeight::Regular },
        if all_selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xC0, 0xC0, 0xC8)
        },
        all_bg,
    );
    if all_resp.clicked() {
        anim_st.favorites_only = false;
        anim_st.scroll_y = 0.0;
    }
    let header_bottom_y = all_rect.max.y;

    let lead_sticker = state
        .selected_timeline_clip()
        .and_then(|c| c.meta.sticker_meta.as_ref().map(|sm| (sm.clone(), c.duration_secs())));
    let (active_id, mut cur_dur, clip_dur_secs) = lead_sticker
        .as_ref()
        .map_or((None, 0.5_f32, 3.0_f64), |(sm, d)| {
            (
                sm.active_animation_id(anim_st.active_kind).map(str::to_owned),
                sm.animation_duration(anim_st.active_kind),
                (*d).max(0.1),
            )
        });
    let has_active_anim = active_id.is_some();
    let duration_bar_h = if has_active_anim { 36.0 } else { 0.0 };

    // 3. 4-column sticker animation gallery grid (`None` + visual motion presets).
    let matches: Vec<(usize, &'static TextAnimationSpec)> =
        timeline::sticker_animations_matching(anim_st.active_kind, &anim_st.search_query)
            .into_iter()
            .filter(|(_, s)| !anim_st.favorites_only || anim_st.favorites.contains(s.id))
            .collect();
    let grid_rect = Rect::from_min_max(
        Pos2::new(left_x, (header_bottom_y + 12.0).round()),
        Pos2::new(
            right_x,
            (body_rect.max.y - 6.0 - duration_bar_h).max(header_bottom_y + 80.0),
        ),
    );
    let mut apply_anim_change: Option<Option<&'static str>> = None;

    if anim_st.favorites_only && matches.is_empty() {
        paint_empty_favorites_state(ui, grid_rect, cleartype_text, panel_bg, "No favorites yet");
    } else if matches.is_empty() {
        paint_empty_favorites_state(ui, grid_rect, cleartype_text, panel_bg, "No animations found");
    } else {
        let include_none = !anim_st.favorites_only && anim_st.search_query.trim().is_empty();
        let mut grid_items: Vec<Option<usize>> = Vec::with_capacity(matches.len() + 1);
        if include_none {
            grid_items.push(None);
        }
        grid_items.extend(matches.into_iter().map(|(idx, _)| Some(idx)));

        const COLS: usize = 4;
        let gap = TextAnimationPanelMetrics::CARD_GAP;
        let card_w = ((inner_w - 8.0 - 3.0 * gap) / (COLS as f32))
            .floor()
            .clamp(42.0, 68.0);
        let card_h = (card_w * TextAnimationPanelMetrics::CARD_HEIGHT_RATIO)
            .round()
            .max(42.0);
        let label_h = 20.0;
        let row_pitch = card_h + label_h + TextAnimationPanelMetrics::CARD_ROW_GAP;
        let total_rows = grid_items.len().div_ceil(COLS);
        let content_h = if total_rows == 0 {
            0.0
        } else {
            (total_rows as f32) * (card_h + label_h)
                + ((total_rows - 1) as f32) * TextAnimationPanelMetrics::CARD_ROW_GAP
        };
        let max_scroll = (content_h - grid_rect.height()).max(0.0);
        if ui.rect_contains_pointer(grid_rect) && max_scroll > 0.0 {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.0 {
                anim_st.scroll_y -= dy;
            }
        }
        anim_st.scroll_y = anim_st.scroll_y.clamp(0.0, max_scroll);

        ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
            ui.set_clip_rect(grid_rect);
            for (slot_idx, item) in grid_items.iter().enumerate() {
                let r = slot_idx / COLS;
                let c = slot_idx % COLS;
                let x = (left_x + (c as f32) * (card_w + gap)).round();
                let y = (grid_rect.min.y + (r as f32) * row_pitch - anim_st.scroll_y).round();
                let cr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
                let full_r =
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h + label_h));
                if full_r.max.y < grid_rect.min.y || cr.min.y > grid_rect.max.y {
                    continue;
                }
                let vis = cr.intersect(grid_rect);
                match item {
                    None => {
                        let resp = if vis.is_positive() {
                            ui.interact(
                                vis,
                                egui::Id::NULL.with(("ed_stk_anim_none", anim_st.active_kind as u8)),
                                Sense::click(),
                            )
                        } else {
                            ui.interact(
                                Rect::NOTHING,
                                egui::Id::NULL.with(("ed_stk_anim_none", anim_st.active_kind as u8)),
                                Sense::hover(),
                            )
                        };
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let selected = active_id.is_none();
                        paint_clear_anim_card(ui.painter(), cr, selected, resp.hovered());
                        paint_anim_card_caption(
                            ui,
                            cleartype_text,
                            cr,
                            grid_rect,
                            "None",
                            card_w,
                            selected,
                            panel_bg,
                        );
                        if resp.clicked() {
                            apply_anim_change = Some(None);
                        }
                    }
                    Some(spec_idx) => {
                        let spec = &TEXT_ANIMATION_PRESETS[*spec_idx];
                        let selected = active_id.as_deref() == Some(spec.id);
                        let downloaded = anim_st.downloaded.contains(spec.id);
                        let favorited = anim_st.favorites.contains(spec.id);

                        let bsz = TextAnimationPanelMetrics::BADGE_CIRCLE_SIZE;
                        let dl_r = Rect::from_min_size(
                            Pos2::new(cr.max.x - (bsz + 3.0), cr.max.y - (bsz + 3.0)),
                            Vec2::splat(bsz),
                        );
                        let star_x = if downloaded {
                            cr.max.x - (bsz + 3.0)
                        } else {
                            cr.max.x - (bsz * 2.0 + 4.0)
                        };
                        let star_r = Rect::from_min_size(
                            Pos2::new(star_x, cr.max.y - (bsz + 3.0)),
                            Vec2::splat(bsz),
                        );
                        let over_sub = ui.input(|i| {
                            i.pointer.interact_pos().is_some_and(|p| {
                                star_r.contains(p) || (!downloaded && dl_r.contains(p))
                            })
                        });
                        let card_sense = if vis.is_positive() && !over_sub {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let card_resp = ui.interact(
                            if vis.is_positive() { vis } else { Rect::NOTHING },
                            egui::Id::NULL.with(("ed_stk_anim_card", spec.id, slot_idx)),
                            card_sense,
                        );
                        let star_resp = ui.interact(
                            star_r.intersect(grid_rect),
                            egui::Id::NULL.with(("ed_stk_anim_star", spec.id, slot_idx)),
                            if star_r.intersect(grid_rect).is_positive() {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let dl_resp = if !downloaded && dl_r.intersect(grid_rect).is_positive() {
                            Some(ui.interact(
                                dl_r.intersect(grid_rect),
                                egui::Id::NULL.with(("ed_stk_anim_dl", spec.id, slot_idx)),
                                Sense::click(),
                            ))
                        } else {
                            None
                        };
                        let hovered = card_resp.hovered()
                            || star_resp.hovered()
                            || dl_resp.as_ref().is_some_and(|r| r.hovered());
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }

                        paint_sticker_anim_card_chrome(
                            ui,
                            cr,
                            spec,
                            editor_icons,
                            selected,
                            hovered,
                            downloaded,
                            favorited,
                            star_r,
                            dl_r,
                        );
                        paint_anim_card_caption(
                            ui,
                            cleartype_text,
                            cr,
                            grid_rect,
                            spec.name,
                            card_w,
                            selected,
                            panel_bg,
                        );

                        if star_resp.clicked() {
                            if !anim_st.favorites.insert(spec.id.to_owned()) {
                                anim_st.favorites.remove(spec.id);
                            }
                        } else if dl_resp.as_ref().is_some_and(|r| r.clicked()) {
                            anim_st.downloaded.insert(spec.id.to_owned());
                        } else if card_resp.clicked() {
                            anim_st.downloaded.insert(spec.id.to_owned());
                            apply_anim_change = Some(Some(spec.id));
                        }
                    }
                }
            }
            if max_scroll > 0.5 && anim_st.scroll_y < max_scroll - 1.0 {
                super::text_yours_ui::paint_vertical_scroll_fade(
                    ui.painter(),
                    grid_rect.min.x,
                    grid_rect.max.x,
                    grid_rect.max.y - 16.0,
                    grid_rect.max.y,
                    8,
                    200.0,
                    panel_bg,
                );
            }
        });

        if max_scroll > 0.5 {
            let track = Rect::from_min_size(
                Pos2::new(body_rect.max.x - 8.0, grid_rect.min.y + 4.0),
                Vec2::new(5.0, (grid_rect.height() - 10.0).max(24.0)),
            );
            let sb_resp = ui.interact(
                track.expand2(Vec2::new(3.0, 0.0)),
                egui::Id::NULL.with("ed_stk_anim_sb"),
                Sense::click_and_drag(),
            );
            let thumb_h = ((grid_rect.height() / content_h.max(1.0)) * track.height())
                .clamp(24.0, track.height());
            if sb_resp.dragged() {
                let travel = (track.height() - thumb_h).max(1.0);
                anim_st.scroll_y = (anim_st.scroll_y
                    + sb_resp.drag_delta().y * (max_scroll / travel))
                    .clamp(0.0, max_scroll);
            } else if sb_resp.clicked()
                && let Some(pos) = sb_resp.interact_pointer_pos()
            {
                let travel = (track.height() - thumb_h).max(1.0);
                let ratio = ((pos.y - track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                anim_st.scroll_y = ratio * max_scroll;
            }
            let ratio = (anim_st.scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track.min.y + (track.height() - thumb_h) * ratio;
            let sb_col = if sb_resp.hovered() || sb_resp.dragged() {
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
    }

    if let Some(next_id) = apply_anim_change {
        let prev = state.timeline_clips.clone();
        let sel_ids = state.selected_timeline_clip_ids_effective();
        let mut changed = false;
        for clip in &mut state.timeline_clips {
            if sel_ids.contains(&clip.id)
                && let Some(ref mut sm) = clip.meta.sticker_meta
            {
                sm.apply_animation(anim_st.active_kind, next_id);
                changed = true;
            }
        }
        if changed {
            state.record_timeline_undo_snapshot(prev);
        }
    }

    // 4. CapCut `StickerAnimationSettingSubView.qml` bottom `36px` `controlBarContainer`:
    //    `"Duration"` (`0.1s..=max`) on `In`/`Out` tabs, `"Speed"` (`0.1s..=5.0s`) on `Loop` tab.
    if has_active_anim {
        let dur_top = (grid_rect.max.y + 6.0).round();
        let dur_rect = Rect::from_min_size(Pos2::new(left_x, dur_top), Vec2::new(inner_w, 28.0));
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(left_x, dur_top - 4.0), Vec2::new(inner_w, 1.0)),
            CornerRadius::ZERO,
            Color32::from_rgb(0x32, 0x32, 0x36),
        );
        let lbl = if matches!(anim_st.active_kind, TextAnimationKind::Loop) {
            "Speed"
        } else {
            "Duration"
        };
        let max_dur = if matches!(anim_st.active_kind, TextAnimationKind::Loop) {
            5.0_f32
        } else {
            (clip_dur_secs as f32).clamp(0.5, 5.0)
        };
        cur_dur = cur_dur.clamp(0.1, max_dur);

        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(dur_rect.min.x, dur_rect.center().y.round()),
            lbl,
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0xC8, 0xC8, 0xD0),
            panel_bg,
        );
        let val_r = Rect::from_min_size(
            Pos2::new((dur_rect.max.x - 36.0).round(), (dur_rect.center().y - 9.0).round()),
            Vec2::new(36.0, 18.0),
        );
        let val_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
        let val_txt = format!("{cur_dur:.1}s");
        cleartype_text.paint_center_w(
            ui,
            val_r.center(),
            &val_txt,
            10.5,
            CtWeight::Medium,
            Color32::from_rgb(0xE8, 0xE8, 0xEE),
            val_bg,
        );
        let slider_r = Rect::from_min_max(
            Pos2::new((dur_rect.min.x + 58.0).round(), dur_rect.center().y - 7.0),
            Pos2::new((val_r.min.x - 6.0).round(), dur_rect.center().y + 7.0),
        );
        let sl_resp = ui.interact(
            slider_r,
            egui::Id::NULL.with(("ed_stk_anim_dur_slider", anim_st.active_kind as u8)),
            Sense::click_and_drag(),
        );
        if sl_resp.hovered() || sl_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sl_resp.drag_started() {
            crate::video_transform_ui::begin_drag_undo_snapshot(ui, state);
        }
        if (sl_resp.clicked() || sl_resp.dragged())
            && let Some(pos) = sl_resp.interact_pointer_pos()
        {
            let norm = ((pos.x - slider_r.min.x) / slider_r.width().max(1.0)).clamp(0.0, 1.0);
            let span = (max_dur - 0.1).max(0.1);
            let snapped = ((0.1 + norm * span) * 10.0).round() / 10.0;
            let next_d = snapped.clamp(0.1, max_dur);
            if (next_d - cur_dur).abs() > 1e-4 {
                let prev = sl_resp.clicked().then(|| state.timeline_clips.clone());
                let sel_ids = state.selected_timeline_clip_ids_effective();
                for clip in &mut state.timeline_clips {
                    if sel_ids.contains(&clip.id)
                        && let Some(ref mut sm) = clip.meta.sticker_meta
                    {
                        sm.set_animation_duration(anim_st.active_kind, next_d);
                    }
                }
                if let Some(p) = prev {
                    state.record_timeline_undo_snapshot(p);
                }
                cur_dur = next_d;
            }
        }
        if sl_resp.drag_stopped() {
            crate::video_transform_ui::commit_drag_undo_snapshot(ui, state);
        }
        let span = (max_dur - 0.1).max(0.1);
        let frac = ((cur_dur - 0.1) / span).clamp(0.0, 1.0);
        let track_r = Rect::from_center_size(slider_r.center(), Vec2::new(slider_r.width(), 3.0));
        ui.painter()
            .rect_filled(track_r, CornerRadius::same(1), Color32::from_rgb(0x3C, 0x3C, 0x42));
        let fill_w = (track_r.width() * frac).round();
        if fill_w > 0.0 {
            ui.painter().rect_filled(
                Rect::from_min_size(track_r.min, Vec2::new(fill_w, 3.0)),
                CornerRadius::same(1),
                rgb(EditorPalette::BRAND_CYAN),
            );
        }
        let knob_c = Pos2::new((track_r.min.x + fill_w).round(), track_r.center().y);
        if sl_resp.hovered() || sl_resp.dragged() {
            ui.painter().circle_filled(
                knob_c,
                8.0,
                Color32::from_rgba_unmultiplied(0, 216, 224, 52),
            );
        }
        ui.painter().circle_filled(knob_c, 5.2, Color32::WHITE);
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, anim_st));
}

/// Paints a sticker-themed visual card preview inside CapCut `10.2.0.4372`'s Sticker Animation grid
/// (compact rounded sticker badge + directional motion trails instead of text `"ABC123"`).
#[allow(clippy::too_many_arguments)]
fn paint_sticker_anim_card_chrome(
    ui: &egui::Ui,
    cr: Rect,
    spec: &TextAnimationSpec,
    editor_icons: &EditorIconTextures,
    selected: bool,
    hovered: bool,
    downloaded: bool,
    favorited: bool,
    star_r: Rect,
    dl_r: Rect,
) {
    let painter = ui.painter();
    let r = CornerRadius::same(TextAnimationPanelMetrics::CARD_CORNER_RADIUS);
    painter.rect_filled(cr, r, Color32::from_rgb(0x28, 0x28, 0x2D));

    let [ar, ag, ab, _] = spec.accent_rgba;
    let accent = Color32::from_rgb(ar, ag, ab);
    let soft = Color32::from_rgba_unmultiplied(ar, ag, ab, 95);
    let center = cr.center();
    let badge_r = (cr.width().min(cr.height()) * 0.23).clamp(7.0, 12.0);

    // Motion cue behind the sticker emblem matching the preset's actual animation trajectory.
    match spec.motion {
        TextAnimationMotion::SlideLeft | TextAnimationMotion::SlideRight => {
            let dir = if matches!(spec.motion, TextAnimationMotion::SlideLeft) { 1.0 } else { -1.0 };
            painter.circle_filled(center + Vec2::new(dir * 7.5, 0.0), badge_r * 0.78, soft);
            painter.circle_filled(center + Vec2::new(dir * 3.8, 0.0), badge_r * 0.88, soft);
        }
        TextAnimationMotion::SlideUp | TextAnimationMotion::SlideDown | TextAnimationMotion::LiquidDrop => {
            let dir = if matches!(spec.motion, TextAnimationMotion::SlideUp) { 1.0 } else { -1.0 };
            painter.circle_filled(center + Vec2::new(0.0, dir * 6.5), badge_r * 0.78, soft);
        }
        TextAnimationMotion::ZoomPop | TextAnimationMotion::SqueezeFocus | TextAnimationMotion::RadarPulse => {
            painter.circle_stroke(center, badge_r * 1.42, Stroke::new(1.1, soft));
            painter.circle_stroke(center, badge_r * 1.15, Stroke::new(1.0, accent));
        }
        TextAnimationMotion::Bounce => {
            painter.line_segment(
                [Pos2::new(center.x - 13.0, center.y + badge_r + 3.0), Pos2::new(center.x + 13.0, center.y + badge_r + 3.0)],
                Stroke::new(1.2, soft),
            );
        }
        TextAnimationMotion::SwingTilt | TextAnimationMotion::OrbitSpin | TextAnimationMotion::SpaceFlip => {
            painter.circle_stroke(center, badge_r * 1.35, Stroke::new(1.1, soft));
            painter.circle_filled(center + Vec2::new(badge_r * 1.35, 0.0), 2.2, accent);
        }
        TextAnimationMotion::WaveMotion | TextAnimationMotion::FloatDrift => {
            let pts: Vec<Pos2> = (0..7)
                .map(|i| {
                    let u = (i as f32) / 6.0 - 0.5;
                    Pos2::new(center.x + u * 26.0, center.y + badge_r + 2.0 + (u * 7.0).sin() * 2.2)
                })
                .collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.3, accent)));
        }
        TextAnimationMotion::Glitch => {
            painter.circle_filled(center + Vec2::new(-2.4, -1.0), badge_r, Color32::from_rgba_unmultiplied(0x00, 0xE5, 0xEE, 160));
            painter.circle_filled(center + Vec2::new(2.4, 1.0), badge_r, Color32::from_rgba_unmultiplied(0xFE, 0x2C, 0x55, 160));
        }
        _ => {
            painter.circle_filled(center, badge_r * 1.25, Color32::from_rgba_unmultiplied(ar, ag, ab, 45));
        }
    }

    // Crisp peeled-sticker emblem (matches CapCut's `Stickers` top-bar icon motif).
    painter.circle_filled(center, badge_r, accent);
    let fold_c = Pos2::new(center.x + badge_r * 0.42, center.y - badge_r * 0.42);
    painter.circle_filled(fold_c, badge_r * 0.36, Color32::from_rgb(0x28, 0x28, 0x2D));
    painter.circle_stroke(fold_c, badge_r * 0.36, Stroke::new(1.0, Color32::WHITE));
    paint_diamond_sparkle(painter, center + Vec2::new(-badge_r * 0.25, badge_r * 0.15), 2.4, Color32::WHITE);

    if spec.is_pro {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let badge_r = Rect::from_min_size(Pos2::new(cr.min.x + 4.0, cr.min.y + 4.0), Vec2::splat(13.0));
        painter.image(editor_icons.proj_vip_diamond.id(), badge_r, uv, Color32::WHITE);
    }
    if hovered || favorited {
        paint_anim_action_circle(painter, star_r.center());
        paint_star_glyph(
            painter,
            star_r.center(),
            4.3,
            if favorited { Color32::from_rgb(0xFF, 0xCC, 0x38) } else { Color32::from_rgb(0xEA, 0xEA, 0xF0) },
            favorited,
        );
    }
    if !downloaded && hovered {
        paint_anim_action_circle(painter, dl_r.center());
        paint_download_badge(painter, dl_r.center());
    }
    let border = if selected {
        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.0, Color32::from_rgb(0x60, 0x60, 0x6A))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3C))
    };
    painter.rect_stroke(cr, r, border, StrokeKind::Inside);
}

/// Persistent UI state for CapCut 10.0 `Animation` Inspector tab.
#[derive(Clone)]
pub(super) struct TextAnimationUiState {
    pub active_kind: TextAnimationKind,
    pub search_query: String,
    pub favorites_only: bool,
    pub scroll_y: f32,
    pub downloaded: HashSet<String>,
    pub favorites: HashSet<String>,
}

impl Default for TextAnimationUiState {
    fn default() -> Self {
        Self {
            active_kind: TextAnimationKind::In,
            search_query: String::new(),
            favorites_only: false,
            scroll_y: 0.0,
            downloaded: HashSet::new(),
            favorites: HashSet::new(),
        }
    }
}

/// Renders the CapCut 10.0 `Animation` (`In | Out | Loop`) tab body inside `body_rect`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_caption_animation_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    is_text: bool,
) {
    let pad_x = 14.0;
    let left_x = (body_rect.min.x + pad_x).round();
    let right_x = (body_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(160.0);

    let st_id = text_animation_ui_state_id();
    let mut anim_st = ui
        .ctx()
        .data(|d| d.get_temp::<TextAnimationUiState>(st_id))
        .unwrap_or_default();

    let header_bottom_y = paint_anim_header_and_filters(
        ui,
        body_rect,
        left_x,
        right_x,
        inner_w,
        cleartype_text,
        &mut anim_st,
    );

    let mut cur_style = if is_text {
        state
            .selected_text_clip()
            .map(|c| c.effective_style(&state.caption_style).clone())
            .unwrap_or_else(::timeline::CaptionClip::default_text_style)
    } else {
        state.caption_style.clone()
    };
    let mut style_changed = false;
    let has_active_anim = cur_style
        .active_text_animation_id(anim_st.active_kind)
        .is_some();
    let duration_bar_h = if has_active_anim { 36.0 } else { 0.0 };

    // 4. 4-column `ABC123` motion grid with below-card labels (`f_001.png`..`f_021.png`).
    let matches: Vec<(usize, &'static TextAnimationSpec)> =
        text_animations_matching(anim_st.active_kind, &anim_st.search_query, false)
            .into_iter()
            .filter(|(_, s)| !anim_st.favorites_only || anim_st.favorites.contains(s.id))
            .collect();
    let grid_rect = Rect::from_min_max(
        Pos2::new(left_x, (header_bottom_y + 12.0).round()),
        Pos2::new(
            right_x,
            (body_rect.max.y - 6.0 - duration_bar_h).max(header_bottom_y + 80.0),
        ),
    );
    if anim_st.favorites_only && matches.is_empty() {
        paint_empty_favorites_state(ui, grid_rect, cleartype_text, panel_bg, "No favorites yet");
    } else if matches.is_empty() {
        paint_empty_favorites_state(ui, grid_rect, cleartype_text, panel_bg, "No animations found");
    } else {
        let include_none = !anim_st.favorites_only && anim_st.search_query.trim().is_empty();
        let mut grid_items: Vec<Option<usize>> = Vec::with_capacity(matches.len() + 1);
        if include_none {
            grid_items.push(None);
        }
        grid_items.extend(matches.into_iter().map(|(idx, _)| Some(idx)));

        const COLS: usize = 4;
        let gap = TextAnimationPanelMetrics::CARD_GAP;
        let card_w = ((inner_w - 8.0 - 3.0 * gap) / (COLS as f32))
            .floor()
            .clamp(42.0, 68.0);
        let card_h = (card_w * TextAnimationPanelMetrics::CARD_HEIGHT_RATIO)
            .round()
            .max(42.0);
        let label_h = 20.0;
        let row_pitch = card_h + label_h + TextAnimationPanelMetrics::CARD_ROW_GAP;
        let total_rows = grid_items.len().div_ceil(COLS);
        let content_h = if total_rows == 0 {
            0.0
        } else {
            (total_rows as f32) * (card_h + label_h)
                + ((total_rows - 1) as f32) * TextAnimationPanelMetrics::CARD_ROW_GAP
        };
        let max_scroll = (content_h - grid_rect.height()).max(0.0);
        if ui.rect_contains_pointer(grid_rect) && max_scroll > 0.0 {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.0 {
                anim_st.scroll_y -= dy;
            }
        }
        anim_st.scroll_y = anim_st.scroll_y.clamp(0.0, max_scroll);
        let active_id = cur_style
            .active_text_animation_id(anim_st.active_kind)
            .map(str::to_owned);

        ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
            ui.set_clip_rect(grid_rect);
            for (slot_idx, item) in grid_items.iter().enumerate() {
                let r = slot_idx / COLS;
                let c = slot_idx % COLS;
                let x = (left_x + (c as f32) * (card_w + gap)).round();
                let y = (grid_rect.min.y + (r as f32) * row_pitch - anim_st.scroll_y).round();
                let cr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
                let full_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h + label_h));
                if full_r.max.y < grid_rect.min.y || cr.min.y > grid_rect.max.y {
                    continue;
                }
                let vis = cr.intersect(grid_rect);
                match item {
                    None => {
                        let resp = if vis.is_positive() {
                            ui.interact(
                                vis,
                                egui::Id::NULL.with(("ed_cap_anim_none", anim_st.active_kind as u8)),
                                Sense::click(),
                            )
                        } else {
                            ui.interact(
                                Rect::NOTHING,
                                egui::Id::NULL.with(("ed_cap_anim_none", anim_st.active_kind as u8)),
                                Sense::hover(),
                            )
                        };
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let selected = active_id.is_none();
                        paint_clear_anim_card(ui.painter(), cr, selected, resp.hovered());
                        paint_anim_card_caption(
                            ui,
                            cleartype_text,
                            cr,
                            grid_rect,
                            "None",
                            card_w,
                            selected,
                            panel_bg,
                        );
                        if resp.clicked() {
                            cur_style.apply_text_animation(anim_st.active_kind, None);
                            style_changed = true;
                        }
                    }
                    Some(spec_idx) => {
                        let spec = &TEXT_ANIMATION_PRESETS[*spec_idx];
                        let selected = active_id.as_deref() == Some(spec.id);
                        let downloaded = anim_st.downloaded.contains(spec.id);
                        let favorited = anim_st.favorites.contains(spec.id);

                        let bsz = TextAnimationPanelMetrics::BADGE_CIRCLE_SIZE;
                        let dl_r = Rect::from_min_size(
                            Pos2::new(cr.max.x - (bsz + 3.0), cr.max.y - (bsz + 3.0)),
                            Vec2::splat(bsz),
                        );
                        let star_x = if downloaded {
                            cr.max.x - (bsz + 3.0)
                        } else {
                            cr.max.x - (bsz * 2.0 + 4.0)
                        };
                        let star_r = Rect::from_min_size(
                            Pos2::new(star_x, cr.max.y - (bsz + 3.0)),
                            Vec2::splat(bsz),
                        );
                        let over_sub = ui.input(|i| {
                            i.pointer.interact_pos().is_some_and(|p| {
                                star_r.contains(p) || (!downloaded && dl_r.contains(p))
                            })
                        });
                        let card_sense = if vis.is_positive() && !over_sub {
                            Sense::click()
                        } else {
                            Sense::hover()
                        };
                        let card_resp = ui.interact(
                            if vis.is_positive() { vis } else { Rect::NOTHING },
                            egui::Id::NULL.with(("ed_cap_anim_card", spec.id, slot_idx)),
                            card_sense,
                        );
                        let star_resp = ui.interact(
                            star_r.intersect(grid_rect),
                            egui::Id::NULL.with(("ed_cap_anim_star", spec.id, slot_idx)),
                            if star_r.intersect(grid_rect).is_positive() {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        let dl_resp = if !downloaded && dl_r.intersect(grid_rect).is_positive() {
                            Some(ui.interact(
                                dl_r.intersect(grid_rect),
                                egui::Id::NULL.with(("ed_cap_anim_dl", spec.id, slot_idx)),
                                Sense::click(),
                            ))
                        } else {
                            None
                        };
                        let hovered = card_resp.hovered()
                            || star_resp.hovered()
                            || dl_resp.as_ref().is_some_and(|r| r.hovered());
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }

                        paint_anim_card_chrome(
                            ui,
                            cr,
                            spec,
                            editor_icons,
                            selected,
                            hovered,
                            downloaded,
                            favorited,
                            star_r,
                            dl_r,
                        );
                        paint_anim_card_caption(
                            ui,
                            cleartype_text,
                            cr,
                            grid_rect,
                            spec.name,
                            card_w,
                            selected,
                            panel_bg,
                        );

                        if star_resp.clicked() {
                            if !anim_st.favorites.insert(spec.id.to_owned()) {
                                anim_st.favorites.remove(spec.id);
                            }
                        } else if dl_resp.as_ref().is_some_and(|r| r.clicked()) {
                            anim_st.downloaded.insert(spec.id.to_owned());
                        } else if card_resp.clicked() {
                            anim_st.downloaded.insert(spec.id.to_owned());
                            cur_style.apply_text_animation(anim_st.active_kind, Some(spec.id));
                            style_changed = true;
                        }
                    }
                }
            }
            if max_scroll > 0.5 && anim_st.scroll_y < max_scroll - 1.0 {
                super::text_yours_ui::paint_vertical_scroll_fade(
                    ui.painter(),
                    grid_rect.min.x,
                    grid_rect.max.x,
                    grid_rect.max.y - 16.0,
                    grid_rect.max.y,
                    8,
                    200.0,
                    panel_bg,
                );
            }
        });

        // Vertical scrollbar thumb (`ScrollBar.vertical`).
        if max_scroll > 0.5 {
            let track = Rect::from_min_size(
                Pos2::new(body_rect.max.x - 8.0, grid_rect.min.y + 4.0),
                Vec2::new(5.0, (grid_rect.height() - 10.0).max(24.0)),
            );
            let sb_resp = ui.interact(
                track.expand2(Vec2::new(3.0, 0.0)),
                egui::Id::NULL.with("ed_cap_anim_sb"),
                Sense::click_and_drag(),
            );
            let thumb_h = ((grid_rect.height() / content_h.max(1.0)) * track.height())
                .clamp(24.0, track.height());
            if sb_resp.dragged() {
                let travel = (track.height() - thumb_h).max(1.0);
                anim_st.scroll_y = (anim_st.scroll_y
                    + sb_resp.drag_delta().y * (max_scroll / travel))
                    .clamp(0.0, max_scroll);
            } else if sb_resp.clicked()
                && let Some(pos) = sb_resp.interact_pointer_pos()
            {
                let travel = (track.height() - thumb_h).max(1.0);
                let ratio = ((pos.y - track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                anim_st.scroll_y = ratio * max_scroll;
            }
            let ratio = (anim_st.scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = track.min.y + (track.height() - thumb_h) * ratio;
            let sb_col = if sb_resp.hovered() || sb_resp.dragged() {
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
    }

    // 5. Contextual `Duration` slider bar at bottom when an active animation is chosen (`0.1..=5.0s`).
    if has_active_anim
        && paint_anim_duration_slider(
            ui,
            left_x,
            inner_w,
            grid_rect,
            anim_st.active_kind,
            &mut cur_style,
            cleartype_text,
            panel_bg,
        )
    {
        style_changed = true;
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, anim_st));
    if style_changed {
        if is_text {
            if let Some(clip) = state.selected_text_clip_mut() {
                clip.text_style = Some(cur_style);
            }
        } else {
            state.caption_style = cur_style;
        }
    }
}

/// Renders the `In | Out | Loop` header, search box, hairline divider, and `[★] / [All]` filter pills.
fn paint_anim_header_and_filters(
    ui: &mut egui::Ui,
    body_rect: Rect,
    left_x: f32,
    right_x: f32,
    inner_w: f32,
    cleartype_text: &mut ClearTypeTextCache,
    anim_st: &mut TextAnimationUiState,
) -> f32 {
    let sub_bar = Rect::from_min_size(
        Pos2::new(left_x, (body_rect.min.y + 12.0).round()),
        Vec2::new(inner_w, TextAnimationPanelMetrics::SUBTAB_HEIGHT),
    );
    ui.painter()
        .rect_filled(sub_bar, CornerRadius::same(6), Color32::from_rgb(0x24, 0x24, 0x27));
    let seg_w = sub_bar.width() / (TextAnimationKind::ALL.len() as f32);
    for (idx, &kind) in TextAnimationKind::ALL.iter().enumerate() {
        let seg_x0 = (sub_bar.min.x + (idx as f32) * seg_w).round();
        let seg_x1 = if idx + 1 == TextAnimationKind::ALL.len() {
            sub_bar.max.x
        } else {
            (sub_bar.min.x + ((idx + 1) as f32) * seg_w).round()
        };
        let seg_r = Rect::from_min_max(Pos2::new(seg_x0, sub_bar.min.y), Pos2::new(seg_x1, sub_bar.max.y));
        let resp = ui.interact(
            seg_r,
            egui::Id::NULL.with(("ed_cap_anim_subtab", idx)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let selected = anim_st.active_kind == kind;
        let bg = if selected {
            Color32::from_rgb(0x3E, 0x3E, 0x44)
        } else if resp.hovered() {
            Color32::from_rgb(0x2C, 0x2C, 0x30)
        } else {
            Color32::from_rgb(0x24, 0x24, 0x27)
        };
        if selected || resp.hovered() {
            ui.painter()
                .rect_filled(seg_r.shrink(1.0), CornerRadius::same(5), bg);
        }
        let txt_col = if selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xB4, 0xB4, 0xBC)
        };
        cleartype_text.paint_center_w(
            ui,
            seg_r.center().round(),
            kind.label(),
            11.0,
            if selected { CtWeight::Medium } else { CtWeight::Regular },
            txt_col,
            bg,
        );
        if resp.clicked() {
            anim_st.active_kind = kind;
        }
    }

    let search_rect = Rect::from_min_size(
        Pos2::new(left_x, (sub_bar.max.y + 10.0).round()),
        Vec2::new(inner_w, TextAnimationPanelMetrics::SEARCH_BOX_HEIGHT),
    );
    ui.painter().rect(
        search_rect,
        CornerRadius::same(6),
        Color32::from_rgb(0x1D, 0x1D, 0x20),
        Stroke::new(1.0, Color32::from_rgb(0x32, 0x32, 0x36)),
        StrokeKind::Inside,
    );
    paint_search_loupe(
        ui.painter(),
        Pos2::new((search_rect.min.x + 14.0).round(), search_rect.center().y.round()),
        5.0,
        Color32::from_rgb(0x7C, 0x7C, 0x84),
    );
    let has_query = !anim_st.search_query.is_empty();
    let edit_r = Rect::from_min_max(
        Pos2::new(search_rect.min.x + 25.0, search_rect.min.y + 4.0),
        Pos2::new(
            search_rect.max.x - if has_query { 22.0 } else { 8.0 },
            search_rect.max.y - 4.0,
        ),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |sub_ui| {
        sub_ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.hovered.bg_fill = Color32::TRANSPARENT;
        sub_ui.visuals_mut().widgets.active.bg_fill = Color32::TRANSPARENT;
        sub_ui.add_sized(
            edit_r.size(),
            egui::TextEdit::singleline(&mut anim_st.search_query)
                .id(egui::Id::NULL.with("ed_cap_anim_search_input"))
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.5))
                .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEE))
                .hint_text(
                    egui::RichText::new("People are searching Typewriter")
                        .size(11.0)
                        .color(Color32::from_rgb(0x72, 0x72, 0x7A)),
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
            egui::Id::NULL.with("ed_cap_anim_search_clear"),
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
            anim_st.search_query.clear();
        }
    }

    let div_y = (search_rect.max.y + 6.0).round();
    ui.painter().line_segment(
        [Pos2::new(left_x, div_y), Pos2::new(right_x, div_y)],
        Stroke::new(1.0, Color32::from_rgb(0x2D, 0x2D, 0x32)),
    );

    let bar_top = (search_rect.max.y + 12.0).round();
    let pill_h = TextAnimationPanelMetrics::FILTER_PILL_HEIGHT;
    let fav_rect = Rect::from_min_size(Pos2::new(left_x, bar_top), Vec2::new(30.0, pill_h));
    let fav_resp = ui.interact(
        fav_rect,
        egui::Id::NULL.with("ed_cap_anim_favorites_btn"),
        Sense::click(),
    );
    if fav_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fav_bg = if anim_st.favorites_only {
        Color32::from_rgb(0x46, 0x46, 0x4D)
    } else if fav_resp.hovered() {
        Color32::from_rgb(0x35, 0x35, 0x3B)
    } else {
        Color32::from_rgb(0x2D, 0x2D, 0x32)
    };
    ui.painter()
        .rect_filled(fav_rect, CornerRadius::same(12), fav_bg);
    if anim_st.favorites_only {
        ui.painter().rect_stroke(
            fav_rect,
            CornerRadius::same(12),
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
    }
    paint_star_glyph(
        ui.painter(),
        fav_rect.center(),
        5.4,
        if anim_st.favorites_only {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0xD8, 0xD8, 0xE0)
        },
        true,
    );
    if fav_resp.clicked() {
        anim_st.favorites_only = true;
    }

    let all_rect = Rect::from_min_size(
        Pos2::new(
            (fav_rect.max.x + TextAnimationPanelMetrics::FILTER_PILL_GAP).round(),
            bar_top,
        ),
        Vec2::new(40.0, pill_h),
    );
    let all_resp = ui.interact(
        all_rect,
        egui::Id::NULL.with("ed_cap_anim_all_btn"),
        Sense::click(),
    );
    if all_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let all_selected = !anim_st.favorites_only;
    let all_bg = if all_selected {
        Color32::from_rgb(0x46, 0x46, 0x4D)
    } else if all_resp.hovered() {
        Color32::from_rgb(0x35, 0x35, 0x3A)
    } else {
        Color32::from_rgb(0x2A, 0x2A, 0x2F)
    };
    ui.painter()
        .rect_filled(all_rect, CornerRadius::same(12), all_bg);
    cleartype_text.paint_center_w(
        ui,
        all_rect.center().round(),
        "All",
        11.0,
        if all_selected { CtWeight::Medium } else { CtWeight::Regular },
        if all_selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xC0, 0xC0, 0xC8)
        },
        all_bg,
    );
    if all_resp.clicked() {
        anim_st.favorites_only = false;
        anim_st.scroll_y = 0.0;
    }

    all_rect.max.y
}

/// Renders the contextual `Duration` / `Speed` bar at the bottom of the Animation panel.
#[allow(clippy::too_many_arguments)]
fn paint_anim_duration_slider(
    ui: &mut egui::Ui,
    left_x: f32,
    inner_w: f32,
    grid_rect: Rect,
    active_kind: TextAnimationKind,
    cur_style: &mut timeline::CaptionStyle,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> bool {
    let mut style_changed = false;
    let dur_top = (grid_rect.max.y + 6.0).round();
    let dur_rect = Rect::from_min_size(Pos2::new(left_x, dur_top), Vec2::new(inner_w, 28.0));
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, dur_top - 4.0), Vec2::new(inner_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x32, 0x32, 0x36),
    );
    let lbl = if matches!(active_kind, TextAnimationKind::Loop) {
        "Speed"
    } else {
        "Duration"
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(dur_rect.min.x, dur_rect.center().y.round()),
        lbl,
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0xC8, 0xC8, 0xD0),
        panel_bg,
    );
    let mut dur = cur_style.text_animation_duration(active_kind);
    let val_r = Rect::from_min_size(
        Pos2::new((dur_rect.max.x - 34.0).round(), (dur_rect.center().y - 9.0).round()),
        Vec2::new(34.0, 18.0),
    );
    let val_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
    ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
    let val_txt = format!("{dur:.1}s");
    cleartype_text.paint_center_w(
        ui,
        val_r.center(),
        &val_txt,
        10.5,
        CtWeight::Medium,
        Color32::from_rgb(0xE8, 0xE8, 0xEE),
        val_bg,
    );
    let slider_r = Rect::from_min_max(
        Pos2::new((dur_rect.min.x + 56.0).round(), dur_rect.center().y - 7.0),
        Pos2::new((val_r.min.x - 6.0).round(), dur_rect.center().y + 7.0),
    );
    let sl_resp = ui.interact(
        slider_r,
        egui::Id::NULL.with(("ed_cap_anim_dur_slider", active_kind as u8)),
        Sense::click_and_drag(),
    );
    if sl_resp.hovered() || sl_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if (sl_resp.clicked() || sl_resp.dragged())
        && let Some(pos) = sl_resp.interact_pointer_pos()
    {
        let norm = ((pos.x - slider_r.min.x) / slider_r.width().max(1.0)).clamp(0.0, 1.0);
        let snapped = ((0.1 + norm * 4.9) * 10.0).round() / 10.0;
        dur = snapped.clamp(0.1, 5.0);
        cur_style.set_text_animation_duration(active_kind, dur);
        style_changed = true;
    }
    let frac = ((dur - 0.1) / 4.9).clamp(0.0, 1.0);
    let track_r = Rect::from_center_size(slider_r.center(), Vec2::new(slider_r.width(), 3.0));
    ui.painter()
        .rect_filled(track_r, CornerRadius::same(1), Color32::from_rgb(0x3C, 0x3C, 0x42));
    let fill_w = (track_r.width() * frac).round();
    if fill_w > 0.0 {
        ui.painter().rect_filled(
            Rect::from_min_size(track_r.min, Vec2::new(fill_w, 3.0)),
            CornerRadius::same(1),
            rgb(EditorPalette::BRAND_CYAN),
        );
    }
    let knob_c = Pos2::new((track_r.min.x + fill_w).round(), track_r.center().y);
    if sl_resp.hovered() || sl_resp.dragged() {
        ui.painter().circle_filled(
            knob_c,
            8.0,
            Color32::from_rgba_unmultiplied(0, 216, 224, 52),
        );
    }
    ui.painter().circle_filled(knob_c, 5.2, Color32::WHITE);
    style_changed
}

fn paint_clear_anim_card(painter: &egui::Painter, cr: Rect, selected: bool, hovered: bool) {
    let bg = if hovered {
        Color32::from_rgb(0x31, 0x31, 0x36)
    } else {
        Color32::from_rgb(0x25, 0x25, 0x29)
    };
    let border = if selected {
        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.0, Color32::from_rgb(0x64, 0x64, 0x6E))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3B))
    };
    painter.rect(
        cr,
        CornerRadius::same(TextAnimationPanelMetrics::CARD_CORNER_RADIUS),
        bg,
        border,
        StrokeKind::Inside,
    );

    let c = cr.center();
    let r = (cr.height() * 0.24).clamp(8.0, 13.0);
    let col = if selected {
        Color32::from_rgb(0xDA, 0xDA, 0xE2)
    } else {
        Color32::from_rgb(0x88, 0x88, 0x90)
    };
    painter.circle_stroke(c, r, Stroke::new(1.4, col));
    let d = r * 0.68;
    painter.line_segment(
        [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
        Stroke::new(1.4, col),
    );
}

/// Paints one circular translucent dark backdrop pill behind a bottom-right card action icon.
fn paint_anim_action_circle(painter: &egui::Painter, center: Pos2) {
    let radius = TextAnimationPanelMetrics::BADGE_CIRCLE_SIZE * 0.5;
    painter.circle_filled(center, radius, Color32::from_rgba_unmultiplied(18, 18, 22, 195));
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(0.6, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
    );
}

/// Renders centered below-card caption with CapCut 10.0 pixel-measured middle-ellipsis (`...`).
#[allow(clippy::too_many_arguments)]
fn paint_anim_card_caption(
    ui: &mut egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    cr: Rect,
    grid_rect: Rect,
    label: &str,
    card_w: f32,
    selected: bool,
    panel_bg: Color32,
) {
    let lbl_y = (cr.max.y + 10.0).round();
    if lbl_y + 6.0 > grid_rect.max.y {
        return;
    }
    let lbl_col = if selected {
        Color32::WHITE
    } else {
        rgb(EditorPalette::TEXT_SECONDARY)
    };
    let disp = super::text_yours_ui::fit_label_middle_ellipsis(
        ui,
        cleartype_text,
        label,
        TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE,
        CtWeight::Regular,
        lbl_col,
        panel_bg,
        card_w + 2.0,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(cr.center().x.round(), lbl_y),
        &disp,
        TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE,
        CtWeight::Regular,
        lbl_col,
        panel_bg,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_anim_card_chrome(
    ui: &mut egui::Ui,
    cr: Rect,
    spec: &TextAnimationSpec,
    editor_icons: &EditorIconTextures,
    selected: bool,
    hovered: bool,
    downloaded: bool,
    favorited: bool,
    star_r: Rect,
    dl_r: Rect,
) {
    let border = if selected {
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
    } else if hovered {
        Stroke::new(1.0, Color32::from_rgb(0x64, 0x64, 0x6E))
    } else {
        Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3C))
    };
    super::text_animation_thumbs::paint_text_animation_raster_bg(
        ui,
        cr,
        spec,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
    );
    if hovered || selected {
        ui.painter().rect(
            cr,
            CornerRadius::same(TextAnimationPanelMetrics::CARD_CORNER_RADIUS),
            Color32::TRANSPARENT,
            border,
            StrokeKind::Inside,
        );
    }

    paint_text_animation_art(ui.painter(), cr, spec);

    if spec.is_pro {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let pro_r = Rect::from_min_size(Pos2::new(cr.min.x + 4.0, cr.min.y + 4.0), Vec2::splat(13.0));
        ui.painter()
            .image(editor_icons.proj_vip_diamond.id(), pro_r, uv, Color32::WHITE);
    }

    paint_anim_action_circle(ui.painter(), star_r.center());
    let star_col = if favorited {
        Color32::from_rgb(0xFF, 0xCC, 0x38)
    } else {
        Color32::from_rgb(0xEA, 0xEA, 0xF0)
    };
    paint_star_glyph(ui.painter(), star_r.center(), 4.3, star_col, favorited);

    if !downloaded {
        paint_anim_action_circle(ui.painter(), dl_r.center());
        paint_download_badge(ui.painter(), dl_r.center());
    }
}

/// Renders stylized `ABC123` motion thumbnail artwork inside an `Animation` card (`In` part 1 +
/// remaining `Out`/`Loop` motions completed in PR 9).
pub(super) fn paint_text_animation_art(
    painter: &egui::Painter,
    cr: Rect,
    spec: &TextAnimationSpec,
) {
    let [r, g, b, _] = spec.accent_rgba;
    let accent = Color32::from_rgb(r, g, b);
    let soft = Color32::from_rgba_unmultiplied(r, g, b, 92);
    let mist = Color32::from_rgba_unmultiplied(r, g, b, 42);
    let center = Pos2::new(cr.center().x, cr.center().y - 3.0);
    let fsz = (cr.height() * 0.25).clamp(11.0, 14.0);
    let font = egui::FontId::new(fsz, egui::FontFamily::Proportional);

    match spec.card_visual() {
        TextAnimationCardVisual::PhantomSmoke => {
            painter.text(center + Vec2::new(-1.5, 0.5), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
            return;
        }
        TextAnimationCardVisual::SoakedIn => {
            painter.text(center + Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), Color32::from_rgba_unmultiplied(0, 0, 0, 120));
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
            return;
        }
        TextAnimationCardVisual::ThunderSmoke => {
            painter.text(center + Vec2::new(-1.0, 0.0), egui::Align2::CENTER_CENTER, "AB", font.clone(), Color32::WHITE);
            painter.text(center + Vec2::new(11.0, 1.0), egui::Align2::CENTER_CENTER, "c", font, Color32::from_rgb(220, 198, 255));
            return;
        }
        TextAnimationCardVisual::GlitchBlock => {
            let split_y = center.y - 0.5;
            let top_clip = Rect::from_min_max(cr.min, Pos2::new(cr.max.x, split_y));
            let bot_clip = Rect::from_min_max(Pos2::new(cr.min.x, split_y + 1.5), cr.max);
            painter.with_clip_rect(top_clip).text(
                center + Vec2::new(-2.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "ABC 123",
                font.clone(),
                Color32::WHITE,
            );
            painter.with_clip_rect(bot_clip).text(
                center + Vec2::new(2.2, 0.4),
                egui::Align2::CENTER_CENTER,
                "ABC 123",
                font,
                Color32::from_rgba_unmultiplied(212, 236, 252, 224),
            );
            painter.line_segment(
                [Pos2::new(cr.min.x + 8.0, split_y + 0.6), Pos2::new(cr.max.x - 8.0, split_y + 0.6)],
                Stroke::new(1.5, Color32::from_rgb(0x28, 0x29, 0x2E)),
            );
            return;
        }
        TextAnimationCardVisual::GradualReveal => {
            let fade_clip = Rect::from_min_max(cr.min, Pos2::new(center.x - 1.5, cr.max.y));
            let crisp_clip = Rect::from_min_max(Pos2::new(center.x - 1.5, cr.min.y), cr.max);
            painter.with_clip_rect(fade_clip).text(
                center,
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font.clone(),
                Color32::from_rgba_unmultiplied(220, 224, 232, 165),
            );
            painter.with_clip_rect(crisp_clip).text(
                center,
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font,
                Color32::from_rgb(0xF2, 0xF4, 0xF8),
            );
            return;
        }
        TextAnimationCardVisual::FractureWave => {
            painter.text(
                center + Vec2::new(-2.4, -0.8),
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font.clone(),
                Color32::from_rgba_unmultiplied(240, 244, 255, 78),
            );
            painter.text(
                center + Vec2::new(2.0, 0.8),
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font.clone(),
                Color32::from_rgba_unmultiplied(220, 228, 246, 68),
            );
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
            return;
        }
        TextAnimationCardVisual::CrossGlitter => {
            for (dx, dy, rad, alpha) in [
                (-16.0, -9.0, 1.0, 245),
                (-11.5, -6.5, 1.3, 255),
                (-7.0, -3.5, 0.9, 230),
                (-13.0, -2.0, 1.1, 220),
                (-4.0, 1.5, 1.2, 235),
                (-9.5, 3.0, 0.9, 210),
                (1.5, 4.5, 1.0, 200),
                (-14.5, 6.0, 0.8, 190),
            ] {
                painter.circle_filled(
                    center + Vec2::new(dx, dy),
                    rad,
                    Color32::from_rgba_unmultiplied(244, 248, 255, alpha),
                );
            }
            paint_diamond_sparkle(painter, center + Vec2::new(-11.5, -6.5), 2.1, Color32::WHITE);
            return;
        }
        _ => {}
    }

    match spec.motion {
        TextAnimationMotion::SprayParticle => {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, center.y - 3.0), Vec2::new(cr.width() * 0.68, 8.0)),
                CornerRadius::same(4),
                mist,
            );
            for (dx, dy, rad) in [
                (-16.0, -7.0, 1.4),
                (-7.0, -9.0, 1.2),
                (5.0, -8.5, 1.5),
                (15.0, -6.5, 1.3),
                (-11.0, 7.0, 1.1),
                (11.0, 6.5, 1.2),
            ] {
                painter.circle_filled(center + Vec2::new(dx, dy), rad, accent);
            }
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, soft);
            painter.text(
                center + Vec2::new(-8.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "AB",
                egui::FontId::new(fsz, egui::FontFamily::Proportional),
                Color32::WHITE,
            );
        }
        TextAnimationMotion::SmokeReveal => {
            for (dx, dy, rad) in [(-10.0, -2.0, 11.0), (4.0, -5.0, 13.0), (14.0, 1.0, 9.0)] {
                painter.circle_filled(center + Vec2::new(dx, dy), rad, mist);
            }
            painter.text(center + Vec2::new(1.5, 1.0), egui::Align2::CENTER_CENTER, "ABC", font.clone(), soft);
            painter.text(
                center + Vec2::new(-6.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "A",
                font,
                Color32::from_rgba_unmultiplied(244, 246, 250, 220),
            );
        }
        TextAnimationMotion::SqueezeFocus => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(cr.width() * 0.72, 12.0)),
                CornerRadius::same(4),
                mist,
            );
            painter.text(center + Vec2::new(-2.2, 0.0), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center + Vec2::new(2.2, 0.0), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::Typewriter => {
            painter.text(
                Pos2::new(center.x - 10.0, center.y),
                egui::Align2::CENTER_CENTER,
                "A",
                font,
                Color32::WHITE,
            );
            painter.line_segment(
                [Pos2::new(center.x - 2.0, center.y - 6.5), Pos2::new(center.x - 2.0, center.y + 6.5)],
                Stroke::new(1.6, Color32::WHITE),
            );
        }
        TextAnimationMotion::TypewriterCursor => {
            painter.text(
                Pos2::new(center.x - 8.0, center.y),
                egui::Align2::CENTER_CENTER,
                "AB",
                font.clone(),
                accent,
            );
            painter.line_segment(
                [Pos2::new(center.x + 2.0, center.y + 6.0), Pos2::new(center.x + 12.0, center.y + 6.0)],
                Stroke::new(1.8, accent),
            );
            painter.text(
                center + Vec2::new(0.0, 1.0),
                egui::Align2::CENTER_CENTER,
                "AB_",
                font,
                mist,
            );
        }
        TextAnimationMotion::ZoomPop => {
            let big = egui::FontId::new(fsz * 1.18, egui::FontFamily::Proportional);
            painter.text(center + Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, "ABC123", big, soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::SlantedOpen => {
            painter.line_segment(
                [center + Vec2::new(-16.0, -10.0), center + Vec2::new(16.0, 10.0)],
                Stroke::new(1.8, accent),
            );
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::SpaceFlip => {
            painter.text(center + Vec2::new(-3.0, -4.0), egui::Align2::CENTER_CENTER, "ABC", font.clone(), mist);
            painter.text(center + Vec2::new(3.0, 3.0), egui::Align2::CENTER_CENTER, "123", font.clone(), soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::WaveMotion => {
            let mut pts = Vec::with_capacity(9);
            for i in 0..9 {
                let u = (i as f32) / 8.0 - 0.5;
                pts.push(Pos2::new(center.x + u * cr.width() * 0.68, center.y + 8.5 + (u * 7.0).sin() * 2.8));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.5, accent)));
            painter.text(center + Vec2::new(1.0, -1.5), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center + Vec2::new(0.0, -2.5), egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::Glitch => {
            painter.text(
                center + Vec2::new(-2.0, -0.8),
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font.clone(),
                Color32::from_rgba_unmultiplied(64, 244, 255, 190),
            );
            painter.text(
                center + Vec2::new(2.0, 0.8),
                egui::Align2::CENTER_CENTER,
                "ABC123",
                font.clone(),
                Color32::from_rgba_unmultiplied(255, 64, 128, 190),
            );
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::Bounce => {
            let pts = vec![
                center + Vec2::new(-18.0, 6.0),
                center + Vec2::new(-6.0, -8.0),
                center + Vec2::new(8.0, 4.0),
                center + Vec2::new(18.0, -5.0),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.2, accent)));
            painter.line_segment(
                [center + Vec2::new(-18.0, 8.5), center + Vec2::new(18.0, 8.5)],
                Stroke::new(1.0, mist),
            );
            painter.text(center + Vec2::new(0.0, -2.0), egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::StarFlow => {
            painter.line_segment(
                [center + Vec2::new(-16.0, 4.0), center + Vec2::new(14.0, -4.0)],
                Stroke::new(1.4, soft),
            );
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC1~", font, Color32::WHITE);
            paint_diamond_sparkle(painter, center + Vec2::new(14.0, -6.0), 3.6, accent);
        }
        TextAnimationMotion::RadarPulse => {
            painter.circle_stroke(center, 11.0, Stroke::new(1.1, soft));
            painter.circle_stroke(center, 16.5, Stroke::new(0.9, mist));
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, accent);
        }
        TextAnimationMotion::FlickerGlow => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(cr.width() * 0.72, 14.0)),
                CornerRadius::same(6),
                mist,
            );
            painter.text(center + Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, accent);
        }
        TextAnimationMotion::FireBurn => {
            painter.circle_filled(center + Vec2::new(0.0, 2.0), 14.0, mist);
            for (dx, dy, rad) in [(-14.0, -9.0, 1.5), (-2.0, -11.0, 1.8), (11.0, -8.5, 1.4), (5.0, -12.5, 1.1)] {
                painter.circle_filled(center + Vec2::new(dx, dy), rad, accent);
            }
            painter.text(center + Vec2::new(0.0, 1.2), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), accent);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::ScanlineWarp => {
            painter.line_segment(
                [Pos2::new(center.x + 2.0, center.y - 10.0), Pos2::new(center.x + 2.0, center.y + 10.0)],
                Stroke::new(1.4, accent),
            );
            painter.text(
                Pos2::new(center.x - 8.0, center.y),
                egui::Align2::CENTER_CENTER,
                "AB|",
                font,
                Color32::WHITE,
            );
        }
        TextAnimationMotion::HeartBurst => {
            for (dx, dy, rad) in [(-14.0, -9.0, 2.2), (12.0, -8.0, 2.0), (-8.0, -11.0, 1.6), (4.0, -10.0, 1.8)] {
                painter.circle_filled(center + Vec2::new(dx, dy), rad, accent);
            }
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::SlideLeft
        | TextAnimationMotion::SlideRight
        | TextAnimationMotion::SlideUp
        | TextAnimationMotion::SlideDown
        | TextAnimationMotion::LiquidDrop => {
            let dir_sign = if spec.kind == timeline::TextAnimationKind::Out { -1.0 } else { 1.0 };
            let trail = match spec.motion {
                TextAnimationMotion::SlideLeft => Vec2::new(6.0 * dir_sign, 0.0),
                TextAnimationMotion::SlideRight => Vec2::new(-6.0 * dir_sign, 0.0),
                TextAnimationMotion::SlideUp => Vec2::new(0.0, 5.0 * dir_sign),
                _ => Vec2::new(0.0, -5.0 * dir_sign),
            };
            painter.text(center + trail, egui::Align2::CENTER_CENTER, "ABC123", font.clone(), mist);
            painter.text(center + trail * 0.5, egui::Align2::CENTER_CENTER, "ABC123", font.clone(), soft);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::SwingTilt => {
            painter.line_segment(
                [Pos2::new(center.x, center.y - 12.0), center],
                Stroke::new(0.9, mist),
            );
            painter.circle_filled(Pos2::new(center.x, center.y - 12.0), 1.6, accent);
            painter.text(center + Vec2::new(0.0, 2.0), egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::FloatDrift => {
            painter.line_segment(
                [center + Vec2::new(-16.0, 9.0), center + Vec2::new(16.0, 9.0)],
                Stroke::new(1.2, soft),
            );
            painter.text(center + Vec2::new(0.0, -2.5), egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
        TextAnimationMotion::OrbitSpin => {
            painter.circle_stroke(center, 15.0, Stroke::new(1.0, soft));
            painter.circle_filled(center + Vec2::new(-15.0, 0.0), 1.5, mist);
            painter.circle_filled(center + Vec2::new(15.0, 0.0), 2.1, accent);
            painter.text(center + Vec2::new(0.8, 0.8), egui::Align2::CENTER_CENTER, "ABC123", font.clone(), mist);
            painter.text(center, egui::Align2::CENTER_CENTER, "ABC123", font, Color32::WHITE);
        }
    }
}
