//! CapCut `10.2.0.4372` `Vector image` Shape Inspector (`ShapeEditSettingSubView.qml` +
//! `PanelSettingsGroup.qml` + `ParamSettingSliderView.qml` + `VESpinBoxSlider.qml` +
//! `VENamedSpinBox.qml` + `VEDoubleSpinBox.qml` + `VEComboBox.qml` + `VEColorComboBox.qml`).
//!
//! Pixel-exact 1:1 layout verified against CapCut `10.2.0.4372` QML & live screenshots:
//! - Margins `12px`, `valueLeftMargin = 68px`, `rowHeight = 22px`, `rowSpacing = 16px`,
//!   `groupHeaderHeight = 22px`, `dataY = 38px`, NO horizontal dividers between groups.
//! - Spinboxes: `86×22` (`68px #1C1C1C` + `2px` gap + `16px #3B3B3B` stepper) on `Size`/`Position`/
//!   `Rotate`; `72×22` (`54px #1C1C1C` + `2px` + `16px #3B3B3B`) + `18px` slider gap + `4px` KF gap.
//! - Sliders: `2px` track (`#404040` inactive / `#FAFAFA` active), `8×13` white rounded thumb,
//!   and `1×8px` `#FAFAFA` center-zero tick for `Shadow > Angle` (`DualWay`).
//! - Checkboxes: `12×12` cyan `#00C1CD` with crisp white checkmark.
//! - Closed `VEComboBox`: text-only (`Solid`, `Start  None`, `End  Arrow`) + crisp white chevron;
//!   opened dropdown popup displays checkmark `✓` + text + right preview icons.

use capcut_core::editor::{
    EditorPalette, SegmentAlignment, TransformKeyframeGroup, TRANSFORM_MAX_SCALE_TOAST,
    TRANSFORM_POS_MAX, TRANSFORM_POS_MIN, TRANSFORM_ROTATE_MAX, TRANSFORM_ROTATE_MIN,
    TRANSFORM_SCALE_EDIT_MAX, TRANSFORM_SCALE_EDIT_MIN,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    ClipShapeSpec, EditorWorkspaceState, KeyframeNavState, ShapeEndpointCap, ShapeFillMode,
    ShapeStrokeStyle, TransformInspectorSummary, TransformScaleAxis, UniformScaleCheckState,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor::color_picker_ui::show_capcut_color_picker_popup;
use crate::editor_icons::EditorIconTextures;
use crate::video_transform_ui::{
    VideoInspectorFeedback, begin_drag_undo_snapshot, commit_drag_undo_snapshot,
    paint_interactive_keyframe_cluster, paint_numeric_spinbox_split,
    paint_numeric_spinbox_split_prefix, paint_rotating_dial, paint_small_caret,
    scale_pct_to_slider_t, slider_t_to_scale_pct,
};

const ROW_H: f32 = 22.0;
const ROW_SPACING: f32 = 16.0;
const ROW_ADVANCE: f32 = ROW_H + ROW_SPACING; // 38.0
const SLIDER_LABEL_H: f32 = 14.0;
const SLIDER_ADVANCE: f32 = SLIDER_LABEL_H + ROW_H + ROW_SPACING; // 52.0
const GROUP_HDR_EXPANDED_ADVANCE: f32 = ROW_H + ROW_SPACING; // 38.0 (`dataY = titleHeight + 16`)
const GROUP_HDR_COLLAPSED_ADVANCE: f32 = ROW_H + ROW_SPACING; // 38.0 (`titleHeight + basicColumn.spacing`)
const VALUE_LEFT_MARGIN: f32 = 68.0; // `ShapeEditSettingSubView.qml:20` (`CAPCUT ? 68 : 56`)
const KF_W: f32 = 32.0;
const SPINBOX_SLIDER_W: f32 = 72.0; // `VESpinBoxSlider.qml:405`
const SPINBOX_SLIDER_LEFT_MARGIN: f32 = 18.0; // `VESpinBoxSlider.qml:132`
const SPINBOX_KF_RIGHT_MARGIN: f32 = 4.0; // `ParamSettingSliderView.qml:59`

const BTN_LEVEL2_BG: Color32 = Color32::from_rgb(0x3B, 0x3B, 0x3B);
const BTN_LEVEL2_HOVER: Color32 = Color32::from_rgb(0x47, 0x47, 0x4B);
const LABEL_COLOR: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xE0);
const LABEL_DISABLED: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x74);
const PLACEHOLDER_COLOR: Color32 = Color32::from_rgb(0x7D, 0x7D, 0x82);
const WHITE0: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShapeInspectorPopup {
    FillColor,
    StrokeColor,
    ShadowColor,
    StrokeStyle,
    CapStart,
    CapEnd,
    RectCornerGrid,
}

#[derive(Clone)]
struct ShapeInspectorUiState {
    fill_expanded: bool,
    stroke_expanded: bool,
    radius_expanded: bool,
    shadow_expanded: bool,
    active_popup: Option<ShapeInspectorPopup>,
    /// Active gradient stop edited inside `Fill` `ColorComboBoxEx` (`0` = start, `1` = end).
    fill_grad_stop: usize,
}

impl Default for ShapeInspectorUiState {
    fn default() -> Self {
        Self {
            fill_expanded: true,
            stroke_expanded: true,
            radius_expanded: true,
            shadow_expanded: true,
            active_popup: None,
            fill_grad_stop: 0,
        }
    }
}

fn mutate_selected_shapes(
    state: &mut EditorWorkspaceState,
    record_undo: bool,
    mut f: impl FnMut(&mut ClipShapeSpec),
) {
    let sel_ids = state.selected_timeline_clip_ids_effective();
    if sel_ids.is_empty() {
        return;
    }
    let prev = record_undo.then(|| state.timeline_clips.clone());
    let mut changed = false;
    for clip in &mut state.timeline_clips {
        if sel_ids.contains(&clip.id)
            && let Some(sh) = clip.shape_spec_mut()
        {
            f(sh);
            changed = true;
        }
    }
    if changed && let Some(p) = prev {
        state.record_timeline_undo_snapshot(p);
    }
}

