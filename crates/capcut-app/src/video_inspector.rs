//! CapCut 9.9-matched Video Clip Inspector (`DraftInspectorVideo.qml` +
//! `VideoBasicSettingSubView.qml` + `SegmentTransformView.qml`).
//!
//! Shown automatically in the center-top panel whenever a Timeline video clip is selected
//! (replacing `Details`), with live interactive Transform controls (`Scale`, `Uniform scale`,
//! `Position X/Y`, `Rotate` + dial, and alignment buttons).

use capcut_core::editor::{
    EditorLayoutMetrics, EditorPalette, MediaAssetKind, StickerInspectorTab, VideoBasicSubTab,
    VideoInspectorTab,
};
use timeline::{EditorWorkspaceState, RelightPresetRecord};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::video_blend_ui::{
    estimate_ai_expand_section_height, estimate_ai_remix_section_height,
    estimate_ai_remove_section_height, estimate_blend_section_height,
    estimate_pro_combo_section_height, render_ai_expand_section, render_ai_remix_section,
    render_ai_remove_section, render_blend_section, render_enhance_quality_section,
    render_optical_flow_section, render_reduce_image_noise_section, render_stabilize_section,
};
pub use crate::video_transform_ui::VideoInspectorFeedback;
use crate::video_lip_sync_ui::{estimate_lip_sync_section_height, render_lip_sync_section};
use crate::video_relight_ui::{
    estimate_ai_movement_section_height, estimate_auto_reframe_section_height,
    estimate_camera_tracking_section_height, estimate_canvas_section_height,
    estimate_motion_blur_section_height, estimate_relight_section_height,
    estimate_remove_flickers_section_height, render_ai_movement_section,
    render_auto_reframe_section, render_camera_tracking_section, render_canvas_section,
    render_chroma_key_section, render_custom_removal_section, render_eye_contact_section,
    render_mask_settings_and_track, render_motion_blur_section, render_relight_section,
    render_remove_bg_stroke_section, render_remove_flickers_section,
};
use crate::video_transform_ui::{
    estimate_transform_section_height, paint_small_caret, render_transform_section,
};

