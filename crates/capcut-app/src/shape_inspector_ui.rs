//! CapCut `10.2.0.4372` Fundamental Shape Inspector (`FundamentalShapeEditSubView.qml` + `en.po`).
//!
//! Renders all 5 CapCut Shape Inspector sections when Shape clip(s) are selected:
//! 1. **Transform**: `Size` (`W` / `H` + aspect lock), `Scale` / `Uniform scale`, `Position` (`X`/`Y`),
//!    `Rotate` (+ dial), Alignment bar, and `Opacity` (`0..=100%`).
//! 2. **Fill** (hidden for Line/Arrow): `Solid` | `Gradient` (+ `Angle`), color palette swatches, `Opacity`.
//! 3. **Stroke**: `Style` (`Solid` | `Dashed` | `Dotted`), `Cap` (`Start` / `End`: `None` | `Arrow` | `Round`
//!    for Line/Arrow), color swatches, `Weight` (`1..=100`), `Opacity` (`0..=100%`).
//! 4. **Corner radius** (closed polygonal shapes): `Corner radius` (`0..=100`) + per-corner `[TL, TR, BR, BL]`
//!    controls for Rectangle.
//! 5. **Shadow**: `Color` swatches, `Distance` (`0..=100`), `Angle` (`-180..=180°`), `Opacity` (`0..=100%`).

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    ClipShapeSpec, EditorWorkspaceState, ShapeEndpointCap, ShapeFillMode, ShapeStrokeStyle,
    TransformInspectorSummary,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::video_transform_ui::{
    VideoInspectorFeedback, begin_drag_undo_snapshot, commit_drag_undo_snapshot,
    estimate_transform_section_height, render_transform_section_with_top_slot,
};

/// CapCut `VEColorComboBox` (`isBaseShapePanel: true`) 12-swatch preset row.
const SHAPE_COLOR_SWATCHES: [[u8; 3]; 12] = [
    [0xFF, 0xFF, 0xFF], // White
    [0x00, 0x00, 0x00], // Black
    [0xFE, 0x2C, 0x55], // CapCut Pink/Red
    [0xFF, 0x7A, 0x00], // Orange
    [0xFF, 0xD4, 0x00], // Yellow
    [0x32, 0xD7, 0x4B], // Green
    [0x00, 0xC1, 0xCD], // CapCut Cyan
    [0x2F, 0x7C, 0xF6], // Blue
    [0x9B, 0x51, 0xE0], // Purple
    [0xFF, 0x6B, 0xC9], // Magenta
    [0x94, 0x94, 0x94], // CapCut Default Neutral Grey (#949494)
    [0x30, 0x30, 0x34], // Dark Charcoal
];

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