/// Renders the exact CapCut `10.2.0.4372` `Vector image` Inspector tab body inside `scroll_rect`.
#[allow(clippy::too_many_arguments)]
pub fn render_shape_inspector_basic_tab(
    ui: &mut egui::Ui,
    scroll_rect: Rect,
    state: &mut EditorWorkspaceState,
    summary: TransformInspectorSummary,
    scroll_y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let Some(shape) = state.selected_timeline_clip().and_then(|c| c.shape_spec().cloned()) else {
        return;
    };

    let ui_state_id = egui::Id::NULL.with("ed_shape_insp_ui_state_v2");
    let mut s_ui = ui
        .ctx()
        .data(|d| d.get_temp::<ShapeInspectorUiState>(ui_state_id))
        .unwrap_or_default();

    // Compute exact scrollable content height matching `ShapeEditSettingSubView.qml`.
    let tf_h = if state.transform_expanded {
        let extra_scale = if summary.uniform_state == UniformScaleCheckState::Checked {
            0.0
        } else {
            SLIDER_ADVANCE
        };
        GROUP_HDR_EXPANDED_ADVANCE
            + ROW_ADVANCE // Size
            + SLIDER_ADVANCE + extra_scale // Scale / Width + Height
            + ROW_ADVANCE // Uniform scale
            + ROW_ADVANCE // Position
            + ROW_ADVANCE // Rotate
            + ROW_ADVANCE // Align bar
            + SLIDER_ADVANCE // Opacity
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    let fill_h = if !shape.supports_fill() {
        0.0
    } else if s_ui.fill_expanded {
        GROUP_HDR_EXPANDED_ADVANCE + ROW_ADVANCE + SLIDER_ADVANCE
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    let stroke_h = if s_ui.stroke_expanded {
        GROUP_HDR_EXPANDED_ADVANCE
            + ROW_ADVANCE // Style
            + if shape.supports_endpoint_caps() { ROW_ADVANCE } else { 0.0 } // Cap
            + ROW_ADVANCE // Color
            + SLIDER_ADVANCE // Weight
            + SLIDER_ADVANCE // Opacity
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    let radius_h = if !shape.supports_corner_radius() {
        0.0
    } else if s_ui.radius_expanded {
        GROUP_HDR_EXPANDED_ADVANCE + ROW_ADVANCE
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    let shadow_h = if s_ui.shadow_expanded {
        GROUP_HDR_EXPANDED_ADVANCE + ROW_ADVANCE + SLIDER_ADVANCE * 3.0
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    // `topPadding: 16` + all groups (last row already carries trailing `16px` `bottomPadding`).
    let total_h = 16.0 + tf_h + fill_h + stroke_h + radius_h + shadow_h;
    let max_scroll = (total_h - scroll_rect.height()).max(0.0);

    let popup_blocks_scroll = matches!(
        s_ui.active_popup,
        Some(
            ShapeInspectorPopup::FillColor
                | ShapeInspectorPopup::StrokeColor
                | ShapeInspectorPopup::ShadowColor
        )
    );
    if !popup_blocks_scroll
        && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| scroll_rect.contains(p)))
    {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
            s_ui.active_popup = None;
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }

    let left_x = (scroll_rect.min.x + 12.0).round();
    let right_x = (scroll_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(160.0);

    let mut fill_color_anchor = Rect::NOTHING;
    let mut stroke_color_anchor = Rect::NOTHING;
    let mut shadow_color_anchor = Rect::NOTHING;
    let mut stroke_style_anchor = Rect::NOTHING;
    let mut cap_start_anchor = Rect::NOTHING;
    let mut cap_end_anchor = Rect::NOTHING;
    let mut rect_corner_anchor = Rect::NOTHING;

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        let mut y = (scroll_rect.min.y + 16.0 - *scroll_y).round();

        // 1. `Transform` section (`pc_shape_property_basic`, exact `ShapeEditSettingSubView.qml:86-912`).
        render_shape_transform_section(
            ui,
            state,
            &shape,
            summary,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            feedback,
        );

        // 2. `Fill` section (`pc_shape_property_fill`, hidden for Line / Arrow / open Custom Bezier).
        if shape.supports_fill() {
            let hdr = render_shape_group_header(
                ui,
                "ed_shp_fill",
                "Fill",
                shape.fill_enabled,
                s_ui.fill_expanded,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            if hdr.toggled_check {
                let next = !shape.fill_enabled;
                if next {
                    s_ui.fill_expanded = true;
                }
                mutate_selected_shapes(state, true, |s| s.fill_enabled = next);
                feedback.pause_playback = true;
            }
            if hdr.toggled_fold {
                s_ui.fill_expanded = !s_ui.fill_expanded;
            }
            if hdr.clicked_reset {
                let def = ClipShapeSpec::default_for(shape.kind);
                mutate_selected_shapes(state, true, |s| {
                    s.fill_enabled = def.fill_enabled;
                    s.fill_mode = def.fill_mode;
                    s.fill_color_rgb = def.fill_color_rgb;
                    s.fill_gradient_end_rgb = def.fill_gradient_end_rgb;
                    s.fill_gradient_angle_deg = def.fill_gradient_angle_deg;
                    s.fill_opacity_pct = def.fill_opacity_pct;
                });
                feedback.pause_playback = true;
            }
            if s_ui.fill_expanded {
                let enabled = shape.fill_enabled;
                let (anc, clicked) = render_shape_color_combo_row(
                    ui,
                    "ed_shp_fill_col_cb",
                    "Color",
                    shape.fill_color_rgb,
                    (shape.fill_mode == ShapeFillMode::Gradient)
                        .then_some(shape.fill_gradient_end_rgb),
                    s_ui.active_popup == Some(ShapeInspectorPopup::FillColor),
                    enabled,
                    left_x,
                    right_x,
                    &mut y,
                    panel_bg,
                    cleartype_text,
                );
                fill_color_anchor = anc;
                if clicked && enabled {
                    s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::FillColor)
                    {
                        None
                    } else {
                        Some(ShapeInspectorPopup::FillColor)
                    };
                }
                if let Some((fop, rec_undo)) = render_shape_param_slider_row(
                    ui,
                    "ed_shp_fill_op",
                    "Opacity",
                    shape.fill_opacity_pct,
                    0.0..=100.0,
                    100.0,
                    "%",
                    false,
                    enabled,
                    left_x,
                    right_x,
                    &mut y,
                    panel_bg,
                    state,
                    cleartype_text,
                ) {
                    mutate_selected_shapes(state, rec_undo, |s| s.fill_opacity_pct = fop);
                    feedback.pause_playback = true;
                }
            }
        }

        // 3. `Stroke` section (`pc_shape_property_stroke`).
        let st_hdr = render_shape_group_header(
            ui,
            "ed_shp_stroke",
            "Stroke",
            shape.stroke_enabled,
            s_ui.stroke_expanded,
            left_x,
            right_x,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        if st_hdr.toggled_check {
            let next = !shape.stroke_enabled;
            if next {
                s_ui.stroke_expanded = true;
            }
            mutate_selected_shapes(state, true, |s| s.stroke_enabled = next);
            feedback.pause_playback = true;
        }
        if st_hdr.toggled_fold {
            s_ui.stroke_expanded = !s_ui.stroke_expanded;
        }
        if st_hdr.clicked_reset {
            let def = ClipShapeSpec::default_for(shape.kind);
            mutate_selected_shapes(state, true, |s| {
                s.stroke_enabled = def.stroke_enabled;
                s.stroke_style = def.stroke_style;
                s.stroke_start_cap = def.stroke_start_cap;
                s.stroke_end_cap = def.stroke_end_cap;
                s.stroke_color_rgb = def.stroke_color_rgb;
                s.stroke_weight = def.stroke_weight;
                s.stroke_opacity_pct = def.stroke_opacity_pct;
            });
            feedback.pause_playback = true;
        }
        if s_ui.stroke_expanded {
            let enabled = shape.stroke_enabled;
            // `Style`: CapCut `VEComboBox` (closed = `"Solid" ⌄`; popup = `✓ Solid [line]`).
            let (st_anc, st_clicked) = render_stroke_style_combo_row(
                ui,
                shape.stroke_style,
                s_ui.active_popup == Some(ShapeInspectorPopup::StrokeStyle),
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
            );
            stroke_style_anchor = st_anc;
            if st_clicked && enabled {
                s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::StrokeStyle) {
                    None
                } else {
                    Some(ShapeInspectorPopup::StrokeStyle)
                };
            }

            // `Cap`: `Start  None ⌄` & `End  Arrow ⌄` (`110×22`, `18px` gap).
            if shape.supports_endpoint_caps() {
                let (s_anc, s_click, e_anc, e_click) = render_shape_cap_combos_row(
                    ui,
                    shape.stroke_start_cap,
                    shape.stroke_end_cap,
                    s_ui.active_popup == Some(ShapeInspectorPopup::CapStart),
                    s_ui.active_popup == Some(ShapeInspectorPopup::CapEnd),
                    enabled,
                    left_x,
                    content_w,
                    &mut y,
                    panel_bg,
                    cleartype_text,
                );
                cap_start_anchor = s_anc;
                cap_end_anchor = e_anc;
                if s_click && enabled {
                    s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::CapStart)
                    {
                        None
                    } else {
                        Some(ShapeInspectorPopup::CapStart)
                    };
                } else if e_click && enabled {
                    s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::CapEnd) {
                        None
                    } else {
                        Some(ShapeInspectorPopup::CapEnd)
                    };
                }
            }

            // `Color`: CapCut `84×22` `VEColorComboBox` (`64×18` swatch + `⌄`) + `< ◇ >`.
            let (sc_anc, sc_clicked) = render_shape_color_combo_row(
                ui,
                "ed_shp_st_col_cb",
                "Color",
                shape.stroke_color_rgb,
                None,
                s_ui.active_popup == Some(ShapeInspectorPopup::StrokeColor),
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
            );
            stroke_color_anchor = sc_anc;
            if sc_clicked && enabled {
                s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::StrokeColor) {
                    None
                } else {
                    Some(ShapeInspectorPopup::StrokeColor)
                };
            }

            // `Weight` (`1..=100`, double-click resets to `8` per `ShapeEditSettingSubView.qml:1305`).
            if let Some((sw, rec_undo)) = render_shape_param_slider_row(
                ui,
                "ed_shp_st_weight",
                "Weight",
                shape.stroke_weight,
                1.0..=100.0,
                8.0,
                "",
                false,
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, rec_undo, |s| s.stroke_weight = sw);
                feedback.pause_playback = true;
            }
            if let Some((sop, rec_undo)) = render_shape_param_slider_row(
                ui,
                "ed_shp_st_op",
                "Opacity",
                shape.stroke_opacity_pct,
                0.0..=100.0,
                100.0,
                "%",
                false,
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, rec_undo, |s| s.stroke_opacity_pct = sop);
                feedback.pause_playback = true;
            }
        }

        // 4. `Corner radius` section (`pc_shape_property_rounded`, closed polygonal shapes).
        if shape.supports_corner_radius() {
            let rd_hdr = render_shape_group_header(
                ui,
                "ed_shp_radius",
                "Corner radius",
                shape.radius_enabled,
                s_ui.radius_expanded,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            if rd_hdr.toggled_check {
                let next = !shape.radius_enabled;
                if next {
                    s_ui.radius_expanded = true;
                }
                mutate_selected_shapes(state, true, |s| s.radius_enabled = next);
                feedback.pause_playback = true;
            }
            if rd_hdr.toggled_fold {
                s_ui.radius_expanded = !s_ui.radius_expanded;
            }
            if rd_hdr.clicked_reset {
                mutate_selected_shapes(state, true, |s| {
                    s.corner_radius = 0.0;
                    s.per_corner_enabled = false;
                    s.corner_radii = [0.0; 4];
                });
                feedback.pause_playback = true;
            }
            if s_ui.radius_expanded {
                let (rc_anc, rc_clicked) = render_shape_corner_radius_row(
                    ui,
                    state,
                    &shape,
                    s_ui.active_popup == Some(ShapeInspectorPopup::RectCornerGrid),
                    left_x,
                    &mut y,
                    panel_bg,
                    cleartype_text,
                    feedback,
                );
                rect_corner_anchor = rc_anc;
                if rc_clicked && shape.radius_enabled && shape.supports_per_corner_radius() {
                    s_ui.active_popup =
                        if s_ui.active_popup == Some(ShapeInspectorPopup::RectCornerGrid) {
                            None
                        } else {
                            Some(ShapeInspectorPopup::RectCornerGrid)
                        };
                }
            }
        }

        // 5. `Shadow` section (`pc_shape_property_shadow`).
        let sh_hdr = render_shape_group_header(
            ui,
            "ed_shp_shadow",
            "Shadow",
            shape.shadow_enabled,
            s_ui.shadow_expanded,
            left_x,
            right_x,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        if sh_hdr.toggled_check {
            let next = !shape.shadow_enabled;
            if next {
                s_ui.shadow_expanded = true;
            }
            mutate_selected_shapes(state, true, |s| s.shadow_enabled = next);
            feedback.pause_playback = true;
        }
        if sh_hdr.toggled_fold {
            s_ui.shadow_expanded = !s_ui.shadow_expanded;
        }
        if sh_hdr.clicked_reset {
            mutate_selected_shapes(state, true, |s| {
                s.shadow_enabled = false;
                s.shadow_color_rgb = [0x00, 0x00, 0x00];
                s.shadow_distance = 10.0;
                s.shadow_angle_deg = 45.0;
                s.shadow_opacity_pct = 50.0;
            });
            feedback.pause_playback = true;
        }
        if s_ui.shadow_expanded {
            let enabled = shape.shadow_enabled;
            let (shc_anc, shc_clicked) = render_shape_color_combo_row(
                ui,
                "ed_shp_sh_col_cb",
                "Color",
                shape.shadow_color_rgb,
                None,
                s_ui.active_popup == Some(ShapeInspectorPopup::ShadowColor),
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
            );
            shadow_color_anchor = shc_anc;
            if shc_clicked && enabled {
                s_ui.active_popup = if s_ui.active_popup == Some(ShapeInspectorPopup::ShadowColor) {
                    None
                } else {
                    Some(ShapeInspectorPopup::ShadowColor)
                };
            }
            if let Some((dist, rec_undo)) = render_shape_param_slider_row(
                ui,
                "ed_shp_sh_dist",
                "Distance",
                shape.shadow_distance,
                0.0..=100.0,
                10.0,
                "",
                false,
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, rec_undo, |s| s.shadow_distance = dist);
                feedback.pause_playback = true;
            }
            if let Some((ang, rec_undo)) = render_shape_param_slider_row(
                ui,
                "ed_shp_sh_ang",
                "Angle",
                shape.shadow_angle_deg,
                -180.0..=180.0,
                45.0,
                "°",
                true, // DualWay center-zero slider (`ShapeEditSettingSubView.qml:1857`)
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, rec_undo, |s| s.shadow_angle_deg = ang);
                feedback.pause_playback = true;
            }
            if let Some((sop, rec_undo)) = render_shape_param_slider_row(
                ui,
                "ed_shp_sh_op",
                "Opacity",
                shape.shadow_opacity_pct,
                0.0..=100.0,
                50.0,
                "%",
                false,
                enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, rec_undo, |s| s.shadow_opacity_pct = sop);
                feedback.pause_playback = true;
            }
        }
    });

    // Right-edge CapCut `VEFlickable` vertical scrollbar (`6px` `#828282` pill, `2px` right inset, interactive drag).
    if max_scroll > 0.5 && scroll_rect.height() > 28.0 {
        let track_h = (scroll_rect.height() - 6.0).max(20.0);
        let ratio = (scroll_rect.height() / total_h.max(1.0)).clamp(0.14, 0.95);
        let thumb_h = (track_h * ratio).max(28.0).min(track_h).round();
        let travel = (track_h - thumb_h).max(1.0);
        let thumb_y = (scroll_rect.min.y + 3.0 + (*scroll_y / max_scroll) * travel).round();
        let thumb_r = Rect::from_min_size(
            Pos2::new((scroll_rect.max.x - 8.0).round(), thumb_y),
            Vec2::new(6.0, thumb_h),
        );
        let sb_resp = ui.interact(
            thumb_r.expand2(Vec2::new(2.0, 0.0)),
            egui::Id::NULL.with("ed_shp_vscroll"),
            Sense::drag(),
        );
        if sb_resp.hovered() || sb_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sb_resp.dragged() {
            let dy = sb_resp.drag_delta().y;
            if dy.abs() > 0.01 {
                *scroll_y = (*scroll_y + (dy / travel) * max_scroll).clamp(0.0, max_scroll);
            }
        }
        let sb_col = if sb_resp.hovered() || sb_resp.dragged() {
            Color32::from_rgb(0x9C, 0x9C, 0xA0)
        } else {
            Color32::from_rgb(0x82, 0x82, 0x82)
        };
        ui.painter()
            .rect_filled(thumb_r, CornerRadius::same(3), sb_col);
    }

    // --- Active Floating Popups (rendered at Foreground order outside clip rect) ---
    match s_ui.active_popup {
        Some(ShapeInspectorPopup::FillColor) if fill_color_anchor.is_positive() => {
            if show_fill_color_ex_popup(
                ui,
                fill_color_anchor,
                &shape,
                &mut s_ui.fill_grad_stop,
                state,
                cleartype_text,
                editor_icons,
                feedback,
            ) {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::StrokeColor) if stroke_color_anchor.is_positive() => {
            let cur = [
                shape.stroke_color_rgb[0],
                shape.stroke_color_rgb[1],
                shape.stroke_color_rgb[2],
                255,
            ];
            let (picked, close, _) = show_capcut_color_picker_popup(
                ui,
                stroke_color_anchor,
                102,
                cur,
                cleartype_text,
                editor_icons,
            );
            if let Some(rgba) = picked {
                mutate_selected_shapes(state, false, |s| {
                    s.stroke_color_rgb = [rgba[0], rgba[1], rgba[2]];
                });
                feedback.pause_playback = true;
            }
            if close {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::ShadowColor) if shadow_color_anchor.is_positive() => {
            let cur = [
                shape.shadow_color_rgb[0],
                shape.shadow_color_rgb[1],
                shape.shadow_color_rgb[2],
                255,
            ];
            let (picked, close, _) = show_capcut_color_picker_popup(
                ui,
                shadow_color_anchor,
                103,
                cur,
                cleartype_text,
                editor_icons,
            );
            if let Some(rgba) = picked {
                mutate_selected_shapes(state, false, |s| {
                    s.shadow_color_rgb = [rgba[0], rgba[1], rgba[2]];
                });
                feedback.pause_playback = true;
            }
            if close {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::StrokeStyle) if stroke_style_anchor.is_positive() => {
            let (picked, close) = show_stroke_style_dropdown_popup(
                ui,
                stroke_style_anchor,
                shape.stroke_style,
                cleartype_text,
            );
            if let Some(style) = picked {
                mutate_selected_shapes(state, true, |s| s.stroke_style = style);
                feedback.pause_playback = true;
            }
            if close {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::CapStart) if cap_start_anchor.is_positive() => {
            let (picked, close) = show_cap_dropdown_popup(
                ui,
                "ed_shp_cap_start_pop",
                cap_start_anchor,
                shape.stroke_start_cap,
                true,
                cleartype_text,
            );
            if let Some(cap) = picked {
                mutate_selected_shapes(state, true, |s| s.stroke_start_cap = cap);
                feedback.pause_playback = true;
            }
            if close {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::CapEnd) if cap_end_anchor.is_positive() => {
            let (picked, close) = show_cap_dropdown_popup(
                ui,
                "ed_shp_cap_end_pop",
                cap_end_anchor,
                shape.stroke_end_cap,
                false,
                cleartype_text,
            );
            if let Some(cap) = picked {
                mutate_selected_shapes(state, true, |s| s.stroke_end_cap = cap);
                feedback.pause_playback = true;
            }
            if close {
                s_ui.active_popup = None;
            }
        }
        Some(ShapeInspectorPopup::RectCornerGrid) if rect_corner_anchor.is_positive() => {
            if show_rect_corner_grid_popup(
                ui,
                rect_corner_anchor,
                &shape,
                state,
                cleartype_text,
                feedback,
            ) {
                s_ui.active_popup = None;
            }
        }
        _ => {}
    }

    ui.ctx().data_mut(|d| d.insert_temp(ui_state_id, s_ui));
}

/// Paints a crisp CapCut `VEComboBox` / `VEColorComboBox` down/up chevron (`8×4.5px`).
fn paint_combo_chevron(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let st = Stroke::new(1.45, color);
    if up {
        painter.line_segment(
            [Pos2::new(center.x - 3.6, center.y + 1.8), Pos2::new(center.x, center.y - 2.0)],
            st,
        );
        painter.line_segment(
            [Pos2::new(center.x, center.y - 2.0), Pos2::new(center.x + 3.6, center.y + 1.8)],
            st,
        );
    } else {
        painter.line_segment(
            [Pos2::new(center.x - 3.6, center.y - 1.8), Pos2::new(center.x, center.y + 2.0)],
            st,
        );
        painter.line_segment(
            [Pos2::new(center.x, center.y + 2.0), Pos2::new(center.x + 3.6, center.y - 1.8)],
            st,
        );
    }
}

/// Paints a crisp white `✓` checkmark inside a checkbox or `VEComboBox` selected menu row.
fn paint_white_checkmark(painter: &egui::Painter, center: Pos2, scale: f32, color: Color32) {
    let st = Stroke::new(1.5, color);
    painter.line_segment(
        [
            Pos2::new(center.x - 3.0 * scale, center.y + 0.2 * scale),
            Pos2::new(center.x - 0.7 * scale, center.y + 2.5 * scale),
        ],
        st,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 0.7 * scale, center.y + 2.5 * scale),
            Pos2::new(center.x + 3.3 * scale, center.y - 2.3 * scale),
        ],
        st,
    );
}

/// Paints a visual CapCut `< ◇ >` keyframe cluster (`32×22`) matching `VEKeyFrame` in
/// `ShapeEditSettingSubView.qml`.
fn paint_shape_keyframe_glyphs(ui: &egui::Ui, rect: Rect, enabled: bool) {
    let cy = rect.center().y.round();
    let cx = rect.center().x.round();
    let arrow_col = Color32::from_rgb(0x5A, 0x5A, 0x60);
    let arrow_st = Stroke::new(1.2, arrow_col);
    ui.painter()
        .line_segment([Pos2::new(cx - 9.0, cy - 3.5), Pos2::new(cx - 12.2, cy)], arrow_st);
    ui.painter()
        .line_segment([Pos2::new(cx - 12.2, cy), Pos2::new(cx - 9.0, cy + 3.5)], arrow_st);
    ui.painter()
        .line_segment([Pos2::new(cx + 9.0, cy - 3.5), Pos2::new(cx + 12.2, cy)], arrow_st);
    ui.painter()
        .line_segment([Pos2::new(cx + 12.2, cy), Pos2::new(cx + 9.0, cy + 3.5)], arrow_st);

    let d = 4.8;
    let pts = vec![
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    let d_col = if enabled {
        Color32::from_rgb(0x9A, 0x9A, 0xA2)
    } else {
        Color32::from_rgb(0x52, 0x52, 0x58)
    };
    ui.painter()
        .add(egui::Shape::closed_line(pts, Stroke::new(1.5, d_col)));
}

/// Paints exact CapCut `lock.svg` / `unlock.svg` (`8×14`) inside the `16×22` `#2D2D32` button
/// between `W` and `H` (verified pixel-for-pixel from CapCut `10.2.0.4372` Screenshot 1).
fn paint_aspect_lock_glyph(painter: &egui::Painter, center: Pos2, locked: bool, color: Color32) {
    let st = Stroke::new(1.4, color);
    // Top inverted-U arch (`y: -6 .. -1.5`, width `6px`).
    let top_pts = vec![
        Pos2::new(center.x - 3.0, center.y - 1.5),
        Pos2::new(center.x - 3.0, center.y - 4.0),
        Pos2::new(center.x - 1.6, center.y - 5.6),
        Pos2::new(center.x + 1.6, center.y - 5.6),
        Pos2::new(center.x + 3.0, center.y - 4.0),
        Pos2::new(center.x + 3.0, center.y - 1.5),
    ];
    // Bottom U arch (`y: +1.5 .. +6`, width `6px`).
    let bot_pts = vec![
        Pos2::new(center.x - 3.0, center.y + 1.5),
        Pos2::new(center.x - 3.0, center.y + 4.0),
        Pos2::new(center.x - 1.6, center.y + 5.6),
        Pos2::new(center.x + 1.6, center.y + 5.6),
        Pos2::new(center.x + 3.0, center.y + 4.0),
        Pos2::new(center.x + 3.0, center.y + 1.5),
    ];
    painter.add(egui::Shape::line(top_pts, st));
    painter.add(egui::Shape::line(bot_pts, st));
    if locked {
        // Connected vertical stem through center when aspect ratio is locked (`lock.svg`).
        painter.line_segment(
            [Pos2::new(center.x, center.y - 3.0), Pos2::new(center.x, center.y + 3.0)],
            Stroke::new(1.5, color),
        );
    }
}

/// Renders the exact CapCut `10.2.0.4372` `Transform` group (`ShapeEditSettingSubView.qml:86-912`):
/// Header (`Transform ▴`, `↺`, `< ◇ >`), `Size` (`W` `86×22`, `16×22` lock, `H` `86×22`, `< ◇ >`),
/// `Scale` (or `Scale width`/`Scale height`), `Uniform scale` (`36×16` cyan switch),
/// `Position` (`X` `86×22` + `12px` + `Y` `86×22`), `Rotate` (`86×22` + `32px` + `22×22` dial),
/// Alignment bar (`294×22` `#3B3B3B`), and `Opacity` (`0..=100%`).
#[allow(clippy::too_many_arguments)]
fn render_shape_transform_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    shape: &ClipShapeSpec,
    summary: TransformInspectorSummary,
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
    // --- Header: `Transform ▴/▾` + `↺` + interactive `< ◇ >` ---
    let hdr_cy = (*y + ROW_H * 0.5).round();
    let tf_w = cleartype_text.measure_width(ui, "Transform", 12.0, CtWeight::SemiBold, WHITE0, panel_bg);
    let fold_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(tf_w + 20.0, ROW_H));
    let fold_resp = ui.interact(fold_r, egui::Id::NULL.with("ed_shp_tf_fold"), Sense::click());
    if fold_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, hdr_cy),
        "Transform",
        12.0,
        CtWeight::SemiBold,
        WHITE0,
        panel_bg,
    );
    paint_small_caret(
        ui.painter(),
        Pos2::new((left_x + tf_w + 8.0).round(), hdr_cy),
        state.transform_expanded,
        Color32::from_rgb(0x9C, 0x9C, 0xA2),
    );
    if fold_resp.clicked() {
        state.transform_expanded = !state.transform_expanded;
    }

    let kf_hdr = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_all",
        kf_hdr,
        summary.kf_all,
        TransformKeyframeGroup::All,
        state,
        feedback,
    );
    let rst_r = Rect::from_min_size(
        Pos2::new((kf_hdr.min.x - 10.0 - 16.0).round(), (hdr_cy - 8.0).round()),
        Vec2::splat(16.0),
    );
    let rst_resp = ui
        .interact(rst_r.expand(2.0), egui::Id::NULL.with("ed_shp_tf_rst"), Sense::click())
        .on_hover_text("Reset");
    let rst_tint = if rst_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xCE)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), rst_r, uv, rst_tint);
    if rst_resp.clicked() {
        let _ = state.reset_transform_all();
        let def = ClipShapeSpec::default_for(shape.kind);
        mutate_selected_shapes(state, true, |s| {
            if !(s.is_custom_shape() && !s.is_awaiting_custom_draw()) {
                s.width_px = def.width_px;
                s.height_px = def.height_px;
                s.line_dx = def.line_dx;
                s.line_dy = def.line_dy;
            }
            s.lock_aspect = def.lock_aspect;
            s.opacity_pct = 100.0;
        });
        feedback.pause_playback = true;
    }

    if !state.transform_expanded {
        *y += GROUP_HDR_COLLAPSED_ADVANCE;
        return;
    }
    *y += GROUP_HDR_EXPANDED_ADVANCE;

    // Common column X (`valueLeftMargin = 68`).
    let val_x = (left_x + VALUE_LEFT_MARGIN).round();

    // --- 1. `Size` (`W` `86×22`, `8px` gap, `16×22` lock, `8px` gap, `H` `86×22`, `< ◇ >`) ---
    render_shape_size_row(ui, state, shape, left_x, right_x, val_x, y, panel_bg, cleartype_text);

    // --- 2. `Scale` (or `Scale width` + `Scale height`) ---
    let is_uniform_checked = summary.uniform_state == UniformScaleCheckState::Checked;
    let first_scale_label = if is_uniform_checked { "Scale" } else { "Scale width" };
    let first_kf_group = if is_uniform_checked {
        TransformKeyframeGroup::ScaleUniform
    } else {
        TransformKeyframeGroup::ScaleX
    };
    render_shape_scale_slider_row(
        ui,
        "ed_shp_scale_x",
        left_x,
        right_x,
        y,
        first_scale_label,
        summary.scale_x.value,
        summary.scale_x.is_mix,
        summary.kf_scale_x,
        first_kf_group,
        TransformScaleAxis::ScaleOrWidth,
        panel_bg,
        state,
        cleartype_text,
        feedback,
    );
    if !is_uniform_checked {
        render_shape_scale_slider_row(
            ui,
            "ed_shp_scale_y",
            left_x,
            right_x,
            y,
            "Scale height",
            summary.scale_y.value,
            summary.scale_y.is_mix,
            summary.kf_scale_y,
            TransformKeyframeGroup::ScaleY,
            TransformScaleAxis::Height,
            panel_bg,
            state,
            cleartype_text,
            feedback,
        );
    }

    // --- 3. `Uniform scale` (`VESwitchButton` `36×16` flush right) ---
    let uni_cy = (*y + ROW_H * 0.5).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, uni_cy),
        "Uniform scale",
        11.0,
        CtWeight::Regular,
        LABEL_COLOR,
        panel_bg,
    );
    let sw_r = Rect::from_min_size(
        Pos2::new((right_x - 36.0).round(), (uni_cy - 8.0).round()),
        Vec2::new(36.0, 16.0),
    );
    if summary.uniform_state == UniformScaleCheckState::PartiallyChecked {
        let dw = cleartype_text.measure_width(ui, "-", 11.0, CtWeight::Regular, LABEL_COLOR, panel_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((sw_r.min.x - 6.0 - dw).round(), uni_cy),
            "-",
            11.0,
            CtWeight::Regular,
            LABEL_COLOR,
            panel_bg,
        );
    }
    let sw_resp = ui.interact(sw_r, egui::Id::NULL.with("ed_shp_uniform"), Sense::click());
    if sw_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sw_on = summary.uniform_state == UniformScaleCheckState::Checked;
    ui.painter().rect_filled(
        sw_r,
        CornerRadius::same(8),
        if sw_on {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0x4A, 0x4A, 0x4E)
        },
    );
    let thumb_cx = if sw_on { sw_r.max.x - 8.0 } else { sw_r.min.x + 8.0 };
    ui.painter()
        .circle_filled(Pos2::new(thumb_cx, sw_r.center().y), 6.0, Color32::WHITE);
    if sw_resp.clicked() && state.set_transform_uniform_scale(!sw_on) {
        feedback.pause_playback = true;
    }
    *y += ROW_ADVANCE;

    // --- 4. `Position` (`X` `86×22` + `12px` + `Y` `86×22` + interactive `< ◇ >`) ---
    let pos_cy = (*y + ROW_H * 0.5).round();
    let pos_lbl_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(56.0, ROW_H));
    let pos_lbl_resp = ui.interact(pos_lbl_r, egui::Id::NULL.with("ed_shp_pos_lbl"), Sense::click());
    if pos_lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, pos_cy),
        "Position",
        11.0,
        CtWeight::Regular,
        LABEL_COLOR,
        panel_bg,
    );
    if pos_lbl_resp.double_clicked() && state.reset_transform_position() {
        feedback.pause_playback = true;
    }
    let kf_pos = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_pos",
        kf_pos,
        summary.kf_position,
        TransformKeyframeGroup::Position,
        state,
        feedback,
    );
    let max_two_w = (kf_pos.min.x - 6.0 - val_x - 12.0).max(116.0);
    let pos_bw = 86.0_f32.min((max_two_w * 0.5).floor());
    let x_box = Rect::from_min_size(Pos2::new(val_x, *y), Vec2::new(pos_bw, ROW_H));
    let y_box = Rect::from_min_size(Pos2::new((x_box.max.x + 12.0).round(), *y), Vec2::new(pos_bw, ROW_H));
    let x_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_shp_pos_x",
        x_box,
        summary.pos_x.value,
        summary.pos_x.is_mix,
        TRANSFORM_POS_MIN..=TRANSFORM_POS_MAX,
        1.0,
        0,
        "",
        "X",
        cleartype_text,
        state,
    );
    if let Some(nv) = x_res.new_value {
        state.apply_transform_position(true, nv.round(), x_res.record_undo);
        feedback.pause_playback = true;
    }
    if x_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }
    let y_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_shp_pos_y",
        y_box,
        summary.pos_y.value,
        summary.pos_y.is_mix,
        TRANSFORM_POS_MIN..=TRANSFORM_POS_MAX,
        1.0,
        0,
        "",
        "Y",
        cleartype_text,
        state,
    );
    if let Some(nv) = y_res.new_value {
        state.apply_transform_position(false, nv.round(), y_res.record_undo);
        feedback.pause_playback = true;
    }
    if y_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }
    *y += ROW_ADVANCE;

    // --- 5. `Rotate` (`86×22` + `32px` + `VERotatingDial` `22×22` + interactive `< ◇ >`) ---
    let rot_cy = (*y + ROW_H * 0.5).round();
    let rot_lbl_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(56.0, ROW_H));
    let rot_lbl_resp = ui.interact(rot_lbl_r, egui::Id::NULL.with("ed_shp_rot_lbl"), Sense::click());
    if rot_lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, rot_cy),
        "Rotate",
        11.0,
        CtWeight::Regular,
        LABEL_COLOR,
        panel_bg,
    );
    if rot_lbl_resp.double_clicked() && state.reset_transform_rotate() {
        feedback.pause_playback = true;
    }
    let kf_rot = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_rot",
        kf_rot,
        summary.kf_rotate,
        TransformKeyframeGroup::Rotate,
        state,
        feedback,
    );
    let rot_w = 86.0_f32.min((kf_rot.min.x - 36.0 - val_x).max(66.0));
    let rot_box = Rect::from_min_size(Pos2::new(val_x, *y), Vec2::new(rot_w, ROW_H));
    let rot_res = paint_numeric_spinbox_split(
        ui,
        "ed_shp_rot",
        rot_box,
        summary.rotate_deg.value,
        summary.rotate_deg.is_mix,
        TRANSFORM_ROTATE_MIN..=TRANSFORM_ROTATE_MAX,
        0.5,
        2,
        "°",
        cleartype_text,
        state,
    );
    if let Some(nv) = rot_res.new_value {
        let rounded = (nv * 100.0).round() / 100.0;
        state.apply_transform_rotate(rounded, rot_res.record_undo);
        feedback.pause_playback = true;
    }
    if rot_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }
    let dial_x = (rot_box.max.x + 32.0)
        .min(kf_rot.min.x - 28.0)
        .max(rot_box.max.x + 8.0)
        .round();
    let dial_r = Rect::from_min_size(Pos2::new(dial_x, *y), Vec2::splat(22.0));
    paint_rotating_dial(ui, dial_r, summary.rotate_deg.value, state, feedback);
    *y += ROW_ADVANCE;

    // --- 6. Alignment Bar (`segAlignItem`, `ShapeEditSettingSubView.qml:655-824`, `294×22` `#3B3B3B`) ---
    let bar_w = 294.0_f32.min(content_w);
    let align_bar = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(bar_w, ROW_H));
    ui.painter()
        .rect_filled(align_bar, CornerRadius::same(4), BTN_LEVEL2_BG);
    let scale_x = bar_w / 294.0;
    let align_icons: [(&egui::TextureHandle, SegmentAlignment); 8] = [
        (&editor_icons.insp_align_left, SegmentAlignment::Left),
        (&editor_icons.insp_align_hcenter, SegmentAlignment::HorizontalCenter),
        (&editor_icons.insp_align_right, SegmentAlignment::Right),
        (&editor_icons.insp_align_top, SegmentAlignment::Top),
        (&editor_icons.insp_align_vcenter, SegmentAlignment::VerticalCenter),
        (&editor_icons.insp_align_bottom, SegmentAlignment::Bottom),
        (&editor_icons.insp_dist_h, SegmentAlignment::DistributeHorizontally),
        (&editor_icons.insp_dist_v, SegmentAlignment::DistributeVertically),
    ];
    // `spaceline`: `2×18` at `leftMargin = 218` (`LVColor.White0A`).
    let sep_x = (align_bar.min.x + 218.0 * scale_x).round();
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(sep_x, align_bar.min.y + 2.0), Vec2::new(1.5, 18.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x4E, 0x4E, 0x52),
    );
    let btn_w = (26.0 * scale_x).max(16.0);
    for (idx, (tex, align)) in align_icons.into_iter().enumerate() {
        let bx = if idx < 6 {
            align_bar.min.x + (6.0 + (idx as f32) * 35.0) * scale_x
        } else {
            align_bar.min.x + (228.0 + ((idx - 6) as f32) * 35.0) * scale_x
        };
        let brect = Rect::from_min_size(Pos2::new(bx.round(), align_bar.min.y), Vec2::new(btn_w, ROW_H));
        let enabled = !align.is_distribution() || summary.can_distribute;
        let bresp = ui
            .interact(
                brect,
                egui::Id::NULL.with(("ed_shp_align", align.code())),
                Sense::click(),
            )
            .on_hover_text(align.tooltip());
        if enabled && bresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(brect.shrink(1.0), CornerRadius::same(3), BTN_LEVEL2_HOVER);
        }
        let ico_r = Rect::from_center_size(brect.center(), Vec2::new((24.0 * scale_x).min(24.0), 20.0));
        let tint = if enabled {
            WHITE0
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 72)
        };
        ui.painter().image(tex.id(), ico_r, uv, tint);
        if enabled && bresp.clicked() && state.apply_segment_alignment(align) {
            feedback.pause_playback = true;
        }
    }
    *y += ROW_ADVANCE;

    // --- 7. `Opacity` (`0..=100%`, exact `ParamSettingSliderView`) ---
    if let Some((next_op, rec_undo)) = render_shape_param_slider_row(
        ui,
        "ed_shp_basic_opacity",
        "Opacity",
        shape.opacity_pct,
        0.0..=100.0,
        100.0,
        "%",
        false,
        true,
        left_x,
        right_x,
        y,
        panel_bg,
        state,
        cleartype_text,
    ) {
        mutate_selected_shapes(state, rec_undo, |s| s.opacity_pct = next_op);
        feedback.pause_playback = true;
    }
}