/// Renders CapCut's Video Clip Inspector panel inside `rect` for the currently selected Timeline clip.
#[allow(clippy::too_many_arguments)]
pub fn show_video_inspector_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    scroll_y: &mut f32,
    tab_scroll_x: &mut f32,
    saved_relight_presets: &[RelightPresetRecord],
    stabilize_progress_pct: Option<f32>,
    enhance_quality_phase: Option<::timeline::EnhanceQualityPhase>,
    auto_removal_phase: Option<::timeline::AutoRemovalPhase>,
    custom_removal_phase: Option<::timeline::AutoRemovalPhase>,
    normalize_loudness_progress: Option<u8>,
    enhance_voice_progress: Option<f32>,
    isolate_voice_progress: Option<f32>,
    audio_translator_progress: Option<f32>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> VideoInspectorFeedback {
    let mut feedback = VideoInspectorFeedback::default();
    let header_h = EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let r = EditorLayoutMetrics::PANEL_RADIUS;
    let header_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), header_h));
    let body_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, (rect.min.y + header_h).min(rect.max.y)),
        rect.max,
    );

    // Panel shell (`#252527` header + `#242426` body, rounded 8px corners).
    ui.painter().rect_filled(
        header_rect,
        CornerRadius { nw: r, ne: r, sw: 0, se: 0 },
        header_bg,
    );
    ui.painter().rect_filled(
        body_rect,
        CornerRadius { nw: 0, ne: 0, sw: r, se: r },
        panel_bg,
    );
    // CapCut `ShapeEditSettingSubView.qml:67` (`marginRec`): clean `1px` inset horizontal divider.
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new((rect.min.x + 12.0).round(), (rect.min.y + header_h - 1.0).round()),
            Vec2::new((rect.width() - 24.0).max(0.0), 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgb(0x2E, 0x2E, 0x33),
    );

    // --- Top Inspector Tabs ---
    // CapCut `10.2.0.4372` Sticker Inspector (`frame_011.png`): dedicated 3-tab header
    // `Stickers | Animation | Tracking` when every selected Timeline clip is a Sticker/Shape/GIPHY.
    let selected_ids = state.selected_timeline_clip_ids_effective();
    let is_sticker_selection = !selected_ids.is_empty()
        && selected_ids.iter().all(|&cid| {
            state
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_some_and(|c| c.is_sticker_clip())
        });
    if is_sticker_selection {
        let is_shape_selection = selected_ids.iter().all(|&cid| {
            state
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_some_and(|c| c.is_shape_clip())
        });
        let tab_gap = 22.0;
        let tab_cy = header_rect.center().y.round();
        let mut tx = header_rect.min.x + 12.0;
        for &tab in StickerInspectorTab::ALL.iter() {
            let active = state.sticker_inspector_tab == tab;
            // CapCut `10.2.0.4372` `DraftInspectorShape` (`shape_pc => "Vector image"`).
            let label = if is_shape_selection && tab == StickerInspectorTab::Stickers {
                "Vector image"
            } else {
                tab.label()
            };
            let tw = cleartype_text.measure_width(
                ui,
                label,
                12.0,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                header_bg,
            );
            let trect = Rect::from_min_size(
                Pos2::new((tx - 4.0).round(), header_rect.min.y + 4.0),
                Vec2::new((tw + 8.0).round(), header_rect.height() - 8.0),
            );
            let resp = ui.interact(
                trect.intersect(header_rect),
                egui::Id::NULL.with(("ed_stkinsp_tab", tab as u8)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let fg = if active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tx.round(), tab_cy),
                label,
                12.0,
                if active { CtWeight::SemiBold } else { CtWeight::Regular },
                fg,
                header_bg,
            );
            if resp.clicked() {
                state.sticker_inspector_tab = tab;
            }
            tx += tw + tab_gap;
        }

        let is_awaiting_custom_draw = is_shape_selection
            && state
                .selected_timeline_clip()
                .and_then(|c| c.shape_spec())
                .is_some_and(|s| s.is_awaiting_custom_draw());
        if is_awaiting_custom_draw {
            // Exact CapCut `10.2.0.4372` `ShapeEditSettingSubView.qml:4273` `overLayBackground`:
            // while Custom shape has `< 2` vertices (`Shape to draw`), all 3 tabs (`Vector image`,
            // `Animation`, `Tracking`) show the centered pen-nib drawing guidance placeholder.
            crate::editor::custom_shape_pen::paint_is_drawing_inspector_overlay(
                ui,
                body_rect,
                panel_bg,
                cleartype_text,
            );
            return feedback;
        }

        match state.sticker_inspector_tab {
            StickerInspectorTab::Stickers => {
                let scroll_rect = Rect::from_min_max(
                    Pos2::new(body_rect.min.x, body_rect.min.y + 4.0),
                    Pos2::new(body_rect.max.x, (body_rect.max.y - 4.0).max(body_rect.min.y + 4.0)),
                );
                let Some(summary) = state.transform_inspector_summary() else {
                    return feedback;
                };
                if is_shape_selection {
                    crate::shape_inspector_ui::render_shape_inspector_basic_tab(
                        ui,
                        scroll_rect,
                        state,
                        summary,
                        scroll_y,
                        panel_bg,
                        editor_icons,
                        cleartype_text,
                        uv,
                        &mut feedback,
                    );
                    return feedback;
                }
                let total_h =
                    estimate_transform_section_height(state.transform_expanded, summary.uniform_state)
                        + 28.0;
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
                let right_x = (scroll_rect.max.x - 12.0).round();
                let content_w = (right_x - left_x).max(120.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
                    ui.set_clip_rect(scroll_rect);
                    let mut y = (scroll_rect.min.y + 12.0 - *scroll_y).round();
                    render_transform_section(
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
                        &mut feedback,
                    );
                });
            }
            StickerInspectorTab::Animation => {
                crate::editor::text_animation_ui::show_sticker_animation_tab(
                    ui,
                    body_rect,
                    state,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                );
            }
            StickerInspectorTab::Tracking => {
                render_sticker_tracking_tab(
                    ui,
                    body_rect,
                    state,
                    panel_bg,
                    editor_icons,
                    cleartype_text,
                    uv,
                );
            }
        }
        return feedback;
    }

    // CapCut 10.0 (`f_032` Video 6-tab vs `f_078`/`f_082`/`f_100` Photo 4-tab `[Video, Animation,
    // Adjust, AI stylize]` hiding `Audio` & `Speed`; multi-clip selection hides `Animation` & `AI`).
    let multi_select = selected_ids.len() > 1;
    let is_photo = !selected_ids.is_empty()
        && selected_ids.iter().all(|&cid| {
            state
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .and_then(|c| state.effective_clip_kind(c))
                == Some(MediaAssetKind::Photo)
        });
    let visible_tabs = visible_video_inspector_tabs_for_kind(multi_select, is_photo);
    if !visible_tabs.contains(&state.video_inspector_tab) {
        state.video_inspector_tab = VideoInspectorTab::Video;
    }
    let visible_sub_tabs = visible_video_basic_sub_tabs(multi_select);
    if !visible_sub_tabs.contains(&state.video_sub_tab) {
        state.video_sub_tab = VideoBasicSubTab::Basic;
    }
    let tab_widths: Vec<f32> = visible_tabs
        .iter()
        .map(|tab| {
            cleartype_text.measure_width(
                ui,
                tab.label(),
                12.0,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                header_bg,
            )
        })
        .collect();
    let tab_gap = 22.0;
    let total_tabs_w: f32 =
        tab_widths.iter().sum::<f32>() + tab_gap * (tab_widths.len().saturating_sub(1) as f32) + 8.0;
    let tabs_outer = Rect::from_min_max(
        Pos2::new(header_rect.min.x + 8.0, header_rect.min.y),
        Pos2::new((header_rect.max.x - 8.0).max(header_rect.min.x + 40.0), header_rect.max.y),
    );
    let max_tab_scroll = (total_tabs_w - tabs_outer.width()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| header_rect.contains(p))) {
        let delta = ui.input(|i| {
            let s = i.smooth_scroll_delta;
            if s.x.abs() > 0.1 { -s.x } else { -s.y }
        });
        if delta.abs() > 0.1 {
            *tab_scroll_x = (*tab_scroll_x + delta).clamp(0.0, max_tab_scroll);
        }
    } else {
        *tab_scroll_x = tab_scroll_x.clamp(0.0, max_tab_scroll);
    }

    let show_left_arrow = *tab_scroll_x > 0.5;
    let show_right_arrow = max_tab_scroll > 0.5 && *tab_scroll_x < max_tab_scroll - 0.5;
    let arrow_btn_w = 18.0;
    let tabs_clip = Rect::from_min_max(
        Pos2::new(
            tabs_outer.min.x + if show_left_arrow { arrow_btn_w + 2.0 } else { 0.0 },
            header_rect.min.y,
        ),
        Pos2::new(
            (tabs_outer.max.x - if show_right_arrow { arrow_btn_w + 2.0 } else { 0.0 })
                .max(tabs_outer.min.x + 24.0),
            header_rect.max.y,
        ),
    );
    let tab_cy = header_rect.center().y.round();
    ui.scope_builder(egui::UiBuilder::new().max_rect(tabs_clip), |ui| {
        ui.set_clip_rect(tabs_clip);
        let mut tx = tabs_outer.min.x + 4.0 - *tab_scroll_x;
        for (i, &tab) in visible_tabs.iter().enumerate() {
            let active = state.video_inspector_tab == tab;
            let label = tab.label();
            let tw = tab_widths[i];
            let trect = Rect::from_min_size(
                Pos2::new((tx - 4.0).round(), header_rect.min.y + 4.0),
                Vec2::new((tw + 8.0).round(), header_rect.height() - 8.0),
            );
            let hit = trect.intersect(tabs_clip);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_vinsp_tab", tab as u8)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_vinsp_tab", tab as u8)), Sense::hover())
            };
            let fg = if active {
                rgb(EditorPalette::BRAND_CYAN)
            } else if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::TEXT_PRIMARY)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tx.round(), tab_cy),
                label,
                12.0,
                if active { CtWeight::SemiBold } else { CtWeight::Regular },
                fg,
                header_bg,
            );
            if resp.clicked() {
                state.video_inspector_tab = tab;
            }
            tx += tw + tab_gap;
        }
    });

    // Interactive `<` / `>` scroll buttons matching CapCut 9.9 (`Media`/`Inspector` tab strip).
    if show_left_arrow {
        let l_rect = Rect::from_min_size(
            Pos2::new((header_rect.min.x + 6.0).round(), (header_rect.center().y - 11.0).round()),
            Vec2::new(arrow_btn_w, 22.0),
        );
        let l_resp = ui.interact(l_rect, egui::Id::NULL.with("ed_vinsp_tab_prev"), Sense::click());
        let l_bg = if l_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x4A, 0x4A, 0x50)
        } else {
            Color32::from_rgb(0x3A, 0x3A, 0x3F)
        };
        ui.painter().rect_filled(l_rect, CornerRadius::same(4), l_bg);
        let cx = l_rect.center().x.round();
        let cy = l_rect.center().y.round();
        let stroke = Stroke::new(1.3, Color32::from_rgb(0xE0, 0xE0, 0xE4));
        ui.painter().line_segment([Pos2::new(cx + 1.5, cy - 3.5), Pos2::new(cx - 2.0, cy)], stroke);
        ui.painter().line_segment([Pos2::new(cx - 2.0, cy), Pos2::new(cx + 1.5, cy + 3.5)], stroke);
        if l_resp.clicked() {
            *tab_scroll_x = (*tab_scroll_x - max_tab_scroll.max(80.0)).clamp(0.0, max_tab_scroll);
        }
    }
    if show_right_arrow {
        let r_rect = Rect::from_min_size(
            Pos2::new((header_rect.max.x - 6.0 - arrow_btn_w).round(), (header_rect.center().y - 11.0).round()),
            Vec2::new(arrow_btn_w, 22.0),
        );
        let r_resp = ui.interact(r_rect, egui::Id::NULL.with("ed_vinsp_tab_next"), Sense::click());
        let r_bg = if r_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x4A, 0x4A, 0x50)
        } else {
            Color32::from_rgb(0x3A, 0x3A, 0x3F)
        };
        ui.painter().rect_filled(r_rect, CornerRadius::same(4), r_bg);
        let cx = r_rect.center().x.round();
        let cy = r_rect.center().y.round();
        let stroke = Stroke::new(1.3, Color32::from_rgb(0xE0, 0xE0, 0xE4));
        ui.painter().line_segment([Pos2::new(cx - 1.5, cy - 3.5), Pos2::new(cx + 2.0, cy)], stroke);
        ui.painter().line_segment([Pos2::new(cx + 2.0, cy), Pos2::new(cx - 1.5, cy + 3.5)], stroke);
        if r_resp.clicked() {
            *tab_scroll_x = (*tab_scroll_x + max_tab_scroll.max(80.0)).clamp(0.0, max_tab_scroll);
        }
    }

    if state.video_inspector_tab == VideoInspectorTab::Audio {
        feedback.audio = crate::inspector_audio::render_audio_inspector_tab(
            ui,
            body_rect,
            state,
            scroll_y,
            normalize_loudness_progress,
            enhance_voice_progress,
            isolate_voice_progress,
            audio_translator_progress,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }
    if state.video_inspector_tab == VideoInspectorTab::Speed {
        crate::inspector_speed::render_speed_inspector_tab(
            ui,
            body_rect,
            state,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }
    if state.video_inspector_tab == VideoInspectorTab::Animation {
        crate::inspector_animation::render_animation_inspector_tab(
            ui,
            body_rect,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }
    if state.video_inspector_tab == VideoInspectorTab::Adjust {
        let adj_rect = crate::editor::render_active_filter_inspector_strip(
            ui,
            body_rect,
            state,
            cleartype_text,
            panel_bg,
        );
        let adj_rect = crate::editor::render_active_effects_inspector_strip(
            ui,
            adj_rect,
            state,
            cleartype_text,
            panel_bg,
        );
        let adj_rect = crate::editor::render_active_template_inspector_strip(
            ui,
            adj_rect,
            state,
            cleartype_text,
            panel_bg,
        );
        crate::inspector_adjust::render_adjust_inspector_tab(
            ui,
            adj_rect,
            state,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }
    if state.video_inspector_tab == VideoInspectorTab::Ai {
        crate::inspector_ai::render_ai_stylize_inspector_tab(
            ui,
            body_rect,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }

    // --- Sub-tab segmented pill bar (`Basic | Remove BG | Mask | Retouch`) ---
    let mut content_top = body_rect.min.y + 10.0;
    if state.video_inspector_tab == VideoInspectorTab::Video {
        let seg_rect = Rect::from_min_size(
            Pos2::new((body_rect.min.x + 12.0).round(), content_top.round()),
            Vec2::new((body_rect.width() - 24.0).max(80.0).round(), 26.0),
        );
        let seg_bg = Color32::from_rgb(0x1D, 0x1D, 0x1F);
        ui.painter().rect_filled(seg_rect, CornerRadius::same(5), seg_bg);
        let cell_w = seg_rect.width() / (visible_sub_tabs.len() as f32);
        for (i, &sub) in visible_sub_tabs.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(seg_rect.min.x + (i as f32) * cell_w, seg_rect.min.y),
                Vec2::new(cell_w, seg_rect.height()),
            );
            let resp = ui.interact(
                cell,
                egui::Id::NULL.with(("ed_vinsp_sub", sub as u8)),
                Sense::click(),
            );
            let active = state.video_sub_tab == sub;
            let cbg = if active {
                let pill = cell.shrink(2.0);
                let fill = Color32::from_rgb(0x38, 0x38, 0x3C);
                ui.painter().rect_filled(pill, CornerRadius::same(4), fill);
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
                Color32::from_rgb(0xA4, 0xA4, 0xAC)
            };
            cleartype_text.paint_center_w(
                ui,
                cell.center().round(),
                sub.label(),
                11.0,
                if active { CtWeight::Medium } else { CtWeight::Regular },
                fg,
                cbg,
            );
            if resp.clicked() {
                state.video_sub_tab = sub;
            }
        }
        let sep_y = (seg_rect.max.y + 10.0).round();
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(body_rect.min.x + 12.0, sep_y),
                Vec2::new((body_rect.width() - 24.0).max(0.0), 1.0),
            ),
            CornerRadius::ZERO,
            Color32::from_rgb(0x2D, 0x2D, 0x31),
        );
        content_top = sep_y + 1.0;
    }

    let scroll_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, content_top),
        Pos2::new(body_rect.max.x, (body_rect.max.y - 4.0).max(content_top)),
    );

    if state.video_inspector_tab == VideoInspectorTab::Video
        && state.video_sub_tab == VideoBasicSubTab::RemoveBg
    {
        let left_x = (scroll_rect.min.x + 12.0).round();
        let right_x = (scroll_rect.max.x - 12.0).round();
        let content_w = (right_x - left_x).max(120.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            ui.set_clip_rect(scroll_rect);
            let mut y = (scroll_rect.min.y + 8.0).round();
            let auto_checked = render_auto_removal_section(
                ui,
                state,
                auto_removal_phase,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
            // CapCut `capcut_remove_bg_1.qml:248`: `Stroke ▾` is ONLY visible when
            // `Auto removal` is checked (`frame_004` unchecked hides it; `frame_007` checked reveals it).
            if ::timeline::should_show_auto_removal_stroke(auto_checked, true) {
                y -= 4.0;
                render_remove_bg_stroke_section(
                    ui,
                    state,
                    scroll_rect,
                    left_x,
                    right_x,
                    content_w,
                    &mut y,
                    panel_bg,
                    editor_icons,
                    cleartype_text,
                    uv,
                    &mut feedback,
                );
            }
            let custom_checked = render_custom_removal_section(
                ui,
                state,
                custom_removal_phase,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
            let custom_applied = state
                .selected_timeline_clip()
                .is_some_and(|c| c.meta.basic_fx.custom_removal_applied);
            if custom_checked && custom_applied && custom_removal_phase.is_none() {
                y -= 4.0;
                render_remove_bg_stroke_section(
                    ui,
                    state,
                    scroll_rect,
                    left_x,
                    right_x,
                    content_w,
                    &mut y,
                    panel_bg,
                    editor_icons,
                    cleartype_text,
                    uv,
                    &mut feedback,
                );
            }
            render_chroma_key_section(
                ui,
                state,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
        });
        return feedback;
    }

    if state.video_inspector_tab == VideoInspectorTab::Video
        && state.video_sub_tab == VideoBasicSubTab::Mask
    {
        render_mask_sub_tab(
            ui,
            state,
            scroll_rect,
            scroll_y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );
        return feedback;
    }

    if state.video_inspector_tab == VideoInspectorTab::Video
        && state.video_sub_tab == VideoBasicSubTab::Retouch
    {
        crate::video_retouch::render_retouch_sub_tab(
            ui,
            Rect::from_min_max(scroll_rect.min, body_rect.max),
            scroll_y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
        );
        return feedback;
    }

    if state.video_inspector_tab != VideoInspectorTab::Video
        || state.video_sub_tab != VideoBasicSubTab::Basic
    {
        let title = if state.video_inspector_tab != VideoInspectorTab::Video {
            format!("{} controls ready", state.video_inspector_tab.label())
        } else {
            format!("{} tools ready", state.video_sub_tab.label())
        };
        cleartype_text.paint_center_w(
            ui,
            scroll_rect.center().round(),
            &title,
            11.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
        return feedback;
    }

    let Some(summary) = state.transform_inspector_summary() else {
        return feedback;
    };

    // Estimate scrollable content height for `Transform` + `Blend` + `Stabilize` + `Enhance quality` + remaining 14 `Video > Basic` rows.
    let tf_h = estimate_transform_section_height(state.transform_expanded, summary.uniform_state);
    let blend_summary = state.blend_inspector_summary();
    let blend_h = if blend_summary.is_some() {
        estimate_blend_section_height(state.blend_expanded)
    } else {
        0.0
    };
    let stab_summary = state.stabilize_inspector_summary();
    let stab_h = if stab_summary.is_some() {
        estimate_pro_combo_section_height(state.stabilize_expanded)
    } else {
        0.0
    };
    let enhq_summary = state.enhance_quality_inspector_summary();
    let enhq_h = if enhq_summary.is_some() {
        estimate_pro_combo_section_height(state.enhance_quality_expanded)
    } else {
        0.0
    };
    let rnoise_summary = state.reduce_image_noise_inspector_summary();
    let rnoise_h = if rnoise_summary.is_some() {
        estimate_pro_combo_section_height(state.reduce_image_noise_expanded)
    } else {
        0.0
    };
    let optflow_summary = state.optical_flow_inspector_summary();
    let optflow_h = if optflow_summary.is_some() {
        estimate_pro_combo_section_height(state.optical_flow_expanded)
    } else {
        0.0
    };
    let fx_snapshot = state.selected_basic_fx().cloned().unwrap_or_default();
    let airem_h = estimate_ai_remove_section_height(state.ai_remove_expanded);
    let aiexp_h = estimate_ai_expand_section_height(state.ai_expand_expanded);
    let airemix_h = estimate_ai_remix_section_height(state.ai_remix_expanded);
    const BASIC_ROW_H: f32 = 44.0;
    let eye_contact_h = BASIC_ROW_H;
    let lipsync_h = estimate_lip_sync_section_height(state.lip_sync_expanded, fx_snapshot.lip_sync_tab);
    let relight_h = estimate_relight_section_height(
        state.relight_expanded,
        fx_snapshot.relight_tab,
        saved_relight_presets.len(),
    );
    let autoref_h = estimate_auto_reframe_section_height(state.auto_reframe_expanded);
    let remflk_h = estimate_remove_flickers_section_height(state.remove_flickers_expanded);
    let aimov_h = estimate_ai_movement_section_height(state.ai_movement_expanded);
    let camtrk_h = estimate_camera_tracking_section_height(state.camera_tracking_expanded);
    let motblur_h = estimate_motion_blur_section_height(state.motion_blur_expanded);
    let canvas_h = estimate_canvas_section_height(state.canvas_expanded, fx_snapshot.canvas_mode_idx);
    let total_h = 14.0
        + tf_h
        + blend_h
        + stab_h
        + enhq_h
        + rnoise_h
        + optflow_h
        + airem_h
        + aiexp_h
        + airemix_h
        + eye_contact_h
        + lipsync_h
        + relight_h
        + autoref_h
        + remflk_h
        + aimov_h
        + camtrk_h
        + motblur_h
        + canvas_h
        + 12.0;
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
    let right_x = (scroll_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        let mut y = (scroll_rect.min.y + 14.0 - *scroll_y).round();

        render_transform_section(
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
            &mut feedback,
        );

        // --- `Video > Basic > Blend` (`VideoBlendGroupView.qml`) ---
        if let Some(bsum) = blend_summary {
            render_blend_section(
                ui,
                state,
                bsum,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
        }

        // --- `Video > Basic > Stabilize` ---
        if let Some(ssum) = stab_summary {
            render_stabilize_section(
                ui,
                state,
                ssum,
                stabilize_progress_pct,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
        }

        // --- `Video > Basic > Enhance quality` ---
        if let Some((eq_enabled, eq_level, eq_mix)) = enhq_summary {
            render_enhance_quality_section(
                ui,
                state,
                eq_enabled,
                eq_level,
                eq_mix,
                enhance_quality_phase,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
        }

        // --- `Video > Basic > Reduce image noise` ---
        if let Some((rn_enabled, rn_level, rn_mix)) = rnoise_summary {
            render_reduce_image_noise_section(
                ui,
                state,
                rn_enabled,
                rn_level,
                rn_mix,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
        }

        // --- `Video > Basic > Optical flow` ---
        if let Some((of_enabled, of_fps, of_mix)) = optflow_summary {
            render_optical_flow_section(
                ui,
                state,
                of_enabled,
                of_fps,
                of_mix,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                &mut feedback,
            );
        }

        // --- `Video > Basic > AI remove` ---
        render_ai_remove_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > AI expand` ---
        render_ai_expand_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > AI remix` ---
        render_ai_remix_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Eye contact` (`VideoEyeCorrectView.qml`) ---
        render_eye_contact_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Lip sync` ---
        render_lip_sync_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Relight` ---
        render_relight_section(
            ui,
            state,
            saved_relight_presets,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Auto reframe` ---
        render_auto_reframe_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Remove flickers` ---
        render_remove_flickers_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > AI movement` ---
        render_ai_movement_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Camera tracking` ---
        render_camera_tracking_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Motion blur` ---
        render_motion_blur_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            editor_icons,
            cleartype_text,
            uv,
            &mut feedback,
        );

        // --- `Video > Basic > Canvas` ---
        render_canvas_section(
            ui,
            state,
            scroll_rect,
            left_x,
            right_x,
            content_w,
            &mut y,
            panel_bg,
            cleartype_text,
            &mut feedback,
        );

        // Floating right-edge overlay scrollbar when content overflows.
        if max_scroll > 0.5 {
            let track_h = (scroll_rect.height() - 16.0).max(20.0);
            let ratio = (scroll_rect.height() / total_h).clamp(0.12, 0.9);
            let thumb_h = (track_h * ratio).max(24.0);
            let t = (*scroll_y / max_scroll).clamp(0.0, 1.0);
            let thumb_y = scroll_rect.min.y + 8.0 + t * (track_h - thumb_h);
            let thumb = Rect::from_min_size(
                Pos2::new(scroll_rect.max.x - 6.0, thumb_y),
                Vec2::new(4.0, thumb_h),
            );
            ui.painter().rect_filled(
                thumb,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });

    feedback
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BasicBadge {
    None,
    Pro,
    Free,
    TryFree,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BasicRight {
    None,
    ResetAndKeyframe,
    KeyframeOnly,
    ResetMuted,
    ApplyToAll,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VideoBasicSectionSpec {
    label: &'static str,
    default_checked: bool,
    has_help: bool,
    badge: BasicBadge,
    has_caret: bool,
    right: BasicRight,
}

/// Exact CapCut 9.9 `Video > Mask` preset grid items (`label`, `is_pro`).
const VIDEO_MASK_PRESETS: [(&str, bool); 9] = [
    ("Split", false),
    ("Filmstrip", false),
    ("Circle", false),
    ("Rectangle", false),
    ("Stars", false),
    ("Heart", false),
    ("Text", false),
    ("Brush", true),
    ("Pen", true),
];

/// Renders CapCut 9.9 `Video > Mask` (`Mask ▲`, `+ Add mask` pill, and scrollable 4-column preset grid).
#[allow(clippy::too_many_arguments)]
fn render_mask_sub_tab(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    scroll_y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    feedback: &mut VideoInspectorFeedback,
) {
    let left_x = (scroll_rect.min.x + 12.0).round();
    let right_x = (scroll_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);
    let tile_sz = 52.0_f32;
    let col_gap = 12.0_f32;
    let row_gap = 28.0_f32;
    let cols = 4usize;
    let rows = VIDEO_MASK_PRESETS.len().div_ceil(cols);

    let chk_id = egui::Id::NULL.with("ed_vmask_enabled");
    let exp_id = egui::Id::NULL.with("ed_vmask_expanded");
    let sel_id = egui::Id::NULL.with("ed_vmask_selected");
    let mut enabled = ui.ctx().data(|d| d.get_temp::<bool>(chk_id)).unwrap_or(true);
    let mut expanded = ui.ctx().data(|d| d.get_temp::<bool>(exp_id)).unwrap_or(true);
    let mut selected = ui.ctx().data(|d| d.get_temp::<Option<usize>>(sel_id)).flatten();

    let extra_h = if selected.is_some() { 380.0 } else { 0.0 };
    let total_h = if expanded {
        12.0 + 24.0 + 14.0 + 24.0 + 18.0 + (rows as f32) * (tile_sz + row_gap) + extra_h + 12.0
    } else {
        48.0
    };
    let max_scroll = (total_h - scroll_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| scroll_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        let mut y = (scroll_rect.min.y + 12.0 - *scroll_y).round();

        // 1. Header row: `[✓] Mask ▲`
        let row_cy = (y + 11.0).round();
        let chk_rect = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
        let chk_hit = chk_rect.expand(4.0).intersect(scroll_rect);
        if chk_hit.is_positive() {
            let chk_resp = ui.interact(chk_hit, egui::Id::NULL.with("ed_vmask_chk_btn"), Sense::click());
            if chk_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if chk_resp.clicked() {
                enabled = !enabled;
                ui.ctx().data_mut(|d| d.insert_temp(chk_id, enabled));
            }
        }
        if enabled {
            ui.painter().rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
            let c = chk_rect.center();
            ui.painter().line_segment(
                [Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)],
                Stroke::new(1.4, Color32::WHITE),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
        } else {
            ui.painter().rect_filled(
                chk_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 58),
            );
        }

        let lbl_x = (chk_rect.max.x + 8.0).round();
        let lbl_w = cleartype_text.measure_width(ui, "Mask", 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
        let fold_hit = Rect::from_min_size(Pos2::new(lbl_x, y), Vec2::new(lbl_w + 20.0, 22.0)).intersect(scroll_rect);
        if fold_hit.is_positive() {
            let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vmask_fold"), Sense::click());
            if fold_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if fold_resp.clicked() {
                expanded = !expanded;
                ui.ctx().data_mut(|d| d.insert_temp(exp_id, expanded));
            }
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(lbl_x, row_cy),
            "Mask",
            11.5,
            CtWeight::SemiBold,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
        paint_small_caret(
            ui.painter(),
            Pos2::new((lbl_x + lbl_w + 8.0).round(), row_cy),
            expanded,
            Color32::from_rgb(0xA4, 0xA4, 0xAC),
        );
        y += 38.0;

        if !expanded {
            return;
        }

        // 2. `Mask1 <Shape>` + `+` pill OR `+ Add mask` rounded pill button.
        let btn_lbl_buf: String;
        let btn_lbl: &str = if let Some(si) = selected {
            btn_lbl_buf = format!("Mask1 {}", VIDEO_MASK_PRESETS[si].0);
            &btn_lbl_buf
        } else {
            "Add mask"
        };
        let btn_fill = Color32::from_rgb(0x38, 0x38, 0x3B);
        let btn_tw = cleartype_text.measure_width(ui, btn_lbl, 11.0, CtWeight::Medium, Color32::from_rgb(0xE8, 0xE8, 0xEC), btn_fill);
        let btn_w = if selected.is_some() {
            (14.0 + btn_tw + 14.0).round()
        } else {
            (12.0 + 12.0 + 6.0 + btn_tw + 14.0).round()
        };
        let btn_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(btn_w, 24.0));
        let btn_hit = btn_rect.intersect(scroll_rect);
        let btn_bg = if btn_hit.is_positive() {
            let resp = ui.interact(btn_hit, egui::Id::NULL.with("ed_vmask_add"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x42, 0x42, 0x46)
            } else {
                btn_fill
            }
        } else {
            btn_fill
        };
        ui.painter().rect_filled(btn_rect, CornerRadius::same(12), btn_bg);
        if selected.is_some() {
            cleartype_text.paint_center_w(ui, btn_rect.center(), btn_lbl, 11.0, CtWeight::Medium, Color32::from_rgb(0xE8, 0xE8, 0xEC), btn_bg);
            let plus_c = Pos2::new(btn_rect.max.x + 18.0, btn_rect.center().y);
            ui.painter().circle_filled(plus_c, 10.0, Color32::from_rgb(0x36, 0x36, 0x3B));
            let ps = Stroke::new(1.4, Color32::from_rgb(0xDC, 0xDC, 0xE2));
            ui.painter().line_segment([Pos2::new(plus_c.x - 4.0, plus_c.y), Pos2::new(plus_c.x + 4.0, plus_c.y)], ps);
            ui.painter().line_segment([Pos2::new(plus_c.x, plus_c.y - 4.0), Pos2::new(plus_c.x, plus_c.y + 4.0)], ps);
        } else {
            let pc = Pos2::new((btn_rect.min.x + 15.0).round(), btn_rect.center().y.round());
            let p_stroke = Stroke::new(1.5, Color32::from_rgb(0xE8, 0xE8, 0xEC));
            ui.painter().line_segment([Pos2::new(pc.x - 4.0, pc.y), Pos2::new(pc.x + 4.0, pc.y)], p_stroke);
            ui.painter().line_segment([Pos2::new(pc.x, pc.y - 4.0), Pos2::new(pc.x, pc.y + 4.0)], p_stroke);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((btn_rect.min.x + 27.0).round(), btn_rect.center().y.round()),
                btn_lbl,
                11.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                btn_bg,
            );
        }
        y += 40.0;

        // 3. 4-column grid of 9 mask presets (`Split`, `Filmstrip`, `Circle`, `Rectangle`, `Stars`, `Heart`, `Text`, `Brush`, `Pen`).
        for (idx, &(label, is_pro)) in VIDEO_MASK_PRESETS.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let tx = (left_x + (col as f32) * (tile_sz + col_gap)).round();
            let ty = (y + (row as f32) * (tile_sz + row_gap)).round();
            let tile_rect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_sz));
            let is_sel = selected == Some(idx);

            let hit = tile_rect.intersect(scroll_rect);
            let mut hovered = false;
            if hit.is_positive() {
                let resp = ui.interact(hit, egui::Id::NULL.with(("ed_vmask_tile", idx)), Sense::click());
                hovered = resp.hovered();
                if hovered && enabled {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() && enabled {
                    selected = if is_sel { None } else { Some(idx) };
                    ui.ctx().data_mut(|d| d.insert_temp(sel_id, selected));
                }
            }

            let card_bg = if is_sel {
                Color32::from_rgb(0x32, 0x36, 0x38)
            } else if hovered && enabled {
                Color32::from_rgb(0x33, 0x33, 0x36)
            } else {
                Color32::from_rgb(0x2C, 0x2C, 0x2E)
            };
            ui.painter().rect_filled(tile_rect, CornerRadius::same(8), card_bg);
            if is_sel {
                ui.painter().rect_stroke(
                    tile_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }

            // Crisp vector mask glyph (`#525256` muted matching CapCut dimmed tiles, brighter when selected).
            let glyph_c = if is_sel {
                rgb(EditorPalette::BRAND_CYAN)
            } else if enabled && hovered {
                Color32::from_rgb(0x90, 0x90, 0x98)
            } else {
                Color32::from_rgb(0x52, 0x52, 0x56)
            };
            paint_mask_glyph(ui.painter(), tile_rect.center(), idx, glyph_c);

            // Tiny dimmed Pro diamond badge at top-left for `Brush` and `Pen`.
            if is_pro {
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(tile_rect.min.x + 3.0, tile_rect.min.y + 3.0), Vec2::splat(11.0)),
                    uv,
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, if is_sel { 255 } else { 95 }),
                );
            }

            // Label centered below tile.
            let lbl_c = if is_sel {
                rgb(EditorPalette::BRAND_CYAN)
            } else if enabled && hovered {
                Color32::from_rgb(0x9E, 0x9E, 0xA6)
            } else {
                Color32::from_rgb(0x56, 0x56, 0x5B)
            };
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(tile_rect.center().x.round(), (tile_rect.max.y + 11.0).round()),
                label,
                10.5,
                CtWeight::Regular,
                lbl_c,
                panel_bg,
            );
        }
        if selected.is_some() {
            y += (rows as f32) * (tile_sz + row_gap) + 8.0;
            render_mask_settings_and_track(
                ui,
                state,
                scroll_rect,
                left_x,
                right_x,
                content_w,
                &mut y,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
                enabled,
                feedback,
            );
        }
    });
}

/// Paints crisp CapCut 9.9-matched vector outline glyphs inside each `52×52` mask tile.
fn paint_mask_glyph(painter: &egui::Painter, center: Pos2, idx: usize, color: Color32) {
    let frame = Rect::from_center_size(center, Vec2::splat(26.0));
    let s = Stroke::new(1.5, color);
    if idx != 6 {
        painter.rect_stroke(frame, CornerRadius::same(2), s, StrokeKind::Inside);
    }
    match idx {
        // 0: Split — horizontal center divider
        0 => {
            painter.line_segment([Pos2::new(frame.min.x, center.y), Pos2::new(frame.max.x, center.y)], s);
        }
        // 1: Filmstrip — two inner horizontal bars
        1 => {
            painter.line_segment([Pos2::new(frame.min.x, center.y - 5.0), Pos2::new(frame.max.x, center.y - 5.0)], s);
            painter.line_segment([Pos2::new(frame.min.x, center.y + 5.0), Pos2::new(frame.max.x, center.y + 5.0)], s);
        }
        // 2: Circle
        2 => {
            painter.circle_stroke(center, 7.5, s);
        }
        // 3: Rectangle
        3 => {
            painter.rect_stroke(Rect::from_center_size(center, Vec2::new(16.0, 12.0)), CornerRadius::same(1), s, StrokeKind::Inside);
        }
        // 4: Stars (5-point outline)
        4 => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 8.5 } else { 3.6 };
                pts.push(Pos2::new(center.x + ang.cos() * r, center.y + ang.sin() * r));
            }
            for i in 0..10 {
                painter.line_segment([pts[i], pts[(i + 1) % 10]], s);
            }
        }
        // 5: Heart outline
        5 => {
            let pts = [
                Pos2::new(center.x, center.y + 7.0),
                Pos2::new(center.x - 7.0, center.y),
                Pos2::new(center.x - 7.0, center.y - 4.0),
                Pos2::new(center.x - 3.5, center.y - 6.5),
                Pos2::new(center.x, center.y - 3.5),
                Pos2::new(center.x + 3.5, center.y - 6.5),
                Pos2::new(center.x + 7.0, center.y - 4.0),
                Pos2::new(center.x + 7.0, center.y),
            ];
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], s);
            }
        }
        // 6: Text (`T` outline)
        6 => {
            let t_stroke = Stroke::new(2.0, color);
            painter.line_segment([Pos2::new(center.x - 9.0, center.y - 9.0), Pos2::new(center.x + 9.0, center.y - 9.0)], t_stroke);
            painter.line_segment([Pos2::new(center.x - 9.0, center.y - 9.0), Pos2::new(center.x - 9.0, center.y - 5.0)], t_stroke);
            painter.line_segment([Pos2::new(center.x + 9.0, center.y - 9.0), Pos2::new(center.x + 9.0, center.y - 5.0)], t_stroke);
            painter.line_segment([Pos2::new(center.x, center.y - 9.0), Pos2::new(center.x, center.y + 10.0)], t_stroke);
            painter.line_segment([Pos2::new(center.x - 4.0, center.y + 10.0), Pos2::new(center.x + 4.0, center.y + 10.0)], t_stroke);
        }
        // 7: Brush (diagonal brush + tip)
        7 => {
            painter.line_segment([Pos2::new(center.x + 7.0, center.y - 7.0), Pos2::new(center.x - 1.0, center.y + 1.0)], Stroke::new(2.2, color));
            painter.circle_stroke(Pos2::new(center.x - 4.0, center.y + 4.0), 3.6, s);
        }
        // 8: Pen (fountain nib outline)
        _ => {
            let pts = [
                Pos2::new(center.x - 6.0, center.y - 6.0),
                Pos2::new(center.x + 5.0, center.y - 1.0),
                Pos2::new(center.x + 1.0, center.y + 5.0),
            ];
            for i in 0..3 {
                painter.line_segment([pts[i], pts[(i + 1) % 3]], s);
            }
            painter.line_segment([Pos2::new(center.x - 6.0, center.y - 6.0), center], s);
            painter.circle_filled(Pos2::new(center.x + 1.5, center.y + 1.5), 1.4, color);
        }
    }
}

