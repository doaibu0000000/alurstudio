//! CapCut 9.9-matched `Adjust` inspector tab (`Basic | HSL | Curves | Color wheel | Mask`).
//!
//! Renders the complete scrollable `Adjust > Basic` layout: `Auto adjust`, `Color match`,
//! `Color correction`, `LUT` (`Name` dropdown + `Intensity` slider), `Protect skin tone`
//! toggle, `Adjust` (`Color` gradient sliders, `Lightness` sliders, `Effects` sliders),
//! floating overlay scrollbar, and fixed bottom `Save as preset` / `Apply to all` footer.

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

const ADJUST_SUB_TABS: [&str; 5] = ["Basic", "HSL", "Curves", "Color wheel", "Mask"];
const ADJUST_TOP_ROWS: [&str; 3] = ["Auto adjust", "Color match", "Color correction"];

#[derive(Clone, Copy, Debug)]
struct AdjustSliderSpec {
    id: &'static str,
    label: &'static str,
    min_val: f32,
    max_val: f32,
    grad: Option<(Color32, Color32)>,
}

const ADJUST_COLOR_SLIDERS: [AdjustSliderSpec; 3] = [
    AdjustSliderSpec {
        id: "ed_adj_temp",
        label: "Temp",
        min_val: -50.0,
        max_val: 50.0,
        grad: Some((Color32::from_rgb(0x16, 0x5C, 0xF0), Color32::from_rgb(0xEC, 0xD8, 0x20))),
    },
    AdjustSliderSpec {
        id: "ed_adj_tint",
        label: "Tint",
        min_val: -50.0,
        max_val: 50.0,
        grad: Some((Color32::from_rgb(0x1C, 0xB8, 0x38), Color32::from_rgb(0xDA, 0x1C, 0xE8))),
    },
    AdjustSliderSpec {
        id: "ed_adj_sat",
        label: "Saturation",
        min_val: -50.0,
        max_val: 50.0,
        grad: Some((Color32::from_rgb(0x46, 0x46, 0x4C), Color32::from_rgb(0xE8, 0x1C, 0x1C))),
    },
];

const ADJUST_LIGHTNESS_SLIDERS: [AdjustSliderSpec; 7] = [
    AdjustSliderSpec { id: "ed_adj_exp", label: "Exposure", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_con", label: "Contrast", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_hi", label: "Highlight", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_sh", label: "Shadow", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_wh", label: "Whites", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_bl", label: "Blacks", min_val: -50.0, max_val: 50.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_br", label: "Brilliance", min_val: -50.0, max_val: 50.0, grad: None },
];