/// CapCut `ParamSettingSliderView` for Transform `Scale` / `Scale width` / `Scale height`.
#[allow(clippy::too_many_arguments)]
fn render_shape_scale_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    label: &str,
    value: f32,
    is_mix: bool,
    kf_nav: KeyframeNavState,
    kf_group: TransformKeyframeGroup,
    axis: TransformScaleAxis,
    panel_bg: Color32,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
    feedback: &mut VideoInspectorFeedback,
) {
    let lbl_w = cleartype_text.measure_width(ui, label, 11.0, CtWeight::Regular, LABEL_COLOR, panel_bg);
    let lbl_r = Rect::from_min_size(Pos2::new(left_x, *y - 1.0), Vec2::new(lbl_w + 6.0, SLIDER_LABEL_H));
    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((id, "lbl")), Sense::click());
    if lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 5.0).round()),
        label,
        11.0,
        CtWeight::Regular,
        LABEL_COLOR,
        panel_bg,
    );
    if lbl_resp.double_clicked() && state.reset_transform_scale(axis) {
        feedback.pause_playback = true;
    }

    let row_y = (*y + SLIDER_LABEL_H).round();
    let kf_r = Rect::from_min_size(Pos2::new(right_x - KF_W, row_y), Vec2::new(KF_W, ROW_H));
    paint_interactive_keyframe_cluster(
        ui,
        &format!("{id}_kf"),
        kf_r,
        kf_nav,
        kf_group,
        state,
        feedback,
    );

    let box_r = Rect::from_min_size(
        Pos2::new((kf_r.min.x - SPINBOX_KF_RIGHT_MARGIN - SPINBOX_SLIDER_W).round(), row_y),
        Vec2::new(SPINBOX_SLIDER_W, ROW_H),
    );
    let spin_res = paint_numeric_spinbox_split(
        ui,
        id,
        box_r,
        value,
        is_mix,
        TRANSFORM_SCALE_EDIT_MIN..=TRANSFORM_SCALE_EDIT_MAX,
        1.0,
        0,
        "%",
        cleartype_text,
        state,
    );
    if spin_res.overflowed_max {
        feedback.toast = Some(TRANSFORM_MAX_SCALE_TOAST);
    }
    if let Some(nv) = spin_res.new_value {
        state.apply_transform_scale(axis, nv.round(), spin_res.record_undo);
        feedback.pause_playback = true;
    }
    if spin_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }

    let sl_r = Rect::from_min_size(
        Pos2::new(left_x, row_y),
        Vec2::new((box_r.min.x - SPINBOX_SLIDER_LEFT_MARGIN - left_x).max(40.0), ROW_H),
    );
    let sresp = ui.interact(sl_r, egui::Id::NULL.with((id, "sl")), Sense::click_and_drag());
    if sresp.hovered() || sresp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if sresp.drag_started() {
        begin_drag_undo_snapshot(ui, state);
    }
    if (sresp.clicked() || sresp.dragged())
        && let Some(p) = sresp.interact_pointer_pos()
    {
        let t = ((p.x - (sl_r.min.x + 4.0)) / (sl_r.width() - 8.0).max(1.0)).clamp(0.0, 1.0);
        let nv = slider_t_to_scale_pct(t);
        if is_mix || (nv - value).abs() > 0.01 {
            state.apply_transform_scale(axis, nv, sresp.clicked() && !sresp.dragged());
            feedback.pause_playback = true;
        }
    }
    if sresp.drag_stopped() {
        commit_drag_undo_snapshot(ui, state);
    }

    let cy = sl_r.center().y.round();
    let track = Rect::from_min_size(Pos2::new(sl_r.min.x, cy - 1.0), Vec2::new(sl_r.width(), 2.0));
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x40, 0x40, 0x40));
    let frac = scale_pct_to_slider_t(if is_mix { 100.0 } else { value });
    let knob_x = (sl_r.min.x + 4.0 + frac * (sl_r.width() - 8.0)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y)),
        CornerRadius::same(1),
        WHITE0,
    );
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(8.0, 13.0)),
        CornerRadius::same(4),
        Color32::WHITE,
    );

    *y += SLIDER_ADVANCE;
}

