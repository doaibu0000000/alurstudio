//! CapCut 10.0 `Video > Basic > Blend` inspector section (`VideoBlendGroupView.qml` +
//! `Resources/MixMode/MixMode.json` + `VECreator.dll` `mixModeList` / `clickBlendGroupChecked`).

use capcut_core::editor::{
    EditorPalette, TransformKeyframeGroup, VideoBlendMode, VideoEnhanceQualityLevel,
    VideoOpticalFlowFps, VideoReduceNoiseLevel, VideoStabilizeLevel,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    BlendInspectorSummary, EditorWorkspaceState, StabilizeInspectorSummary, UniformScaleCheckState,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::video_transform_ui::{
    begin_drag_undo_snapshot, commit_drag_undo_snapshot, paint_interactive_keyframe_cluster,
    paint_numeric_spinbox_split, paint_small_caret, VideoBasicAction, VideoInspectorFeedback,
};

/// Exact CapCut 10.0 `Enhance quality > Level (?)` tooltip (`Resources/po/en.po` `pc_uhd_clear`).
pub const ENHANCE_QUALITY_LEVEL_TOOLTIP: &str = "HD (high-definition) makes videos clearer and more natural. UHD (ultra high-definition) provides more precise and vivid details of videos.";

/// Estimates vertical height of the `Blend` section for scroll clamping.
#[must_use]
pub fn estimate_blend_section_height(expanded: bool) -> f32 {
    if expanded {
        126.0
    } else {
        44.0
    }
}

/// Estimates vertical height of a single-combo collapsible section (`Stabilize`, `Enhance quality`).
#[must_use]
pub fn estimate_pro_combo_section_height(expanded: bool) -> f32 {
    if expanded {
        76.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `AI remove` section for scroll clamping.
#[must_use]
pub fn estimate_ai_remove_section_height(expanded: bool) -> f32 {
    if expanded {
        312.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `AI expand` section for scroll clamping.
#[must_use]
pub fn estimate_ai_expand_section_height(expanded: bool) -> f32 {
    if expanded {
        118.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `AI remix` section for scroll clamping.
#[must_use]
pub fn estimate_ai_remix_section_height(expanded: bool) -> f32 {
    if expanded {
        228.0
    } else {
        44.0
    }
}

pub(crate) fn paint_section_checkbox(
    ui: &mut egui::Ui,
    id: &str,
    chk_rect: Rect,
    scroll_rect: Rect,
    state_val: UniformScaleCheckState,
) -> Option<bool> {
    let mut toggled = None;
    let chk_hit = chk_rect.expand(4.0).intersect(scroll_rect);
    if chk_hit.is_positive() {
        let tip = if state_val == UniformScaleCheckState::Checked {
            "Turn off"
        } else {
            "Turn on"
        };
        let chk_resp = ui
            .interact(chk_hit, egui::Id::NULL.with(id), Sense::click())
            .on_hover_text(tip);
        if chk_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if chk_resp.clicked() {
            toggled = Some(state_val != UniformScaleCheckState::Checked);
        }
    }
    match state_val {
        UniformScaleCheckState::Checked => {
            ui.painter()
                .rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
            let c = chk_rect.center();
            ui.painter().line_segment(
                [Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)],
                Stroke::new(1.4, Color32::WHITE),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
        }
        UniformScaleCheckState::PartiallyChecked => {
            ui.painter()
                .rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
            let c = chk_rect.center();
            ui.painter().line_segment(
                [Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)],
                Stroke::new(1.5, Color32::WHITE),
            );
        }
        UniformScaleCheckState::Unchecked => {
            ui.painter().rect_filled(
                chk_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 58),
            );
        }
    }
    toggled
}

/// Shared CapCut 10.0 inspector combo box + `Order::Debug` popup menu (`Mode`, `Level`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_capcut_combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    scroll_rect: Rect,
    combo_rect: Rect,
    controls_enabled: bool,
    current: T,
    is_mix: bool,
    items: &[T],
    label_of: impl Fn(T) -> &'static str,
    fg_color: Color32,
    text_primary: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<T> {
    let mut picked = None;
    let popup_id = egui::Id::NULL.with((id, "open"));
    let mut is_open = controls_enabled
        && ui.ctx().data(|d| d.get_temp::<bool>(popup_id)).unwrap_or(false);

    let combo_hit = combo_rect.intersect(scroll_rect);
    let combo_resp = if controls_enabled && combo_hit.is_positive() {
        Some(ui.interact(combo_hit, egui::Id::NULL.with((id, "btn")), Sense::click()))
    } else {
        None
    };
    if combo_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if combo_resp.as_ref().is_some_and(egui::Response::clicked) {
        is_open = !is_open;
        ui.ctx().data_mut(|d| d.insert_temp(popup_id, is_open));
    }

    let combo_bg = if !controls_enabled {
        Color32::from_rgb(0x28, 0x28, 0x2C)
    } else if is_open || combo_resp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x3B, 0x3B, 0x40)
    } else {
        Color32::from_rgb(0x33, 0x33, 0x37)
    };
    ui.painter()
        .rect_filled(combo_rect, CornerRadius::same(4), combo_bg);
    if is_open {
        ui.painter().rect_stroke(
            combo_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4C)),
            StrokeKind::Inside,
        );
    }

    let current_text = if is_mix { "-" } else { label_of(current) };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(combo_rect.min.x + 10.0, combo_rect.center().y.round()),
        current_text,
        11.5,
        CtWeight::Regular,
        fg_color,
        combo_bg,
    );

    let chev_color = if controls_enabled {
        Color32::from_rgb(0xC0, 0xC0, 0xC6)
    } else {
        Color32::from_rgba_unmultiplied(0xC0, 0xC0, 0xC6, 90)
    };
    let chev_cx = combo_rect.max.x - 12.0;
    let chev_cy = combo_rect.center().y;
    let chev_stroke = Stroke::new(1.3, chev_color);
    if is_open {
        ui.painter().line_segment(
            [Pos2::new(chev_cx - 3.2, chev_cy + 1.5), Pos2::new(chev_cx, chev_cy - 1.8)],
            chev_stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(chev_cx, chev_cy - 1.8), Pos2::new(chev_cx + 3.2, chev_cy + 1.5)],
            chev_stroke,
        );
    } else {
        ui.painter().line_segment(
            [Pos2::new(chev_cx - 3.2, chev_cy - 1.5), Pos2::new(chev_cx, chev_cy + 1.8)],
            chev_stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(chev_cx, chev_cy + 1.8), Pos2::new(chev_cx + 3.2, chev_cy - 1.5)],
            chev_stroke,
        );
    }

    if is_open {
        let item_h = 32.0;
        let pad_v = 6.0;
        let popup_h = (items.len() as f32) * item_h + pad_v * 2.0;
        let screen = ui.ctx().content_rect();
        let popup_y = if combo_rect.max.y + 4.0 + popup_h <= screen.max.y - 8.0 {
            combo_rect.max.y + 4.0
        } else {
            (combo_rect.min.y - 4.0 - popup_h).max(screen.min.y + 8.0)
        };
        let popup_rect = Rect::from_min_size(
            Pos2::new(combo_rect.min.x, popup_y),
            Vec2::new(combo_rect.width(), popup_h),
        );
        let popup_bg = Color32::from_rgb(0x28, 0x28, 0x2B);

        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let outside_click = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer.interact_pos().is_some_and(|p| {
                    !popup_rect.contains(p) && !combo_rect.contains(p)
                })
        });
        if esc_pressed || outside_click {
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
        } else {
            egui::Area::new(egui::Id::NULL.with((id, "popup")))
                .order(egui::Order::Debug)
                .fixed_pos(popup_rect.min)
                .constrain(false)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (resp_rect, _) =
                        ui.allocate_exact_size(popup_rect.size(), Sense::hover());
                    let shadow = egui::Shadow {
                        offset: [0, 4],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                    };
                    ui.painter().add(shadow.as_shape(resp_rect, CornerRadius::same(6)));
                    ui.painter()
                        .rect_filled(resp_rect, CornerRadius::same(6), popup_bg);
                    ui.painter().rect_stroke(
                        resp_rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)),
                        StrokeKind::Inside,
                    );

                    for (idx, &item) in items.iter().enumerate() {
                        let iy = resp_rect.min.y + pad_v + (idx as f32) * item_h;
                        let item_rect = Rect::from_min_size(
                            Pos2::new(resp_rect.min.x + 4.0, iy),
                            Vec2::new(resp_rect.width() - 8.0, item_h),
                        );
                        let iresp = ui.interact(
                            item_rect,
                            egui::Id::NULL.with((id, "item", idx)),
                            Sense::click(),
                        );
                        let item_bg = if iresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            let bg = Color32::from_rgb(0x38, 0x38, 0x3E);
                            ui.painter().rect_filled(item_rect, CornerRadius::same(4), bg);
                            bg
                        } else {
                            popup_bg
                        };

                        if !is_mix && current == item {
                            let cx = item_rect.min.x + 12.0;
                            let cy = item_rect.center().y;
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment(
                                [Pos2::new(cx - 3.2, cy + 0.2), Pos2::new(cx - 0.8, cy + 2.6)],
                                Stroke::new(1.6, cyan),
                            );
                            ui.painter().line_segment(
                                [Pos2::new(cx - 0.8, cy + 2.6), Pos2::new(cx + 3.6, cy - 2.2)],
                                Stroke::new(1.6, cyan),
                            );
                        }

                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(item_rect.min.x + 28.0, item_rect.center().y.round()),
                            label_of(item),
                            11.5,
                            CtWeight::Regular,
                            text_primary,
                            item_bg,
                        );

                        if iresp.clicked() {
                            picked = Some(item);
                            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
                        }
                    }
                });
        }
    }
    picked
}