/// Renders the full CapCut `10.2.0.4372` `Shapes` Inspector tab body inside `scroll_rect`.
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

    // Estimate full scrollable content height cleanly for wheel & scrollbar clamping.
    let tf_h = estimate_transform_section_height(state.transform_expanded, summary.uniform_state)
        + 76.0; // Size W/H + Opacity rows
    let fill_h = if !shape.supports_fill() {
        0.0
    } else if shape.fill_enabled {
        if shape.fill_mode == ShapeFillMode::Gradient { 176.0 } else { 112.0 }
    } else {
        36.0
    };
    let stroke_h = if shape.stroke_enabled {
        166.0 + if shape.supports_endpoint_caps() { 36.0 } else { 0.0 }
    } else {
        36.0
    };
    let radius_h = if !shape.supports_corner_radius() {
        0.0
    } else if shape.radius_enabled {
        if shape.supports_per_corner_radius() && shape.per_corner_enabled { 166.0 } else { 78.0 }
    } else {
        36.0
    };
    let shadow_h = if shape.shadow_enabled { 154.0 } else { 36.0 };
    let total_h = tf_h + fill_h + stroke_h + radius_h + shadow_h + 44.0;
    let max_scroll = (total_h - scroll_rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| scroll_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }

    let left_x = (scroll_rect.min.x + 12.0).round();
    let right_x = (scroll_rect.max.x - 14.0).round();
    let content_w = (right_x - left_x).max(140.0);

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        let mut y = (scroll_rect.min.y + 12.0 - *scroll_y).round();

        // 1. Transform section with `Size (W / H + lock)` AT THE TOP (immediately above `Scale`,
        //    matching CapCut `10.2.0.4372` `FundamentalShapeEditSubView.qml` & `frame_005..031`)
        //    followed by `Scale`, `Uniform scale`, `Position`, `Rotate`, Alignment bar, and `Opacity`.
        let shape_for_size = shape.clone();
        let mut size_slot = |ui: &mut egui::Ui,
                             state: &mut EditorWorkspaceState,
                             y: &mut f32,
                             ct: &mut ClearTypeTextCache| {
            render_shape_size_row(ui, state, &shape_for_size, left_x, right_x, y, panel_bg, ct);
        };
        let mut reset_shape_tf = |state: &mut EditorWorkspaceState| {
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
        };
        render_transform_section_with_top_slot(
            ui,
            state,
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
            Some(&mut size_slot),
            Some(&mut reset_shape_tf),
        );
        if state.transform_expanded {
            if let Some(next_op) = render_shape_slider_row(
                ui,
                "ed_shp_basic_opacity",
                "Opacity",
                shape.opacity_pct,
                0.0,
                100.0,
                "%",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.opacity_pct = next_op);
                feedback.pause_playback = true;
            }
        }

        // 2. `Fill` section (`pc_shape_property_fill`, hidden for Line / Arrow / open Custom Bezier).
        if shape.supports_fill() {
            paint_section_divider(ui, left_x, right_x, &mut y);
            let (toggled, reset) = render_shape_group_header(
                ui,
                "ed_shp_fill",
                "Fill",
                shape.fill_enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            if toggled {
                let next = !shape.fill_enabled;
                mutate_selected_shapes(state, true, |s| s.fill_enabled = next);
            }
            if reset {
                let def = ClipShapeSpec::default_for(shape.kind);
                mutate_selected_shapes(state, true, |s| {
                    s.fill_enabled = def.fill_enabled;
                    s.fill_mode = def.fill_mode;
                    s.fill_color_rgb = def.fill_color_rgb;
                    s.fill_gradient_end_rgb = def.fill_gradient_end_rgb;
                    s.fill_gradient_angle_deg = def.fill_gradient_angle_deg;
                    s.fill_opacity_pct = def.fill_opacity_pct;
                });
            }
            if shape.fill_enabled {
                // Solid | Gradient mode pills (`pc_shape_color_panel_pure` / `pc_shape_color_panel_gradient`).
                let seg_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 24.0));
                ui.painter().rect_filled(seg_r, CornerRadius::same(5), Color32::from_rgb(0x1E, 0x1E, 0x22));
                let half_w = seg_r.width() * 0.5;
                for (i, mode) in ShapeFillMode::ALL.iter().enumerate() {
                    let mr = Rect::from_min_size(
                        Pos2::new((seg_r.min.x + (i as f32) * half_w).round(), seg_r.min.y),
                        Vec2::new(half_w.round(), 24.0),
                    );
                    let resp = ui.interact(mr, egui::Id::NULL.with(("ed_shp_fill_mode", i)), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let active = shape.fill_mode == *mode;
                    let bg = if active {
                        Color32::from_rgb(0x38, 0x38, 0x3E)
                    } else {
                        Color32::from_rgb(0x1E, 0x1E, 0x22)
                    };
                    if active {
                        ui.painter().rect_filled(mr.shrink(1.5), CornerRadius::same(4), bg);
                    }
                    cleartype_text.paint_center_w(
                        ui,
                        mr.center(),
                        mode.label(),
                        10.5,
                        if active { CtWeight::Medium } else { CtWeight::Regular },
                        if active { Color32::WHITE } else { rgb(EditorPalette::TEXT_SECONDARY) },
                        bg,
                    );
                    if resp.clicked() {
                        mutate_selected_shapes(state, true, |s| s.fill_mode = *mode);
                    }
                }
                y += 32.0;

                if let Some(col) = render_color_swatch_row(
                    ui,
                    "ed_shp_fill_col",
                    "Color",
                    shape.fill_color_rgb,
                    left_x,
                    right_x,
                    &mut y,
                    panel_bg,
                    cleartype_text,
                ) {
                    mutate_selected_shapes(state, true, |s| s.fill_color_rgb = col);
                }
                if shape.fill_mode == ShapeFillMode::Gradient {
                    if let Some(col2) = render_color_swatch_row(
                        ui,
                        "ed_shp_fill_col2",
                        "End",
                        shape.fill_gradient_end_rgb,
                        left_x,
                        right_x,
                        &mut y,
                        panel_bg,
                        cleartype_text,
                    ) {
                        mutate_selected_shapes(state, true, |s| s.fill_gradient_end_rgb = col2);
                    }
                    if let Some(ang) = render_shape_slider_row(
                        ui,
                        "ed_shp_fill_ang",
                        "Angle",
                        shape.fill_gradient_angle_deg,
                        -180.0,
                        180.0,
                        "°",
                        0,
                        left_x,
                        right_x,
                        &mut y,
                        panel_bg,
                        state,
                        cleartype_text,
                    ) {
                        mutate_selected_shapes(state, false, |s| s.fill_gradient_angle_deg = ang);
                    }
                }
                if let Some(fop) = render_shape_slider_row(
                    ui,
                    "ed_shp_fill_op",
                    "Opacity",
                    shape.fill_opacity_pct,
                    0.0,
                    100.0,
                    "%",
                    0,
                    left_x,
                    right_x,
                    &mut y,
                    panel_bg,
                    state,
                    cleartype_text,
                ) {
                    mutate_selected_shapes(state, false, |s| s.fill_opacity_pct = fop);
                }
            }
        }

        // 3. `Stroke` section (`pc_shape_property_stroke`).
        paint_section_divider(ui, left_x, right_x, &mut y);
        let (st_tog, st_rst) = render_shape_group_header(
            ui,
            "ed_shp_stroke",
            "Stroke",
            shape.stroke_enabled,
            left_x,
            right_x,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        if st_tog {
            let next = !shape.stroke_enabled;
            mutate_selected_shapes(state, true, |s| s.stroke_enabled = next);
        }
        if st_rst {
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
        }
        if shape.stroke_enabled {
            // `Style`: Solid | Dashed | Dotted
            render_shape_enum_row(
                ui,
                "ed_shp_st_style",
                "Style",
                &["Solid", "Dashed", "Dotted"],
                shape.stroke_style.code() as usize,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
                |idx| {
                    let style = ShapeStrokeStyle::from_code(idx as u8);
                    mutate_selected_shapes(state, true, |s| s.stroke_style = style);
                },
            );
            // `Cap` Start / End for Line & Arrow (`pc_shape_property_stroke_endpoints`).
            if shape.supports_endpoint_caps() {
                render_shape_cap_row(ui, state, &shape, left_x, right_x, &mut y, panel_bg, cleartype_text);
            }
            if let Some(scol) = render_color_swatch_row(
                ui,
                "ed_shp_st_col",
                "Color",
                shape.stroke_color_rgb,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, true, |s| s.stroke_color_rgb = scol);
            }
            if let Some(sw) = render_shape_slider_row(
                ui,
                "ed_shp_st_weight",
                "Weight",
                shape.stroke_weight,
                1.0,
                100.0,
                "",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.stroke_weight = sw);
            }
            if let Some(sop) = render_shape_slider_row(
                ui,
                "ed_shp_st_op",
                "Opacity",
                shape.stroke_opacity_pct,
                0.0,
                100.0,
                "%",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.stroke_opacity_pct = sop);
            }
        }

        // 4. `Corner radius` section (`pc_shape_property_rounded`, closed polygonal shapes).
        if shape.supports_corner_radius() {
            paint_section_divider(ui, left_x, right_x, &mut y);
            let (rd_tog, rd_rst) = render_shape_group_header(
                ui,
                "ed_shp_radius",
                "Corner radius",
                shape.radius_enabled,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            if rd_tog {
                let next = !shape.radius_enabled;
                mutate_selected_shapes(state, true, |s| s.radius_enabled = next);
            }
            if rd_rst {
                mutate_selected_shapes(state, true, |s| {
                    s.corner_radius = 0.0;
                    s.per_corner_enabled = false;
                    s.corner_radii = [0.0; 4];
                });
            }
            if shape.radius_enabled {
                if let Some(cr) = render_shape_slider_row(
                    ui,
                    "ed_shp_rad_all",
                    "Radius",
                    shape.corner_radius,
                    0.0,
                    100.0,
                    "",
                    0,
                    left_x,
                    right_x,
                    &mut y,
                    panel_bg,
                    state,
                    cleartype_text,
                ) {
                    mutate_selected_shapes(state, false, |s| {
                        s.corner_radius = cr;
                        if !s.per_corner_enabled {
                            s.corner_radii = [cr; 4];
                        }
                    });
                }
                if shape.supports_per_corner_radius() {
                    let cy = (y + 10.0).round();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(left_x, cy),
                        "Independent corners",
                        10.5,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_SECONDARY),
                        panel_bg,
                    );
                    let sw_r = Rect::from_min_size(
                        Pos2::new((right_x - 30.0).round(), (cy - 7.5).round()),
                        Vec2::new(30.0, 15.0),
                    );
                    let sw_resp = ui.interact(
                        sw_r,
                        egui::Id::NULL.with("ed_shp_per_corner_sw"),
                        Sense::click(),
                    );
                    if sw_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let on = shape.per_corner_enabled;
                    ui.painter().rect_filled(
                        sw_r,
                        CornerRadius::same(8),
                        if on { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0x44, 0x44, 0x4A) },
                    );
                    let kx = if on { sw_r.max.x - 7.5 } else { sw_r.min.x + 7.5 };
                    ui.painter().circle_filled(Pos2::new(kx, sw_r.center().y), 5.5, Color32::WHITE);
                    if sw_resp.clicked() {
                        let next = !on;
                        mutate_selected_shapes(state, true, |s| {
                            s.per_corner_enabled = next;
                            if next && s.corner_radii == [0.0; 4] {
                                s.corner_radii = [s.corner_radius; 4];
                            }
                        });
                    }
                    y += 26.0;

                    if shape.per_corner_enabled {
                        for (cidx, clbl) in ["Top left", "Top right", "Bottom right", "Bottom left"].iter().enumerate() {
                            if let Some(cv) = render_shape_slider_row(
                                ui,
                                match cidx {
                                    0 => "ed_shp_cr_tl",
                                    1 => "ed_shp_cr_tr",
                                    2 => "ed_shp_cr_br",
                                    _ => "ed_shp_cr_bl",
                                },
                                clbl,
                                shape.corner_radii[cidx],
                                0.0,
                                100.0,
                                "",
                                0,
                                left_x,
                                right_x,
                                &mut y,
                                panel_bg,
                                state,
                                cleartype_text,
                            ) {
                                mutate_selected_shapes(state, false, |s| s.corner_radii[cidx] = cv);
                            }
                        }
                    }
                }
            }
        }

        // 5. `Shadow` section (`pc_shape_property_shadow`).
        paint_section_divider(ui, left_x, right_x, &mut y);
        let (sh_tog, sh_rst) = render_shape_group_header(
            ui,
            "ed_shp_shadow",
            "Shadow",
            shape.shadow_enabled,
            left_x,
            right_x,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        if sh_tog {
            let next = !shape.shadow_enabled;
            mutate_selected_shapes(state, true, |s| s.shadow_enabled = next);
        }
        if sh_rst {
            mutate_selected_shapes(state, true, |s| {
                s.shadow_enabled = false;
                s.shadow_color_rgb = [0x00, 0x00, 0x00];
                s.shadow_distance = 10.0;
                s.shadow_angle_deg = 45.0;
                s.shadow_opacity_pct = 50.0;
            });
        }
        if shape.shadow_enabled {
            if let Some(shc) = render_color_swatch_row(
                ui,
                "ed_shp_sh_col",
                "Color",
                shape.shadow_color_rgb,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, true, |s| s.shadow_color_rgb = shc);
            }
            if let Some(dist) = render_shape_slider_row(
                ui,
                "ed_shp_sh_dist",
                "Distance",
                shape.shadow_distance,
                0.0,
                100.0,
                "",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.shadow_distance = dist);
            }
            if let Some(ang) = render_shape_slider_row(
                ui,
                "ed_shp_sh_ang",
                "Angle",
                shape.shadow_angle_deg,
                -180.0,
                180.0,
                "°",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.shadow_angle_deg = ang);
            }
            if let Some(sop) = render_shape_slider_row(
                ui,
                "ed_shp_sh_op",
                "Opacity",
                shape.shadow_opacity_pct,
                0.0,
                100.0,
                "%",
                0,
                left_x,
                right_x,
                &mut y,
                panel_bg,
                state,
                cleartype_text,
            ) {
                mutate_selected_shapes(state, false, |s| s.shadow_opacity_pct = sop);
            }
        }
    });

    // Right-edge slim vertical scrollbar when Shape Inspector overflows vertically.
    if max_scroll > 0.5 && scroll_rect.height() > 28.0 {
        let track_h = (scroll_rect.height() - 8.0).max(20.0);
        let ratio = (scroll_rect.height() / total_h.max(1.0)).clamp(0.12, 0.95);
        let thumb_h = (track_h * ratio).max(24.0).min(track_h).round();
        let travel = (track_h - thumb_h).max(1.0);
        let thumb_y = (scroll_rect.min.y + 4.0 + (*scroll_y / max_scroll) * travel).round();
        let thumb_r = Rect::from_min_size(
            Pos2::new((scroll_rect.max.x - 6.0).round(), thumb_y),
            Vec2::new(4.0, thumb_h),
        );
        ui.painter()
            .rect_filled(thumb_r, CornerRadius::same(2), Color32::from_rgb(0x52, 0x52, 0x59));
    }
}