struct GroupHeaderOutcome {
    toggled_check: bool,
    toggled_fold: bool,
    clicked_reset: bool,
}

/// CapCut `PanelSettingsGroup` header (`12×12` cyan checkbox with crisp WHITE checkmark, `8px` gap,
/// `12px` SemiBold title + solid fold caret, `16×16` Reset `↺` + `10px` + `32×22` `< ◇ >`).
#[allow(clippy::too_many_arguments)]
fn render_shape_group_header(
    ui: &mut egui::Ui,
    salt: &'static str,
    title: &str,
    checked: bool,
    expanded: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> GroupHeaderOutcome {
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let cy = (*y + ROW_H * 0.5).round();

    let chk_r = Rect::from_min_size(Pos2::new(left_x, (cy - 6.0).round()), Vec2::splat(12.0));
    let chk_resp = ui.interact(chk_r.expand(3.0), egui::Id::NULL.with((salt, "chk")), Sense::click());
    if chk_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if checked {
        ui.painter().rect_filled(chk_r, CornerRadius::same(3), cyan);
        paint_white_checkmark(ui.painter(), chk_r.center(), 0.92, WHITE0);
    } else {
        ui.painter().rect(
            chk_r,
            CornerRadius::same(3),
            Color32::from_rgb(0x26, 0x26, 0x26),
            Stroke::new(1.1, Color32::from_rgb(0x64, 0x64, 0x6A)),
            StrokeKind::Inside,
        );
    }

    let title_x = chk_r.max.x + 8.0;
    let title_w = cleartype_text.measure_width(ui, title, 12.0, CtWeight::SemiBold, WHITE0, panel_bg);
    let fold_r = Rect::from_min_size(
        Pos2::new(title_x - 2.0, *y),
        Vec2::new((title_w + 22.0).max(52.0), ROW_H),
    );
    let fold_resp = ui.interact(fold_r, egui::Id::NULL.with((salt, "fold")), Sense::click());
    if fold_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(title_x, cy),
        title,
        12.0,
        CtWeight::SemiBold,
        WHITE0,
        panel_bg,
    );
    paint_small_caret(
        ui.painter(),
        Pos2::new((title_x + title_w + 8.0).round(), cy),
        expanded,
        Color32::from_rgb(0x9C, 0x9C, 0xA2),
    );

    let kf_r = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_shape_keyframe_glyphs(ui, kf_r, checked);

    let rst_r = Rect::from_min_size(
        Pos2::new((kf_r.min.x - 10.0 - 16.0).round(), (cy - 8.0).round()),
        Vec2::splat(16.0),
    );
    let rst_resp = ui
        .interact(rst_r.expand(2.0), egui::Id::NULL.with((salt, "rst")), Sense::click())
        .on_hover_text("Reset");
    if rst_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().image(
        editor_icons.insp_reset.id(),
        rst_r,
        uv,
        if rst_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xC8, 0xC8, 0xCE)
        },
    );

    *y += if expanded {
        GROUP_HDR_EXPANDED_ADVANCE
    } else {
        GROUP_HDR_COLLAPSED_ADVANCE
    };
    GroupHeaderOutcome {
        toggled_check: chk_resp.clicked(),
        toggled_fold: fold_resp.clicked(),
        clicked_reset: rst_resp.clicked(),
    }
}