/// Renders CapCut 10.0 `Video > Basic > Blend` (`[✓] Blend ▲`, `↺`, `< ◇ >`, `Mode`, `Opacity`).
#[allow(clippy::too_many_arguments)]
pub fn render_blend_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    summary: BlendInspectorSummary,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    // Top divider above `[✓] Blend`
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    // --- Header Row: `[✓] Blend ▲` + `↺` + `< ◇ >` ---
    let hdr_h = if state.blend_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let chk_rect = Rect::from_min_size(
        Pos2::new(left_x, (hdr_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    if let Some(next_enabled) = paint_section_checkbox(
        ui,
        "ed_vblend_chk",
        chk_rect,
        scroll_rect,
        summary.enabled_state,
    ) {
        if state.set_blend_enabled(next_enabled) {
            feedback.pause_playback = true;
        }
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Blend", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        "Blend",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let caret_x = (lbl_x + lbl_w + 8.0).round();
    paint_small_caret(
        ui.painter(),
        Pos2::new(caret_x, hdr_cy),
        state.blend_expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vblend_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.blend_expanded = !state.blend_expanded;
        }
    }

    // Right-aligned `< ◇ >` (`KFTypeAlpha`) + `↺` Reset button.
    let kf_w = 34.0;
    let kf_hdr = Rect::from_min_size(
        Pos2::new(right_x - kf_w, (hdr_cy - 11.0).round()),
        Vec2::new(kf_w, 22.0),
    );
    paint_interactive_keyframe_cluster(
        ui,
        "ed_vblend_kf_hdr",
        kf_hdr,
        summary.kf_opacity,
        TransformKeyframeGroup::Opacity,
        state,
        feedback,
    );

    let reset_rect = Rect::from_min_size(
        Pos2::new((kf_hdr.min.x - 24.0).round(), (hdr_cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let reset_hit = reset_rect.intersect(scroll_rect);
    let reset_resp = if reset_hit.is_positive() {
        Some(
            ui.interact(reset_hit, egui::Id::NULL.with("ed_vblend_reset"), Sense::click())
                .on_hover_text("Reset"),
        )
    } else {
        None
    };
    let reset_tint = if reset_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), reset_rect, uv, reset_tint);
    if reset_resp.is_some_and(|r| r.clicked()) && state.reset_blend() {
        feedback.pause_playback = true;
    }

    *y += hdr_h;
    if !state.blend_expanded {
        return;
    }

    let controls_enabled = summary.enabled_state != UniformScaleCheckState::Unchecked;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. Mode row (`LVComboBox` with all 11 CapCut MixMode entries) ---
    let mode_y = y.round();
    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);
    let combo_rect = Rect::from_min_size(Pos2::new(combo_x, mode_y), Vec2::new(combo_w, 24.0));

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, combo_rect.center().y.round()),
        "Mode",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );

    if let Some(mode) = paint_capcut_combo(
        ui,
        "ed_vblend_mode",
        scroll_rect,
        combo_rect,
        controls_enabled,
        summary.mode,
        summary.mode_is_mix,
        &VideoBlendMode::ALL,
        VideoBlendMode::label,
        fg_color,
        text_primary,
        cleartype_text,
    ) {
        if state.set_blend_mode(mode) {
            feedback.pause_playback = true;
        }
    }

    *y += 34.0;

    // --- 2. Opacity row (`0%..=100%` slider + spinbox + `< ◇ >`, double-click resets to `100%`) ---
    let op_y = y.round();
    let lbl_w = cleartype_text.measure_width(ui, "Opacity", 11.0, CtWeight::Regular, fg_color, panel_bg);
    let lbl_rect = Rect::from_min_size(Pos2::new(left_x, op_y - 2.0), Vec2::new(lbl_w + 6.0, 16.0));
    if controls_enabled {
        let lbl_hit = lbl_rect.intersect(scroll_rect);
        if lbl_hit.is_positive() {
            let lbl_resp = ui.interact(lbl_hit, egui::Id::NULL.with("ed_vblend_op_lbl"), Sense::click());
            if lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if lbl_resp.double_clicked() && state.set_blend_opacity(100.0, true) {
                feedback.pause_playback = true;
            }
        }
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (op_y + 6.0).round()),
        "Opacity",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );

    let row_y = (op_y + 18.0).round();
    let kf_rect = Rect::from_min_size(Pos2::new(right_x - kf_w, row_y), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_vblend_op_kf",
        kf_rect,
        summary.kf_opacity,
        TransformKeyframeGroup::Opacity,
        state,
        feedback,
    );

    let box_w = 70.0;
    let box_rect = Rect::from_min_size(
        Pos2::new((kf_rect.min.x - 6.0 - box_w).round(), row_y),
        Vec2::new(box_w, 22.0),
    );
    if controls_enabled {
        let spin_res = paint_numeric_spinbox_split(
            ui,
            "ed_vblend_opacity",
            box_rect,
            summary.opacity.value,
            summary.opacity.is_mix,
            0.0..=100.0,
            1.0,
            0,
            "%",
            cleartype_text,
            state,
        );
        if let Some(nv) = spin_res.new_value {
            state.set_blend_opacity(nv.round(), spin_res.record_undo);
            feedback.pause_playback = true;
        }
        if spin_res.commit_drag_undo {
            commit_drag_undo_snapshot(ui, state);
        }
    } else {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), Color32::from_rgb(0x26, 0x26, 0x2A));
        let txt = if summary.opacity.is_mix {
            "-".to_owned()
        } else {
            format!("{}%", summary.opacity.value.round() as i32)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(box_rect.min.x + 8.0, box_rect.center().y.round()),
            &txt,
            11.0,
            CtWeight::Regular,
            fg_color,
            Color32::from_rgb(0x26, 0x26, 0x2A),
        );
    }

    let slider_rect = Rect::from_min_size(
        Pos2::new(left_x, row_y),
        Vec2::new((box_rect.min.x - 12.0 - left_x).max(40.0), 22.0),
    );
    if controls_enabled {
        let slider_hit = slider_rect.intersect(scroll_rect);
        if slider_hit.is_positive() {
            let sresp = ui.interact(
                slider_hit,
                egui::Id::NULL.with("ed_vblend_opacity_slider"),
                Sense::click_and_drag(),
            );
            if sresp.hovered() || sresp.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if sresp.drag_started() {
                begin_drag_undo_snapshot(ui, state);
            }
            if sresp.clicked() || sresp.dragged() {
                if let Some(p) = sresp.interact_pointer_pos() {
                    let t = ((p.x - (slider_rect.min.x + 5.0))
                        / (slider_rect.width() - 10.0).max(1.0))
                    .clamp(0.0, 1.0);
                    let nv = (t * 100.0).round();
                    if summary.opacity.is_mix || (nv - summary.opacity.value).abs() > 0.01 {
                        let record_now = sresp.clicked() && !sresp.dragged();
                        state.set_blend_opacity(nv, record_now);
                        feedback.pause_playback = true;
                    }
                }
            }
            if sresp.drag_stopped() {
                commit_drag_undo_snapshot(ui, state);
            }
        }
    }

    let cy = slider_rect.center().y.round();
    let track = Rect::from_min_size(
        Pos2::new(slider_rect.min.x, cy - 1.0),
        Vec2::new(slider_rect.width(), 2.0),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x46, 0x46, 0x4A));
    let frac = if summary.opacity.is_mix {
        1.0
    } else {
        (summary.opacity.value / 100.0).clamp(0.0, 1.0)
    };
    let knob_x = (slider_rect.min.x + 5.0 + frac * (slider_rect.width() - 10.0)).round();
    let fill_color = if controls_enabled {
        Color32::from_rgb(0xD8, 0xD8, 0xDE)
    } else {
        Color32::from_rgba_unmultiplied(0xD8, 0xD8, 0xDE, 85)
    };
    let knob_color = if controls_enabled {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 90)
    };
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y)),
        CornerRadius::same(1),
        fill_color,
    );
    let knob_rect = Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(7.0, 13.0));
    ui.painter()
        .rect_filled(knob_rect, CornerRadius::same(3), knob_color);

    *y += 52.0;
}