/// Exact CapCut 9.9 `Video > Remove BG` collapsible sections.
#[cfg(test)]
const VIDEO_REMOVE_BG_SECTIONS: [VideoBasicSectionSpec; 3] = [
    VideoBasicSectionSpec { label: "Auto removal", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: false, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Custom removal", default_checked: false, has_help: false, badge: BasicBadge::None, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "Chroma key", default_checked: false, has_help: false, badge: BasicBadge::None, has_caret: true, right: BasicRight::ResetAndKeyframe },
];

/// Renders CapCut `10.0.0.4298` `Video > Remove BG > Auto removal` (`capcut_remove_bg_1.qml`
/// `aiMattingGroup`: `12×12` cyan checkbox with `"Hide"` hover tooltip, `"Auto removal"`, purple
/// Pro diamond badge, and right-aligned integer `"Processing XX%"` progress summary).
/// Returns `true` when `Auto removal` is checked so the caller can reveal `Stroke ▾` conditionally.
#[allow(clippy::too_many_arguments)]
fn render_auto_removal_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    auto_removal_phase: Option<::timeline::AutoRemovalPhase>,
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
) -> bool {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let chk_state = state
        .auto_removal_inspector_summary()
        .unwrap_or(timeline::UniformScaleCheckState::Unchecked);
    let mut is_checked = chk_state == timeline::UniformScaleCheckState::Checked;

    let row_h = 40.0;
    let row_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, row_h));
    let cy = row_rect.center().y.round();

    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (cy - 6.0).round()), Vec2::splat(12.0));
    let chk_hit = chk_rect.expand(4.0).intersect(scroll_rect);
    let chk_resp = if chk_hit.is_positive() {
        Some(ui.interact(chk_hit, egui::Id::NULL.with("ed_vremovebg_auto_chk"), Sense::click()))
    } else {
        None
    };
    let chk_hovered = chk_resp.as_ref().is_some_and(egui::Response::hovered);
    if chk_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if let Some(ref resp) = chk_resp {
        if is_checked {
            resp.clone().on_hover_text("Hide");
        }
    }

    // Paint 12×12 CapCut section checkbox (`#00C1CD` cyan fill + dark check when active).
    if is_checked {
        let fill = rgb(EditorPalette::BRAND_CYAN);
        ui.painter().rect_filled(chk_rect, CornerRadius::same(2), fill);
        let st = Stroke::new(1.5, Color32::from_rgb(0x11, 0x12, 0x14));
        ui.painter().line_segment(
            [
                Pos2::new(chk_rect.min.x + 2.8, chk_rect.center().y + 0.3),
                Pos2::new(chk_rect.min.x + 5.1, chk_rect.max.y - 3.0),
            ],
            st,
        );
        ui.painter().line_segment(
            [
                Pos2::new(chk_rect.min.x + 5.1, chk_rect.max.y - 3.0),
                Pos2::new(chk_rect.max.x - 2.6, chk_rect.min.y + 3.0),
            ],
            st,
        );
    } else {
        let stroke_col = if chk_hovered {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0x76, 0x76, 0x7E)
        };
        ui.painter().rect_stroke(
            chk_rect,
            CornerRadius::same(2),
            Stroke::new(1.2, stroke_col),
            StrokeKind::Inside,
        );
    }

    if chk_resp.is_some_and(|r| r.clicked()) {
        let next = !is_checked;
        if state.set_auto_removal_enabled(next) {
            is_checked = next;
            feedback.pause_playback = true;
            feedback.action = Some(crate::video_transform_ui::VideoBasicAction::ToggleAutoRemoval(
                next,
            ));
        }
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl = ::timeline::AUTO_REMOVAL_LABEL;
    let lbl_w = cleartype_text.measure_width(ui, lbl, 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, cy),
        lbl,
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    let badge_x = (lbl_x + lbl_w + 5.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (cy - 6.5).round()), Vec2::splat(13.0)),
        uv,
        Color32::WHITE,
    );

    // Right-aligned live CapCut summary (`"Queued for processing"` / `"Processing 13%"`..`"Processing 99%"`).
    let summary_text = ::timeline::format_auto_removal_summary(auto_removal_phase);
    if !summary_text.is_empty() {
        let summary_col = Color32::from_rgb(0x8E, 0x8E, 0x95);
        let sw = cleartype_text.measure_width(
            ui,
            &summary_text,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
        let min_x = (badge_x + 18.0).round();
        let sx = (right_x - sw).max(min_x).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sx, cy),
            &summary_text,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
    }

    *y += row_h;
    is_checked
}