/// CapCut `ShapeEditSettingSubView.qml:120-260` `Size` row (`W [ 320 ↕] [🔓] H [ 0 ↕] < ◇ >`).
#[allow(clippy::too_many_arguments)]
fn render_shape_size_row(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    shape: &ClipShapeSpec,
    left_x: f32,
    right_x: f32,
    val_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let cy = (*y + ROW_H * 0.5).round();
    let lbl_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(56.0, ROW_H));
    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with("ed_shp_sz_lbl"), Sense::click());
    if lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Size",
        11.0,
        CtWeight::Regular,
        LABEL_COLOR,
        panel_bg,
    );
    if lbl_resp.double_clicked() && !(shape.is_custom_shape() && !shape.is_awaiting_custom_draw()) {
        let def = ClipShapeSpec::default_for(shape.kind);
        mutate_selected_shapes(state, true, |s| {
            s.width_px = def.width_px;
            s.height_px = def.height_px;
            s.line_dx = def.line_dx;
            s.line_dy = def.line_dy;
        });
    }

    let kf_r = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_shape_keyframe_glyphs(ui, kf_r, true);

    let lock_w = 16.0;
    let gap = 8.0;
    let avail = (kf_r.min.x - 6.0 - val_x - lock_w - gap * 2.0).max(112.0);
    let bw = 86.0_f32.min((avail * 0.5).floor());

    let w_r = Rect::from_min_size(Pos2::new(val_x, *y), Vec2::new(bw, ROW_H));
    let lock_r = Rect::from_min_size(Pos2::new((w_r.max.x + gap).round(), *y), Vec2::new(lock_w, ROW_H));
    let h_r = Rect::from_min_size(Pos2::new((lock_r.max.x + gap).round(), *y), Vec2::new(bw, ROW_H));

    let dim_min = if shape.is_line_shape() || shape.is_custom_open_path() {
        0.0
    } else {
        1.0
    };
    let w_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_shp_sz_w",
        w_r,
        shape.width_px,
        false,
        dim_min..=9999.0,
        1.0,
        0,
        "",
        "W",
        cleartype_text,
        state,
    );
    if let Some(nv) = w_res.new_value {
        let ratio = if shape.width_px > 1.0 {
            shape.height_px / shape.width_px
        } else {
            1.0
        };
        mutate_selected_shapes(state, w_res.record_undo, |s| {
            s.width_px = nv.round().clamp(dim_min, 9999.0);
            if s.lock_aspect && !s.is_line_shape() && !s.is_custom_open_path() {
                s.height_px = (s.width_px * ratio).round().clamp(1.0, 9999.0);
            }
            s.sync_line_vector_from_size();
        });
    }
    if w_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }

    let h_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_shp_sz_h",
        h_r,
        shape.height_px,
        false,
        dim_min..=9999.0,
        1.0,
        0,
        "",
        "H",
        cleartype_text,
        state,
    );
    if let Some(nv) = h_res.new_value {
        let ratio = if shape.height_px > 1.0 {
            shape.width_px / shape.height_px
        } else {
            1.0
        };
        mutate_selected_shapes(state, h_res.record_undo, |s| {
            s.height_px = nv.round().clamp(dim_min, 9999.0);
            if s.lock_aspect && !s.is_line_shape() && !s.is_custom_open_path() {
                s.width_px = (s.height_px * ratio).round().clamp(1.0, 9999.0);
            }
            s.sync_line_vector_from_size();
        });
    }
    if h_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }

    // Aspect lock button (`ShapeEditSettingSubView.qml:179`: `16×22`, `#2D2D32`, `radius: 4`).
    let lock_resp = ui
        .interact(lock_r, egui::Id::NULL.with("ed_shp_sz_lock"), Sense::click())
        .on_hover_text(if shape.lock_aspect {
            "Unlock aspect ratio"
        } else {
            "Lock aspect ratio"
        });
    if lock_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let lock_bg = if lock_resp.hovered() {
        Color32::from_rgb(0x3B, 0x3B, 0x42)
    } else {
        Color32::from_rgb(0x2D, 0x2D, 0x32)
    };
    ui.painter().rect_filled(lock_r, CornerRadius::same(4), lock_bg);
    let lcol = if shape.lock_aspect {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::from_rgb(0xD8, 0xD8, 0xDC)
    };
    paint_aspect_lock_glyph(ui.painter(), lock_r.center(), shape.lock_aspect, lcol);
    if lock_resp.clicked() {
        let next = !shape.lock_aspect;
        mutate_selected_shapes(state, true, |s| s.lock_aspect = next);
    }
    *y += ROW_ADVANCE;
}

/// CapCut `ParamSettingSliderView` (`isWrap = true`):
/// `14px` label row + `22px` slider/spinbox/keyframe row + `16px` `rowSpacing` = `52px`.
/// Track `2px` (`#404040` / `#FAFAFA`), `8×13` white rounded thumb, `18px` gap to `72×22` spinbox,
/// `4px` gap to `32×22` `< ◇ >`. Supports `Normal` and `DualWay` (`1×8px` `#FAFAFA` center tick).
#[allow(clippy::too_many_arguments)]
fn render_shape_param_slider_row(
    ui: &mut egui::Ui,
    id: &'static str,
    label: &str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    unit: &str,
    dual_way: bool,
    enabled: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<(f32, bool)> {
    let mut out: Option<(f32, bool)> = None;
    let text_col = if enabled { LABEL_COLOR } else { LABEL_DISABLED };
    let lbl_w = cleartype_text.measure_width(ui, label, 11.0, CtWeight::Regular, text_col, panel_bg);
    let lbl_r = Rect::from_min_size(Pos2::new(left_x, *y - 1.0), Vec2::new(lbl_w + 6.0, SLIDER_LABEL_H));
    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with((id, "lbl")), Sense::click());
    if enabled && lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 5.0).round()),
        label,
        11.0,
        CtWeight::Regular,
        text_col,
        panel_bg,
    );
    if enabled && lbl_resp.double_clicked() && (value - default_val).abs() > 1e-3 {
        out = Some((default_val, true));
    }

    let row_y = (*y + SLIDER_LABEL_H).round();
    let kf_r = Rect::from_min_size(Pos2::new(right_x - KF_W, row_y), Vec2::new(KF_W, ROW_H));
    paint_shape_keyframe_glyphs(ui, kf_r, enabled);

    let box_r = Rect::from_min_size(
        Pos2::new((kf_r.min.x - SPINBOX_KF_RIGHT_MARGIN - SPINBOX_SLIDER_W).round(), row_y),
        Vec2::new(SPINBOX_SLIDER_W, ROW_H),
    );
    let min_v = *range.start();
    let max_v = *range.end();
    if enabled {
        let spin_res = paint_numeric_spinbox_split(
            ui,
            id,
            box_r,
            value,
            false,
            range.clone(),
            1.0,
            0,
            unit,
            cleartype_text,
            state,
        );
        if let Some(nv) = spin_res.new_value {
            out = Some((nv.round().clamp(min_v, max_v), spin_res.record_undo));
        }
        if spin_res.commit_drag_undo {
            commit_drag_undo_snapshot(ui, state);
        }
    } else {
        let val_r = Rect::from_min_max(box_r.min, Pos2::new(box_r.max.x - 18.0, box_r.max.y));
        let stp_r = Rect::from_min_max(Pos2::new(box_r.max.x - 16.0, box_r.min.y), box_r.max);
        let bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
        ui.painter().rect_filled(val_r, CornerRadius::same(4), bg);
        ui.painter()
            .rect_filled(stp_r, CornerRadius::same(4), Color32::from_rgb(0x2D, 0x2D, 0x30));
        let txt = format!("{}{unit}", value.round() as i32);
        cleartype_text.paint_center_w(
            ui,
            val_r.center(),
            &txt,
            10.5,
            CtWeight::Regular,
            LABEL_DISABLED,
            bg,
        );
        let scx = stp_r.center().x;
        let scy = stp_r.center().y;
        let dst = Stroke::new(1.3, LABEL_DISABLED);
        ui.painter().line_segment([Pos2::new(scx - 2.5, scy - 2.2), Pos2::new(scx, scy - 4.6)], dst);
        ui.painter().line_segment([Pos2::new(scx, scy - 4.6), Pos2::new(scx + 2.5, scy - 2.2)], dst);
        ui.painter().line_segment([Pos2::new(scx - 2.5, scy + 2.2), Pos2::new(scx, scy + 4.6)], dst);
        ui.painter().line_segment([Pos2::new(scx, scy + 4.6), Pos2::new(scx + 2.5, scy + 2.2)], dst);
    }

    let sl_r = Rect::from_min_size(
        Pos2::new(left_x, row_y),
        Vec2::new((box_r.min.x - SPINBOX_SLIDER_LEFT_MARGIN - left_x).max(40.0), ROW_H),
    );
    let span = (max_v - min_v).max(1e-4);
    if enabled {
        let sresp = ui.interact(
            sl_r,
            egui::Id::NULL.with((id, "sl")),
            Sense::click_and_drag(),
        );
        if sresp.hovered() || sresp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sresp.drag_started() {
            begin_drag_undo_snapshot(ui, state);
        }
        if (sresp.clicked() || sresp.dragged())
            && let Some(pos) = sresp.interact_pointer_pos()
        {
            let t = ((pos.x - (sl_r.min.x + 4.0)) / (sl_r.width() - 8.0).max(1.0)).clamp(0.0, 1.0);
            let nv = (min_v + t * span).round().clamp(min_v, max_v);
            if (nv - value).abs() > 1e-3 {
                out = Some((nv, sresp.clicked() && !sresp.dragged()));
            }
        }
        if sresp.drag_stopped() {
            commit_drag_undo_snapshot(ui, state);
        }
    }

    let cur = out.map_or(value, |(v, _)| v);
    let frac = ((cur - min_v) / span).clamp(0.0, 1.0);
    let cy = sl_r.center().y.round();
    let track = Rect::from_min_size(Pos2::new(sl_r.min.x, cy - 1.0), Vec2::new(sl_r.width(), 2.0));
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x40, 0x40, 0x40));
    let knob_x = (sl_r.min.x + 4.0 + frac * (sl_r.width() - 8.0)).round();
    let active_col = if enabled {
        WHITE0
    } else {
        Color32::from_rgb(0x66, 0x66, 0x6C)
    };
    if dual_way {
        let zero_frac = ((0.0 - min_v) / span).clamp(0.0, 1.0);
        let zero_x = (sl_r.min.x + 4.0 + zero_frac * (sl_r.width() - 8.0)).round();
        let (x0, x1) = if knob_x >= zero_x {
            (zero_x, knob_x)
        } else {
            (knob_x, zero_x)
        };
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(x0, track.min.y), Pos2::new(x1, track.max.y)),
            CornerRadius::same(1),
            active_col,
        );
        // Exact CapCut `VEDualWaySlider` center zero tick (`1px × 8px`, `#FAFAFA`).
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(zero_x, cy), Vec2::new(1.0, 8.0)),
            CornerRadius::ZERO,
            active_col,
        );
    } else {
        ui.painter().rect_filled(
            Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y)),
            CornerRadius::same(1),
            active_col,
        );
    }
    let knob_col = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x84, 0x84, 0x8A)
    };
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(8.0, 13.0)),
        CornerRadius::same(4),
        knob_col,
    );

    *y += SLIDER_ADVANCE;
    out
}