/// Renders CapCut 10.0 `Video > Basic > Stabilize` (`[✓] Stabilize 💎 ▲`, right-aligned
/// `Processing %.1f%` status summary, and `Level` dropdown).
#[allow(clippy::too_many_arguments)]
pub fn render_stabilize_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    summary: StabilizeInspectorSummary,
    stabilize_progress_pct: Option<f32>,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let mut expanded = state.stabilize_expanded;
    let progress_summary = stabilize_progress_pct.map(::timeline::format_stabilize_processing_summary);
    let (next_enabled, _, picked) = render_pro_combo_section(
        ui,
        "ed_vstab",
        "Stabilize",
        "Level",
        None,
        false,
        progress_summary.as_deref(),
        summary.enabled_state,
        &mut expanded,
        summary.level,
        summary.level_is_mix,
        &VideoStabilizeLevel::ALL,
        VideoStabilizeLevel::label,
        scroll_rect,
        left_x,
        right_x,
        content_w,
        y,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
    );
    state.stabilize_expanded = expanded;
    if let Some(enabled) = next_enabled {
        if state.set_stabilize_enabled(enabled) {
            feedback.pause_playback = true;
            feedback.action = Some(VideoBasicAction::ToggleStabilize(enabled));
        }
        if enabled {
            state.stabilize_expanded = true;
        }
    }
    if let Some(level) = picked
        && state.set_stabilize_level(level)
    {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::StabilizeLevelSwitched);
    }
}

/// Renders CapCut 10.0 `Video > Basic > Enhance quality` (`[✓] Enhance quality 💎 ▲`,
/// right-aligned `Waiting...` / `Enhancing image quality... %.1f%` status summary, and `Level ?`).
#[allow(clippy::too_many_arguments)]
pub fn render_enhance_quality_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    enabled_state: UniformScaleCheckState,
    level: VideoEnhanceQualityLevel,
    level_is_mix: bool,
    enhance_quality_phase: Option<::timeline::EnhanceQualityPhase>,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let mut expanded = state.enhance_quality_expanded;
    let progress_summary =
        enhance_quality_phase.map(::timeline::format_enhance_quality_inspector_summary);
    let (next_enabled, _, picked) = render_pro_combo_section(
        ui,
        "ed_venhq",
        "Enhance quality",
        "Level",
        Some(ENHANCE_QUALITY_LEVEL_TOOLTIP),
        false,
        progress_summary.as_deref(),
        enabled_state,
        &mut expanded,
        level,
        level_is_mix,
        &VideoEnhanceQualityLevel::ALL,
        VideoEnhanceQualityLevel::label,
        scroll_rect,
        left_x,
        right_x,
        content_w,
        y,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
    );
    state.enhance_quality_expanded = expanded;
    if let Some(enabled) = next_enabled {
        if state.set_enhance_quality_enabled(enabled) {
            feedback.pause_playback = true;
            feedback.action = Some(VideoBasicAction::ToggleEnhanceQuality(enabled));
        }
        if enabled {
            state.enhance_quality_expanded = true;
        }
    }
    if let Some(lvl) = picked
        && state.set_enhance_quality_level(lvl)
    {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::EnhanceQualityLevelSwitched);
    }
}

/// Renders CapCut 10.0 `Video > Basic > Reduce image noise` (`[✓] Reduce image noise 💎 ▲`, `Level`).
#[allow(clippy::too_many_arguments)]
pub fn render_reduce_image_noise_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    enabled_state: UniformScaleCheckState,
    level: VideoReduceNoiseLevel,
    level_is_mix: bool,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let mut expanded = state.reduce_image_noise_expanded;
    let (next_enabled, _, picked) = render_pro_combo_section(
        ui,
        "ed_vrnoise",
        "Reduce image noise",
        "Level",
        None,
        false,
        None,
        enabled_state,
        &mut expanded,
        level,
        level_is_mix,
        &VideoReduceNoiseLevel::ALL,
        VideoReduceNoiseLevel::label,
        scroll_rect,
        left_x,
        right_x,
        content_w,
        y,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
    );
    state.reduce_image_noise_expanded = expanded;
    if let Some(enabled) = next_enabled {
        if state.set_reduce_image_noise_enabled(enabled) {
            feedback.pause_playback = true;
            feedback.action = Some(VideoBasicAction::RefreshFxCache);
        }
        if enabled {
            state.reduce_image_noise_expanded = true;
        }
    }
    if let Some(lvl) = picked
        && state.set_reduce_image_noise_level(lvl)
    {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
}