const ADJUST_EFFECTS_SLIDERS: [AdjustSliderSpec; 5] = [
    AdjustSliderSpec { id: "ed_adj_sharp", label: "Sharpen", min_val: 0.0, max_val: 100.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_clar", label: "Clarity", min_val: 0.0, max_val: 100.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_part", label: "Particles", min_val: 0.0, max_val: 100.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_fade", label: "Fade", min_val: 0.0, max_val: 100.0, grad: None },
    AdjustSliderSpec { id: "ed_adj_vig", label: "Vignette", min_val: -50.0, max_val: 50.0, grad: None },
];

/// Renders CapCut 9.9 `Adjust` inspector body inside `body_rect`, live-syncing `Auto adjust`
/// (`smart_color`) toggle & `Intensity` (`0..=100`, default `80`) with the selected timeline clip.
#[allow(clippy::too_many_arguments)]
pub fn render_adjust_inspector_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut timeline::EditorWorkspaceState,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let sub_id = egui::Id::NULL.with("ed_adj_sub_tab");
    let mut active_sub = ui.ctx().data(|d| d.get_temp::<usize>(sub_id)).unwrap_or(0);

    let left_x = (body_rect.min.x + 12.0).round();
    let right_x = (body_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);

    // 1. Segmented sub-tab pill bar: `Basic | HSL | Curves | Color wheel | Mask`.
    let seg_rect = Rect::from_min_size(
        Pos2::new(left_x, (body_rect.min.y + 10.0).round()),
        Vec2::new(content_w, 26.0),
    );
    let seg_bg = Color32::from_rgb(0x1D, 0x1D, 0x1F);
    ui.painter().rect_filled(seg_rect, CornerRadius::same(5), seg_bg);
    let frac = [0.18_f32, 0.16, 0.20, 0.28, 0.18];
    let mut cx = seg_rect.min.x;
    for (i, &lbl) in ADJUST_SUB_TABS.iter().enumerate() {
        let cw = if i == 4 { seg_rect.max.x - cx } else { (seg_rect.width() * frac[i]).round() };
        let cell = Rect::from_min_size(Pos2::new(cx, seg_rect.min.y), Vec2::new(cw, seg_rect.height()));
        cx += cw;
        let resp = ui.interact(cell, egui::Id::NULL.with(("ed_adj_sub", i)), Sense::click());
        let active = active_sub == i;
        let cbg = if active {
            let fill = Color32::from_rgb(0x38, 0x38, 0x3C);
            ui.painter().rect_filled(cell.shrink(2.0), CornerRadius::same(4), fill);
            fill
        } else {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            seg_bg
        };
        let fg = if active || resp.hovered() {
            rgb(EditorPalette::TEXT_PRIMARY)
        } else {
            Color32::from_rgb(0xB8, 0xB8, 0xC0)
        };
        cleartype_text.paint_center_w(
            ui,
            cell.center().round(),
            lbl,
            10.5,
            if active { CtWeight::Medium } else { CtWeight::Regular },
            fg,
            cbg,
        );
        if resp.clicked() {
            active_sub = i;
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, active_sub));
        }
    }

    let sep_y = (seg_rect.max.y + 10.0).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, sep_y), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x2D, 0x2D, 0x31),
    );

    // Fixed bottom footer (`Save as preset` + `Apply to all`).
    let footer_h = 38.0;
    let footer_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, (body_rect.max.y - footer_h).max(sep_y + 1.0)),
        body_rect.max,
    );
    let scroll_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, sep_y + 1.0),
        Pos2::new(body_rect.max.x, footer_rect.min.y),
    );

    if active_sub == 1 {
        render_adjust_hsl_sub_tab(ui, scroll_rect, panel_bg, editor_icons, cleartype_text, uv);
    } else if active_sub == 2 {
        render_adjust_curves_sub_tab(ui, scroll_rect, panel_bg, editor_icons, cleartype_text, uv);
    } else if active_sub == 3 {
        render_adjust_color_wheel_sub_tab(ui, scroll_rect, panel_bg, editor_icons, cleartype_text, uv);
    } else if active_sub != 0 {
        render_adjust_mask_sub_tab(ui, scroll_rect, panel_bg, editor_icons, cleartype_text, uv);
    } else {
        let lut_exp_id = egui::Id::NULL.with("ed_adj_lut_exp");
        let lut_chk_id = egui::Id::NULL.with("ed_adj_lut_chk");
        let adj_exp_id = egui::Id::NULL.with("ed_adj_main_exp");
        let adj_chk_id = egui::Id::NULL.with("ed_adj_main_chk");
        let auto_exp_id = egui::Id::NULL.with("ed_adj_auto_exp");
        let match_exp_id = egui::Id::NULL.with("ed_adj_match_exp");
        let match_ref_id = egui::Id::NULL.with("ed_adj_match_ref");
        let corr_exp_id = egui::Id::NULL.with("ed_adj_corr_exp");
        let skin_id = egui::Id::NULL.with("ed_adj_skin_tone");
        let scroll_id = egui::Id::NULL.with("ed_adj_scroll_y");

        let mut lut_exp = ui.ctx().data(|d| d.get_temp::<bool>(lut_exp_id)).unwrap_or(true);
        let mut lut_on = ui.ctx().data(|d| d.get_temp::<bool>(lut_chk_id)).unwrap_or(true);
        let mut adj_exp = ui.ctx().data(|d| d.get_temp::<bool>(adj_exp_id)).unwrap_or(true);
        let mut adj_on = ui.ctx().data(|d| d.get_temp::<bool>(adj_chk_id)).unwrap_or(true);
        let auto_exp = ui.ctx().data(|d| d.get_temp::<bool>(auto_exp_id)).unwrap_or(false);
        let match_exp = ui.ctx().data(|d| d.get_temp::<bool>(match_exp_id)).unwrap_or(false);
        let corr_exp = ui.ctx().data(|d| d.get_temp::<bool>(corr_exp_id)).unwrap_or(false);
        let mut skin_on = ui.ctx().data(|d| d.get_temp::<bool>(skin_id)).unwrap_or(false);
        let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

        let lut_h = if lut_exp { 114.0 } else { 42.0 };
        let sliders_h = if adj_exp {
            34.0
                + (ADJUST_COLOR_SLIDERS.len() as f32) * 42.0
                + 28.0
                + (ADJUST_LIGHTNESS_SLIDERS.len() as f32) * 42.0
                + 28.0
                + (ADJUST_EFFECTS_SLIDERS.len() as f32) * 42.0
                + 16.0
        } else {
            42.0
        };
        let auto_body_h = if auto_exp { 46.0 } else { 0.0 };
        let match_body_h = if match_exp { 134.0 } else { 0.0 };
        let corr_body_h = if corr_exp { 46.0 } else { 0.0 };
        let total_h = (ADJUST_TOP_ROWS.len() as f32) * 44.0 + auto_body_h + match_body_h + corr_body_h + lut_h + 46.0 + sliders_h;
        let max_scroll = (total_h - scroll_rect.height()).max(0.0);

        if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| scroll_rect.contains(p))) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
            }
        }
        scroll_y = scroll_y.clamp(0.0, max_scroll);
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

        let div_c = Color32::from_rgb(0x37, 0x37, 0x37);
        let kf_w = 34.0;
        let text_primary = rgb(EditorPalette::TEXT_PRIMARY);

        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            ui.set_clip_rect(scroll_rect);
            let mut y = (scroll_rect.min.y - scroll_y).round();

            // 2. Top 3 Pro rows: `Auto adjust` (expandable with `Intensity`), `Color match`, `Color correction`.
            let clip_auto_adjust = state.auto_adjust_inspector_summary().map(|(s, int, _)| {
                (s == timeline::UniformScaleCheckState::Checked, int)
            });
            if let Some((aa_on, aa_int)) = clip_auto_adjust {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with(("ed_adj_top_chk", 0usize)), aa_on);
                    d.insert_temp(egui::Id::NULL.with("ed_adj_auto_int"), f32::from(aa_int));
                });
            }
            let clip_color_match = state.color_match_inspector_summary().map(|(s, int, _)| {
                (s == timeline::UniformScaleCheckState::Checked, int)
            });
            if let Some((cm_on, cm_int)) = clip_color_match {
                let has_ref = state.color_match_reference_path.is_some();
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with(("ed_adj_top_chk", 1usize)), cm_on);
                    d.insert_temp(egui::Id::NULL.with("ed_adj_match_int"), f32::from(cm_int));
                    d.insert_temp(match_ref_id, has_ref);
                });
            }
            for (idx, &label) in ADJUST_TOP_ROWS.iter().enumerate() {
                let row_cy = (y + 22.0).round();
                let cid = egui::Id::NULL.with(("ed_adj_top_chk", idx));
                let was_checked = ui.ctx().data(|d| d.get_temp::<bool>(cid)).unwrap_or(false);
                let mut checked = was_checked;
                let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
                paint_checkbox_hit(ui, &format!("ed_adj_tc_{idx}"), cr, scroll_rect, &mut checked);
                ui.ctx().data_mut(|d| d.insert_temp(cid, checked));
                if idx == 0 && checked != was_checked {
                    let _ = state.set_auto_adjust_enabled(checked);
                    if checked {
                        ui.ctx().data_mut(|d| d.insert_temp(auto_exp_id, true));
                    }
                } else if idx == 1 && checked != was_checked {
                    if checked {
                        ui.ctx().data_mut(|d| d.insert_temp(match_exp_id, true));
                        if state.color_match_reference_path.is_some() {
                            let _ = state.set_color_match_enabled(true);
                        } else {
                            crate::project_inspector::open_select_source_frame_modal(
                                ui.ctx(),
                                state,
                                true,
                            );
                        }
                    } else {
                        let _ = state.set_color_match_enabled(false);
                    }
                } else if idx == 2 && !was_checked && checked {
                    ui.ctx().data_mut(|d| d.insert_temp(corr_exp_id, true));
                }

                let mut tx = (cr.max.x + 8.0).round();
                let lw = cleartype_text.measure_width(ui, label, 11.5, CtWeight::Medium, text_primary, panel_bg);
                let is_exp = match idx {
                    0 => ui.ctx().data(|d| d.get_temp::<bool>(auto_exp_id)).unwrap_or(false),
                    1 => ui.ctx().data(|d| d.get_temp::<bool>(match_exp_id)).unwrap_or(false),
                    _ => ui.ctx().data(|d| d.get_temp::<bool>(corr_exp_id)).unwrap_or(false),
                };
                let exp_key = match idx {
                    0 => auto_exp_id,
                    1 => match_exp_id,
                    _ => corr_exp_id,
                };
                let fold_r = Rect::from_min_size(
                    Pos2::new(tx, row_cy - 11.0),
                    Vec2::new(lw + 32.0, 22.0),
                )
                .intersect(scroll_rect);
                if fold_r.is_positive() {
                    let r = ui.interact(fold_r, egui::Id::NULL.with(("ed_adj_top_fold", idx)), Sense::click());
                    if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if r.clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(exp_key, !is_exp));
                    }
                }
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, row_cy), label, 11.5, CtWeight::Medium, text_primary, panel_bg);
                tx += lw + 6.0;
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 7.0).round()), Vec2::splat(14.0)),
                    uv,
                    Color32::WHITE,
                );
                tx += 20.0;
                paint_caret(ui.painter(), Pos2::new(tx, row_cy), is_exp, Color32::from_rgb(0x98, 0x98, 0xA0));

                let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (row_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
                paint_keyframe_cluster(ui.painter(), kfr);
                let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 24.0).round(), (row_cy - 9.0).round()), Vec2::splat(18.0));
                let r_hit = rr.intersect(scroll_rect);
                if r_hit.is_positive() {
                    let r_resp = ui.interact(r_hit, egui::Id::NULL.with(("ed_adj_top_rst", idx)), Sense::click());
                    if r_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if r_resp.clicked() {
                        ui.ctx().data_mut(|d| {
                            match idx {
                                0 => {
                                    d.insert_temp(
                                        egui::Id::NULL.with("ed_adj_auto_int"),
                                        f32::from(timeline::AUTO_ADJUST_DEFAULT_INTENSITY),
                                    );
                                }
                                1 => {
                                    d.insert_temp(
                                        egui::Id::NULL.with("ed_adj_match_int"),
                                        f32::from(timeline::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY),
                                    );
                                    d.insert_temp(match_ref_id, state.color_match_reference_path.is_some());
                                }
                                _ => {
                                    d.insert_temp(egui::Id::NULL.with("ed_adj_corr_int"), 80.0_f32);
                                }
                            }
                            d.insert_temp(cid, false);
                        });
                        if idx == 0 {
                            let _ = state.mutate_selected_clip_quick_tools(true, |q| {
                                q.auto_adjust = false;
                                q.auto_adjust_intensity = timeline::AUTO_ADJUST_DEFAULT_INTENSITY;
                            });
                        } else if idx == 1 {
                            let _ = state.mutate_selected_clip_quick_tools(true, |q| {
                                q.color_match = false;
                                q.color_match_intensity =
                                    timeline::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY;
                            });
                            if state.global_color_match_summary().enabled_clip_count == 0 {
                                state.global_edits[1] = false;
                            }
                        }
                        checked = false;
                    }
                }
                ui.painter().image(
                    editor_icons.insp_reset.id(),
                    rr,
                    uv,
                    if checked { Color32::from_rgb(0xC8, 0xC8, 0xCE) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) },
                );

                y += 44.0;
                if idx == 0 && is_exp {
                    let prev_aa_int = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_adj_auto_int")))
                        .unwrap_or(f32::from(timeline::AUTO_ADJUST_DEFAULT_INTENSITY));
                    paint_adjust_slider(
                        ui,
                        "ed_adj_auto_int",
                        "Intensity",
                        0.0,
                        100.0,
                        f32::from(timeline::AUTO_ADJUST_DEFAULT_INTENSITY),
                        None,
                        checked,
                        left_x,
                        right_x,
                        &mut y,
                        scroll_rect,
                        panel_bg,
                        cleartype_text,
                    );
                    let next_aa_int = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_adj_auto_int")))
                        .unwrap_or(prev_aa_int)
                        .round()
                        .clamp(0.0, 100.0) as u8;
                    if (f32::from(next_aa_int) - prev_aa_int).abs() > 0.5 {
                        let record_undo = !ui.input(|i| i.pointer.primary_down());
                        let _ = state.set_auto_adjust_intensity(next_aa_int, record_undo);
                    }
                    y += 4.0;
                } else if idx == 1 && is_exp {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(left_x, y + 6.0),
                        "Select a frame or import an image.",
                        11.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xCC, 0xCC, 0xD2),
                        panel_bg,
                    );
                    y += 22.0;

                    let has_ref = state.color_match_reference_path.is_some();
                    let plus_r = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::splat(54.0));
                    let plus_hit = plus_r.intersect(scroll_rect);
                    let plus_hov = if plus_hit.is_positive() {
                        let p_resp = ui.interact(plus_hit, egui::Id::NULL.with("ed_adj_match_plus"), Sense::click());
                        if p_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if p_resp.clicked() {
                            crate::project_inspector::open_select_source_frame_modal(
                                ui.ctx(),
                                state,
                                true,
                            );
                        }
                        p_resp.hovered()
                    } else {
                        false
                    };
                    let plus_bg = if plus_hov {
                        Color32::from_rgb(0x4C, 0x4C, 0x52)
                    } else {
                        Color32::from_rgb(0x3E, 0x3E, 0x43)
                    };
                    ui.painter().rect_filled(plus_r, CornerRadius::same(8), plus_bg);
                    let ref_thumb = state
                        .color_match_reference_path
                        .as_deref()
                        .and_then(|p| crate::project_inspector::resolve_color_match_ref_thumbnail(ui.ctx(), p));
                    if let Some(ref thumb) = ref_thumb {
                        ui.painter().image(thumb.id(), plus_r.shrink(1.0), uv, Color32::WHITE);
                        ui.painter().rect_stroke(
                            plus_r,
                            CornerRadius::same(8),
                            Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        if has_ref {
                            ui.painter().rect_stroke(
                                plus_r,
                                CornerRadius::same(8),
                                Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let pc = plus_r.center();
                        let p_st = Stroke::new(2.2, Color32::from_rgb(0xB8, 0xB8, 0xC0));
                        ui.painter().line_segment([Pos2::new(pc.x - 8.5, pc.y), Pos2::new(pc.x + 8.5, pc.y)], p_st);
                        ui.painter().line_segment([Pos2::new(pc.x, pc.y - 8.5), Pos2::new(pc.x, pc.y + 8.5)], p_st);
                    }
                    y += 66.0;

                    let prev_cm_int = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_adj_match_int")))
                        .unwrap_or(f32::from(timeline::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY));
                    paint_adjust_slider(
                        ui,
                        "ed_adj_match_int",
                        "Intensity",
                        0.0,
                        100.0,
                        f32::from(timeline::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY),
                        None,
                        checked && has_ref,
                        left_x,
                        right_x,
                        &mut y,
                        scroll_rect,
                        panel_bg,
                        cleartype_text,
                    );
                    let next_cm_int = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_adj_match_int")))
                        .unwrap_or(prev_cm_int)
                        .round()
                        .clamp(0.0, 100.0) as u8;
                    if (f32::from(next_cm_int) - prev_cm_int).abs() > 0.5 {
                        let record_undo = !ui.input(|i| i.pointer.primary_down());
                        let _ = state.set_color_match_intensity(next_cm_int, record_undo);
                    }
                    y += 4.0;
                } else if idx == 2 && is_exp {
                    paint_adjust_slider(
                        ui,
                        "ed_adj_corr_int",
                        "Intensity",
                        0.0,
                        100.0,
                        80.0,
                        None,
                        checked,
                        left_x,
                        right_x,
                        &mut y,
                        scroll_rect,
                        panel_bg,
                        cleartype_text,
                    );
                    y += 4.0;
                }
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)), CornerRadius::ZERO, div_c);
            }

            // 3. `LUT ▲` section.
            let l_cy = (y + 22.0).round();
            let l_chk = Rect::from_min_size(Pos2::new(left_x, (l_cy - 6.0).round()), Vec2::splat(12.0));
            paint_checkbox_hit(ui, "ed_adj_lut_c", l_chk, scroll_rect, &mut lut_on);
            ui.ctx().data_mut(|d| d.insert_temp(lut_chk_id, lut_on));

            let l_tx = (l_chk.max.x + 8.0).round();
            let l_lw = cleartype_text.measure_width(ui, "LUT", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
            let l_fold = Rect::from_min_size(Pos2::new(l_tx, l_cy - 11.0), Vec2::new(l_lw + 18.0, 22.0)).intersect(scroll_rect);
            if l_fold.is_positive() {
                let r = ui.interact(l_fold, egui::Id::NULL.with("ed_adj_lut_fold"), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    lut_exp = !lut_exp;
                    ui.ctx().data_mut(|d| d.insert_temp(lut_exp_id, lut_exp));
                }
            }
            cleartype_text.paint_left_center_w(ui, Pos2::new(l_tx, l_cy), "LUT", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
            paint_caret(ui.painter(), Pos2::new((l_tx + l_lw + 8.0).round(), l_cy), lut_exp, Color32::from_rgb(0xA4, 0xA4, 0xAC));
            let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (l_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
            paint_keyframe_cluster(ui.painter(), kfr);
            let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 24.0).round(), (l_cy - 9.0).round()), Vec2::splat(18.0));
            ui.painter().image(editor_icons.insp_reset.id(), rr, uv, if lut_on { Color32::from_rgb(0xD4, 0xD4, 0xDA) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) });
            y += 42.0;

            if lut_exp {
                // `Name` + `None ▼` dropdown.
                let nr_cy = (y + 11.0).round();
                cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, nr_cy), "Name", 11.0, CtWeight::Regular, Color32::from_rgb(0xD4, 0xD4, 0xDA), panel_bg);
                let dd_w = (content_w * 0.64).round().clamp(110.0, 210.0);
                let dd_r = Rect::from_min_size(Pos2::new(right_x - dd_w, (nr_cy - 12.0).round()), Vec2::new(dd_w, 24.0));
                let dd_bg = Color32::from_rgb(0x2E, 0x2E, 0x31);
                ui.painter().rect_filled(dd_r, CornerRadius::same(4), dd_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(dd_r.min.x + 10.0, nr_cy), "None", 11.0, CtWeight::Regular, Color32::from_rgb(0xA8, 0xA8, 0xB0), dd_bg);
                paint_chevron_down(ui.painter(), Pos2::new(dd_r.max.x - 10.0, nr_cy), Color32::from_rgb(0xC0, 0xC0, 0xC6));
                y += 30.0;

                // Disabled `Intensity` slider (default 100 when Name == None).
                paint_adjust_slider(ui, "ed_adj_lut_int", "Intensity", 0.0, 100.0, 100.0, None, false, left_x, right_x, &mut y, scroll_rect, panel_bg, cleartype_text);
            }

            // 4. `Protect skin tone` row.
            let sk_cy = (y + 12.0).round();
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, sk_cy), "Protect skin tone", 11.5, CtWeight::Regular, text_primary, panel_bg);
            cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (sk_cy + 16.0).round()), "Turn it on to make skin tones more natural.", 10.5, CtWeight::Regular, Color32::from_rgb(0x80, 0x80, 0x86), panel_bg);
            let sw_r = Rect::from_min_size(Pos2::new(right_x - 32.0, (sk_cy - 1.0).round()), Vec2::new(32.0, 16.0));
            let sw_hit = sw_r.intersect(scroll_rect);
            if sw_hit.is_positive() {
                let r = ui.interact(sw_hit, egui::Id::NULL.with("ed_adj_skin_sw"), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    skin_on = !skin_on;
                    ui.ctx().data_mut(|d| d.insert_temp(skin_id, skin_on));
                }
            }
            ui.painter().rect_filled(sw_r, CornerRadius::same(8), if skin_on { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0x48, 0x48, 0x4C) });
            ui.painter().circle_filled(Pos2::new(if skin_on { sw_r.max.x - 8.0 } else { sw_r.min.x + 8.0 }, sw_r.center().y), 4.6, Color32::WHITE);
            y += 46.0;

            // 5. `Adjust ▲` section.
            let a_cy = (y + 22.0).round();
            let a_chk = Rect::from_min_size(Pos2::new(left_x, (a_cy - 6.0).round()), Vec2::splat(12.0));
            paint_checkbox_hit(ui, "ed_adj_main_c", a_chk, scroll_rect, &mut adj_on);
            ui.ctx().data_mut(|d| d.insert_temp(adj_chk_id, adj_on));

            let a_tx = (a_chk.max.x + 8.0).round();
            let a_lw = cleartype_text.measure_width(ui, "Adjust", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
            let a_fold = Rect::from_min_size(Pos2::new(a_tx, a_cy - 11.0), Vec2::new(a_lw + 18.0, 22.0)).intersect(scroll_rect);
            if a_fold.is_positive() {
                let r = ui.interact(a_fold, egui::Id::NULL.with("ed_adj_main_fold"), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    adj_exp = !adj_exp;
                    ui.ctx().data_mut(|d| d.insert_temp(adj_exp_id, adj_exp));
                }
            }
            cleartype_text.paint_left_center_w(ui, Pos2::new(a_tx, a_cy), "Adjust", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
            paint_caret(ui.painter(), Pos2::new((a_tx + a_lw + 8.0).round(), a_cy), adj_exp, Color32::from_rgb(0xA4, 0xA4, 0xAC));
            let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (a_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
            paint_keyframe_cluster(ui.painter(), kfr);
            let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 24.0).round(), (a_cy - 9.0).round()), Vec2::splat(18.0));
            let r_resp = ui.interact(rr.intersect(scroll_rect), egui::Id::NULL.with("ed_adj_all_rst"), Sense::click());
            if r_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r_resp.clicked() {
                ui.ctx().data_mut(|d| {
                    for s in ADJUST_COLOR_SLIDERS.iter().chain(ADJUST_LIGHTNESS_SLIDERS.iter()).chain(ADJUST_EFFECTS_SLIDERS.iter()) {
                        d.insert_temp(egui::Id::NULL.with(s.id), 0.0_f32);
                    }
                });
            }
            ui.painter().image(editor_icons.insp_reset.id(), rr, uv, if adj_on { Color32::from_rgb(0xD4, 0xD4, 0xDA) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) });
            y += 42.0;

            if adj_exp {
                paint_sub_heading(ui, "Color", left_x, content_w, &mut y, panel_bg, cleartype_text);
                for s in ADJUST_COLOR_SLIDERS {
                    paint_adjust_slider(ui, s.id, s.label, s.min_val, s.max_val, 0.0, s.grad, adj_on, left_x, right_x, &mut y, scroll_rect, panel_bg, cleartype_text);
                }
                paint_sub_heading(ui, "Lightness", left_x, content_w, &mut y, panel_bg, cleartype_text);
                for s in ADJUST_LIGHTNESS_SLIDERS {
                    paint_adjust_slider(ui, s.id, s.label, s.min_val, s.max_val, 0.0, s.grad, adj_on, left_x, right_x, &mut y, scroll_rect, panel_bg, cleartype_text);
                }
                paint_sub_heading(ui, "Effects", left_x, content_w, &mut y, panel_bg, cleartype_text);
                for s in ADJUST_EFFECTS_SLIDERS {
                    paint_adjust_slider(ui, s.id, s.label, s.min_val, s.max_val, 0.0, s.grad, adj_on, left_x, right_x, &mut y, scroll_rect, panel_bg, cleartype_text);
                }
            }

            // Floating right-edge overlay scrollbar.
            if max_scroll > 0.5 {
                let track_h = (scroll_rect.height() - 16.0).max(20.0);
                let ratio = (scroll_rect.height() / total_h).clamp(0.12, 0.9);
                let thumb_h = (track_h * ratio).max(26.0);
                let t = (scroll_y / max_scroll).clamp(0.0, 1.0);
                let ty = scroll_rect.min.y + 8.0 + t * (track_h - thumb_h);
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(scroll_rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
                );
            }
        });
    }

    // 6. Fixed bottom footer: `Save as preset` (cyan) + `Apply to all` (gray) — hidden on `Mask`.
    ui.painter().rect_filled(
        footer_rect,
        crate::editor::panel_footer_corner_radius(true, true),
        panel_bg,
    );
    if active_sub == 4 {
        return;
    }
    let apply_w = 78.0;
    let save_w = 94.0;
    let btn_h = 24.0;
    let by = (footer_rect.center().y - btn_h * 0.5).round();
    let apply_r = Rect::from_min_size(Pos2::new(right_x - apply_w, by), Vec2::new(apply_w, btn_h));
    let save_r = Rect::from_min_size(Pos2::new(apply_r.min.x - 8.0 - save_w, by), Vec2::new(save_w, btn_h));

    let s_resp = ui.interact(save_r, egui::Id::NULL.with("ed_adj_save_preset"), Sense::click());
    let s_bg = if s_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x18, 0xD2, 0xDC)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter().rect_filled(save_r, CornerRadius::same(4), s_bg);
    cleartype_text.paint_center_w(ui, save_r.center().round(), "Save as preset", 10.5, CtWeight::SemiBold, Color32::WHITE, s_bg);

    let a_resp = ui.interact(apply_r, egui::Id::NULL.with("ed_adj_apply_all"), Sense::click());
    let a_bg = if a_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x52, 0x52, 0x58)
    } else {
        Color32::from_rgb(0x46, 0x46, 0x4B)
    };
    ui.painter().rect_filled(apply_r, CornerRadius::same(4), a_bg);
    cleartype_text.paint_center_w(ui, apply_r.center().round(), "Apply to all", 10.5, CtWeight::Medium, rgb(EditorPalette::TEXT_PRIMARY), a_bg);
}