/// CapCut `VEColorComboBox` / `ColorComboBoxEx` (`84×22` `#3B3B3B` pill at `left_x + 68`,
/// inner `64×18` swatch at `+2,+2` with `2px` radius, right crisp white chevron + `< ◇ >`).
#[allow(clippy::too_many_arguments)]
fn render_shape_color_combo_row(
    ui: &mut egui::Ui,
    salt: &'static str,
    label: &str,
    rgb_start: [u8; 3],
    grad_end: Option<[u8; 3]>,
    popup_open: bool,
    enabled: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Rect, bool) {
    let cy = (*y + ROW_H * 0.5).round();
    let fg = if enabled { LABEL_COLOR } else { LABEL_DISABLED };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        label,
        11.0,
        CtWeight::Regular,
        fg,
        panel_bg,
    );

    let kf_r = Rect::from_min_size(Pos2::new(right_x - KF_W, *y), Vec2::new(KF_W, ROW_H));
    paint_shape_keyframe_glyphs(ui, kf_r, enabled);

    let cb_x = (left_x + VALUE_LEFT_MARGIN).round();
    let cb_r = Rect::from_min_size(Pos2::new(cb_x, *y), Vec2::new(84.0, ROW_H));
    let resp = ui.interact(cb_r, egui::Id::NULL.with(salt), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let frame_bg = if !enabled {
        Color32::from_rgb(0x2D, 0x2D, 0x30)
    } else if resp.hovered() || popup_open {
        BTN_LEVEL2_HOVER
    } else {
        BTN_LEVEL2_BG
    };
    ui.painter().rect_filled(cb_r, CornerRadius::same(4), frame_bg);

    // Exact `VEColorComboBox_cf1a5f0.qml:109`: `width: 64, height: 18, radius: 2, leftMargin: 2, topMargin: 2`.
    let swatch_r = Rect::from_min_size(
        Pos2::new(cb_r.min.x + 2.0, cb_r.min.y + 2.0),
        Vec2::new(64.0, 18.0),
    );
    let alpha_u8 = if enabled { 255 } else { 90 };
    if let Some(rgb_end) = grad_end {
        let steps = 16usize;
        let step_w = swatch_r.width() / (steps as f32);
        for i in 0..steps {
            let t = (i as f32) / ((steps - 1) as f32);
            let r = (f32::from(rgb_start[0])
                + (f32::from(rgb_end[0]) - f32::from(rgb_start[0])) * t)
                .round() as u8;
            let g = (f32::from(rgb_start[1])
                + (f32::from(rgb_end[1]) - f32::from(rgb_start[1])) * t)
                .round() as u8;
            let b = (f32::from(rgb_start[2])
                + (f32::from(rgb_end[2]) - f32::from(rgb_start[2])) * t)
                .round() as u8;
            let sr = Rect::from_min_max(
                Pos2::new(swatch_r.min.x + (i as f32) * step_w, swatch_r.min.y),
                Pos2::new(
                    (swatch_r.min.x + ((i + 1) as f32) * step_w + 0.5).min(swatch_r.max.x),
                    swatch_r.max.y,
                ),
            );
            let cr = if i == 0 {
                CornerRadius { nw: 2, sw: 2, ne: 0, se: 0 }
            } else if i + 1 == steps {
                CornerRadius { nw: 0, sw: 0, ne: 2, se: 2 }
            } else {
                CornerRadius::ZERO
            };
            ui.painter()
                .rect_filled(sr, cr, Color32::from_rgba_unmultiplied(r, g, b, alpha_u8));
        }
    } else {
        ui.painter().rect_filled(
            swatch_r,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(rgb_start[0], rgb_start[1], rgb_start[2], alpha_u8),
        );
    }

    let arrow_col = if !enabled {
        LABEL_DISABLED
    } else if resp.hovered() || popup_open {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xE8, 0xE8, 0xEC)
    };
    paint_combo_chevron(
        ui.painter(),
        Pos2::new((cb_r.max.x - 9.0).round(), cy),
        popup_open,
        arrow_col,
    );

    *y += ROW_ADVANCE;
    (cb_r, resp.clicked())
}

/// Paints a crisp vector preview icon for `Solid` / `Dashed` / `Dotted` stroke style (`lineSolid.svg`).
fn paint_stroke_style_preview(painter: &egui::Painter, rect: Rect, style: ShapeStrokeStyle, col: Color32) {
    let cy = rect.center().y.round();
    let x0 = rect.min.x;
    let x1 = rect.max.x;
    match style {
        ShapeStrokeStyle::Solid => {
            painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(1.5, col));
        }
        ShapeStrokeStyle::Dashed => {
            let mut x = x0;
            while x < x1 - 1.0 {
                let seg_end = (x + 5.5).min(x1);
                painter.line_segment([Pos2::new(x, cy), Pos2::new(seg_end, cy)], Stroke::new(1.5, col));
                x += 9.5;
            }
        }
        ShapeStrokeStyle::Dotted => {
            let mut x = x0 + 1.5;
            while x <= x1 - 1.0 {
                painter.circle_filled(Pos2::new(x, cy), 1.3, col);
                x += 5.0;
            }
        }
    }
}

/// Paints a crisp vector endpoint cap preview icon (`leftNone`/`leftTriangle`/`leftCircle` & right).
fn paint_cap_preview(
    painter: &egui::Painter,
    rect: Rect,
    cap: ShapeEndpointCap,
    is_start: bool,
    col: Color32,
) {
    let cy = rect.center().y.round();
    let x0 = rect.min.x + 1.0;
    let x1 = rect.max.x - 1.0;
    let st = Stroke::new(1.4, col);
    match cap {
        ShapeEndpointCap::None => {
            painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], st);
        }
        ShapeEndpointCap::Arrow => {
            if is_start {
                painter.line_segment([Pos2::new(x0 + 5.0, cy), Pos2::new(x1, cy)], st);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x0, cy),
                        Pos2::new(x0 + 5.5, cy - 3.2),
                        Pos2::new(x0 + 5.5, cy + 3.2),
                    ],
                    col,
                    Stroke::NONE,
                ));
            } else {
                painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1 - 5.0, cy)], st);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(x1, cy),
                        Pos2::new(x1 - 5.5, cy - 3.2),
                        Pos2::new(x1 - 5.5, cy + 3.2),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        ShapeEndpointCap::Round => {
            if is_start {
                painter.line_segment([Pos2::new(x0 + 3.0, cy), Pos2::new(x1, cy)], st);
                painter.circle_filled(Pos2::new(x0 + 2.8, cy), 2.8, col);
            } else {
                painter.line_segment([Pos2::new(x0, cy), Pos2::new(x1 - 3.0, cy)], st);
                painter.circle_filled(Pos2::new(x1 - 2.8, cy), 2.8, col);
            }
        }
    }
}

/// CapCut `ShapeEditSettingSubView.qml:1126-1157` + `VEComboBox.qml` `Style` row:
/// Closed combo displays text ONLY (`Solid` / `Dashed` / `Dotted`) + right chevron `⌄`
/// spanning `left_x + 68 .. right_x - 4`, `#3B3B3B` fill (icons appear in the opened popup!).
#[allow(clippy::too_many_arguments)]
fn render_stroke_style_combo_row(
    ui: &mut egui::Ui,
    style: ShapeStrokeStyle,
    popup_open: bool,
    enabled: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Rect, bool) {
    let cy = (*y + ROW_H * 0.5).round();
    let fg = if enabled { LABEL_COLOR } else { LABEL_DISABLED };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Style",
        11.0,
        CtWeight::Regular,
        fg,
        panel_bg,
    );

    let cb_x = (left_x + VALUE_LEFT_MARGIN).round();
    let cb_r = Rect::from_min_max(Pos2::new(cb_x, *y), Pos2::new((right_x - 4.0).max(cb_x + 60.0), *y + ROW_H));
    let resp = ui.interact(cb_r, egui::Id::NULL.with("ed_shp_style_cb"), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if !enabled {
        Color32::from_rgb(0x2D, 0x2D, 0x30)
    } else if resp.hovered() || popup_open {
        BTN_LEVEL2_HOVER
    } else {
        BTN_LEVEL2_BG
    };
    ui.painter().rect_filled(cb_r, CornerRadius::same(4), bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(cb_r.min.x + 8.0, cy),
        style.label(),
        11.0,
        CtWeight::Regular,
        if enabled { WHITE0 } else { LABEL_DISABLED },
        bg,
    );
    paint_combo_chevron(
        ui.painter(),
        Pos2::new((cb_r.max.x - 10.0).round(), cy),
        popup_open,
        if enabled { WHITE0 } else { LABEL_DISABLED },
    );

    *y += ROW_ADVANCE;
    (cb_r, resp.clicked())
}

/// CapCut `ShapeEditSettingSubView.qml:1160-1219` + `VEComboBox.qml` `Cap` row:
/// Two `110×22` `#3B3B3B` combo boxes (`Start  None ⌄` and `End  Arrow ⌄`) with `18px` gap
/// (`showConstantFrontTextInDisplayBox: true`: muted `#7D7D82` front label + `8px` + `#FAFAFA` value).
#[allow(clippy::too_many_arguments)]
fn render_shape_cap_combos_row(
    ui: &mut egui::Ui,
    start_cap: ShapeEndpointCap,
    end_cap: ShapeEndpointCap,
    start_open: bool,
    end_open: bool,
    enabled: bool,
    left_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Rect, bool, Rect, bool) {
    let cy = (*y + ROW_H * 0.5).round();
    let fg = if enabled { LABEL_COLOR } else { LABEL_DISABLED };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Cap",
        11.0,
        CtWeight::Regular,
        fg,
        panel_bg,
    );

    let left = (left_x + VALUE_LEFT_MARGIN).round();
    let avail = (content_w - VALUE_LEFT_MARGIN - 4.0).max(132.0);
    let (bw, gap) = if content_w > 310.0 && avail >= 238.0 {
        (110.0, 18.0)
    } else if avail >= 226.0 {
        (110.0, (avail - 220.0).clamp(6.0, 18.0))
    } else {
        (((avail - 8.0) * 0.5).floor().max(64.0), 8.0)
    };
    let s_r = Rect::from_min_size(Pos2::new(left, *y), Vec2::new(bw, ROW_H));
    let e_r = Rect::from_min_size(Pos2::new((s_r.max.x + gap).round(), *y), Vec2::new(bw, ROW_H));

    let paint_one = |ui: &mut egui::Ui,
                     rect: Rect,
                     salt: &'static str,
                     prefix: &str,
                     cap: ShapeEndpointCap,
                     open: bool,
                     ct: &mut ClearTypeTextCache|
     -> bool {
        let resp = ui.interact(rect, egui::Id::NULL.with(salt), Sense::click());
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if !enabled {
            Color32::from_rgb(0x2D, 0x2D, 0x30)
        } else if resp.hovered() || open {
            BTN_LEVEL2_HOVER
        } else {
            BTN_LEVEL2_BG
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        let pref_col = if enabled { PLACEHOLDER_COLOR } else { LABEL_DISABLED };
        let pw = ct.measure_width(ui, prefix, 11.0, CtWeight::Regular, pref_col, bg);
        ct.paint_left_center_w(
            ui,
            Pos2::new((rect.min.x + 8.0).round(), cy),
            prefix,
            11.0,
            CtWeight::Regular,
            pref_col,
            bg,
        );
        ct.paint_left_center_w(
            ui,
            Pos2::new((rect.min.x + 8.0 + pw + 8.0).round(), cy),
            cap.label(),
            11.0,
            CtWeight::Regular,
            if enabled { WHITE0 } else { LABEL_DISABLED },
            bg,
        );
        paint_combo_chevron(
            ui.painter(),
            Pos2::new((rect.max.x - 10.0).round(), cy),
            open,
            if enabled { WHITE0 } else { LABEL_DISABLED },
        );
        resp.clicked()
    };

    let s_click = paint_one(
        ui,
        s_r,
        "ed_shp_cap_start_cb",
        "Start",
        start_cap,
        start_open,
        cleartype_text,
    );
    let e_click = paint_one(
        ui,
        e_r,
        "ed_shp_cap_end_cb",
        "End",
        end_cap,
        end_open,
        cleartype_text,
    );

    *y += ROW_ADVANCE;
    (s_r, s_click, e_r, e_click)
}