/// Renders CapCut 10.0 `Video > Basic > Optical flow` (`[✓] Optical flow 💎 ▲` + `Apply to all`, `Frame rate:`).
#[allow(clippy::too_many_arguments)]
pub fn render_optical_flow_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    enabled_state: UniformScaleCheckState,
    fps: VideoOpticalFlowFps,
    fps_is_mix: bool,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let mut expanded = state.optical_flow_expanded;
    let (next_enabled, apply_all, picked) = render_pro_combo_section(
        ui,
        "ed_voptflow",
        "Optical flow",
        "Frame rate:",
        None,
        true,
        None,
        enabled_state,
        &mut expanded,
        fps,
        fps_is_mix,
        &VideoOpticalFlowFps::ALL,
        VideoOpticalFlowFps::label,
        scroll_rect,
        left_x,
        right_x,
        content_w,
        y,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
    );
    state.optical_flow_expanded = expanded;
    if let Some(enabled) = next_enabled {
        if state.set_optical_flow_enabled(enabled) {
            feedback.pause_playback = true;
            feedback.action = Some(VideoBasicAction::RefreshFxCache);
        }
        if enabled {
            state.optical_flow_expanded = true;
        }
    }
    if apply_all && state.apply_optical_flow_to_all() {
        feedback.pause_playback = true;
        feedback.toast = Some("Optical flow applied to all clips");
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
    if let Some(target_fps) = picked
        && state.set_optical_flow_fps(target_fps)
    {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
}

pub(crate) fn paint_four_point_sparkle(painter: &egui::Painter, c: Pos2, r: f32, color: Color32) {
    let ir = r * 0.34;
    let pts = vec![
        Pos2::new(c.x, c.y - r),
        Pos2::new(c.x + ir, c.y - ir),
        Pos2::new(c.x + r, c.y),
        Pos2::new(c.x + ir, c.y + ir),
        Pos2::new(c.x, c.y + r),
        Pos2::new(c.x - ir, c.y + ir),
        Pos2::new(c.x - r, c.y),
        Pos2::new(c.x - ir, c.y - ir),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Renders CapCut 10.0 `Video > Basic > AI remove` (`[✓] AI remove 💎 ▲`, brush/eraser tools,
/// `Size` slider + spinbox, `Prompt` multiline box, credits row, and `✦ Remove` CTA).
#[allow(clippy::too_many_arguments)]
pub fn render_ai_remove_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let hdr_h = if state.ai_remove_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(
        Pos2::new(left_x, (hdr_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    let chk_state = if fx.ai_remove_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) = paint_section_checkbox(
        ui,
        "ed_vairem_chk",
        chk_rect,
        scroll_rect,
        chk_state,
    ) {
        state.ai_remove_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.ai_remove_enabled = next_enabled);
        if next_enabled {
            state.ai_remove_expanded = true;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(
        ui,
        "AI remove",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        "AI remove",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(
        ui.painter(),
        Pos2::new(caret_x, hdr_cy),
        state.ai_remove_expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vairem_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.ai_remove_expanded = !state.ai_remove_expanded;
        }
    }

    // Right-aligned Reset `↺` button
    let reset_rect = Rect::from_min_size(
        Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let reset_hit = reset_rect.intersect(scroll_rect);
    let reset_resp = if reset_hit.is_positive() {
        Some(
            ui.interact(reset_hit, egui::Id::NULL.with("ed_vairem_reset"), Sense::click())
                .on_hover_text("Reset"),
        )
    } else {
        None
    };
    let reset_tint = if reset_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), reset_rect, uv, reset_tint);
    if reset_resp.is_some_and(|r| r.clicked()) {
        state.ai_remove_tool = 0;
        state.ai_remove_size = 20.0;
        state.ai_remove_prompt.clear();
        state.mutate_selected_basic_fx(true, |b| {
            b.ai_remove_tool = 0;
            b.ai_remove_size = 20.0;
            b.ai_remove_prompt.clear();
            b.ai_remove_strokes.clear();
            b.ai_remove_applied = false;
        });
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    *y += hdr_h;
    if !state.ai_remove_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.ai_remove_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. Tool selector row: Smart brush / Brush / Eraser (`26×26`) ---
    let tools_y = y.round();
    let tool_tips = ["Smart brush", "Brush", "Eraser"];
    for idx in 0..3u8 {
        let bx = left_x + (idx as f32) * 34.0;
        let brect = Rect::from_min_size(Pos2::new(bx, tools_y), Vec2::splat(26.0));
        let selected = fx.ai_remove_tool == idx;
        let bhit = brect.intersect(scroll_rect);
        let bresp = if controls_enabled && bhit.is_positive() {
            Some(
                ui.interact(bhit, egui::Id::NULL.with(("ed_vairem_tool", idx)), Sense::click())
                    .on_hover_text(tool_tips[idx as usize]),
            )
        } else {
            None
        };
        let hovered = bresp.as_ref().is_some_and(egui::Response::hovered);
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let btn_bg = if selected {
            Color32::from_rgb(0x12, 0x12, 0x14)
        } else if hovered {
            Color32::from_rgb(0x44, 0x44, 0x49)
        } else {
            Color32::from_rgb(0x38, 0x38, 0x3C)
        };
        ui.painter()
            .rect_filled(brect, CornerRadius::same(5), btn_bg);

        let c = brect.center();
        let ic = if controls_enabled {
            Color32::from_rgb(0xE8, 0xE8, 0xEE)
        } else {
            Color32::from_rgba_unmultiplied(0xE8, 0xE8, 0xEE, 85)
        };
        let st = Stroke::new(1.35, ic);
        let paint_brush = |ox: f32, oy: f32| {
            // Angled trapezoid brush handle (top-right)
            let handle = vec![
                Pos2::new(c.x + ox + 1.0, c.y + oy - 1.5),
                Pos2::new(c.x + ox + 5.2, c.y + oy - 6.0),
                Pos2::new(c.x + ox + 6.4, c.y + oy - 4.6),
                Pos2::new(c.x + ox + 2.6, c.y + oy + 0.1),
            ];
            ui.painter().add(egui::Shape::closed_line(handle, st));
            // Teardrop brush nib (bottom-left)
            let nib = vec![
                Pos2::new(c.x + ox + 0.5, c.y + oy - 0.5),
                Pos2::new(c.x + ox + 1.8, c.y + oy + 1.2),
                Pos2::new(c.x + ox + 0.2, c.y + oy + 4.4),
                Pos2::new(c.x + ox - 3.6, c.y + oy + 5.2),
                Pos2::new(c.x + ox - 4.2, c.y + oy + 4.4),
                Pos2::new(c.x + ox - 2.6, c.y + oy + 1.0),
            ];
            ui.painter().add(egui::Shape::closed_line(nib, st));
        };
        match idx {
            0 => {
                // Dotted top-left selection frame (3 top dots + 3 left dots) + Brush
                for d in [0.0_f32, 3.0, 6.0] {
                    ui.painter().circle_filled(Pos2::new(c.x - 6.2 + d, c.y - 6.2), 0.85, ic);
                }
                for d in [3.0_f32, 6.0, 9.0] {
                    ui.painter().circle_filled(Pos2::new(c.x - 6.2, c.y - 6.2 + d), 0.85, ic);
                }
                paint_brush(0.5, 1.0);
            }
            1 => {
                paint_brush(-0.5, 0.5);
            }
            _ => {
                // Tilted Eraser block with center divider
                let pts = vec![
                    Pos2::new(c.x + 1.2, c.y - 5.8),
                    Pos2::new(c.x + 6.5, c.y - 0.5),
                    Pos2::new(c.x - 0.2, c.y + 5.8),
                    Pos2::new(c.x - 5.5, c.y + 0.5),
                ];
                ui.painter().add(egui::Shape::closed_line(pts, st));
                ui.painter().line_segment(
                    [Pos2::new(c.x - 2.4, c.y - 2.4), Pos2::new(c.x + 2.8, c.y + 2.8)],
                    st,
                );
                ui.painter().line_segment(
                    [Pos2::new(c.x - 1.5, c.y + 5.8), Pos2::new(c.x + 5.2, c.y + 5.8)],
                    st,
                );
            }
        }
        if bresp.is_some_and(|r| r.clicked()) {
            state.ai_remove_tool = idx;
            state.mutate_selected_basic_fx(false, |b| b.ai_remove_tool = idx);
            feedback.pause_playback = true;
        }
    }
    *y += 38.0;

    // --- 2. `Size` slider (`1..=100`, default `20`) + split SpinBox ---
    let mut cur_size = fx.ai_remove_size;
    let size_y = y.round();
    let lbl_w = cleartype_text.measure_width(ui, "Size", 11.0, CtWeight::Regular, fg_color, panel_bg);
    let lbl_rect = Rect::from_min_size(Pos2::new(left_x, size_y - 2.0), Vec2::new(lbl_w + 6.0, 16.0));
    if controls_enabled {
        let lbl_hit = lbl_rect.intersect(scroll_rect);
        if lbl_hit.is_positive() {
            let lbl_resp = ui.interact(lbl_hit, egui::Id::NULL.with("ed_vairem_size_lbl"), Sense::click());
            if lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if lbl_resp.double_clicked() {
                cur_size = 20.0;
                state.ai_remove_size = 20.0;
                state.mutate_selected_basic_fx(true, |b| b.ai_remove_size = 20.0);
                feedback.pause_playback = true;
            }
        }
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (size_y + 6.0).round()),
        "Size",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );

    let row_y = (size_y + 18.0).round();
    let box_w = 70.0;
    let box_rect = Rect::from_min_size(Pos2::new((right_x - box_w).round(), row_y), Vec2::new(box_w, 22.0));
    if controls_enabled {
        let spin_res = paint_numeric_spinbox_split(
            ui,
            "ed_vairem_size",
            box_rect,
            cur_size,
            false,
            1.0..=100.0,
            1.0,
            0,
            "",
            cleartype_text,
            state,
        );
        if let Some(nv) = spin_res.new_value {
            cur_size = nv.round().clamp(1.0, 100.0);
            state.ai_remove_size = cur_size;
            state.mutate_selected_basic_fx(spin_res.record_undo, |b| b.ai_remove_size = cur_size);
            feedback.pause_playback = true;
        }
    } else {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1A));
        let txt = format!("{}", cur_size.round() as i32);
        let tw = cleartype_text.measure_width(ui, &txt, 11.0, CtWeight::Regular, fg_color, Color32::from_rgb(0x18, 0x18, 0x1A));
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((box_rect.min.x + 24.0 - tw * 0.5).round(), box_rect.center().y.round()),
            &txt,
            11.0,
            CtWeight::Regular,
            fg_color,
            Color32::from_rgb(0x18, 0x18, 0x1A),
        );
    }

    let slider_rect = Rect::from_min_size(
        Pos2::new(left_x, row_y),
        Vec2::new((box_rect.min.x - 14.0 - left_x).max(40.0), 22.0),
    );
    if controls_enabled {
        let slider_hit = slider_rect.intersect(scroll_rect);
        if slider_hit.is_positive() {
            let sresp = ui.interact(
                slider_hit,
                egui::Id::NULL.with("ed_vairem_size_slider"),
                Sense::click_and_drag(),
            );
            if sresp.hovered() || sresp.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if (sresp.clicked() || sresp.dragged())
                && let Some(p) = sresp.interact_pointer_pos()
            {
                let t = ((p.x - (slider_rect.min.x + 5.0))
                    / (slider_rect.width() - 10.0).max(1.0))
                .clamp(0.0, 1.0);
                cur_size = (1.0 + t * 99.0).round().clamp(1.0, 100.0);
                state.ai_remove_size = cur_size;
                state.mutate_selected_basic_fx(false, |b| b.ai_remove_size = cur_size);
                feedback.pause_playback = true;
            }
        }
    }
    let cy = slider_rect.center().y.round();
    let track = Rect::from_min_size(
        Pos2::new(slider_rect.min.x, cy - 1.0),
        Vec2::new(slider_rect.width(), 2.0),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x46, 0x46, 0x4A));
    let frac = ((cur_size - 1.0) / 99.0).clamp(0.0, 1.0);
    let knob_x = (slider_rect.min.x + 5.0 + frac * (slider_rect.width() - 10.0)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y)),
        CornerRadius::same(1),
        if controls_enabled {
            Color32::from_rgb(0xD8, 0xD8, 0xDE)
        } else {
            Color32::from_rgba_unmultiplied(0xD8, 0xD8, 0xDE, 85)
        },
    );
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(7.0, 13.0)),
        CornerRadius::same(3),
        if controls_enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 90)
        },
    );
    *y += 52.0;

    // --- 3. `Prompt` multiline input ---
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 6.0).round()),
        "Prompt",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    *y += 20.0;

    let prompt_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 92.0));
    let prompt_bg = Color32::from_rgb(0x18, 0x18, 0x1A);
    ui.painter()
        .rect_filled(prompt_rect, CornerRadius::same(6), prompt_bg);
    let inner_prompt = prompt_rect.shrink2(Vec2::new(10.0, 8.0));
    let mut rem_prompt = fx.ai_remove_prompt.clone();
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner_prompt), |ui| {
        let te = ui.add_enabled(
            controls_enabled,
            egui::TextEdit::multiline(&mut rem_prompt)
                .desired_width(inner_prompt.width())
                .desired_rows(4)
                .frame(egui::Frame::NONE)
                .hint_text(
                    egui::RichText::new("Describe what you want to remove")
                        .size(11.5)
                        .color(Color32::from_rgb(0x64, 0x64, 0x6C)),
                )
                .font(egui::FontId::proportional(11.5))
                .text_color(fg_color),
        );
        if te.changed() {
            state.ai_remove_prompt = rem_prompt.clone();
            state.mutate_selected_basic_fx(false, |b| b.ai_remove_prompt = rem_prompt.clone());
        }
    });
    *y += 102.0;

    // --- 4. Credits row: `Estimated credits needed ✦ 696 ⓘ` ... `Credits left 500 >` ---
    let cred_cy = (*y + 10.0).round();
    let est_txt = "Estimated credits needed";
    let est_w = cleartype_text.measure_width(ui, est_txt, 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cred_cy),
        est_txt,
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    let sp_x = (left_x + est_w + 10.0).round();
    paint_four_point_sparkle(ui.painter(), Pos2::new(sp_x, cred_cy), 4.5, rgb(EditorPalette::BRAND_CYAN));
    let cost_txt = "696";
    let cost_w = cleartype_text.measure_width(ui, cost_txt, 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(sp_x + 8.0, cred_cy),
        cost_txt,
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    ui.painter().image(
        editor_icons.help_tip.id(),
        Rect::from_min_size(
            Pos2::new((sp_x + 8.0 + cost_w + 5.0).round(), (cred_cy - 5.0).round()),
            Vec2::splat(10.0),
        ),
        uv,
        Color32::from_rgb(0x88, 0x88, 0x90),
    );

    let left_num = format!("{}", state.credits_balance);
    let arrow_w = 8.0;
    let num_w = cleartype_text.measure_width(
        ui,
        &left_num,
        11.0,
        CtWeight::Medium,
        Color32::from_rgb(0xFF, 0x8A, 0x2B),
        panel_bg,
    );
    let clbl = "Credits left";
    let clbl_w = cleartype_text.measure_width(
        ui,
        clbl,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    let rx = right_x;
    ui.painter().line_segment(
        [Pos2::new(rx - 5.0, cred_cy - 3.0), Pos2::new(rx - 2.0, cred_cy)],
        Stroke::new(1.2, Color32::from_rgb(0x90, 0x90, 0x98)),
    );
    ui.painter().line_segment(
        [Pos2::new(rx - 2.0, cred_cy), Pos2::new(rx - 5.0, cred_cy + 3.0)],
        Stroke::new(1.2, Color32::from_rgb(0x90, 0x90, 0x98)),
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rx - arrow_w - num_w - 2.0).round(), cred_cy),
        &left_num,
        11.0,
        CtWeight::Medium,
        Color32::from_rgb(0xFF, 0x8A, 0x2B),
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rx - arrow_w - num_w - clbl_w - 8.0).round(), cred_cy),
        clbl,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    *y += 26.0;

    // --- 5. `✦ Remove` CTA button ---
    let btn_w = 92.0;
    let btn_rect = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, 26.0));
    let btn_hit = btn_rect.intersect(scroll_rect);
    let btn_resp = if controls_enabled && btn_hit.is_positive() {
        Some(ui.interact(btn_hit, egui::Id::NULL.with("ed_vairem_go"), Sense::click()))
    } else {
        None
    };
    let hovered = btn_resp.as_ref().is_some_and(egui::Response::hovered);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if !controls_enabled {
        Color32::from_rgb(0x0B, 0x5C, 0x62)
    } else if hovered {
        Color32::from_rgb(0x16, 0xD4, 0xE0)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter()
        .rect_filled(btn_rect, CornerRadius::same(5), btn_bg);
    let dark_fg = if controls_enabled {
        Color32::from_rgb(0x10, 0x10, 0x12)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x46)
    };
    paint_four_point_sparkle(
        ui.painter(),
        Pos2::new(btn_rect.min.x + 20.0, btn_rect.center().y),
        4.5,
        dark_fg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(btn_rect.min.x + 30.0, btn_rect.center().y.round()),
        "Remove",
        11.5,
        CtWeight::SemiBold,
        dark_fg,
        btn_bg,
    );
    if btn_resp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RunAiRemove);
    }

    *y += 34.0;
}