const HSL_SWATCHES: [Color32; 8] = [
    Color32::from_rgb(0xE5, 0x38, 0x38), // Red
    Color32::from_rgb(0xE2, 0x88, 0x32), // Orange
    Color32::from_rgb(0xEB, 0xE2, 0x26), // Yellow
    Color32::from_rgb(0x3C, 0xD8, 0x32), // Green
    Color32::from_rgb(0x3A, 0xD8, 0xD8), // Cyan
    Color32::from_rgb(0x3E, 0x7E, 0xE8), // Blue
    Color32::from_rgb(0x88, 0x42, 0xE5), // Purple
    Color32::from_rgb(0xE0, 0x3A, 0xD8), // Magenta
];

/// Renders CapCut 9.9 `Adjust > HSL` (`[✓] Basic ↺ < ◇ >`, eyedropper + 8 color ring swatches,
/// and per-channel `Hue`, `Saturation`, `Brightness` gradient sliders).
fn render_adjust_hsl_sub_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let chk_id = egui::Id::NULL.with("ed_adj_hsl_chk");
    let ch_id = egui::Id::NULL.with("ed_adj_hsl_ch");
    let scroll_id = egui::Id::NULL.with("ed_adj_hsl_scroll_y");
    let mut enabled = ui.ctx().data(|d| d.get_temp::<bool>(chk_id)).unwrap_or(true);
    let mut ch = ui.ctx().data(|d| d.get_temp::<usize>(ch_id)).unwrap_or(0);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let total_h = 12.0 + 38.0 + 38.0 + 3.0 * 42.0 + 14.0;
    let max_scroll = (total_h - rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    scroll_y = scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let kf_w = 34.0;

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let mut y = (rect.min.y + 12.0 - scroll_y).round();

        // 1. Header row: cyan checkbox + `Basic` + right `↺` and `< ◇ >`.
        let h_cy = (y + 11.0).round();
        let chk_r = Rect::from_min_size(Pos2::new(left_x, (h_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_adj_hsl_c", chk_r, rect, &mut enabled);
        ui.ctx().data_mut(|d| d.insert_temp(chk_id, enabled));
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((chk_r.max.x + 8.0).round(), h_cy),
            "Basic",
            11.5,
            CtWeight::SemiBold,
            text_primary,
            panel_bg,
        );
        let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (h_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
        paint_keyframe_cluster(ui.painter(), kfr);
        let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 24.0).round(), (h_cy - 9.0).round()), Vec2::splat(18.0));
        let r_hit = rr.intersect(rect);
        if r_hit.is_positive() {
            let r_resp = ui.interact(r_hit, egui::Id::NULL.with("ed_adj_hsl_rst"), Sense::click());
            if r_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r_resp.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with(format!("ed_adj_hsl_h_{ch}")), 0.0_f32);
                    d.insert_temp(egui::Id::NULL.with(format!("ed_adj_hsl_s_{ch}")), 0.0_f32);
                    d.insert_temp(egui::Id::NULL.with(format!("ed_adj_hsl_l_{ch}")), 0.0_f32);
                });
            }
        }
        ui.painter().image(
            editor_icons.insp_reset.id(),
            rr,
            uv,
            if enabled { Color32::from_rgb(0xD4, 0xD4, 0xDA) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) },
        );
        y += 38.0;

        // 2. Eyedropper + 8 HSL circular swatches (ring when unselected, solid+white ring when selected).
        let sw_cy = (y + 12.0).round();
        let drop_c = Pos2::new(left_x + 12.0, sw_cy);
        let drop_r = Rect::from_center_size(drop_c, Vec2::splat(24.0));
        let d_hit = drop_r.intersect(rect);
        let d_hovered = if d_hit.is_positive() {
            let d_resp = ui.interact(d_hit, egui::Id::NULL.with("ed_adj_hsl_drop"), Sense::click());
            if d_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            d_resp.hovered()
        } else {
            false
        };
        let d_bg = if d_hovered { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x36, 0x36, 0x3A) };
        ui.painter().circle_filled(drop_c, 12.0, d_bg);
        let ic = Color32::from_rgb(0xE0, 0xE0, 0xE6);
        ui.painter().line_segment([Pos2::new(drop_c.x - 4.0, drop_c.y + 4.0), Pos2::new(drop_c.x + 2.5, drop_c.y - 2.5)], Stroke::new(1.4, ic));
        ui.painter().line_segment([Pos2::new(drop_c.x + 0.2, drop_c.y - 3.6), Pos2::new(drop_c.x + 3.6, drop_c.y - 0.2)], Stroke::new(1.5, ic));
        ui.painter().circle_filled(Pos2::new(drop_c.x + 3.6, drop_c.y - 3.6), 2.1, ic);
        ui.painter().line_segment([Pos2::new(drop_c.x - 4.8, drop_c.y + 4.8), Pos2::new(drop_c.x - 3.2, drop_c.y + 3.2)], Stroke::new(1.0, ic));

        let sw_start = left_x + 36.0;
        let sw_span = (right_x - sw_start - 10.0).max(80.0);
        let step = sw_span / 7.0;
        for (i, &col) in HSL_SWATCHES.iter().enumerate() {
            let sc = Pos2::new((sw_start + 10.0 + i as f32 * step).round(), sw_cy);
            let sr = Rect::from_center_size(sc, Vec2::splat(24.0)).intersect(rect);
            if sr.is_positive() {
                let r = ui.interact(sr, egui::Id::NULL.with(("ed_adj_hsl_sw", i)), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    ch = i;
                    ui.ctx().data_mut(|d| d.insert_temp(ch_id, ch));
                }
            }
            if ch == i {
                ui.painter().circle_filled(sc, 7.6, col);
                ui.painter().circle_stroke(sc, 10.0, Stroke::new(1.25, Color32::from_rgb(0xEC, 0xEC, 0xF0)));
            } else {
                ui.painter().circle_stroke(sc, 8.2, Stroke::new(3.0, col));
            }
        }
        y += 38.0;

        // 3. Per-channel `Hue`, `Saturation`, `Brightness` gradient sliders.
        let active_col = HSL_SWATCHES[ch];
        let prev_col = HSL_SWATCHES[(ch + 7) % 8];
        let next_col = HSL_SWATCHES[(ch + 1) % 8];
        let dark_col = Color32::from_rgb(
            (active_col.r() as f32 * 0.28) as u8,
            (active_col.g() as f32 * 0.28) as u8,
            (active_col.b() as f32 * 0.28) as u8,
        );
        paint_adjust_slider(ui, &format!("ed_adj_hsl_h_{ch}"), "Hue", -100.0, 100.0, 0.0, Some((prev_col, next_col)), enabled, left_x, right_x, &mut y, rect, panel_bg, cleartype_text);
        paint_adjust_slider(ui, &format!("ed_adj_hsl_s_{ch}"), "Saturation", -100.0, 100.0, 0.0, Some((Color32::from_rgb(0x6C, 0x6C, 0x72), active_col)), enabled, left_x, right_x, &mut y, rect, panel_bg, cleartype_text);
        paint_adjust_slider(ui, &format!("ed_adj_hsl_l_{ch}"), "Brightness", -100.0, 100.0, 0.0, Some((dark_col, Color32::from_rgb(0xF0, 0xF0, 0xF4))), enabled, left_x, right_x, &mut y, rect, panel_bg, cleartype_text);

        // Floating right-edge overlay scrollbar when content overflows.
        if max_scroll > 0.5 {
            let track_h = (rect.height() - 16.0).max(20.0);
            let ratio = (rect.height() / total_h).clamp(0.18, 0.9);
            let thumb_h = (track_h * ratio).max(26.0);
            let t = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });
}