/// Paints a small corner arc icon (`⌜`, `⌝`, `⌞`, `⌟`) inside `Corner radius` spinboxes.
fn paint_corner_arc_glyph(painter: &egui::Painter, rect: Rect, corner_idx: usize, col: Color32) {
    let st = Stroke::new(1.3, col);
    let x0 = rect.min.x + 2.0;
    let x1 = rect.max.x - 2.0;
    let y0 = rect.min.y + 2.0;
    let y1 = rect.max.y - 2.0;
    let r = 3.2;
    let pts = match corner_idx {
        0 => vec![
            Pos2::new(x0, y1),
            Pos2::new(x0, y0 + r),
            Pos2::new(x0 + r * 0.35, y0 + r * 0.35),
            Pos2::new(x0 + r, y0),
            Pos2::new(x1, y0),
        ],
        1 => vec![
            Pos2::new(x0, y0),
            Pos2::new(x1 - r, y0),
            Pos2::new(x1 - r * 0.35, y0 + r * 0.35),
            Pos2::new(x1, y0 + r),
            Pos2::new(x1, y1),
        ],
        2 => vec![
            Pos2::new(x1, y0),
            Pos2::new(x1, y1 - r),
            Pos2::new(x1 - r * 0.35, y1 - r * 0.35),
            Pos2::new(x1 - r, y1),
            Pos2::new(x0, y1),
        ],
        _ => vec![
            Pos2::new(x0, y0),
            Pos2::new(x0, y1 - r),
            Pos2::new(x0 + r * 0.35, y1 - r * 0.35),
            Pos2::new(x0 + r, y1),
            Pos2::new(x1, y1),
        ],
    };
    painter.add(egui::Shape::line(pts, st));
}

/// CapCut `ShapeEditSettingSubView.qml:1428-1575` `Corner radius` row (`[⌜ 0 ↕]` + `[▢ ⌄]`).
#[allow(clippy::too_many_arguments)]
fn render_shape_corner_radius_row(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    shape: &ClipShapeSpec,
    popup_open: bool,
    left_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    feedback: &mut VideoInspectorFeedback,
) -> (Rect, bool) {
    let enabled = shape.radius_enabled;
    let cy = (*y + ROW_H * 0.5).round();
    let fg = if enabled { LABEL_COLOR } else { LABEL_DISABLED };
    let lbl_w = cleartype_text.measure_width(ui, "Corner radius", 11.0, CtWeight::Regular, fg, panel_bg);
    let lbl_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(lbl_w + 4.0, ROW_H));
    let lbl_resp = ui.interact(lbl_r, egui::Id::NULL.with("ed_shp_rad_lbl"), Sense::click());
    if enabled && lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Corner radius",
        11.0,
        CtWeight::Regular,
        fg,
        panel_bg,
    );
    if enabled && lbl_resp.double_clicked() {
        mutate_selected_shapes(state, true, |s| {
            s.corner_radius = 0.0;
            s.per_corner_enabled = false;
            s.corner_radii = [0.0; 4];
        });
        feedback.pause_playback = true;
    }

    let spin_x = (left_x + VALUE_LEFT_MARGIN).max(left_x + lbl_w + 8.0).round();
    let spin_r = Rect::from_min_size(Pos2::new(spin_x, *y), Vec2::new(88.0, ROW_H));
    let is_mixed_corners = shape.per_corner_enabled
        && shape.corner_radii.iter().any(|&v| (v - shape.corner_radii[0]).abs() > 0.5);
    if enabled {
        let sres = paint_numeric_spinbox_split_prefix(
            ui,
            "ed_shp_rad_all",
            spin_r,
            shape.corner_radius,
            is_mixed_corners,
            0.0..=100.0,
            1.0,
            0,
            "",
            "  ",
            cleartype_text,
            state,
        );
        if let Some(nv) = sres.new_value {
            let v = nv.round().clamp(0.0, 100.0);
            mutate_selected_shapes(state, sres.record_undo, |s| {
                s.corner_radius = v;
                s.per_corner_enabled = false;
                s.corner_radii = [v; 4];
            });
            feedback.pause_playback = true;
        }
        if sres.commit_drag_undo {
            commit_drag_undo_snapshot(ui, state);
        }
    } else {
        let val_r = Rect::from_min_max(spin_r.min, Pos2::new(spin_r.max.x - 18.0, spin_r.max.y));
        let stp_r = Rect::from_min_max(Pos2::new(spin_r.max.x - 16.0, spin_r.min.y), spin_r.max);
        let bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
        ui.painter().rect_filled(val_r, CornerRadius::same(4), bg);
        ui.painter()
            .rect_filled(stp_r, CornerRadius::same(4), Color32::from_rgb(0x2D, 0x2D, 0x30));
        let txt = format!("{}", shape.corner_radius.round() as i32);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new((val_r.min.x + 18.0 + val_r.max.x) * 0.5, cy),
            &txt,
            10.5,
            CtWeight::Regular,
            LABEL_DISABLED,
            bg,
        );
        let scx = stp_r.center().x;
        let scy = stp_r.center().y;
        let dst = Stroke::new(1.3, LABEL_DISABLED);
        ui.painter().line_segment([Pos2::new(scx - 2.5, scy - 2.2), Pos2::new(scx, scy - 4.6)], dst);
        ui.painter().line_segment([Pos2::new(scx, scy - 4.6), Pos2::new(scx + 2.5, scy - 2.2)], dst);
        ui.painter().line_segment([Pos2::new(scx - 2.5, scy + 2.2), Pos2::new(scx, scy + 4.6)], dst);
        ui.painter().line_segment([Pos2::new(scx, scy + 4.6), Pos2::new(scx + 2.5, scy + 2.2)], dst);
    }
    paint_corner_arc_glyph(
        ui.painter(),
        Rect::from_min_size(Pos2::new(spin_r.min.x + 5.0, spin_r.min.y + 4.0), Vec2::splat(13.0)),
        0,
        if enabled {
            Color32::from_rgb(0xB4, 0xB4, 0xBC)
        } else {
            LABEL_DISABLED
        },
    );

    // Individual-corners button (`outermostRect`, `42×22`, `leftMargin: 12`, `#3B3B3B`).
    let can_per_corner = enabled && shape.supports_per_corner_radius();
    let btn_r = Rect::from_min_size(Pos2::new((spin_r.max.x + 12.0).round(), *y), Vec2::new(42.0, ROW_H));
    let mut btn_resp = ui.interact(btn_r, egui::Id::NULL.with("ed_shp_rect_cr_btn"), Sense::click());
    if !shape.supports_per_corner_radius() {
        btn_resp = btn_resp.on_hover_text(
            "You can only set the individual corner radius for rectangles without corner radius keyframes",
        );
    } else if can_per_corner && btn_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if popup_open {
        Color32::from_rgb(0x22, 0x22, 0x26)
    } else if can_per_corner && btn_resp.hovered() {
        BTN_LEVEL2_HOVER
    } else if can_per_corner {
        BTN_LEVEL2_BG
    } else {
        Color32::from_rgb(0x2D, 0x2D, 0x30)
    };
    ui.painter().rect(
        btn_r,
        CornerRadius::same(4),
        btn_bg,
        Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4C)),
        StrokeKind::Inside,
    );
    let ico_col = if can_per_corner {
        if shape.per_corner_enabled {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            WHITE0
        }
    } else {
        Color32::from_rgb(0x5E, 0x5E, 0x66)
    };
    ui.painter().rect_stroke(
        Rect::from_center_size(Pos2::new(btn_r.min.x + 13.0, cy), Vec2::splat(11.0)),
        CornerRadius::same(3),
        Stroke::new(1.3, ico_col),
        StrokeKind::Inside,
    );
    paint_combo_chevron(
        ui.painter(),
        Pos2::new((btn_r.max.x - 9.0).round(), cy),
        popup_open,
        ico_col,
    );

    *y += ROW_ADVANCE;
    (btn_r, btn_resp.clicked())
}

/// Floating CapCut `ColorComboBoxEx` popup (`Solid | Gradient` header + Gradient stops & Angle +
/// CapCut's full `show_capcut_color_picker_popup`). Returns `true` when the popup should close.
#[allow(clippy::too_many_arguments)]
fn show_fill_color_ex_popup(
    ui: &mut egui::Ui,
    trigger: Rect,
    shape: &ClipShapeSpec,
    active_stop: &mut usize,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
    feedback: &mut VideoInspectorFeedback,
) -> bool {
    let screen = ui.ctx().content_rect();
    let pop_w = 240.0_f32;
    let is_grad = shape.fill_mode == ShapeFillMode::Gradient;
    let header_h = if is_grad { 96.0 } else { 36.0 };
    let total_h = header_h + 385.0 + 4.0;

    let pop_x = (trigger.center().x - pop_w * 0.5)
        .clamp(screen.min.x + 6.0, (screen.max.x - pop_w - 6.0).max(screen.min.x + 6.0));
    let pop_y = if trigger.max.y + 4.0 + total_h <= screen.max.y - 6.0 {
        trigger.max.y + 4.0
    } else {
        (screen.max.y - total_h - 6.0).max(screen.min.y + 6.0)
    };
    let header_rect = Rect::from_min_size(Pos2::new(pop_x.round(), pop_y.round()), Vec2::new(pop_w, header_h));

    egui::Area::new(egui::Id::NULL.with("ed_shp_fill_ex_hdr"))
        .order(egui::Order::Foreground)
        .fixed_pos(header_rect.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(header_rect.size(), Sense::click_and_drag());
            let bg = Color32::from_rgb(0x26, 0x26, 0x26);
            ui.painter().rect(
                rect,
                CornerRadius::same(6),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40)),
                StrokeKind::Inside,
            );

            let tab_r = Rect::from_min_size(
                Pos2::new(rect.min.x + 12.0, rect.min.y + 6.0),
                Vec2::new(pop_w - 24.0, 24.0),
            );
            ui.painter()
                .rect_filled(tab_r, CornerRadius::same(5), Color32::from_rgb(0x1C, 0x1C, 0x1C));
            let half_w = tab_r.width() * 0.5;
            for (i, mode) in ShapeFillMode::ALL.iter().enumerate() {
                let mr = Rect::from_min_size(
                    Pos2::new((tab_r.min.x + (i as f32) * half_w).round(), tab_r.min.y),
                    Vec2::new(half_w.round(), 24.0),
                );
                let resp = ui.interact(mr, egui::Id::NULL.with(("ed_shp_fill_ex_tab", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = shape.fill_mode == *mode;
                let pill_bg = if active {
                    BTN_LEVEL2_BG
                } else {
                    Color32::from_rgb(0x1C, 0x1C, 0x1C)
                };
                if active {
                    ui.painter().rect_filled(mr.shrink(1.5), CornerRadius::same(4), pill_bg);
                }
                cleartype_text.paint_center_w(
                    ui,
                    mr.center(),
                    mode.label(),
                    10.5,
                    if active { CtWeight::Medium } else { CtWeight::Regular },
                    if active { Color32::WHITE } else { rgb(EditorPalette::TEXT_SECONDARY) },
                    pill_bg,
                );
                if resp.clicked() {
                    mutate_selected_shapes(state, true, |s| s.fill_mode = *mode);
                    feedback.pause_playback = true;
                }
            }

            if is_grad {
                let bar_r = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0, rect.min.y + 40.0),
                    Vec2::new(pop_w - 32.0, 14.0),
                );
                let c0 = shape.fill_color_rgb;
                let c1 = shape.fill_gradient_end_rgb;
                let steps = 24usize;
                let sw = bar_r.width() / (steps as f32);
                for i in 0..steps {
                    let t = (i as f32) / ((steps - 1) as f32);
                    let r = (f32::from(c0[0]) + (f32::from(c1[0]) - f32::from(c0[0])) * t).round() as u8;
                    let g = (f32::from(c0[1]) + (f32::from(c1[1]) - f32::from(c0[1])) * t).round() as u8;
                    let b = (f32::from(c0[2]) + (f32::from(c1[2]) - f32::from(c0[2])) * t).round() as u8;
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(bar_r.min.x + (i as f32) * sw, bar_r.min.y),
                            Pos2::new(
                                (bar_r.min.x + ((i + 1) as f32) * sw + 0.5).min(bar_r.max.x),
                                bar_r.max.y,
                            ),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(r, g, b),
                    );
                }
                ui.painter().rect_stroke(
                    bar_r,
                    CornerRadius::same(3),
                    Stroke::new(1.0, Color32::from_rgb(0x48, 0x48, 0x50)),
                    StrokeKind::Inside,
                );
                for (stop_idx, (sx, scol)) in [
                    (bar_r.min.x, Color32::from_rgb(c0[0], c0[1], c0[2])),
                    (bar_r.max.x, Color32::from_rgb(c1[0], c1[1], c1[2])),
                ]
                .into_iter()
                .enumerate()
                {
                    let sr = Rect::from_center_size(Pos2::new(sx, bar_r.center().y), Vec2::splat(16.0));
                    let sresp =
                        ui.interact(sr, egui::Id::NULL.with(("ed_shp_grad_stop", stop_idx)), Sense::click());
                    if sresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let sel = *active_stop == stop_idx;
                    ui.painter().circle(
                        sr.center(),
                        6.5,
                        scol,
                        Stroke::new(
                            if sel { 2.0 } else { 1.3 },
                            if sel { rgb(EditorPalette::BRAND_CYAN) } else { Color32::WHITE },
                        ),
                    );
                    if sresp.clicked() {
                        *active_stop = stop_idx;
                    }
                }

                let ang_y = rect.min.y + 72.0;
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rect.min.x + 12.0, ang_y),
                    "Angle",
                    10.5,
                    CtWeight::Regular,
                    LABEL_COLOR,
                    bg,
                );
                let val_txt = format!("{}°", shape.fill_gradient_angle_deg.round() as i32);
                let vw = cleartype_text.measure_width(ui, &val_txt, 10.0, CtWeight::Medium, WHITE0, bg);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rect.max.x - 12.0 - vw).round(), ang_y),
                    &val_txt,
                    10.0,
                    CtWeight::Medium,
                    WHITE0,
                    bg,
                );
                let sl_r = Rect::from_min_max(
                    Pos2::new(rect.min.x + 56.0, ang_y - 8.0),
                    Pos2::new(rect.max.x - 46.0, ang_y + 8.0),
                );
                let aresp = ui.interact(sl_r, egui::Id::NULL.with("ed_shp_grad_ang_sl"), Sense::click_and_drag());
                if aresp.hovered() || aresp.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if aresp.drag_started() {
                    begin_drag_undo_snapshot(ui, state);
                }
                if (aresp.clicked() || aresp.dragged())
                    && let Some(p) = aresp.interact_pointer_pos()
                {
                    let t = ((p.x - sl_r.min.x) / sl_r.width().max(1.0)).clamp(0.0, 1.0);
                    let ang = (-180.0 + t * 360.0).round().clamp(-180.0, 180.0);
                    mutate_selected_shapes(state, aresp.clicked() && !aresp.dragged(), |s| {
                        s.fill_gradient_angle_deg = ang;
                    });
                    feedback.pause_playback = true;
                }
                if aresp.drag_stopped() {
                    commit_drag_undo_snapshot(ui, state);
                }
                let tr = Rect::from_center_size(sl_r.center(), Vec2::new(sl_r.width(), 2.0));
                ui.painter()
                    .rect_filled(tr, CornerRadius::same(1), Color32::from_rgb(0x40, 0x40, 0x40));
                let frac = ((shape.fill_gradient_angle_deg + 180.0) / 360.0).clamp(0.0, 1.0);
                let kx = (tr.min.x + tr.width() * frac).round();
                ui.painter().rect_filled(
                    Rect::from_center_size(Pos2::new(kx, tr.center().y), Vec2::new(7.0, 12.0)),
                    CornerRadius::same(3),
                    Color32::WHITE,
                );
            }
        });

    let edit_rgb = if is_grad && *active_stop == 1 {
        shape.fill_gradient_end_rgb
    } else {
        shape.fill_color_rgb
    };
    let slot = if is_grad && *active_stop == 1 { 104 } else { 101 };
    let (picked, close, _) = show_capcut_color_picker_popup(
        ui,
        header_rect,
        slot,
        [edit_rgb[0], edit_rgb[1], edit_rgb[2], 255],
        cleartype_text,
        editor_icons,
    );
    if let Some(rgba) = picked {
        let rgb_out = [rgba[0], rgba[1], rgba[2]];
        mutate_selected_shapes(state, false, |s| {
            if is_grad && *active_stop == 1 {
                s.fill_gradient_end_rgb = rgb_out;
            } else {
                s.fill_color_rgb = rgb_out;
            }
        });
        feedback.pause_playback = true;
    }
    close
}