const AI_EXPAND_RATIOS: [(&str, Option<(f32, f32)>, bool); 10] = [
    ("Fit", None, true),
    ("16:9", Some((16.0, 9.0)), false),
    ("4:3", Some((14.0, 10.5)), false),
    ("2.35:1", Some((16.0, 7.0)), false),
    ("2:1", Some((16.0, 8.0)), false),
    ("1.85:1", Some((16.0, 8.6)), true),
    ("9:16", Some((9.0, 16.0)), false),
    ("3:4", Some((10.5, 14.0)), false),
    ("5.8-inch", Some((7.0, 15.0)), false),
    ("1:1", Some((13.0, 13.0)), false),
];

/// Renders CapCut 10.0 `Video > Basic > AI expand` (`[✓] AI expand Free ▲` + `↺`,
/// `Aspect ratio` combo with ratio icons & dividers, and `✦ Generate` button with `Free` badge).
#[allow(clippy::too_many_arguments)]
pub fn render_ai_expand_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let hdr_h = if state.ai_expand_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(
        Pos2::new(left_x, (hdr_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    let chk_state = if fx.ai_expand_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) = paint_section_checkbox(
        ui,
        "ed_vaiexp_chk",
        chk_rect,
        scroll_rect,
        chk_state,
    ) {
        state.ai_expand_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.ai_expand_enabled = next_enabled);
        if next_enabled {
            state.ai_expand_expanded = true;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(
        ui,
        "AI expand",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        "AI expand",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
    let bw = cleartype_text.measure_width(ui, "Free", 9.5, CtWeight::SemiBold, Color32::WHITE, bfill)
        + 10.0;
    let brect = Rect::from_min_size(
        Pos2::new(badge_x, (hdr_cy - 7.0).round()),
        Vec2::new(bw.round(), 14.0),
    );
    ui.painter().rect_filled(brect, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(
        ui,
        brect.center(),
        "Free",
        9.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        bfill,
    );

    let caret_x = (brect.max.x + 8.0).round();
    paint_small_caret(
        ui.painter(),
        Pos2::new(caret_x, hdr_cy),
        state.ai_expand_expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vaiexp_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.ai_expand_expanded = !state.ai_expand_expanded;
        }
    }

    let reset_rect = Rect::from_min_size(
        Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let reset_hit = reset_rect.intersect(scroll_rect);
    let reset_resp = if reset_hit.is_positive() {
        Some(
            ui.interact(reset_hit, egui::Id::NULL.with("ed_vaiexp_reset"), Sense::click())
                .on_hover_text("Reset"),
        )
    } else {
        None
    };
    let reset_tint = if reset_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), reset_rect, uv, reset_tint);
    if reset_resp.is_some_and(|r| r.clicked()) {
        state.ai_expand_aspect_idx = 0;
        state.mutate_selected_basic_fx(true, |b| {
            b.ai_expand_aspect_idx = 0;
            b.ai_expand_applied = false;
        });
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    *y += hdr_h;
    if !state.ai_expand_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.ai_expand_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. `Aspect ratio` combo box with aspect-ratio icons & 2 dividers ---
    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);
    let combo_rect = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, combo_rect.center().y.round()),
        "Aspect ratio",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );

    let popup_id = egui::Id::NULL.with("ed_vaiexp_ratio_open");
    let mut is_open = controls_enabled
        && ui.ctx().data(|d| d.get_temp::<bool>(popup_id)).unwrap_or(false);
    let combo_hit = combo_rect.intersect(scroll_rect);
    let combo_resp = if controls_enabled && combo_hit.is_positive() {
        Some(ui.interact(combo_hit, egui::Id::NULL.with("ed_vaiexp_ratio_btn"), Sense::click()))
    } else {
        None
    };
    if combo_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if combo_resp.as_ref().is_some_and(egui::Response::clicked) {
        is_open = !is_open;
        ui.ctx().data_mut(|d| d.insert_temp(popup_id, is_open));
    }
    let combo_bg = if !controls_enabled {
        Color32::from_rgb(0x28, 0x28, 0x2C)
    } else if is_open || combo_resp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x3B, 0x3B, 0x40)
    } else {
        Color32::from_rgb(0x33, 0x33, 0x37)
    };
    ui.painter()
        .rect_filled(combo_rect, CornerRadius::same(4), combo_bg);
    if is_open {
        ui.painter().rect_stroke(
            combo_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4C)),
            StrokeKind::Inside,
        );
    }
    let cur_idx = fx.ai_expand_aspect_idx.min(AI_EXPAND_RATIOS.len() - 1);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(combo_rect.min.x + 10.0, combo_rect.center().y.round()),
        AI_EXPAND_RATIOS[cur_idx].0,
        11.5,
        CtWeight::Regular,
        fg_color,
        combo_bg,
    );
    let chev_color = if controls_enabled {
        Color32::from_rgb(0xC0, 0xC0, 0xC6)
    } else {
        Color32::from_rgba_unmultiplied(0xC0, 0xC0, 0xC6, 90)
    };
    let chev_cx = combo_rect.max.x - 12.0;
    let chev_cy = combo_rect.center().y;
    let chev_stroke = Stroke::new(1.3, chev_color);
    if is_open {
        ui.painter().line_segment([Pos2::new(chev_cx - 3.2, chev_cy + 1.5), Pos2::new(chev_cx, chev_cy - 1.8)], chev_stroke);
        ui.painter().line_segment([Pos2::new(chev_cx, chev_cy - 1.8), Pos2::new(chev_cx + 3.2, chev_cy + 1.5)], chev_stroke);
    } else {
        ui.painter().line_segment([Pos2::new(chev_cx - 3.2, chev_cy - 1.5), Pos2::new(chev_cx, chev_cy + 1.8)], chev_stroke);
        ui.painter().line_segment([Pos2::new(chev_cx, chev_cy + 1.8), Pos2::new(chev_cx + 3.2, chev_cy - 1.5)], chev_stroke);
    }

    if is_open {
        let item_h = 30.0;
        let div_h = 7.0;
        let pad_v = 6.0;
        let div_count = AI_EXPAND_RATIOS.iter().filter(|r| r.2).count() as f32;
        let popup_h = (AI_EXPAND_RATIOS.len() as f32) * item_h + div_count * div_h + pad_v * 2.0;
        let screen = ui.ctx().content_rect();
        let popup_y = if combo_rect.max.y + 4.0 + popup_h <= screen.max.y - 8.0 {
            combo_rect.max.y + 4.0
        } else {
            (combo_rect.min.y - 4.0 - popup_h).max(screen.min.y + 8.0)
        };
        let popup_rect = Rect::from_min_size(
            Pos2::new(combo_rect.min.x, popup_y),
            Vec2::new(combo_rect.width(), popup_h),
        );
        let popup_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let outside_click = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer.interact_pos().is_some_and(|p| {
                    !popup_rect.contains(p) && !combo_rect.contains(p)
                })
        });
        if esc_pressed || outside_click {
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
        } else {
            egui::Area::new(egui::Id::NULL.with("ed_vaiexp_ratio_popup"))
                .order(egui::Order::Debug)
                .fixed_pos(popup_rect.min)
                .show(ui.ctx(), |ui| {
                    let (resp_rect, _) =
                        ui.allocate_exact_size(popup_rect.size(), Sense::click());
                    let shadow = egui::Shadow {
                        offset: [0, 4],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                    };
                    ui.painter().add(shadow.as_shape(resp_rect, CornerRadius::same(6)));
                    ui.painter()
                        .rect_filled(resp_rect, CornerRadius::same(6), popup_bg);
                    ui.painter().rect_stroke(
                        resp_rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)),
                        StrokeKind::Inside,
                    );

                    let mut iy = resp_rect.min.y + pad_v;
                    for (idx, (label, icon_dims, has_div)) in AI_EXPAND_RATIOS.into_iter().enumerate() {
                        let item_rect = Rect::from_min_size(
                            Pos2::new(resp_rect.min.x + 4.0, iy),
                            Vec2::new(resp_rect.width() - 8.0, item_h),
                        );
                        let iresp = ui.interact(
                            item_rect,
                            egui::Id::NULL.with(("ed_vaiexp_ratio_item", idx)),
                            Sense::click(),
                        );
                        let item_bg = if iresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            let bg = Color32::from_rgb(0x38, 0x38, 0x3E);
                            ui.painter().rect_filled(item_rect, CornerRadius::same(4), bg);
                            bg
                        } else {
                            popup_bg
                        };

                        if cur_idx == idx {
                            let cx = item_rect.min.x + 12.0;
                            let cy = item_rect.center().y;
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment([Pos2::new(cx - 3.2, cy + 0.2), Pos2::new(cx - 0.8, cy + 2.6)], Stroke::new(1.6, cyan));
                            ui.painter().line_segment([Pos2::new(cx - 0.8, cy + 2.6), Pos2::new(cx + 3.6, cy - 2.2)], Stroke::new(1.6, cyan));
                        }

                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(item_rect.min.x + 28.0, item_rect.center().y.round()),
                            label,
                            11.5,
                            CtWeight::Regular,
                            text_primary,
                            item_bg,
                        );

                        if let Some((rw, rh)) = icon_dims {
                            let rrect = Rect::from_center_size(
                                Pos2::new(item_rect.max.x - 20.0, item_rect.center().y),
                                Vec2::new(rw, rh),
                            );
                            ui.painter().rect_stroke(
                                rrect,
                                CornerRadius::same(1),
                                Stroke::new(1.1, Color32::from_rgb(0xA8, 0xA8, 0xB0)),
                                StrokeKind::Inside,
                            );
                        }

                        if iresp.clicked() {
                            state.ai_expand_aspect_idx = idx;
                            state.mutate_selected_basic_fx(true, |b| b.ai_expand_aspect_idx = idx);
                            feedback.pause_playback = true;
                            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
                        }

                        iy += item_h;
                        if has_div {
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(resp_rect.min.x + 4.0, iy + 3.0),
                                    Vec2::new(resp_rect.width() - 8.0, 1.0),
                                ),
                                CornerRadius::ZERO,
                                div_color,
                            );
                            iy += div_h;
                        }
                    }
                });
        }
    }
    *y += 38.0;

    // --- 2. `✦ Generate` button with floating `Free` badge at top-right ---
    let btn_w = 96.0;
    let btn_rect = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, 26.0));
    let btn_hit = btn_rect.intersect(scroll_rect);
    let btn_resp = if controls_enabled && btn_hit.is_positive() {
        Some(ui.interact(btn_hit, egui::Id::NULL.with("ed_vaiexp_go"), Sense::click()))
    } else {
        None
    };
    let hovered = btn_resp.as_ref().is_some_and(egui::Response::hovered);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if !controls_enabled {
        Color32::from_rgb(0x0B, 0x5C, 0x62)
    } else if hovered {
        Color32::from_rgb(0x16, 0xD4, 0xE0)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter()
        .rect_filled(btn_rect, CornerRadius::same(5), btn_bg);
    let dark_fg = if controls_enabled {
        Color32::from_rgb(0x10, 0x10, 0x12)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x46)
    };
    paint_four_point_sparkle(
        ui.painter(),
        Pos2::new(btn_rect.min.x + 18.0, btn_rect.center().y),
        4.5,
        dark_fg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(btn_rect.min.x + 28.0, btn_rect.center().y.round()),
        "Generate",
        11.5,
        CtWeight::SemiBold,
        dark_fg,
        btn_bg,
    );
    let pill_rect = Rect::from_min_size(
        Pos2::new(btn_rect.max.x - 28.0, btn_rect.min.y - 7.0),
        Vec2::new(28.0, 14.0),
    );
    ui.painter().rect_filled(pill_rect, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(
        ui,
        pill_rect.center(),
        "Free",
        9.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        bfill,
    );
    if btn_resp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RunAiExpand);
    }

    *y += 40.0;
}