const CURVE_CHANNELS: [(&str, Color32); 4] = [
    ("Luma", Color32::from_rgb(0xF2, 0xF2, 0xF6)),
    ("Red (R)", Color32::from_rgb(0xF0, 0x18, 0x18)),
    ("Green (G)", Color32::from_rgb(0x18, 0xF0, 0x18)),
    ("Blue (B)", Color32::from_rgb(0x18, 0x38, 0xF8)),
];

/// Renders CapCut 9.9 `Adjust > Curves` (`[✓] All ↺` + scrollable 4-channel curve editors:
/// `Luma`, `Red (R)`, `Green (G)`, `Blue (B)`, each with eyedropper, reset, 4×4 grid, and
/// diagonal curve with draggable hollow endpoints).
fn render_adjust_curves_sub_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let all_chk_id = egui::Id::NULL.with("ed_adj_curves_all_chk");
    let scroll_id = egui::Id::NULL.with("ed_adj_curves_scroll_y");
    let mut all_on = ui.ctx().data(|d| d.get_temp::<bool>(all_chk_id)).unwrap_or(true);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);
    let graph_h = (content_w * 0.68).round().clamp(140.0, 210.0);
    let block_h = 34.0 + graph_h + 14.0;
    let total_h = 12.0 + 32.0 + (CURVE_CHANNELS.len() as f32) * block_h + 8.0;
    let max_scroll = (total_h - rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    scroll_y = scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let mut y = (rect.min.y + 12.0 - scroll_y).round();

        // 1. `[✓] All ↺` top header row.
        let h_cy = (y + 11.0).round();
        let chk_r = Rect::from_min_size(Pos2::new(left_x, (h_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_adj_curves_c", chk_r, rect, &mut all_on);
        ui.ctx().data_mut(|d| d.insert_temp(all_chk_id, all_on));
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((chk_r.max.x + 8.0).round(), h_cy),
            "All",
            11.5,
            CtWeight::SemiBold,
            text_primary,
            panel_bg,
        );
        let all_rr = Rect::from_min_size(Pos2::new((right_x - 20.0).round(), (h_cy - 9.0).round()), Vec2::splat(18.0));
        let all_rh = all_rr.intersect(rect);
        if all_rh.is_positive() {
            let r = ui.interact(all_rh, egui::Id::NULL.with("ed_adj_curves_rst_all"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                ui.ctx().data_mut(|d| {
                    for ci in 0..4 {
                        d.insert_temp(egui::Id::NULL.with(("ed_adj_cv_lo", ci)), 0.0_f32);
                        d.insert_temp(egui::Id::NULL.with(("ed_adj_cv_hi", ci)), 1.0_f32);
                    }
                });
            }
        }
        ui.painter().image(
            editor_icons.insp_reset.id(),
            all_rr,
            uv,
            if all_on { Color32::from_rgb(0xD4, 0xD4, 0xDA) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) },
        );
        y += 32.0;

        // 2. 4 channel curve editors (`Luma`, `Red (R)`, `Green (G)`, `Blue (B)`).
        for (ci, &(label, color)) in CURVE_CHANNELS.iter().enumerate() {
            let cy = (y + 12.0).round();
            let lo_id = egui::Id::NULL.with(("ed_adj_cv_lo", ci));
            let hi_id = egui::Id::NULL.with(("ed_adj_cv_hi", ci));
            let mut y_lo = ui.ctx().data(|d| d.get_temp::<f32>(lo_id)).unwrap_or(0.0);
            let mut y_hi = ui.ctx().data(|d| d.get_temp::<f32>(hi_id)).unwrap_or(1.0);

            // White dot + channel label.
            ui.painter().circle_filled(Pos2::new(left_x + 6.0, cy), 5.5, Color32::from_rgb(0xF4, 0xF4, 0xF8));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x + 20.0, cy),
                label,
                11.0,
                CtWeight::Medium,
                text_primary,
                panel_bg,
            );

            // Right reset `↺` + eyedropper icon.
            let rr = Rect::from_min_size(Pos2::new((right_x - 20.0).round(), (cy - 9.0).round()), Vec2::splat(18.0));
            let rh = rr.intersect(rect);
            if rh.is_positive() {
                let r = ui.interact(rh, egui::Id::NULL.with(("ed_adj_cv_rst", ci)), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    y_lo = 0.0;
                    y_hi = 1.0;
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(lo_id, y_lo);
                        d.insert_temp(hi_id, y_hi);
                    });
                }
            }
            ui.painter().image(editor_icons.insp_reset.id(), rr, uv, Color32::from_rgb(0xD4, 0xD4, 0xDA));

            let dc = Pos2::new((rr.min.x - 16.0).round(), cy);
            let ic = Color32::from_rgb(0xE0, 0xE0, 0xE6);
            ui.painter().line_segment([Pos2::new(dc.x - 4.0, dc.y + 4.0), Pos2::new(dc.x + 2.5, dc.y - 2.5)], Stroke::new(1.4, ic));
            ui.painter().line_segment([Pos2::new(dc.x + 0.2, dc.y - 3.6), Pos2::new(dc.x + 3.6, dc.y - 0.2)], Stroke::new(1.5, ic));
            ui.painter().circle_filled(Pos2::new(dc.x + 3.6, dc.y - 3.6), 2.0, ic);

            y += 30.0;
            let graph = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, graph_h));
            ui.painter().rect(
                graph,
                CornerRadius::same(4),
                Color32::from_rgb(0x0A, 0x0A, 0x0C),
                Stroke::new(1.0, Color32::from_rgb(0x26, 0x26, 0x2A)),
                egui::StrokeKind::Inside,
            );
            // 4×4 internal gridlines.
            let gc = Color32::from_rgb(0x1E, 0x1E, 0x22);
            for k in 1..4 {
                let gx = (graph.min.x + graph.width() * (k as f32 / 4.0)).round();
                let gy = (graph.min.y + graph.height() * (k as f32 / 4.0)).round();
                ui.painter().vline(gx, graph.min.y..=graph.max.y, Stroke::new(1.0, gc));
                ui.painter().hline(graph.min.x..=graph.max.x, gy, Stroke::new(1.0, gc));
            }

            // Diagonal curve with draggable left/right endpoints.
            let p0 = Pos2::new(graph.min.x, graph.max.y - y_lo * graph.height());
            let p1 = Pos2::new(graph.max.x, graph.max.y - y_hi * graph.height());
            let line_col = if all_on { color } else { Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 100) };
            if all_on {
                let h0 = Rect::from_center_size(p0, Vec2::splat(16.0)).intersect(rect);
                if h0.is_positive() {
                    let r = ui.interact(h0, egui::Id::NULL.with(("ed_adj_cv_p0", ci)), Sense::drag());
                    if r.hovered() || r.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    }
                    if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) {
                        y_lo = ((graph.max.y - p.y) / graph.height()).clamp(0.0, 1.0);
                        ui.ctx().data_mut(|d| d.insert_temp(lo_id, y_lo));
                    }
                }
                let h1 = Rect::from_center_size(p1, Vec2::splat(16.0)).intersect(rect);
                if h1.is_positive() {
                    let r = ui.interact(h1, egui::Id::NULL.with(("ed_adj_cv_p1", ci)), Sense::drag());
                    if r.hovered() || r.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    }
                    if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) {
                        y_hi = ((graph.max.y - p.y) / graph.height()).clamp(0.0, 1.0);
                        ui.ctx().data_mut(|d| d.insert_temp(hi_id, y_hi));
                    }
                }
            }
            ui.painter().line_segment([p0, p1], Stroke::new(1.4, line_col));
            for pt in [p0, p1] {
                ui.painter().circle_filled(pt, 4.0, Color32::from_rgb(0x0A, 0x0A, 0x0C));
                ui.painter().circle_stroke(pt, 4.0, Stroke::new(1.8, line_col));
            }
            y += graph_h + 18.0;
        }

        // Floating right-edge overlay scrollbar.
        if max_scroll > 0.5 {
            let track_h = (rect.height() - 16.0).max(20.0);
            let ratio = (rect.height() / total_h).clamp(0.10, 0.9);
            let thumb_h = (track_h * ratio).max(26.0);
            let t = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });
}