/// Floating CapCut `VEComboBox` popup for `Stroke > Style` (`✓` + label + right line icon).
fn show_stroke_style_dropdown_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    current: ShapeStrokeStyle,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Option<ShapeStrokeStyle>, bool) {
    let items = [
        ShapeStrokeStyle::Solid,
        ShapeStrokeStyle::Dashed,
        ShapeStrokeStyle::Dotted,
    ];
    let pop_w = anchor.width().max(156.0);
    let row_h = 28.0;
    let pop_h = (items.len() as f32) * row_h + 12.0;
    let screen = ui.ctx().content_rect();
    let pop_y = if anchor.max.y + 4.0 + pop_h <= screen.max.y - 6.0 {
        anchor.max.y + 4.0
    } else {
        (anchor.min.y - 4.0 - pop_h).max(screen.min.y + 6.0)
    };
    let pop_r = Rect::from_min_size(Pos2::new(anchor.min.x.round(), pop_y.round()), Vec2::new(pop_w, pop_h));

    let mut picked = None;
    let mut close = false;
    egui::Area::new(egui::Id::NULL.with("ed_shp_style_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_r.size(), Sense::click());
            let bg = Color32::from_rgb(0x28, 0x28, 0x2A);
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)),
                StrokeKind::Inside,
            );
            for (i, st) in items.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (i as f32) * row_h),
                    Vec2::new(rect.width() - 12.0, row_h - 4.0),
                );
                let resp = ui.interact(rr, egui::Id::NULL.with(("ed_shp_style_opt", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = *st == current;
                let row_bg = if resp.hovered() {
                    Color32::from_rgb(0x3A, 0x3A, 0x3F)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(rr, CornerRadius::same(4), row_bg);
                }
                if active {
                    paint_white_checkmark(
                        ui.painter(),
                        Pos2::new(rr.min.x + 11.0, rr.center().y),
                        1.05,
                        WHITE0,
                    );
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rr.min.x + 26.0, rr.center().y.round()),
                    st.label(),
                    11.0,
                    CtWeight::Regular,
                    WHITE0,
                    row_bg,
                );
                let lr = Rect::from_min_max(
                    Pos2::new(rr.max.x - 42.0, rr.min.y + 4.0),
                    Pos2::new(rr.max.x - 8.0, rr.max.y - 4.0),
                );
                paint_stroke_style_preview(ui.painter(), lr, *st, WHITE0);
                if resp.clicked() {
                    picked = Some(*st);
                    close = true;
                }
            }
        });

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        && !pop_r.contains(pos)
        && !anchor.contains(pos)
    {
        close = true;
    }
    (picked, close)
}

/// Floating CapCut `VEComboBox` popup for `Stroke > Cap` (`✓` + `None`/`Arrow`/`Round` + right cap icon).
fn show_cap_dropdown_popup(
    ui: &mut egui::Ui,
    salt: &'static str,
    anchor: Rect,
    current: ShapeEndpointCap,
    is_start: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Option<ShapeEndpointCap>, bool) {
    let items = [
        ShapeEndpointCap::None,
        ShapeEndpointCap::Arrow,
        ShapeEndpointCap::Round,
    ];
    let pop_w = anchor.width().max(122.0);
    let row_h = 28.0;
    let pop_h = (items.len() as f32) * row_h + 12.0;
    let screen = ui.ctx().content_rect();
    let pop_y = if anchor.max.y + 4.0 + pop_h <= screen.max.y - 6.0 {
        anchor.max.y + 4.0
    } else {
        (anchor.min.y - 4.0 - pop_h).max(screen.min.y + 6.0)
    };
    let pop_r = Rect::from_min_size(Pos2::new(anchor.min.x.round(), pop_y.round()), Vec2::new(pop_w, pop_h));

    let mut picked = None;
    let mut close = false;
    egui::Area::new(egui::Id::NULL.with(salt))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_r.size(), Sense::click());
            let bg = Color32::from_rgb(0x28, 0x28, 0x2A);
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)),
                StrokeKind::Inside,
            );
            for (i, cap) in items.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (i as f32) * row_h),
                    Vec2::new(rect.width() - 12.0, row_h - 4.0),
                );
                let resp = ui.interact(rr, egui::Id::NULL.with((salt, i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = *cap == current;
                let row_bg = if resp.hovered() {
                    Color32::from_rgb(0x3A, 0x3A, 0x3F)
                } else {
                    bg
                };
                if resp.hovered() {
                    ui.painter().rect_filled(rr, CornerRadius::same(4), row_bg);
                }
                if active {
                    paint_white_checkmark(
                        ui.painter(),
                        Pos2::new(rr.min.x + 10.0, rr.center().y),
                        1.05,
                        WHITE0,
                    );
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rr.min.x + 24.0, rr.center().y.round()),
                    cap.label(),
                    11.0,
                    CtWeight::Regular,
                    WHITE0,
                    row_bg,
                );
                let ir = Rect::from_min_max(
                    Pos2::new(rr.max.x - 28.0, rr.min.y + 4.0),
                    Pos2::new(rr.max.x - 6.0, rr.max.y - 4.0),
                );
                paint_cap_preview(ui.painter(), ir, *cap, is_start, WHITE0);
                if resp.clicked() {
                    picked = Some(*cap);
                    close = true;
                }
            }
        });

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        && !pop_r.contains(pos)
        && !anchor.contains(pos)
    {
        close = true;
    }
    (picked, close)
}

/// CapCut `ShapeEditSettingSubView.qml:1577-1668` `rectCirclePopup` (`198×68` `#303030`, border
/// `#434344`, 2×2 grid of `88×22` individual Rectangle corner spinboxes `TL`, `TR`, `BL`, `BR`).
fn show_rect_corner_grid_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    shape: &ClipShapeSpec,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
    feedback: &mut VideoInspectorFeedback,
) -> bool {
    let pop_w = 198.0;
    let pop_h = 68.0;
    let screen = ui.ctx().content_rect();
    let pop_x = (anchor.max.x - pop_w)
        .clamp(screen.min.x + 6.0, (screen.max.x - pop_w - 6.0).max(screen.min.x + 6.0));
    let pop_y = if anchor.max.y + 6.0 + pop_h <= screen.max.y - 6.0 {
        anchor.max.y + 6.0
    } else {
        (anchor.min.y - 6.0 - pop_h).max(screen.min.y + 6.0)
    };
    let pop_r = Rect::from_min_size(Pos2::new(pop_x.round(), pop_y.round()), Vec2::new(pop_w, pop_h));

    let cur_radii = if shape.per_corner_enabled {
        shape.corner_radii
    } else {
        [shape.corner_radius; 4]
    };

    egui::Area::new(egui::Id::NULL.with("ed_shp_rect_cr_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_r.size(), Sense::click());
            ui.painter().rect(
                rect,
                CornerRadius::same(4),
                Color32::from_rgb(0x30, 0x30, 0x30),
                Stroke::new(1.0, Color32::from_rgb(0x43, 0x43, 0x44)),
                StrokeKind::Inside,
            );
            let cells: [(usize, usize, usize, &'static str); 4] = [
                (0, 0, 0, "ed_shp_cr_tl"),
                (1, 0, 1, "ed_shp_cr_tr"),
                (0, 1, 3, "ed_shp_cr_bl"),
                (1, 1, 2, "ed_shp_cr_br"),
            ];
            for (col, row, cidx, salt) in cells {
                let cr = Rect::from_min_size(
                    Pos2::new(
                        rect.min.x + 8.0 + (col as f32) * 94.0,
                        rect.min.y + 8.0 + (row as f32) * 30.0,
                    ),
                    Vec2::new(88.0, ROW_H),
                );
                let sres = paint_numeric_spinbox_split_prefix(
                    ui,
                    salt,
                    cr,
                    cur_radii[cidx],
                    false,
                    0.0..=100.0,
                    1.0,
                    0,
                    "",
                    "  ",
                    cleartype_text,
                    state,
                );
                paint_corner_arc_glyph(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(cr.min.x + 5.0, cr.min.y + 4.0), Vec2::splat(13.0)),
                    cidx,
                    Color32::from_rgb(0xB4, 0xB4, 0xBC),
                );
                if let Some(nv) = sres.new_value {
                    let v = nv.round().clamp(0.0, 100.0);
                    mutate_selected_shapes(state, sres.record_undo, |s| {
                        if !s.per_corner_enabled {
                            s.corner_radii = [s.corner_radius; 4];
                            s.per_corner_enabled = true;
                        }
                        s.corner_radii[cidx] = v;
                    });
                    feedback.pause_playback = true;
                }
                if sres.commit_drag_undo {
                    commit_drag_undo_snapshot(ui, state);
                }
            }
        });

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return true;
    }
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        && !pop_r.contains(pos)
        && !anchor.contains(pos)
    {
        return true;
    }
    false
}