fn paint_section_divider(ui: &egui::Ui, left_x: f32, right_x: f32, y: &mut f32) {
    *y += 4.0;
    ui.painter().hline(
        left_x..=right_x,
        y.round(),
        Stroke::new(1.0, Color32::from_rgb(0x2F, 0x2F, 0x35)),
    );
    *y += 10.0;
}

#[allow(clippy::too_many_arguments)]
fn render_shape_group_header(
    ui: &mut egui::Ui,
    salt: &'static str,
    title: &str,
    checked: bool,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> (bool, bool) {
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let cy = (*y + 11.0).round();
    let chk_r = Rect::from_min_size(Pos2::new(left_x, (cy - 7.0).round()), Vec2::splat(14.0));
    let hit_r = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new((right_x - left_x - 24.0).max(80.0), 22.0));
    let resp = ui.interact(hit_r, egui::Id::NULL.with((salt, "chk")), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect(
        chk_r,
        CornerRadius::same(3),
        if checked { cyan } else { Color32::from_rgb(0x2F, 0x2F, 0x34) },
        Stroke::new(1.0, if checked { cyan } else { Color32::from_rgb(0x52, 0x52, 0x5A) }),
        StrokeKind::Inside,
    );
    if checked {
        let c = chk_r.center();
        let st = Stroke::new(1.5, Color32::from_rgb(0x0E, 0x16, 0x18));
        ui.painter().line_segment([Pos2::new(c.x - 3.2, c.y), Pos2::new(c.x - 0.8, c.y + 2.6)], st);
        ui.painter().line_segment([Pos2::new(c.x - 0.8, c.y + 2.6), Pos2::new(c.x + 3.4, c.y - 2.6)], st);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(chk_r.max.x + 8.0, cy),
        title,
        11.5,
        CtWeight::SemiBold,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let rst_r = Rect::from_min_size(
        Pos2::new((right_x - 18.0).round(), (cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let rst_resp = ui
        .interact(rst_r, egui::Id::NULL.with((salt, "rst")), Sense::click())
        .on_hover_text("Reset");
    if rst_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().image(
        editor_icons.insp_reset.id(),
        rst_r,
        uv,
        if rst_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xB8, 0xB8, 0xC0) },
    );
    *y += 30.0;
    (resp.clicked(), rst_resp.clicked())
}

#[allow(clippy::too_many_arguments)]
fn render_shape_size_row(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    shape: &ClipShapeSpec,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Size",
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let box_left = (left_x + 70.0).round();
    let lock_w = 20.0;
    let avail = (right_x - box_left - lock_w - 8.0).max(88.0);
    let bw = (avail * 0.5).floor();

    let w_r = Rect::from_min_size(Pos2::new(box_left, *y), Vec2::new(bw, 22.0));
    let lock_r = Rect::from_min_size(Pos2::new(w_r.max.x + 4.0, *y), Vec2::new(lock_w, 22.0));
    let h_r = Rect::from_min_size(Pos2::new(lock_r.max.x + 4.0, *y), Vec2::new(bw, 22.0));

    let paint_dim_drag = |ui: &mut egui::Ui,
                          r: Rect,
                          salt: &'static str,
                          prefix: &str,
                          val: f32,
                          min_v: f32,
                          ct: &mut ClearTypeTextCache|
     -> Option<(f32, bool)> {
        let resp = ui.interact(r, egui::Id::NULL.with(salt), Sense::click_and_drag());
        let bg = if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            Color32::from_rgb(0x32, 0x32, 0x38)
        } else {
            Color32::from_rgb(0x28, 0x28, 0x2D)
        };
        ui.painter().rect_filled(r, CornerRadius::same(4), bg);
        ct.paint_left_center_w(
            ui,
            Pos2::new(r.min.x + 6.0, r.center().y.round()),
            prefix,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x88, 0x92),
            bg,
        );
        let txt = format!("{}", val.round() as i32);
        ct.paint_center_w(
            ui,
            Pos2::new((r.min.x + r.width() * 0.60).round(), r.center().y.round()),
            &txt,
            10.5,
            CtWeight::Medium,
            Color32::WHITE,
            bg,
        );
        if resp.drag_started() {
            return Some((val, true));
        }
        if resp.dragged() && resp.drag_delta().x.abs() > 0.1 {
            let next = (val + resp.drag_delta().x * 2.0).round().clamp(min_v, 9999.0);
            return Some((next, false));
        }
        None
    };

    let dim_min = if shape.is_line_shape() || shape.is_custom_open_path() {
        0.0
    } else {
        1.0
    };
    if let Some((nv, started)) =
        paint_dim_drag(ui, w_r, "ed_shp_sz_w", "W", shape.width_px, dim_min, cleartype_text)
    {
        if started {
            begin_drag_undo_snapshot(ui, state);
        } else {
            let ratio = if shape.width_px > 1.0 { shape.height_px / shape.width_px } else { 1.0 };
            mutate_selected_shapes(state, false, |s| {
                s.width_px = nv;
                if s.lock_aspect && !s.is_line_shape() && !s.is_custom_open_path() {
                    s.height_px = (nv * ratio).round().clamp(1.0, 9999.0);
                }
                s.sync_line_vector_from_size();
            });
        }
    }
    if let Some((nv, started)) = paint_dim_drag(
        ui,
        h_r,
        "ed_shp_sz_h",
        "H",
        shape.height_px,
        dim_min,
        cleartype_text,
    ) {
        if started {
            begin_drag_undo_snapshot(ui, state);
        } else {
            let ratio = if shape.height_px > 1.0 { shape.width_px / shape.height_px } else { 1.0 };
            mutate_selected_shapes(state, false, |s| {
                s.height_px = nv;
                if s.lock_aspect && !s.is_line_shape() && !s.is_custom_open_path() {
                    s.width_px = (nv * ratio).round().clamp(1.0, 9999.0);
                }
                s.sync_line_vector_from_size();
            });
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        commit_drag_undo_snapshot(ui, state);
    }

    // Aspect lock button (`lockSrc`).
    let lock_resp = ui
        .interact(lock_r, egui::Id::NULL.with("ed_shp_sz_lock"), Sense::click())
        .on_hover_text(if shape.lock_aspect { "Unlock aspect ratio" } else { "Lock aspect ratio" });
    if lock_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let lc = lock_r.center();
    let lcol = if shape.lock_aspect {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::from_rgb(0x88, 0x88, 0x90)
    };
    ui.painter().rect_stroke(
        Rect::from_center_size(Pos2::new(lc.x, lc.y + 2.0), Vec2::new(9.0, 7.0)),
        CornerRadius::same(2),
        Stroke::new(1.2, lcol),
        StrokeKind::Inside,
    );
    ui.painter().circle_stroke(Pos2::new(lc.x, lc.y - 3.0), 3.0, Stroke::new(1.2, lcol));
    if lock_resp.clicked() {
        let next = !shape.lock_aspect;
        mutate_selected_shapes(state, true, |s| s.lock_aspect = next);
    }
    *y += 32.0;
}

#[allow(clippy::too_many_arguments)]
fn render_color_swatch_row(
    ui: &mut egui::Ui,
    salt: &'static str,
    label: &str,
    current: [u8; 3],
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<[u8; 3]> {
    let mut picked: Option<[u8; 3]> = None;
    let cy = (*y + 10.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        label,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let sw_left = (left_x + 56.0).round();
    let avail = (right_x - sw_left).max(120.0);
    let cols = 6usize;
    let gap = 5.0;
    let cell = ((avail - gap * ((cols - 1) as f32)) / (cols as f32)).floor().clamp(14.0, 22.0);
    for (idx, &rgb_val) in SHAPE_COLOR_SWATCHES.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let r = Rect::from_min_size(
            Pos2::new(
                (sw_left + (col as f32) * (cell + gap)).round(),
                (*y + (row as f32) * (cell + gap)).round(),
            ),
            Vec2::splat(cell),
        );
        let resp = ui.interact(r, egui::Id::NULL.with((salt, idx)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = current == rgb_val;
        ui.painter().rect_filled(
            r,
            CornerRadius::same(4),
            Color32::from_rgb(rgb_val[0], rgb_val[1], rgb_val[2]),
        );
        let border = if active {
            Stroke::new(1.8, rgb(EditorPalette::BRAND_CYAN))
        } else {
            Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4E))
        };
        ui.painter().rect_stroke(r, CornerRadius::same(4), border, StrokeKind::Inside);
        if resp.clicked() {
            picked = Some(rgb_val);
        }
    }
    *y += (cell * 2.0 + gap + 10.0).round();
    picked
}

#[allow(clippy::too_many_arguments)]
fn render_shape_enum_row(
    ui: &mut egui::Ui,
    salt: &'static str,
    label: &str,
    options: &[&str],
    active_idx: usize,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    mut on_pick: impl FnMut(usize),
) {
    let cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        label,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let left = (left_x + 56.0).round();
    let avail = (right_x - left).max(110.0);
    let gap = 4.0;
    let bw = ((avail - gap * ((options.len().saturating_sub(1)) as f32)) / (options.len().max(1) as f32))
        .floor()
        .max(32.0);
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    for (idx, &opt) in options.iter().enumerate() {
        let br = Rect::from_min_size(
            Pos2::new((left + (idx as f32) * (bw + gap)).round(), *y),
            Vec2::new(bw, 22.0),
        );
        let resp = ui.interact(br, egui::Id::NULL.with((salt, idx)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = idx == active_idx;
        let bg = if active {
            Color32::from_rgb(0x22, 0x3F, 0x42)
        } else if resp.hovered() {
            Color32::from_rgb(0x34, 0x34, 0x3A)
        } else {
            Color32::from_rgb(0x2C, 0x2C, 0x30)
        };
        let border = if active {
            Stroke::new(1.0, cyan)
        } else {
            Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42))
        };
        ui.painter().rect(br, CornerRadius::same(4), bg, border, StrokeKind::Inside);
        cleartype_text.paint_center_w(
            ui,
            br.center(),
            opt,
            10.0,
            if active { CtWeight::Medium } else { CtWeight::Regular },
            if active { cyan } else { rgb(EditorPalette::TEXT_PRIMARY) },
            bg,
        );
        if resp.clicked() {
            on_pick(idx);
        }
    }
    *y += 30.0;
}

#[allow(clippy::too_many_arguments)]
fn render_shape_cap_row(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    shape: &ClipShapeSpec,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        "Cap",
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let left = (left_x + 56.0).round();
    let avail = (right_x - left).max(110.0);
    let bw = ((avail - 6.0) * 0.5).floor();
    for (slot, (prefix, cur_cap)) in [
        ("Start", shape.stroke_start_cap),
        ("End", shape.stroke_end_cap),
    ]
    .into_iter()
    .enumerate()
    {
        let br = Rect::from_min_size(
            Pos2::new((left + (slot as f32) * (bw + 6.0)).round(), *y),
            Vec2::new(bw, 22.0),
        );
        let resp = ui.interact(br, egui::Id::NULL.with(("ed_shp_cap", slot)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if resp.hovered() {
            Color32::from_rgb(0x36, 0x36, 0x3D)
        } else {
            Color32::from_rgb(0x2C, 0x2C, 0x31)
        };
        ui.painter().rect(
            br,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x46)),
            StrokeKind::Inside,
        );
        let txt = format!("{prefix}: {}", cur_cap.label());
        cleartype_text.paint_center_w(
            ui,
            br.center(),
            &txt,
            10.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            bg,
        );
        if resp.clicked() {
            let next = ShapeEndpointCap::from_code((cur_cap.code() + 1) % 3);
            mutate_selected_shapes(state, true, |s| {
                if slot == 0 {
                    s.stroke_start_cap = next;
                } else {
                    s.stroke_end_cap = next;
                }
            });
        }
    }
    *y += 30.0;
}

#[allow(clippy::too_many_arguments)]
fn render_shape_slider_row(
    ui: &mut egui::Ui,
    salt: &'static str,
    label: &str,
    value: f32,
    min_v: f32,
    max_v: f32,
    unit: &str,
    decimals: usize,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    state: &mut EditorWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<f32> {
    let mut out = None;
    let cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, cy),
        label,
        10.5,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let val_w = 42.0;
    let val_r = Rect::from_min_size(
        Pos2::new((right_x - val_w).round(), (cy - 9.0).round()),
        Vec2::new(val_w, 18.0),
    );
    let val_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
    ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
    let txt = if decimals == 0 {
        format!("{}{unit}", value.round() as i32)
    } else {
        format!("{value:.decimals$}{unit}")
    };
    cleartype_text.paint_center_w(
        ui,
        val_r.center(),
        &txt,
        10.0,
        CtWeight::Medium,
        Color32::from_rgb(0xE8, 0xE8, 0xEE),
        val_bg,
    );
    let sl_left = (left_x + 70.0).round();
    let sl_r = Rect::from_min_max(
        Pos2::new(sl_left, cy - 7.0),
        Pos2::new((val_r.min.x - 6.0).max(sl_left + 36.0), cy + 7.0),
    );
    let resp = ui.interact(sl_r, egui::Id::NULL.with(salt), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.drag_started() {
        begin_drag_undo_snapshot(ui, state);
    }
    let span = (max_v - min_v).max(1e-4);
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let norm = ((pos.x - sl_r.min.x) / sl_r.width().max(1.0)).clamp(0.0, 1.0);
        let raw = min_v + norm * span;
        let next = if decimals == 0 { raw.round() } else { (raw * 10.0).round() / 10.0 }
            .clamp(min_v, max_v);
        if (next - value).abs() > 1e-4 {
            if resp.clicked() {
                state.record_timeline_undo_snapshot(state.timeline_clips.clone());
            }
            out = Some(next);
        }
    }
    if resp.drag_stopped() {
        commit_drag_undo_snapshot(ui, state);
    }
    let cur = out.unwrap_or(value);
    let frac = ((cur - min_v) / span).clamp(0.0, 1.0);
    let track = Rect::from_center_size(sl_r.center(), Vec2::new(sl_r.width(), 3.0));
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x3C, 0x3C, 0x42));
    let fill_w = (track.width() * frac).round();
    if fill_w > 0.0 {
        ui.painter().rect_filled(
            Rect::from_min_size(track.min, Vec2::new(fill_w, 3.0)),
            CornerRadius::same(1),
            rgb(EditorPalette::BRAND_CYAN),
        );
    }
    let knob = Pos2::new((track.min.x + fill_w).round(), track.center().y);
    ui.painter().circle_filled(knob, 5.0, Color32::WHITE);
    *y += 28.0;
    out
}