const COLOR_WHEEL_NAMES: [&str; 4] = ["Shadows", "Middle grey", "Tint", "Offset"];

/// Renders CapCut 9.9 `Adjust > Color wheel` (`[✓] Color wheel ◆ ▲ ↺`, `Primary ▼` dropdown,
/// `Intensity` slider default 100, and scrollable 2×2 grid of `Shadows`, `Middle grey`, `Tint`, `Offset`).
fn render_adjust_color_wheel_sub_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let chk_id = egui::Id::NULL.with("ed_adj_cw_chk");
    let exp_id = egui::Id::NULL.with("ed_adj_cw_exp");
    let scroll_id = egui::Id::NULL.with("ed_adj_cw_scroll_y");
    let mut enabled = ui.ctx().data(|d| d.get_temp::<bool>(chk_id)).unwrap_or(true);
    let mut expanded = ui.ctx().data(|d| d.get_temp::<bool>(exp_id)).unwrap_or(true);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(140.0);
    let col_w = ((content_w - 16.0) * 0.5).floor().max(64.0);
    let wheel_r = (col_w * 0.42).clamp(32.0, 52.0);
    let wheel_row_h = 24.0 + wheel_r * 2.0 + 36.0;
    let total_h = if expanded { 12.0 + 32.0 + 34.0 + 42.0 + 2.0 * wheel_row_h + 18.0 } else { 44.0 };
    let max_scroll = (total_h - rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    scroll_y = scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let mut y = (rect.min.y + 12.0 - scroll_y).round();

        // 1. `[✓] Color wheel ◆ ▲ ↺` header row.
        let h_cy = (y + 11.0).round();
        let chk_r = Rect::from_min_size(Pos2::new(left_x, (h_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_adj_cw_c", chk_r, rect, &mut enabled);
        ui.ctx().data_mut(|d| d.insert_temp(chk_id, enabled));

        let mut tx = (chk_r.max.x + 8.0).round();
        let lw = cleartype_text.measure_width(ui, "Color wheel", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
        let fold_hit = Rect::from_min_size(Pos2::new(tx, h_cy - 11.0), Vec2::new(lw + 38.0, 22.0)).intersect(rect);
        if fold_hit.is_positive() {
            let r = ui.interact(fold_hit, egui::Id::NULL.with("ed_adj_cw_fold"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                expanded = !expanded;
                ui.ctx().data_mut(|d| d.insert_temp(exp_id, expanded));
            }
        }
        cleartype_text.paint_left_center_w(ui, Pos2::new(tx, h_cy), "Color wheel", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
        tx += lw + 6.0;
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new(tx.round(), (h_cy - 6.5).round()), Vec2::splat(13.0)),
            uv,
            Color32::WHITE,
        );
        paint_caret(ui.painter(), Pos2::new((tx + 20.0).round(), h_cy), expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));

        let all_rr = Rect::from_min_size(Pos2::new((right_x - 20.0).round(), (h_cy - 9.0).round()), Vec2::splat(18.0));
        let all_rh = all_rr.intersect(rect);
        if all_rh.is_positive() {
            let r = ui.interact(all_rh, egui::Id::NULL.with("ed_adj_cw_rst_all"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with("ed_adj_cw_int"), 100.0_f32);
                    for wi in 0..4 {
                        d.insert_temp(egui::Id::NULL.with(("ed_adj_cw_pt", wi)), Vec2::ZERO);
                    }
                });
            }
        }
        ui.painter().image(
            editor_icons.insp_reset.id(),
            all_rr,
            uv,
            if enabled { Color32::from_rgb(0xD4, 0xD4, 0xDA) } else { Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95) },
        );
        y += 32.0;

        if !expanded {
            return;
        }

        // 2. `Primary ▼` dropdown.
        let dd_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 24.0));
        let dd_bg = Color32::from_rgb(0x2E, 0x2E, 0x31);
        ui.painter().rect_filled(dd_r, CornerRadius::same(4), dd_bg);
        cleartype_text.paint_left_center_w(ui, Pos2::new(dd_r.min.x + 10.0, dd_r.center().y.round()), "Primary", 11.0, CtWeight::Regular, text_primary, dd_bg);
        paint_chevron_down(ui.painter(), Pos2::new(dd_r.max.x - 10.0, dd_r.center().y), Color32::from_rgb(0xC0, 0xC0, 0xC6));
        y += 34.0;

        // 3. `Intensity` slider (default 100, white filled left segment).
        let int_id = egui::Id::NULL.with("ed_adj_cw_int");
        let mut int_val = ui.ctx().data(|d| d.get_temp::<f32>(int_id)).unwrap_or(100.0);
        let fg = if enabled { Color32::from_rgb(0xE0, 0xE0, 0xE6) } else { Color32::from_rgb(0x68, 0x68, 0x6E) };
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, y + 6.0), "Intensity", 11.0, CtWeight::Regular, fg, panel_bg);
        let sy = y + 24.0;
        let kf_w = 34.0;
        let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (sy - 11.0).round()), Vec2::new(kf_w, 22.0));
        paint_keyframe_cluster(ui.painter(), kfr);
        let box_w = 58.0;
        let box_rect = Rect::from_min_size(Pos2::new((kfr.min.x - 8.0 - box_w).round(), (sy - 10.0).round()), Vec2::new(box_w, 20.0));
        let tmin = left_x + 4.0;
        let tmax = (box_rect.min.x - 14.0).max(tmin + 30.0);
        let sl_hit = Rect::from_min_max(Pos2::new(tmin - 4.0, sy - 8.0), Pos2::new(tmax + 4.0, sy + 8.0)).intersect(rect);
        if enabled && sl_hit.is_positive() {
            let r = ui.interact(sl_hit, egui::Id::NULL.with("ed_adj_cw_int_sl"), Sense::click_and_drag());
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
                int_val = (((p.x - tmin) / (tmax - tmin)).clamp(0.0, 1.0) * 100.0).round();
                ui.ctx().data_mut(|d| d.insert_temp(int_id, int_val));
            }
        }
        let kx = tmin + (int_val / 100.0).clamp(0.0, 1.0) * (tmax - tmin);
        ui.painter().hline(tmin..=tmax, sy, Stroke::new(2.0, Color32::from_rgb(0x46, 0x46, 0x4A)));
        ui.painter().hline(tmin..=kx, sy, Stroke::new(2.0, if enabled { Color32::from_rgb(0xF0, 0xF0, 0xF4) } else { Color32::from_rgb(0x68, 0x68, 0x6E) }));
        ui.painter().rect_filled(Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(7.0, 11.5)), CornerRadius::same(3), if enabled { Color32::from_rgb(0xF4, 0xF4, 0xF8) } else { Color32::from_rgb(0x6A, 0x6A, 0x70) });
        let box_bg = Color32::from_rgb(0x2E, 0x2E, 0x31);
        ui.painter().rect_filled(box_rect, CornerRadius::same(4), box_bg);
        cleartype_text.paint_center_w(ui, Pos2::new(box_rect.min.x + 22.0, box_rect.center().y.round()), &format!("{int_val:.0}"), 10.5, CtWeight::Regular, fg, box_bg);
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(box_rect.max.x - 14.0, box_rect.min.y), Vec2::new(14.0, box_rect.height())),
            CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 },
            Color32::from_rgb(0x36, 0x36, 0x3A),
        );
        let ax = box_rect.max.x - 7.0;
        let ay = box_rect.center().y;
        let sc = Color32::from_rgb(0xA0, 0xA0, 0xA6);
        ui.painter().line_segment([Pos2::new(ax - 2.0, ay - 2.0), Pos2::new(ax, ay - 4.0)], Stroke::new(1.1, sc));
        ui.painter().line_segment([Pos2::new(ax, ay - 4.0), Pos2::new(ax + 2.0, ay - 2.0)], Stroke::new(1.1, sc));
        ui.painter().line_segment([Pos2::new(ax - 2.0, ay + 2.0), Pos2::new(ax, ay + 4.0)], Stroke::new(1.1, sc));
        ui.painter().line_segment([Pos2::new(ax, ay + 4.0), Pos2::new(ax + 2.0, ay + 2.0)], Stroke::new(1.1, sc));
        y += 44.0;

        // 4. 2×2 grid of circular color wheels (`Shadows`, `Middle grey`, `Tint`, `Offset`).
        for (wi, &name) in COLOR_WHEEL_NAMES.iter().enumerate() {
            let row = wi / 2;
            let col = wi % 2;
            let cell_x = left_x + col as f32 * (col_w + 16.0);
            let cell_y = y + row as f32 * wheel_row_h;
            let cx = (cell_x + col_w * 0.5).round();

            let pt_id = egui::Id::NULL.with(("ed_adj_cw_pt", wi));
            let mut offset = ui.ctx().data(|d| d.get_temp::<Vec2>(pt_id)).unwrap_or(Vec2::ZERO);

            // Title + small reset `↺`.
            cleartype_text.paint_center_w(ui, Pos2::new(cx - 4.0, cell_y + 9.0), name, 10.5, CtWeight::Regular, Color32::from_rgb(0xD4, 0xD4, 0xDA), panel_bg);
            let rr = Rect::from_center_size(Pos2::new(cell_x + col_w - 10.0, cell_y + 9.0), Vec2::splat(16.0));
            let rh = rr.intersect(rect);
            if rh.is_positive() {
                let r = ui.interact(rh, egui::Id::NULL.with(("ed_adj_cw_rst", wi)), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if r.clicked() {
                    offset = Vec2::ZERO;
                    ui.ctx().data_mut(|d| d.insert_temp(pt_id, offset));
                }
            }
            ui.painter().image(editor_icons.insp_reset.id(), rr, uv, Color32::from_rgb(0xB4, 0xB4, 0xBC));

            // Wheel disc.
            let wc = Pos2::new(cx - 3.0, cell_y + 22.0 + wheel_r);
            paint_color_wheel_disc(ui.painter(), wc, wheel_r);

            // Draggable white dot inside the wheel.
            let w_hit = Rect::from_center_size(wc, Vec2::splat(wheel_r * 2.0)).intersect(rect);
            if enabled && w_hit.is_positive() {
                let r = ui.interact(w_hit, egui::Id::NULL.with(("ed_adj_cw_drag", wi)), Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
                    let mut v = (p - wc) / (wheel_r * 0.82);
                    let len = v.length();
                    if len > 1.0 {
                        v /= len;
                    }
                    offset = v;
                    ui.ctx().data_mut(|d| d.insert_temp(pt_id, offset));
                }
            }
            let dot_p = wc + offset * (wheel_r * 0.82);
            ui.painter().circle_filled(dot_p, 4.0, Color32::WHITE);
            ui.painter().circle_stroke(dot_p, 4.0, Stroke::new(1.0, Color32::from_rgb(0x18, 0x18, 0x1A)));

            // RGB readout pill below the wheel.
            let rgb_r = Rect::from_min_size(Pos2::new(cell_x, wc.y + wheel_r + 10.0), Vec2::new(col_w, 19.0));
            let rgb_bg = Color32::from_rgb(0x23, 0x23, 0x26);
            ui.painter().rect_filled(rgb_r, CornerRadius::same(3), rgb_bg);
            let third = rgb_r.width() / 3.0;
            let r_val = offset.x * 0.5;
            let g_val = -offset.y * 0.5;
            let b_val = (-offset.x * 0.35 + offset.y * 0.35).clamp(-1.0, 1.0);
            let bar_cols = [
                (Color32::from_rgb(0xF0, 0x14, 0x14), r_val),
                (Color32::from_rgb(0x18, 0xE8, 0x18), g_val),
                (Color32::from_rgb(0x14, 0x38, 0xF8), b_val),
            ];
            for (bi, &(bc, val)) in bar_cols.iter().enumerate() {
                let bx = rgb_r.min.x + bi as f32 * third;
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(bx + 6.0, rgb_r.min.y - 3.5), Vec2::new((third - 12.0).max(8.0), 3.5)),
                    CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 },
                    bc,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new((bx + third * 0.5).round(), rgb_r.center().y.round()),
                    &format!("{val:.2}"),
                    10.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xE0, 0xE0, 0xE6),
                    rgb_bg,
                );
            }
        }

        // Floating right-edge overlay scrollbar.
        if max_scroll > 0.5 {
            let track_h = (rect.height() - 16.0).max(20.0);
            let ratio = (rect.height() / total_h).clamp(0.14, 0.9);
            let thumb_h = (track_h * ratio).max(26.0);
            let t = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });
}

fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> Color32 {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color32::from_rgb(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

fn paint_color_wheel_disc(painter: &egui::Painter, center: Pos2, radius: f32) {
    let segs = 48usize;
    let inner_r = radius * 0.84;
    let dark_center = Color32::from_rgb(0x18, 0x16, 0x18);
    // Dark circular disc base + soft hue glow fading toward center.
    painter.circle_filled(center, radius, Color32::from_rgb(0x10, 0x10, 0x12));
    let mut inner_mesh = egui::Mesh::default();
    inner_mesh.colored_vertex(center, dark_center);
    for i in 0..segs {
        let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let hue = (ang.to_degrees() + 90.0) % 360.0;
        let c = hsv_to_rgb(hue, 0.85, 0.42);
        inner_mesh.colored_vertex(Pos2::new(center.x + ang.cos() * inner_r, center.y + ang.sin() * inner_r), c);
    }
    for i in 0..segs as u32 {
        inner_mesh.add_triangle(0, 1 + i, 1 + (i + 1) % segs as u32);
    }
    painter.add(egui::Shape::mesh(inner_mesh));

    // Crisp outer rainbow hue ring.
    let mut ring_mesh = egui::Mesh::default();
    for i in 0..segs {
        let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let hue = (ang.to_degrees() + 90.0) % 360.0;
        let col_o = hsv_to_rgb(hue, 0.86, 0.94);
        let col_i = hsv_to_rgb(hue, 0.82, 0.72);
        ring_mesh.colored_vertex(Pos2::new(center.x + ang.cos() * inner_r, center.y + ang.sin() * inner_r), col_i);
        ring_mesh.colored_vertex(Pos2::new(center.x + ang.cos() * radius, center.y + ang.sin() * radius), col_o);
    }
    for i in 0..segs as u32 {
        let n = (i + 1) % segs as u32;
        let i0 = i * 2;
        let n0 = n * 2;
        ring_mesh.add_triangle(i0, i0 + 1, n0 + 1);
        ring_mesh.add_triangle(i0, n0 + 1, n0);
    }
    painter.add(egui::Shape::mesh(ring_mesh));
    painter.circle_stroke(center, radius, Stroke::new(1.2, Color32::from_rgb(0x0E, 0x0E, 0x10)));

    // Small side triangles (`◀` left, `▶` right).
    let tc = Color32::from_rgb(0xE8, 0xE8, 0xEC);
    let lx = center.x - radius - 5.0;
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(lx - 3.0, center.y), Pos2::new(lx + 1.0, center.y - 3.2), Pos2::new(lx + 1.0, center.y + 3.2)],
        tc,
        Stroke::NONE,
    ));
    let rx = center.x + radius + 5.0;
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(rx + 3.0, center.y), Pos2::new(rx - 1.0, center.y - 3.2), Pos2::new(rx - 1.0, center.y + 3.2)],
        tc,
        Stroke::NONE,
    ));

    // Curved vertical lightness arc on the right edge.
    let arc_r = radius + 8.0;
    let arc_segs = 14usize;
    for s in 0..arc_segs {
        let t0 = s as f32 / arc_segs as f32;
        let t1 = (s + 1) as f32 / arc_segs as f32;
        let a0 = -0.82 + t0 * 1.64;
        let a1 = -0.82 + t1 * 1.64;
        let shade = (165.0 * (1.0 - t0) + 42.0 * t0) as u8;
        painter.line_segment(
            [
                Pos2::new(center.x + a0.cos() * arc_r, center.y + a0.sin() * arc_r),
                Pos2::new(center.x + a1.cos() * arc_r, center.y + a1.sin() * arc_r),
            ],
            Stroke::new(3.8, Color32::from_rgb(shade, shade, shade.saturating_add(6))),
        );
    }
}