/// Renders CapCut `10.2.0.4372` Sticker Inspector `Tracking` tab (`Motion tracking`),
/// CapCut `10.2.0.4372` Sticker Inspector `Tracking` tab (`TrackerSettingsBaseView.qml` + `en.po`):
/// - `PanelSettingsGroup` header: checkbox + `"Tracking"` (`track_p_c`) + right-aligned `↺` Reset
/// - 2-card `VEGridView` (`62×69`, `16px` gap): `"None"` (`⊘`) | `"Motion tracking"` (`sport_track`)
/// - When `Motion tracking` is selected:
///   - `"Direction"` (`Both` / `Forward` / `Backward`, matching `TrackerSettingsBaseView.qml:182`)
///   - `"Scale"` switch (`zoom_follow_selected_object_zoom`)
///   - `"Distance"` switch (`distance_follow_selected_object_adjust_distance`)
///   - `"Start"` / `"Restart"` CTA button (`start_tracking_pc` / `retrace_tracking`)
#[allow(clippy::too_many_arguments)]
fn render_sticker_tracking_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let left_x = (body_rect.min.x + 12.0).round();
    let right_x = (body_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);

    let (enabled, dir_idx, applied, track_scale, track_dist) = state.selected_timeline_clip().map_or(
        (false, 0usize, false, true, true),
        |c| {
            let (ts, td) = c
                .meta
                .sticker_meta
                .as_ref()
                .map_or((true, true), |sm| (sm.tracking_scale, sm.tracking_distance));
            (
                c.meta.basic_fx.camera_tracking_enabled,
                c.meta.basic_fx.camera_tracking_target_idx.min(2),
                c.meta.basic_fx.camera_tracking_applied,
                ts,
                td,
            )
        },
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        let mut y = (body_rect.min.y + 16.0).round();
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        let primary = rgb(EditorPalette::TEXT_PRIMARY);
        let secondary = rgb(EditorPalette::TEXT_SECONDARY);

        // 1. Header row: checkbox + `Tracking` (`track_p_c`) + right-aligned `↺` Reset icon.
        let hdr_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 22.0));
        let toggle_r = Rect::from_min_size(Pos2::new(left_x, (y + 4.0).round()), Vec2::splat(14.0));
        let hdr_hit = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new((content_w - 28.0).max(80.0), 22.0));
        let toggle_resp = ui.interact(
            hdr_hit,
            egui::Id::NULL.with("ed_stk_track_toggle"),
            Sense::click(),
        );
        if toggle_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect(
            toggle_r,
            CornerRadius::same(3),
            if enabled { cyan } else { Color32::from_rgb(0x2F, 0x2F, 0x34) },
            Stroke::new(
                1.0,
                if enabled { cyan } else { Color32::from_rgb(0x52, 0x52, 0x5A) },
            ),
            StrokeKind::Inside,
        );
        if enabled {
            let c = toggle_r.center();
            let st = Stroke::new(1.5, Color32::from_rgb(0x0E, 0x16, 0x18));
            ui.painter().line_segment([Pos2::new(c.x - 3.2, c.y), Pos2::new(c.x - 0.8, c.y + 2.6)], st);
            ui.painter().line_segment([Pos2::new(c.x - 0.8, c.y + 2.6), Pos2::new(c.x + 3.4, c.y - 2.6)], st);
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(toggle_r.max.x + 8.0, hdr_r.center().y.round()),
            "Tracking",
            12.0,
            CtWeight::SemiBold,
            primary,
            panel_bg,
        );
        if toggle_resp.clicked() {
            let prev = state.timeline_clips.clone();
            let next = !enabled;
            let sel_ids = state.selected_timeline_clip_ids_effective();
            for clip in &mut state.timeline_clips {
                if sel_ids.contains(&clip.id) {
                    clip.meta.basic_fx.camera_tracking_enabled = next;
                    if !next {
                        clip.meta.basic_fx.camera_tracking_applied = false;
                    }
                }
            }
            state.record_timeline_undo_snapshot(prev);
        }

        if enabled || applied {
            let reset_r = Rect::from_min_size(
                Pos2::new((right_x - 18.0).round(), (hdr_r.center().y - 9.0).round()),
                Vec2::splat(18.0),
            );
            let reset_resp = ui
                .interact(reset_r, egui::Id::NULL.with("ed_stk_track_reset"), Sense::click())
                .on_hover_text("Reset");
            if reset_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().image(
                editor_icons.insp_reset.id(),
                reset_r,
                uv,
                if reset_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xC8, 0xC8, 0xCE) },
            );
            if reset_resp.clicked() {
                let prev = state.timeline_clips.clone();
                let sel_ids = state.selected_timeline_clip_ids_effective();
                for clip in &mut state.timeline_clips {
                    if sel_ids.contains(&clip.id) {
                        clip.meta.basic_fx.camera_tracking_enabled = false;
                        clip.meta.basic_fx.camera_tracking_applied = false;
                        clip.meta.basic_fx.camera_tracking_target_idx = 0;
                        clip.meta.basic_fx.camera_tracking_roi = [0.5, 0.42, 0.26, 0.30];
                        if let Some(ref mut sm) = clip.meta.sticker_meta {
                            sm.tracking_scale = true;
                            sm.tracking_distance = true;
                        }
                    }
                }
                state.record_timeline_undo_snapshot(prev);
            }
        }
        y += 32.0;

        // 2. CapCut `TrackerSettingsBaseView.qml` `trackTypeView`: `None` | `Motion tracking` tiles.
        let tile_w = 62.0_f32;
        let tile_box_h = 48.0_f32;
        let tile_gap = 16.0_f32;
        for (idx, tile_label) in ["None", "Motion tracking"].iter().enumerate() {
            let tx = (left_x + (idx as f32) * (tile_w + tile_gap)).round();
            let box_r = Rect::from_min_size(Pos2::new(tx, y), Vec2::new(tile_w, tile_box_h));
            let hit_r = Rect::from_min_size(Pos2::new(tx, y), Vec2::new(tile_w, tile_box_h + 20.0));
            let resp = ui.interact(
                hit_r,
                egui::Id::NULL.with(("ed_stk_track_type", idx)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let selected = (idx == 0 && !enabled) || (idx == 1 && enabled);
            let bg = Color32::from_rgb(0x2C, 0x2C, 0x31);
            let border = if selected {
                Stroke::new(1.5, cyan)
            } else if resp.hovered() {
                Stroke::new(1.0, Color32::from_rgb(0x52, 0x52, 0x5C))
            } else {
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40))
            };
            ui.painter().rect(box_r, CornerRadius::same(6), bg, border, StrokeKind::Inside);
            let c = box_r.center();
            let icon_col = if selected { cyan } else { Color32::from_rgb(0xB8, 0xB8, 0xC2) };
            if idx == 0 {
                // `None` (`⊘`)
                ui.painter().circle_stroke(c, 9.0, Stroke::new(1.5, icon_col));
                ui.painter().line_segment(
                    [Pos2::new(c.x - 6.2, c.y - 6.2), Pos2::new(c.x + 6.2, c.y + 6.2)],
                    Stroke::new(1.5, icon_col),
                );
            } else {
                // `Motion tracking` (`track_motion.svg` target reticle)
                let r = 9.0_f32;
                let arm = 4.0_f32;
                let st = Stroke::new(1.5, icon_col);
                for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let corner = Pos2::new(c.x + sx * r, c.y + sy * r);
                    ui.painter().line_segment([corner, Pos2::new(corner.x - sx * arm, corner.y)], st);
                    ui.painter().line_segment([corner, Pos2::new(corner.x, corner.y - sy * arm)], st);
                }
                ui.painter().circle_filled(c, 2.2, icon_col);
            }
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(box_r.center().x, (box_r.max.y + 10.0).round()),
                tile_label,
                9.5,
                if selected { CtWeight::Medium } else { CtWeight::Regular },
                if selected { cyan } else { secondary },
                panel_bg,
            );
            if resp.clicked() {
                let want_enabled = idx == 1;
                if want_enabled != enabled {
                    let prev = state.timeline_clips.clone();
                    let sel_ids = state.selected_timeline_clip_ids_effective();
                    for clip in &mut state.timeline_clips {
                        if sel_ids.contains(&clip.id) {
                            clip.meta.basic_fx.camera_tracking_enabled = want_enabled;
                            if !want_enabled {
                                clip.meta.basic_fx.camera_tracking_applied = false;
                            }
                        }
                    }
                    state.record_timeline_undo_snapshot(prev);
                }
            }
        }
        y += tile_box_h + 32.0;

        if !enabled {
            return;
        }

        // 3. `Direction` (`Both` / `Forward` / `Backward`, exact `TrackerSettingsBaseView.qml:182` order).
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (y + 10.0).round()),
            "Direction",
            11.0,
            CtWeight::Regular,
            primary,
            panel_bg,
        );
        y += 24.0;
        let dirs = ["Both", "Forward", "Backward"];
        let gap = 6.0;
        let btn_w = ((content_w - gap * 2.0) / 3.0).max(48.0);
        for (i, label) in dirs.iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new((left_x + (i as f32) * (btn_w + gap)).round(), y),
                Vec2::new(btn_w.round(), 24.0),
            );
            let resp = ui.interact(br, egui::Id::NULL.with(("ed_stk_track_dir", i)), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let active = dir_idx == i;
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
            ui.painter().rect(br, CornerRadius::same(5), bg, border, StrokeKind::Inside);
            cleartype_text.paint_center_w(
                ui,
                br.center(),
                label,
                11.0,
                if active { CtWeight::Medium } else { CtWeight::Regular },
                if active { cyan } else { primary },
                bg,
            );
            if resp.clicked() {
                let sel_ids = state.selected_timeline_clip_ids_effective();
                for clip in &mut state.timeline_clips {
                    if sel_ids.contains(&clip.id) {
                        clip.meta.basic_fx.camera_tracking_enabled = true;
                        clip.meta.basic_fx.camera_tracking_target_idx = i;
                    }
                }
            }
        }
        y += 38.0;

        // 4. `Scale` & `Distance` toggles (`TrackerSettingsBaseView.qml:197-225`).
        for (row_idx, (row_label, checked_val)) in
            [("Scale", track_scale), ("Distance", track_dist)].into_iter().enumerate()
        {
            let cy = (y + 11.0).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, cy),
                row_label,
                11.0,
                CtWeight::Regular,
                primary,
                panel_bg,
            );
            let sw_r = Rect::from_min_size(
                Pos2::new((right_x - 32.0).round(), (cy - 8.0).round()),
                Vec2::new(32.0, 16.0),
            );
            let sw_resp = ui.interact(
                sw_r,
                egui::Id::NULL.with(("ed_stk_track_sw", row_idx)),
                Sense::click(),
            );
            if sw_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let sw_bg = if checked_val {
                cyan
            } else {
                Color32::from_rgb(0x44, 0x44, 0x4A)
            };
            ui.painter().rect_filled(sw_r, CornerRadius::same(8), sw_bg);
            let knob_x = if checked_val {
                sw_r.max.x - 8.0
            } else {
                sw_r.min.x + 8.0
            };
            ui.painter()
                .circle_filled(Pos2::new(knob_x, sw_r.center().y), 6.0, Color32::WHITE);
            if sw_resp.clicked() {
                let next_v = !checked_val;
                let sel_ids = state.selected_timeline_clip_ids_effective();
                for clip in &mut state.timeline_clips {
                    if sel_ids.contains(&clip.id)
                        && let Some(ref mut sm) = clip.meta.sticker_meta
                    {
                        if row_idx == 0 {
                            sm.tracking_scale = next_v;
                        } else {
                            sm.tracking_distance = next_v;
                        }
                    }
                }
            }
            y += 32.0;
        }
        y += 6.0;

        // 5. Primary `Start` / `Restart` button (`start_tracking_pc` / `retrace_tracking`).
        let cta_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 28.0));
        let cta_resp = ui.interact(
            cta_r,
            egui::Id::NULL.with("ed_stk_track_start"),
            Sense::click(),
        );
        if cta_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cta_bg = if applied {
            if cta_resp.hovered() {
                Color32::from_rgb(0x3A, 0x3A, 0x40)
            } else {
                Color32::from_rgb(0x30, 0x30, 0x36)
            }
        } else if cta_resp.hovered() {
            rgb(EditorPalette::BRAND_CYAN_HOVER)
        } else {
            cyan
        };
        let cta_fg = if applied {
            primary
        } else {
            Color32::from_rgb(0x0E, 0x16, 0x18)
        };
        ui.painter().rect_filled(cta_r, CornerRadius::same(6), cta_bg);
        cleartype_text.paint_center_w(
            ui,
            cta_r.center(),
            if applied { "Restart" } else { "Start" },
            11.5,
            CtWeight::SemiBold,
            cta_fg,
            cta_bg,
        );
        if cta_resp.clicked() {
            let prev = state.timeline_clips.clone();
            let sel_ids = state.selected_timeline_clip_ids_effective();
            for clip in &mut state.timeline_clips {
                if sel_ids.contains(&clip.id) {
                    clip.meta.basic_fx.camera_tracking_enabled = true;
                    clip.meta.basic_fx.camera_tracking_applied = true;
                }
            }
            state.record_timeline_undo_snapshot(prev);
        }
    });
}