/// Renders CapCut 10.0 `Video > Basic > AI remix` (`[✓] AI remix Try free ▲` + `↺`,
/// `Describe your edit` multiline box, `Estimated credits needed ✦ 0 5` / `Credits left`, `✦ Generate`).
#[allow(clippy::too_many_arguments)]
pub fn render_ai_remix_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let hdr_h = if state.ai_remix_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(
        Pos2::new(left_x, (hdr_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    let chk_state = if fx.ai_remix_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) = paint_section_checkbox(
        ui,
        "ed_vairemix_chk",
        chk_rect,
        scroll_rect,
        chk_state,
    ) {
        state.ai_remix_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.ai_remix_enabled = next_enabled);
        if next_enabled {
            state.ai_remix_expanded = true;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(
        ui,
        "AI remix",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        "AI remix",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
    let bw = cleartype_text.measure_width(ui, "Try free", 9.5, CtWeight::SemiBold, Color32::WHITE, bfill)
        + 10.0;
    let brect = Rect::from_min_size(
        Pos2::new(badge_x, (hdr_cy - 7.0).round()),
        Vec2::new(bw.round(), 14.0),
    );
    ui.painter().rect_filled(brect, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(
        ui,
        brect.center(),
        "Try free",
        9.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        bfill,
    );

    let caret_x = (brect.max.x + 8.0).round();
    paint_small_caret(
        ui.painter(),
        Pos2::new(caret_x, hdr_cy),
        state.ai_remix_expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vairemix_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.ai_remix_expanded = !state.ai_remix_expanded;
        }
    }

    let reset_rect = Rect::from_min_size(
        Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let reset_hit = reset_rect.intersect(scroll_rect);
    let reset_resp = if reset_hit.is_positive() {
        Some(
            ui.interact(reset_hit, egui::Id::NULL.with("ed_vairemix_reset"), Sense::click())
                .on_hover_text("Reset"),
        )
    } else {
        None
    };
    let reset_tint = if reset_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), reset_rect, uv, reset_tint);
    if reset_resp.is_some_and(|r| r.clicked()) {
        state.ai_remix_prompt.clear();
        state.mutate_selected_basic_fx(true, |b| {
            b.ai_remix_prompt.clear();
            b.ai_remix_local_style = None;
        });
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    *y += hdr_h;
    if !state.ai_remix_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.ai_remix_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. `Describe your edit` multiline input ---
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 6.0).round()),
        "Describe your edit",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    *y += 20.0;

    let prompt_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 96.0));
    let prompt_bg = Color32::from_rgb(0x18, 0x18, 0x1A);
    ui.painter()
        .rect_filled(prompt_rect, CornerRadius::same(6), prompt_bg);
    let inner_prompt = prompt_rect.shrink2(Vec2::new(10.0, 8.0));
    let mut remix_buf = fx.ai_remix_prompt.clone();
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner_prompt), |ui| {
        let te = ui.add_enabled(
            controls_enabled,
            egui::TextEdit::multiline(&mut remix_buf)
                .desired_width(inner_prompt.width())
                .desired_rows(4)
                .frame(egui::Frame::NONE)
                .hint_text(
                    egui::RichText::new("Example: Change hair to brown, add a rainbow, remove the cr...")
                        .size(11.5)
                        .color(Color32::from_rgb(0x64, 0x64, 0x6C)),
                )
                .font(egui::FontId::proportional(11.5))
                .text_color(fg_color),
        );
        if te.changed() {
            state.ai_remix_prompt = remix_buf.clone();
            state.mutate_selected_basic_fx(false, |b| b.ai_remix_prompt = remix_buf.clone());
        }
    });
    *y += 106.0;

    // --- 2. Credits row: `Estimated credits needed ✦ 0 5` ... `Credits left 500 >` ---
    let cred_cy = (*y + 10.0).round();
    let est_txt = "Estimated credits needed";
    let est_w = cleartype_text.measure_width(ui, est_txt, 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cred_cy),
        est_txt,
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    let sp_x = (left_x + est_w + 10.0).round();
    paint_four_point_sparkle(ui.painter(), Pos2::new(sp_x, cred_cy), 4.5, rgb(EditorPalette::BRAND_CYAN));
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(sp_x + 8.0, cred_cy),
        "0",
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(sp_x + 20.0, cred_cy),
        "5",
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x78, 0x78, 0x80),
        panel_bg,
    );

    let left_num = format!("{}", state.credits_balance);
    let arrow_w = 8.0;
    let num_w = cleartype_text.measure_width(
        ui,
        &left_num,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    let clbl = "Credits left";
    let clbl_w = cleartype_text.measure_width(
        ui,
        clbl,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    let rx = right_x;
    ui.painter().line_segment(
        [Pos2::new(rx - 5.0, cred_cy - 3.0), Pos2::new(rx - 2.0, cred_cy)],
        Stroke::new(1.2, Color32::from_rgb(0x90, 0x90, 0x98)),
    );
    ui.painter().line_segment(
        [Pos2::new(rx - 2.0, cred_cy), Pos2::new(rx - 5.0, cred_cy + 3.0)],
        Stroke::new(1.2, Color32::from_rgb(0x90, 0x90, 0x98)),
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rx - arrow_w - num_w - 2.0).round(), cred_cy),
        &left_num,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rx - arrow_w - num_w - clbl_w - 8.0).round(), cred_cy),
        clbl,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x90, 0x90, 0x98),
        panel_bg,
    );
    *y += 26.0;

    // --- 3. `✦ Generate` CTA button ---
    let btn_w = 96.0;
    let btn_rect = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, 26.0));
    let btn_hit = btn_rect.intersect(scroll_rect);
    let btn_resp = if controls_enabled && btn_hit.is_positive() {
        Some(ui.interact(btn_hit, egui::Id::NULL.with("ed_vairemix_go"), Sense::click()))
    } else {
        None
    };
    let hovered = btn_resp.as_ref().is_some_and(egui::Response::hovered);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if !controls_enabled {
        Color32::from_rgb(0x0B, 0x5C, 0x62)
    } else if hovered {
        Color32::from_rgb(0x16, 0xD4, 0xE0)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter()
        .rect_filled(btn_rect, CornerRadius::same(5), btn_bg);
    let dark_fg = if controls_enabled {
        Color32::from_rgb(0x10, 0x10, 0x12)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x46)
    };
    paint_four_point_sparkle(
        ui.painter(),
        Pos2::new(btn_rect.min.x + 18.0, btn_rect.center().y),
        4.5,
        dark_fg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(btn_rect.min.x + 28.0, btn_rect.center().y.round()),
        "Generate",
        11.5,
        CtWeight::SemiBold,
        dark_fg,
        btn_bg,
    );
    if btn_resp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RunAiRemix);
    }

    *y += 36.0;
}