const ADJUST_MASK_TILES: [&str; 7] = [
    "Split", "Filmstrip", "Circle", "Rectangle", "Text", "Brush", "Pen",
];

/// Renders CapCut 9.9 `Adjust > Mask` (`[✓] Mask ◆ ▲`, `+ Add mask` pill, and scrollable
/// 4-column grid of 7 dimmed mask tiles: `Split`, `Filmstrip`, `Circle`, `Rectangle`, `Text`, `Brush`, `Pen`).
fn render_adjust_mask_sub_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let chk_id = egui::Id::NULL.with("ed_adj_mask_chk");
    let exp_id = egui::Id::NULL.with("ed_adj_mask_exp");
    let scroll_id = egui::Id::NULL.with("ed_adj_mask_scroll_y");
    let mut enabled = ui.ctx().data(|d| d.get_temp::<bool>(chk_id)).unwrap_or(true);
    let mut expanded = ui.ctx().data(|d| d.get_temp::<bool>(exp_id)).unwrap_or(true);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);
    let cols = 4usize;
    let gap_x = 12.0;
    let gap_y = 14.0;
    let tile_sz = ((content_w - (cols as f32 - 1.0) * gap_x) / cols as f32).floor().clamp(44.0, 58.0);
    let row_h = tile_sz + 20.0;
    let total_h = if expanded { 12.0 + 34.0 + 40.0 + 2.0 * row_h + gap_y + 12.0 } else { 44.0 };
    let max_scroll = (total_h - rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    scroll_y = scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let mut y = (rect.min.y + 12.0 - scroll_y).round();

        // 1. `[✓] Mask ◆ ▲` header.
        let h_cy = (y + 11.0).round();
        let chk_r = Rect::from_min_size(Pos2::new(left_x, (h_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_adj_mask_c", chk_r, rect, &mut enabled);
        ui.ctx().data_mut(|d| d.insert_temp(chk_id, enabled));

        let mut tx = (chk_r.max.x + 8.0).round();
        let lw = cleartype_text.measure_width(ui, "Mask", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
        let fold_hit = Rect::from_min_size(Pos2::new(tx, h_cy - 11.0), Vec2::new(lw + 38.0, 22.0)).intersect(rect);
        if fold_hit.is_positive() {
            let r = ui.interact(fold_hit, egui::Id::NULL.with("ed_adj_mask_fold"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                expanded = !expanded;
                ui.ctx().data_mut(|d| d.insert_temp(exp_id, expanded));
            }
        }
        cleartype_text.paint_left_center_w(ui, Pos2::new(tx, h_cy), "Mask", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
        tx += lw + 6.0;
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new(tx.round(), (h_cy - 6.5).round()), Vec2::splat(13.0)),
            uv,
            Color32::WHITE,
        );
        paint_caret(ui.painter(), Pos2::new((tx + 20.0).round(), h_cy), expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
        y += 34.0;

        if !expanded {
            return;
        }

        // 2. `+ Add mask` pill button.
        let add_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(98.0, 28.0));
        let add_hit = add_r.intersect(rect);
        let add_hovered = if add_hit.is_positive() {
            let r = ui.interact(add_hit, egui::Id::NULL.with("ed_adj_mask_add"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            r.hovered()
        } else {
            false
        };
        let add_bg = if add_hovered { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x36, 0x36, 0x3A) };
        ui.painter().rect_filled(add_r, CornerRadius::same(14), add_bg);
        let pc = Pos2::new(add_r.min.x + 17.0, add_r.center().y);
        ui.painter().line_segment([Pos2::new(pc.x - 4.0, pc.y), Pos2::new(pc.x + 4.0, pc.y)], Stroke::new(1.5, text_primary));
        ui.painter().line_segment([Pos2::new(pc.x, pc.y - 4.0), Pos2::new(pc.x, pc.y + 4.0)], Stroke::new(1.5, text_primary));
        cleartype_text.paint_left_center_w(ui, Pos2::new(add_r.min.x + 30.0, add_r.center().y.round()), "Add mask", 11.0, CtWeight::Medium, text_primary, add_bg);
        y += 42.0;

        // 3. 7 dimmed mask tiles (`Split`, `Filmstrip`, `Circle`, `Rectangle`, `Text`, `Brush`, `Pen`).
        let dim_ic = Color32::from_rgb(0x48, 0x48, 0x4E);
        let tile_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
        for (idx, &label) in ADJUST_MASK_TILES.iter().enumerate() {
            let row = idx / cols;
            let col = idx % cols;
            let tx = (left_x + col as f32 * (tile_sz + gap_x)).round();
            let ty = (y + row as f32 * (row_h + gap_y)).round();
            let tile = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_sz));
            ui.painter().rect_filled(tile, CornerRadius::same(8), tile_bg);

            let ir = tile.shrink(11.0);
            let st = Stroke::new(1.5, dim_ic);
            match idx {
                0 => {
                    // Split
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    ui.painter().hline(ir.min.x..=ir.max.x, ir.center().y, st);
                }
                1 => {
                    // Filmstrip
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    ui.painter().hline(ir.min.x..=ir.max.x, ir.min.y + ir.height() * 0.28, st);
                    ui.painter().hline(ir.min.x..=ir.max.x, ir.max.y - ir.height() * 0.28, st);
                }
                2 => {
                    // Circle
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    ui.painter().circle_stroke(ir.center(), ir.width() * 0.31, st);
                }
                3 => {
                    // Rectangle
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    ui.painter().rect_stroke(ir.shrink(5.5), CornerRadius::same(1), st, egui::StrokeKind::Inside);
                }
                4 => {
                    // Text (`T`)
                    let w = ir.width() * 0.80;
                    let tx0 = ir.center().x - w * 0.5;
                    let tx1 = ir.center().x + w * 0.5;
                    let ty0 = ir.min.y + 3.0;
                    ui.painter().line_segment([Pos2::new(tx0, ty0), Pos2::new(tx1, ty0)], Stroke::new(3.0, dim_ic));
                    ui.painter().line_segment([Pos2::new(ir.center().x, ty0), Pos2::new(ir.center().x, ir.max.y - 2.0)], Stroke::new(3.0, dim_ic));
                }
                5 => {
                    // Brush
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    ui.painter().line_segment([Pos2::new(ir.min.x + 6.0, ir.max.y - 6.0), Pos2::new(ir.max.x - 6.0, ir.min.y + 6.0)], Stroke::new(2.0, dim_ic));
                    ui.painter().circle_filled(Pos2::new(ir.min.x + 8.0, ir.max.y - 8.0), 3.0, dim_ic);
                }
                _ => {
                    // Pen nib
                    ui.painter().rect_stroke(ir, CornerRadius::same(1), st, egui::StrokeKind::Inside);
                    let cc = ir.center();
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![Pos2::new(cc.x - 5.0, cc.y + 5.0), Pos2::new(cc.x + 5.0, cc.y - 5.0), Pos2::new(cc.x + 7.0, cc.y - 1.0)],
                        dim_ic,
                        Stroke::NONE,
                    ));
                }
            }

            // Dimmed download icon badge at bottom-right.
            let dc = Pos2::new(tile.max.x - 9.0, tile.max.y - 9.0);
            let dst = Stroke::new(1.1, Color32::from_rgb(0x46, 0x46, 0x4C));
            ui.painter().line_segment([Pos2::new(dc.x, dc.y - 3.5), Pos2::new(dc.x, dc.y + 1.0)], dst);
            ui.painter().line_segment([Pos2::new(dc.x - 2.2, dc.y - 0.8), Pos2::new(dc.x, dc.y + 1.4)], dst);
            ui.painter().line_segment([Pos2::new(dc.x + 2.2, dc.y - 0.8), Pos2::new(dc.x, dc.y + 1.4)], dst);
            ui.painter().line_segment([Pos2::new(dc.x - 2.8, dc.y + 3.0), Pos2::new(dc.x + 2.8, dc.y + 3.0)], dst);

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(tile.center().x.round(), (tile.max.y + 10.0).round()),
                label,
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0x48, 0x48, 0x4E),
                panel_bg,
            );
        }

        // Floating right-edge overlay scrollbar when content overflows.
        if max_scroll > 0.5 {
            let track_h = (rect.height() - 16.0).max(20.0);
            let ratio = (rect.height() / total_h).clamp(0.18, 0.9);
            let thumb_h = (track_h * ratio).max(26.0);
            let t = (scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });
}