/// Exact CapCut 9.9 `Video > Basic` collapsible section stack below `Transform`.
#[cfg(test)]
const VIDEO_BASIC_SECTIONS: [VideoBasicSectionSpec; 17] = [
    VideoBasicSectionSpec { label: "Blend", default_checked: true, has_help: false, badge: BasicBadge::None, has_caret: true, right: BasicRight::ResetAndKeyframe },
    VideoBasicSectionSpec { label: "Stabilize", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Enhance quality", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Reduce image noise", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Optical flow", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::ApplyToAll },
    VideoBasicSectionSpec { label: "AI remove", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "AI expand", default_checked: false, has_help: false, badge: BasicBadge::Free, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "AI remix", default_checked: false, has_help: false, badge: BasicBadge::TryFree, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "Eye contact", default_checked: false, has_help: true, badge: BasicBadge::Free, has_caret: false, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Lip sync", default_checked: false, has_help: false, badge: BasicBadge::TryFree, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Relight", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::KeyframeOnly },
    VideoBasicSectionSpec { label: "Auto reframe", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "Remove flickers", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::None },
    VideoBasicSectionSpec { label: "AI movement", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "Camera tracking", default_checked: false, has_help: false, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "Motion blur", default_checked: false, has_help: true, badge: BasicBadge::Pro, has_caret: true, right: BasicRight::ResetMuted },
    VideoBasicSectionSpec { label: "Canvas", default_checked: true, has_help: false, badge: BasicBadge::None, has_caret: true, right: BasicRight::ApplyToAll },
];

/// CapCut 10.0 top Video/Photo Inspector tabs:
/// - Single Video (`f_032`): all 6 tabs (`Video | Audio | Speed | Animation | Adjust | AI stylize`)
/// - Single Photo (`f_078`/`f_082`/`f_100`): 4 tabs (`Video | Animation | Adjust | AI stylize` — NO `Audio`/`Speed`)
/// - Multi Video: 4 tabs (`Video | Audio | Speed | Adjust`)
/// - Multi Photo: 2 tabs (`Video | Adjust`).
pub fn visible_video_inspector_tabs_for_kind(
    multi_select: bool,
    is_photo: bool,
) -> &'static [VideoInspectorTab] {
    match (multi_select, is_photo) {
        (false, false) => &VideoInspectorTab::ALL,
        (false, true) => &[
            VideoInspectorTab::Video,
            VideoInspectorTab::Animation,
            VideoInspectorTab::Adjust,
            VideoInspectorTab::Ai,
        ],
        (true, false) => &[
            VideoInspectorTab::Video,
            VideoInspectorTab::Audio,
            VideoInspectorTab::Speed,
            VideoInspectorTab::Adjust,
        ],
        (true, true) => &[VideoInspectorTab::Video, VideoInspectorTab::Adjust],
    }
}