/// Shared CapCut 10.0 Pro-badge collapsible section with a single `Level` combo row.
#[allow(clippy::too_many_arguments)]
fn render_pro_combo_section<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_prefix: &str,
    title: &str,
    row_label: &str,
    row_help_tip: Option<&str>,
    has_apply_to_all: bool,
    header_summary: Option<&str>,
    enabled_state: UniformScaleCheckState,
    expanded: &mut bool,
    current_val: T,
    val_is_mix: bool,
    items: &[T],
    label_of: impl Fn(T) -> &'static str,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> (Option<bool>, bool, Option<T>) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let hdr_h = if *expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let chk_rect = Rect::from_min_size(
        Pos2::new(left_x, (hdr_cy - 6.0).round()),
        Vec2::splat(12.0),
    );
    let toggled = paint_section_checkbox(
        ui,
        &format!("{id_prefix}_chk"),
        chk_rect,
        scroll_rect,
        enabled_state,
    );

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, title, 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        title,
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(
        ui.painter(),
        Pos2::new(caret_x, hdr_cy),
        *expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_tip = if *expanded { "Collapse" } else { "Expand" };
        let fold_resp = ui
            .interact(fold_hit, egui::Id::NULL.with((id_prefix, "fold")), Sense::click())
            .on_hover_text(fold_tip);
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            *expanded = !*expanded;
        }
    }

    let controls_enabled = enabled_state != UniformScaleCheckState::Unchecked;
    let mut apply_all_clicked = false;
    if has_apply_to_all {
        let btn_w = 68.0;
        let btn_rect = Rect::from_min_size(
            Pos2::new((right_x - btn_w).round(), (hdr_cy - 11.0).round()),
            Vec2::new(btn_w, 22.0),
        );
        let btn_hit = btn_rect.intersect(scroll_rect);
        let btn_resp = if controls_enabled && btn_hit.is_positive() {
            Some(ui.interact(btn_hit, egui::Id::NULL.with((id_prefix, "apply_all")), Sense::click()))
        } else {
            None
        };
        let hovered = btn_resp.as_ref().is_some_and(egui::Response::hovered);
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let btn_bg = if !controls_enabled {
            Color32::from_rgb(0x2B, 0x2B, 0x2F)
        } else if hovered {
            Color32::from_rgb(0x46, 0x46, 0x4C)
        } else {
            Color32::from_rgb(0x38, 0x38, 0x3D)
        };
        let btn_fg = if controls_enabled {
            text_primary
        } else {
            Color32::from_rgb(0x6C, 0x6C, 0x72)
        };
        ui.painter().rect_filled(btn_rect, CornerRadius::same(4), btn_bg);
        cleartype_text.paint_center_w(
            ui,
            btn_rect.center(),
            "Apply to all",
            10.5,
            CtWeight::Regular,
            btn_fg,
            btn_bg,
        );
        if btn_resp.is_some_and(|r| r.clicked()) {
            apply_all_clicked = true;
        }
    } else if let Some(summary_txt) = header_summary {
        // CapCut 10.0 `PanelSettingsGroup.qml` L207–214 (`LVFont.ButtonRegular11`, `LVColor.Grey1`,
        // `limitSummaryWidth: CAPCUT` elides cleanly if Inspector panel is narrow).
        let summary_col = Color32::from_rgb(0x8E, 0x8E, 0x94);
        let min_x = caret_x + 10.0;
        let max_summary_w = (right_x - min_x).max(24.0);
        let raw_w = cleartype_text.measure_width(
            ui,
            summary_txt,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
        let (draw_summary, draw_w) = if raw_w <= max_summary_w {
            (summary_txt.to_owned(), raw_w)
        } else {
            let mut s = summary_txt.to_owned();
            while s.len() > 3 {
                s.pop();
                let cand = format!("{s}...");
                let cw = cleartype_text.measure_width(
                    ui,
                    &cand,
                    11.0,
                    CtWeight::Regular,
                    summary_col,
                    panel_bg,
                );
                if cw <= max_summary_w {
                    s = cand;
                    break;
                }
            }
            let fw = cleartype_text.measure_width(
                ui,
                &s,
                11.0,
                CtWeight::Regular,
                summary_col,
                panel_bg,
            );
            (s, fw)
        };
        let sum_x = (right_x - draw_w).max(min_x).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sum_x, hdr_cy),
            &draw_summary,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
    }

    *y += hdr_h;
    if !*expanded {
        return (toggled, apply_all_clicked, None);
    }

    // `VideoAntiShakingView.qml` L56: `opacity: enabled ? 1 : 0.3` (`0.3 * 255 ≈ 77`).
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 77)
    };

    let lvl_y = y.round();
    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);
    let combo_rect = Rect::from_min_size(Pos2::new(combo_x, lvl_y), Vec2::new(combo_w, 24.0));
    let row_cy = combo_rect.center().y.round();

    let row_lbl_w = cleartype_text.measure_width(ui, row_label, 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, row_cy),
        row_label,
        11.0,
        CtWeight::Regular,
        fg_color,
        panel_bg,
    );
    if let Some(tip) = row_help_tip {
        let help_r = Rect::from_min_size(
            Pos2::new((left_x + row_lbl_w + 5.0).round(), (row_cy - 5.0).round()),
            Vec2::splat(10.0),
        );
        let hhit = help_r.expand(3.0).intersect(scroll_rect);
        if hhit.is_positive() {
            ui.interact(hhit, egui::Id::NULL.with((id_prefix, "help")), Sense::hover())
                .on_hover_text(tip);
        }
        ui.painter().image(
            editor_icons.help_tip.id(),
            help_r,
            uv,
            if controls_enabled {
                Color32::from_rgb(0x88, 0x88, 0x90)
            } else {
                Color32::from_rgba_unmultiplied(0x88, 0x88, 0x90, 90)
            },
        );
    }

    let picked = paint_capcut_combo(
        ui,
        id_prefix,
        scroll_rect,
        combo_rect,
        controls_enabled,
        current_val,
        val_is_mix,
        items,
        label_of,
        fg_color,
        text_primary,
        cleartype_text,
    );

    *y += 36.0;
    (toggled, apply_all_clicked, picked)
}