fn paint_sub_heading(
    ui: &mut egui::Ui,
    title: &str,
    left_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 6.0).round()),
        title,
        11.0,
        CtWeight::Medium,
        Color32::from_rgb(0x90, 0x90, 0x96),
        panel_bg,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, (*y + 18.0).round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );
    *y += 28.0;
}

#[allow(clippy::too_many_arguments)]
fn paint_adjust_slider(
    ui: &mut egui::Ui,
    id_key: &str,
    label: &str,
    min_val: f32,
    max_val: f32,
    default_val: f32,
    grad: Option<(Color32, Color32)>,
    enabled: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    clip: Rect,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let val_id = egui::Id::NULL.with(id_key);
    let mut val = ui.ctx().data(|d| d.get_temp::<f32>(val_id)).unwrap_or(default_val);
    let fg = if enabled { Color32::from_rgb(0xE0, 0xE0, 0xE6) } else { Color32::from_rgb(0x68, 0x68, 0x6E) };
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, *y + 6.0), label, 11.0, CtWeight::Regular, fg, panel_bg);

    let sy = *y + 24.0;
    let kf_w = 34.0;
    let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (sy - 11.0).round()), Vec2::new(kf_w, 22.0));
    paint_keyframe_cluster(ui.painter(), kfr);

    let box_w = 58.0;
    let box_rect = Rect::from_min_size(Pos2::new((kfr.min.x - 8.0 - box_w).round(), (sy - 10.0).round()), Vec2::new(box_w, 20.0));
    let track_min = left_x + 4.0;
    let track_max = (box_rect.min.x - 14.0).max(track_min + 30.0);
    let hit = Rect::from_min_max(Pos2::new(track_min - 4.0, sy - 8.0), Pos2::new(track_max + 4.0, sy + 8.0)).intersect(clip);
    if enabled && hit.is_positive() {
        let r = ui.interact(hit, egui::Id::NULL.with((id_key, "sl")), Sense::click_and_drag());
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
            let t = ((p.x - track_min) / (track_max - track_min)).clamp(0.0, 1.0);
            val = (min_val + t * (max_val - min_val)).round();
            ui.ctx().data_mut(|d| d.insert_temp(val_id, val));
        }
    }

    let t = ((val - min_val) / (max_val - min_val).max(0.001)).clamp(0.0, 1.0);
    let kx = track_min + t * (track_max - track_min);

    if let Some((c0, c1)) = grad {
        let tr = Rect::from_min_max(Pos2::new(track_min, sy - 1.5), Pos2::new(track_max, sy + 1.5));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(tr.left_top(), c0);
        mesh.colored_vertex(tr.right_top(), c1);
        mesh.colored_vertex(tr.right_bottom(), c1);
        mesh.colored_vertex(tr.left_bottom(), c0);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    } else {
        ui.painter().hline(track_min..=track_max, sy, Stroke::new(2.0, Color32::from_rgb(0x46, 0x46, 0x4A)));
        let active_c = if enabled { Color32::from_rgb(0xE6, 0xE6, 0xE8) } else { Color32::from_rgb(0x6A, 0x6A, 0x70) };
        let fill_start = if min_val < 0.0 {
            let zero_t = ((0.0 - min_val) / (max_val - min_val).max(0.001)).clamp(0.0, 1.0);
            track_min + zero_t * (track_max - track_min)
        } else {
            track_min
        };
        if (kx - fill_start).abs() > 0.5 {
            ui.painter().hline(fill_start.min(kx)..=fill_start.max(kx), sy, Stroke::new(2.2, active_c));
        }
    }

    let knob_c = if enabled { Color32::from_rgb(0xF0, 0xF0, 0xF4) } else { Color32::from_rgb(0x6A, 0x6A, 0x70) };
    ui.painter().rect_filled(Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(7.0, 13.0)), CornerRadius::same(3), knob_c);

    // CapCut 10.0 split spinbox: `#18181A` value box + `3px` gap + `#3C3C40` `[↕]` arrow box.
    let btn_w = 14.0;
    let gap = 3.0;
    let val_r = Rect::from_min_max(
        box_rect.min,
        Pos2::new((box_rect.max.x - btn_w - gap).round(), box_rect.max.y),
    );
    let btn_r = Rect::from_min_max(
        Pos2::new((box_rect.max.x - btn_w).round(), box_rect.min.y),
        box_rect.max,
    );
    let val_bg = Color32::from_rgb(0x18, 0x18, 0x1A);
    let btn_bg = if enabled {
        Color32::from_rgb(0x3C, 0x3C, 0x40)
    } else {
        Color32::from_rgb(0x2B, 0x2B, 0x2E)
    };
    ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
    ui.painter().rect_filled(btn_r, CornerRadius::same(4), btn_bg);
    if enabled {
        let btn_hit = btn_r.intersect(clip);
        if btn_hit.is_positive() {
            let b_resp = ui.interact(btn_hit, egui::Id::NULL.with((id_key, "spin")), Sense::click_and_drag());
            if b_resp.hovered() || b_resp.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if b_resp.clicked() {
                let cy = btn_r.center().y;
                let pos_y = b_resp.interact_pointer_pos().map_or(cy, |p| p.y);
                let delta = if pos_y < cy { 1.0 } else { -1.0 };
                val = (val + delta).clamp(min_val, max_val);
                ui.ctx().data_mut(|d| d.insert_temp(val_id, val));
            } else if b_resp.dragged() {
                let dy = b_resp.drag_delta().y;
                if dy.abs() > 0.5 {
                    val = (val - dy * 0.5).round().clamp(min_val, max_val);
                    ui.ctx().data_mut(|d| d.insert_temp(val_id, val));
                }
            }
        }
    }
    let txt = format!("{:.0}", val);
    cleartype_text.paint_center_w(ui, val_r.center().round(), &txt, 10.5, CtWeight::Regular, fg, val_bg);
    let ax = btn_r.center().x;
    let ay = btn_r.center().y;
    let sc = if enabled { Color32::from_rgb(0xE8, 0xE8, 0xEC) } else { Color32::from_rgb(0x78, 0x78, 0x80) };
    let st = Stroke::new(1.35, sc);
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay - 2.2), Pos2::new(ax, ay - 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay - 4.4), Pos2::new(ax + 2.3, ay - 2.2)], st);
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay + 2.2), Pos2::new(ax, ay + 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay + 4.4), Pos2::new(ax + 2.3, ay + 2.2)], st);

    *y += 42.0;
}

fn paint_checkbox_hit(ui: &mut egui::Ui, id_key: &str, rect: Rect, clip: Rect, checked: &mut bool) {
    let hit = rect.expand(4.0).intersect(clip);
    if hit.is_positive() {
        let resp = ui.interact(hit, egui::Id::NULL.with(id_key), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *checked = !*checked;
        }
    }
    if *checked {
        ui.painter().rect_filled(rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = rect.center();
        ui.painter().line_segment([Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)], Stroke::new(1.4, Color32::WHITE));
        ui.painter().line_segment([Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)], Stroke::new(1.4, Color32::WHITE));
    } else {
        ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 58));
    }
}

fn paint_caret(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let pts = if up {
        vec![Pos2::new(center.x, center.y - 2.5), Pos2::new(center.x - 3.5, center.y + 2.0), Pos2::new(center.x + 3.5, center.y + 2.0)]
    } else {
        vec![Pos2::new(center.x, center.y + 2.5), Pos2::new(center.x - 3.5, center.y - 2.0), Pos2::new(center.x + 3.5, center.y - 2.0)]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_chevron_down(painter: &egui::Painter, center: Pos2, color: Color32) {
    let st = Stroke::new(1.2, color);
    painter.line_segment([Pos2::new(center.x - 3.2, center.y - 1.5), Pos2::new(center.x, center.y + 1.8)], st);
    painter.line_segment([Pos2::new(center.x, center.y + 1.8), Pos2::new(center.x + 3.2, center.y - 1.5)], st);
}

fn paint_keyframe_cluster(painter: &egui::Painter, rect: Rect) {
    let cy = rect.center().y.round();
    let cx = rect.center().x.round();
    let stroke = Stroke::new(1.15, Color32::from_rgb(0x64, 0x64, 0x6C));
    painter.line_segment([Pos2::new(cx - 10.5, cy - 3.2), Pos2::new(cx - 13.5, cy)], stroke);
    painter.line_segment([Pos2::new(cx - 13.5, cy), Pos2::new(cx - 10.5, cy + 3.2)], stroke);
    painter.line_segment([Pos2::new(cx + 10.5, cy - 3.2), Pos2::new(cx + 13.5, cy)], stroke);
    painter.line_segment([Pos2::new(cx + 13.5, cy), Pos2::new(cx + 10.5, cy + 3.2)], stroke);
    let d = 4.7;
    let ds = Stroke::new(1.55, Color32::from_rgb(0xA4, 0xA4, 0xAE));
    let pts = vec![
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    painter.add(egui::Shape::closed_line(pts, ds));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjust_tab_sections_match_capcut_screenshots() {
        assert_eq!(ADJUST_SUB_TABS, ["Basic", "HSL", "Curves", "Color wheel", "Mask"]);
        assert_eq!(ADJUST_TOP_ROWS, ["Auto adjust", "Color match", "Color correction"]);
        assert_eq!(ADJUST_COLOR_SLIDERS.len(), 3);
        assert_eq!(ADJUST_LIGHTNESS_SLIDERS.len(), 7);
        assert_eq!(ADJUST_EFFECTS_SLIDERS.len(), 5);
        assert_eq!(HSL_SWATCHES.len(), 8);
        assert_eq!(CURVE_CHANNELS.len(), 4);
        assert_eq!(CURVE_CHANNELS[0].0, "Luma");
        assert_eq!(CURVE_CHANNELS[3].0, "Blue (B)");
        assert_eq!(COLOR_WHEEL_NAMES, ["Shadows", "Middle grey", "Tint", "Offset"]);
        assert_eq!(ADJUST_MASK_TILES, ["Split", "Filmstrip", "Circle", "Rectangle", "Text", "Brush", "Pen"]);
    }
}