/// CapCut 10.0 top Video Inspector tabs (non-Photo convenience helper).
#[cfg(test)]
pub fn visible_video_inspector_tabs(multi_select: bool) -> &'static [VideoInspectorTab] {
    visible_video_inspector_tabs_for_kind(multi_select, false)
}

/// CapCut 10.0 `Video` sub-tab bar: single selection shows `[Basic, Remove BG, Mask, Retouch]`,
/// whereas multi-clip selection shows `[Basic, Retouch]` (50%/50% segmented bar).
pub fn visible_video_basic_sub_tabs(multi_select: bool) -> &'static [VideoBasicSubTab] {
    if multi_select {
        &[VideoBasicSubTab::Basic, VideoBasicSubTab::Retouch]
    } else {
        &VideoBasicSubTab::ALL
    }
}

#[cfg(test)]
mod tests {
    use super::{
        visible_video_basic_sub_tabs, visible_video_inspector_tabs, BasicBadge, BasicRight,
        VideoBasicSubTab, VideoInspectorTab, VIDEO_BASIC_SECTIONS, VIDEO_MASK_PRESETS,
        VIDEO_REMOVE_BG_SECTIONS,
    };

    #[test]
    fn video_basic_sections_match_capcut_rea_order_and_badges() {
        assert_eq!(VIDEO_BASIC_SECTIONS.len(), 17);
        assert_eq!(VIDEO_BASIC_SECTIONS[0].label, "Blend");
        assert!(VIDEO_BASIC_SECTIONS[0].default_checked);
        assert_eq!(VIDEO_BASIC_SECTIONS[0].right, BasicRight::ResetAndKeyframe);
        assert_eq!(VIDEO_BASIC_SECTIONS[6].label, "AI expand");
        assert_eq!(VIDEO_BASIC_SECTIONS[6].badge, BasicBadge::Free);
        assert_eq!(VIDEO_BASIC_SECTIONS[7].label, "AI remix");
        assert_eq!(VIDEO_BASIC_SECTIONS[7].badge, BasicBadge::TryFree);
        assert_eq!(VIDEO_BASIC_SECTIONS[8].label, "Eye contact");
        assert!(VIDEO_BASIC_SECTIONS[8].has_help);
        assert!(!VIDEO_BASIC_SECTIONS[8].has_caret);
        assert_eq!(VIDEO_BASIC_SECTIONS[15].label, "Motion blur");
        assert!(VIDEO_BASIC_SECTIONS[15].has_help);
        assert_eq!(VIDEO_BASIC_SECTIONS[16].label, "Canvas");
        assert!(VIDEO_BASIC_SECTIONS[16].default_checked);
        assert_eq!(VIDEO_BASIC_SECTIONS[16].right, BasicRight::ApplyToAll);

        assert_eq!(VIDEO_REMOVE_BG_SECTIONS.len(), 3);
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[0].label, "Auto removal");
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[0].badge, BasicBadge::Pro);
        assert!(!VIDEO_REMOVE_BG_SECTIONS[0].has_caret);
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[1].label, "Custom removal");
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[1].right, BasicRight::ResetMuted);
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[2].label, "Chroma key");
        assert_eq!(VIDEO_REMOVE_BG_SECTIONS[2].right, BasicRight::ResetAndKeyframe);

        assert_eq!(VIDEO_MASK_PRESETS.len(), 9);
        assert_eq!(VIDEO_MASK_PRESETS[0], ("Split", false));
        assert_eq!(VIDEO_MASK_PRESETS[6], ("Text", false));
        assert_eq!(VIDEO_MASK_PRESETS[7], ("Brush", true));
        assert_eq!(VIDEO_MASK_PRESETS[8], ("Pen", true));

        // Multi-clip selection hides `Animation`/`AI` and `Remove BG`/`Mask` (CapCut 10.0 REA).
        assert_eq!(visible_video_inspector_tabs(false).len(), 6);
        assert_eq!(
            visible_video_inspector_tabs(true),
            &[
                VideoInspectorTab::Video,
                VideoInspectorTab::Audio,
                VideoInspectorTab::Speed,
                VideoInspectorTab::Adjust,
            ]
        );
        // Photo selection hides `Audio` & `Speed` (4 tabs: Video | Animation | Adjust | AI stylize).
        assert_eq!(
            super::visible_video_inspector_tabs_for_kind(false, true),
            &[
                VideoInspectorTab::Video,
                VideoInspectorTab::Animation,
                VideoInspectorTab::Adjust,
                VideoInspectorTab::Ai,
            ]
        );
        assert_eq!(
            super::visible_video_inspector_tabs_for_kind(true, true),
            &[VideoInspectorTab::Video, VideoInspectorTab::Adjust]
        );
        assert_eq!(visible_video_basic_sub_tabs(false).len(), 4);
        assert_eq!(
            visible_video_basic_sub_tabs(true),
            &[VideoBasicSubTab::Basic, VideoBasicSubTab::Retouch]
        );
    }
}
