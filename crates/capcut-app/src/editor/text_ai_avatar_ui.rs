//! CapCut 10.0 `Text > AI avatars [◆]` Inspector tab (`text_ai_avatar_ui.rs`).
//!
//! Renders the 2-step wizard `(1) Choose avatar — (2) Add speech`, collapsible `AI avatar`
//! section with 21 category pills & wrap drawer, 3-column avatar cards, `My avatars > Create`,
//! `Frame` & `Background` sections, and live Player avatar composition.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use capcut_core::editor::{AiAvatarPanelMetrics, EditorPalette};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use timeline::{
    AI_AVATAR_BG_COLORS, AI_AVATAR_BG_IMAGES, AI_AVATAR_CATEGORIES, AI_AVATAR_PRESETS,
    AiAvatarBackground, AiAvatarBgImageSpec, AiAvatarCategory, AiAvatarFrameMode,
    AiAvatarPresetSpec, CustomAiAvatarSource, EditorWorkspaceState, TEXT_TO_SPEECH_VOICES,
    filter_ai_avatars_by_category, find_ai_avatar, find_ai_avatar_bg_image, find_tts_voice,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};

use super::text_effects_ui::{paint_drawer_chevron, paint_star_glyph};
use super::EditorUiState;

/// Active step inside CapCut 10.0 `AI avatars` wizard (`ins_001.png`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AiAvatarWizardStep {
    #[default]
    ChooseAvatar,
    AddSpeech,
}

/// Persistent ephemeral UI state for CapCut 10.0 `Text > AI avatars`.
#[derive(Clone)]
pub(super) struct TextAiAvatarUiState {
    pub step: AiAvatarWizardStep,
    pub ai_avatar_expanded: bool,
    pub active_category: AiAvatarCategory,
    pub category_scroll_x: f32,
    pub category_drawer_open: bool,
    pub grid_expanded: bool,
    pub frame_expanded: bool,
    pub bg_expanded: bool,
    pub bg_colors_expanded: bool,
    pub bg_images_expanded: bool,
    pub bg_custom_color_open: bool,
    pub custom_bg_rgb: [u8; 3],
    pub notice_modal_open: bool,
    pub video_wizard_open: bool,
    pub video_wizard_step: u8,
    pub video_wizard_terms_accepted: bool,
    pub video_wizard_consent_checked: bool,
    pub video_wizard_tutorial_playing: bool,
    pub video_wizard_avatar_name: String,
    pub video_wizard_path: String,
    pub downloaded_ids: HashSet<String>,
    pub grid_scroll_y: f32,
    pub speech_scroll_y: f32,
}

impl Default for TextAiAvatarUiState {
    fn default() -> Self {
        Self {
            step: AiAvatarWizardStep::ChooseAvatar,
            ai_avatar_expanded: true,
            active_category: AiAvatarCategory::Trending,
            category_scroll_x: 0.0,
            category_drawer_open: false,
            grid_expanded: false,
            frame_expanded: false,
            bg_expanded: false,
            bg_colors_expanded: false,
            bg_images_expanded: false,
            bg_custom_color_open: false,
            custom_bg_rgb: [0x2B, 0x8F, 0x9E],
            notice_modal_open: false,
            video_wizard_open: false,
            video_wizard_step: 0,
            video_wizard_terms_accepted: false,
            video_wizard_consent_checked: true,
            video_wizard_tutorial_playing: false,
            video_wizard_avatar_name: String::new(),
            video_wizard_path: String::new(),
            downloaded_ids: HashSet::new(),
            grid_scroll_y: 0.0,
            speech_scroll_y: 0.0,
        }
    }
}

/// Temp storage ID for `TextAiAvatarUiState` (exposed for deterministic UI tests).
pub(super) fn text_ai_avatar_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_cap_text_ai_avatar_ui_state")
}

/// Renders CapCut 10.0 `Text > AI avatars` tab body inside `body_rect`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_caption_ai_avatar_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let pad_x = 14.0;
    let left_x = (body_rect.min.x + pad_x).round();
    let right_x = (body_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(160.0);

    let st_id = text_ai_avatar_ui_state_id();
    let mut av_st = ui
        .ctx()
        .data(|d| d.get_temp::<TextAiAvatarUiState>(st_id))
        .unwrap_or_default();

    // 1. Top 2-step wizard bar (`(1) Choose avatar  —  (2) Add speech`, `ins_001.png`).
    let step_y = (body_rect.min.y + 14.0).round();
    let s1_active = av_st.step == AiAvatarWizardStep::ChooseAvatar;
    let s2_active = av_st.step == AiAvatarWizardStep::AddSpeech;
    let cyan = rgb(EditorPalette::BRAND_CYAN);

    let s1_r = Rect::from_min_size(Pos2::new(left_x, step_y), Vec2::new(116.0, 20.0));
    let s1_resp = ui.interact(s1_r, egui::Id::NULL.with("ed_av_step1"), Sense::click());
    if s1_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_step_badge(ui, cleartype_text, s1_r.min, "1", "Choose avatar", s1_active, panel_bg);
    if s1_resp.clicked() {
        av_st.step = AiAvatarWizardStep::ChooseAvatar;
    }

    let line_x0 = s1_r.max.x + 8.0;
    let line_x1 = line_x0 + 22.0;
    ui.painter().line_segment(
        [
            Pos2::new(line_x0, s1_r.center().y),
            Pos2::new(line_x1, s1_r.center().y),
        ],
        Stroke::new(1.0, Color32::from_rgb(0x4A, 0x4A, 0x52)),
    );

    let s2_r = Rect::from_min_size(Pos2::new(line_x1 + 10.0, step_y), Vec2::new(100.0, 20.0));
    let s2_resp = ui.interact(s2_r, egui::Id::NULL.with("ed_av_step2"), Sense::click());
    if s2_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_step_badge(ui, cleartype_text, s2_r.min, "2", "Add speech", s2_active, panel_bg);
    if s2_resp.clicked() {
        av_st.step = AiAvatarWizardStep::AddSpeech;
        av_st.category_drawer_open = false;
        ensure_selected_avatar_voice(state);
    }

    let sep_y = (step_y + 28.0).round();
    ui.painter().line_segment(
        [Pos2::new(left_x, sep_y), Pos2::new(right_x, sep_y)],
        Stroke::new(1.0, Color32::from_rgb(0x2C, 0x2C, 0x30)),
    );

    // Reserve fixed footer bar (`Next` / `Generate` CTA, `ins_001.png`).
    let footer_h = 40.0_f32;
    let footer_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, (body_rect.max.y - footer_h).round()),
        body_rect.max,
    );

    let content_top = sep_y + 10.0;
    if av_st.step == AiAvatarWizardStep::ChooseAvatar {
        // Collapsible `AI avatar` section header (`ins_001.png`).
        let hdr_r = Rect::from_min_size(Pos2::new(left_x, content_top), Vec2::new(92.0, 20.0));
        let hdr_resp = ui.interact(hdr_r, egui::Id::NULL.with("ed_av_sec_hdr"), Sense::click());
        if hdr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let lbl_col = if av_st.ai_avatar_expanded || hdr_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD2, 0xD2, 0xD8)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, hdr_r.center().y),
            "AI avatar",
            12.0,
            CtWeight::SemiBold,
            lbl_col,
            panel_bg,
        );
        let tw = cleartype_text.measure_width(ui, "AI avatar", 12.0, CtWeight::SemiBold, lbl_col, panel_bg);
        paint_solid_triangle_toggle(
            ui.painter(),
            Pos2::new(left_x + tw + 9.0, hdr_r.center().y),
            av_st.ai_avatar_expanded,
            Color32::from_rgb(0xB8, 0xB8, 0xC2),
        );
        if hdr_resp.clicked() {
            av_st.ai_avatar_expanded = !av_st.ai_avatar_expanded;
            av_st.category_drawer_open = false;
        }

        if av_st.ai_avatar_expanded {
            let row_y = (hdr_r.max.y + 8.0).round();
            let drw_btn_r = Rect::from_min_size(Pos2::new(right_x - 24.0, row_y), Vec2::new(24.0, 24.0));
            let drw_resp = ui.interact(
                drw_btn_r,
                egui::Id::NULL.with("ed_av_cat_drawer_btn"),
                Sense::click(),
            );
            if drw_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let drw_bg = if av_st.category_drawer_open {
                Color32::from_rgb(0x44, 0x44, 0x49)
            } else if drw_resp.hovered() {
                Color32::from_rgb(0x36, 0x36, 0x3B)
            } else {
                Color32::from_rgb(0x2D, 0x2D, 0x32)
            };
            ui.painter().rect_filled(drw_btn_r, CornerRadius::same(6), drw_bg);
            paint_solid_triangle_toggle(
                ui.painter(),
                drw_btn_r.center(),
                av_st.category_drawer_open,
                Color32::from_rgb(0xD8, 0xD8, 0xDF),
            );
            if drw_resp.clicked() {
                av_st.category_drawer_open = !av_st.category_drawer_open;
            }

            // Scrollable horizontal category pill strip (`My avatars | Trending | Marketing | Gaming`).
            let strip_r = Rect::from_min_max(
                Pos2::new(left_x, row_y),
                Pos2::new(
                    (drw_btn_r.min.x - 6.0).max(left_x + 40.0),
                    row_y + AiAvatarPanelMetrics::CATEGORY_PILL_HEIGHT,
                ),
            );
            let pill_gap = AiAvatarPanelMetrics::CATEGORY_PILL_GAP;
            let mut pill_widths = Vec::with_capacity(AI_AVATAR_CATEGORIES.len());
            let mut total_w = 0.0_f32;
            for &cat in &AI_AVATAR_CATEGORIES {
                let w = cleartype_text.measure_width(
                    ui,
                    cat.label(),
                    11.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    panel_bg,
                );
                let pw = (w + 20.0).ceil();
                pill_widths.push(pw);
                total_w += pw + pill_gap;
            }
            let max_sx = (total_w - strip_r.width()).max(0.0);
            if ui.rect_contains_pointer(strip_r) {
                let wy = ui.input(|i| i.smooth_scroll_delta.y - i.smooth_scroll_delta.x);
                if wy.abs() > 0.1 {
                    av_st.category_scroll_x = (av_st.category_scroll_x - wy * 0.6).clamp(0.0, max_sx);
                }
            }
            av_st.category_scroll_x = av_st.category_scroll_x.clamp(0.0, max_sx);

            ui.scope_builder(egui::UiBuilder::new().max_rect(strip_r), |ui| {
                ui.set_clip_rect(strip_r);
                let mut px = (strip_r.min.x - av_st.category_scroll_x).round();
                for (idx, &cat) in AI_AVATAR_CATEGORIES.iter().enumerate() {
                    let pw = pill_widths[idx];
                    let pr = Rect::from_min_size(
                        Pos2::new(px, row_y),
                        Vec2::new(pw, AiAvatarPanelMetrics::CATEGORY_PILL_HEIGHT),
                    );
                    px += pw + pill_gap;
                    if pr.max.x < strip_r.min.x || pr.min.x > strip_r.max.x {
                        continue;
                    }
                    if paint_ai_avatar_category_pill(
                        ui,
                        pr,
                        pr.intersect(strip_r),
                        egui::Id::NULL.with(("ed_av_cat_pill", idx)),
                        cat.label(),
                        av_st.active_category == cat,
                        Color32::from_rgb(0x2B, 0x2B, 0x30),
                        cleartype_text,
                    ) {
                        av_st.active_category = cat;
                        av_st.grid_scroll_y = 0.0;
                    }
                }
            });

            if av_st.category_drawer_open {
                paint_ai_avatar_category_drawer(
                    ui.ctx(),
                    Rect::from_min_max(Pos2::new(left_x, row_y + 28.0), Pos2::new(right_x, footer_rect.min.y)),
                    &pill_widths,
                    &mut av_st,
                    cleartype_text,
                );
            }

            // 2. Scrollable sections area below category strip (`AI avatar` grid + `Frame` section).
            let grid_viewport = Rect::from_min_max(
                Pos2::new(left_x, (row_y + 34.0).round()),
                Pos2::new(right_x, (footer_rect.min.y - 6.0).max(row_y + 90.0)),
            );
            paint_ai_avatar_choose_body(
                ui,
                grid_viewport,
                inner_w,
                state,
                &mut av_st,
                cleartype_text,
                panel_bg,
            );
        } else {
            let collapsed_vp = Rect::from_min_max(
                Pos2::new(left_x, (hdr_r.max.y + 8.0).round()),
                Pos2::new(right_x, (footer_rect.min.y - 6.0).max(hdr_r.max.y + 60.0)),
            );
            let mut next_y = collapsed_vp.min.y - av_st.grid_scroll_y;
            ui.scope_builder(egui::UiBuilder::new().max_rect(collapsed_vp), |ui| {
                ui.set_clip_rect(collapsed_vp);
                next_y = paint_frame_section(
                    ui,
                    collapsed_vp,
                    next_y,
                    inner_w,
                    state,
                    &mut av_st,
                    cleartype_text,
                    panel_bg,
                );
                next_y = paint_background_section(
                    ui,
                    collapsed_vp,
                    next_y + 6.0,
                    inner_w,
                    state,
                    &mut av_st,
                    cleartype_text,
                    panel_bg,
                );
            });
            let max_s = (next_y + av_st.grid_scroll_y - collapsed_vp.max.y + 12.0).max(0.0);
            if ui.rect_contains_pointer(collapsed_vp) {
                let wy = ui.input(|i| i.smooth_scroll_delta.y);
                if wy.abs() > 0.1 {
                    av_st.grid_scroll_y = (av_st.grid_scroll_y - wy * 0.85).clamp(0.0, max_s);
                }
            }
            av_st.grid_scroll_y = av_st.grid_scroll_y.clamp(0.0, max_s);
        }
    } else {
        let step2_vp = Rect::from_min_max(
            Pos2::new(left_x, content_top),
            Pos2::new(right_x, (footer_rect.min.y - 6.0).max(content_top + 40.0)),
        );
        paint_step2_add_speech_section(
            ui,
            step2_vp,
            state,
            &mut av_st,
            cleartype_text,
            panel_bg,
        );
    }

    // Bottom footer separator + navigation / cyan CTA (`Next` / `Back` + `Generate`, `ins_001.png`).
    let footer_bg = Color32::from_rgb(0x24, 0x24, 0x28);
    ui.painter().rect_filled(footer_rect, CornerRadius::ZERO, footer_bg);
    ui.painter().line_segment(
        [footer_rect.min, Pos2::new(footer_rect.max.x, footer_rect.min.y)],
        Stroke::new(1.0, Color32::from_rgb(0x2F, 0x2F, 0x35)),
    );
    let is_step1 = av_st.step == AiAvatarWizardStep::ChooseAvatar;
    let generating = super::tts_worker::is_generate_tts_in_flight(ui.ctx());
    let cta_w = if is_step1 {
        AiAvatarPanelMetrics::FOOTER_CTA_WIDTH
    } else if generating {
        92.0
    } else {
        78.0
    };
    let cta_r = Rect::from_min_size(
        Pos2::new(
            (right_x - cta_w).round(),
            (footer_rect.center().y - AiAvatarPanelMetrics::FOOTER_CTA_HEIGHT * 0.5).round(),
        ),
        Vec2::new(cta_w, AiAvatarPanelMetrics::FOOTER_CTA_HEIGHT),
    );
    if !is_step1 {
        let back_r = Rect::from_min_size(
            Pos2::new((cta_r.min.x - 76.0).round(), cta_r.min.y),
            Vec2::new(68.0, 26.0),
        );
        let back_resp = ui.interact(back_r, egui::Id::NULL.with("ed_av_footer_back"), Sense::click());
        if back_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let back_bg = if back_resp.hovered() {
            Color32::from_rgb(0x3D, 0x3D, 0x44)
        } else {
            Color32::from_rgb(0x2F, 0x2F, 0x35)
        };
        ui.painter().rect_filled(back_r, CornerRadius::same(6), back_bg);
        cleartype_text.paint_center_w(
            ui,
            back_r.center(),
            "Back",
            11.0,
            CtWeight::SemiBold,
            Color32::from_rgb(0xE0, 0xE0, 0xE8),
            back_bg,
        );
        if back_resp.clicked() {
            av_st.step = AiAvatarWizardStep::ChooseAvatar;
        }
    }

    let cta_resp = ui.interact(cta_r, egui::Id::NULL.with("ed_av_footer_cta"), Sense::click());
    let cta_enabled = is_step1 || !generating;
    if cta_enabled && cta_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let cta_bg = if !cta_enabled {
        Color32::from_rgb(0x1E, 0x3C, 0x3F)
    } else if cta_resp.hovered() {
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        cyan
    };
    ui.painter().rect_filled(cta_r, CornerRadius::same(6), cta_bg);
    cleartype_text.paint_center_w(
        ui,
        cta_r.center(),
        if is_step1 {
            "Next"
        } else if generating {
            "Generating..."
        } else {
            "Generate"
        },
        11.0,
        CtWeight::SemiBold,
        if cta_enabled {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x6C, 0x86, 0x8A)
        },
        cta_bg,
    );
    if cta_enabled && cta_resp.clicked() {
        if is_step1 {
            av_st.step = AiAvatarWizardStep::AddSpeech;
            av_st.category_drawer_open = false;
            ensure_selected_avatar_voice(state);
        } else {
            ensure_selected_avatar_voice(state);
            if let Some(clip) = state.selected_text_clip_mut() {
                let st = clip
                    .text_style
                    .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                st.ai_avatar_applied = true;
            }
            super::tts_worker::start_generate_tts_speech(ui.ctx(), state, ui_state, true, now);
        }
    }

    if av_st.notice_modal_open {
        paint_ai_avatar_notice_modal(ui.ctx(), state, &mut av_st, cleartype_text);
    }
    if av_st.video_wizard_open {
        paint_create_video_avatar_wizard_modal(ui.ctx(), state, &mut av_st, cleartype_text);
    }
    poll_custom_photo_avatar_picker(ui.ctx(), state);

    ui.ctx().data_mut(|d| d.insert_temp(st_id, av_st));
}

fn paint_step_badge(
    ui: &mut egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    pos: Pos2,
    num: &str,
    label: &str,
    active: bool,
    panel_bg: Color32,
) {
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let circle_c = Pos2::new(pos.x + 8.5, pos.y + 10.0);
    let c_bg = if active { cyan } else { Color32::from_rgb(0x44, 0x44, 0x4A) };
    ui.painter().circle_filled(circle_c, 8.5, c_bg);
    cleartype_text.paint_center_w(
        ui,
        circle_c,
        num,
        10.5,
        CtWeight::SemiBold,
        if active { Color32::WHITE } else { Color32::from_rgb(0x9A, 0x9A, 0xA2) },
        c_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(pos.x + 23.0, circle_c.y),
        label,
        11.5,
        CtWeight::SemiBold,
        if active { cyan } else { Color32::from_rgb(0x7C, 0x7C, 0x84) },
        panel_bg,
    );
}

/// Paints a crisp filled small CapCut toggle triangle (`▲` when `points_up`, else `▼`).
fn paint_solid_triangle_toggle(
    painter: &egui::Painter,
    center: Pos2,
    points_up: bool,
    color: Color32,
) {
    let pts = if points_up {
        vec![
            Pos2::new(center.x, center.y - 2.4),
            Pos2::new(center.x + 3.4, center.y + 2.0),
            Pos2::new(center.x - 3.4, center.y + 2.0),
        ]
    } else {
        vec![
            Pos2::new(center.x - 3.4, center.y - 1.8),
            Pos2::new(center.x + 3.4, center.y - 1.8),
            Pos2::new(center.x, center.y + 2.6),
        ]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Paints one clickable AI avatar category capsule pill and returns `true` when clicked.
#[allow(clippy::too_many_arguments)]
fn paint_ai_avatar_category_pill(
    ui: &mut egui::Ui,
    draw_rect: Rect,
    hit_rect: Rect,
    id: egui::Id,
    label: &str,
    active: bool,
    idle_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let resp = ui.interact(hit_rect, id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if active {
        Color32::from_rgb(0x48, 0x48, 0x50)
    } else if resp.hovered() {
        Color32::from_rgb(0x36, 0x36, 0x3C)
    } else {
        idle_bg
    };
    ui.painter().rect_filled(draw_rect, CornerRadius::same(12), bg);
    cleartype_text.paint_center_w(
        ui,
        draw_rect.center(),
        label,
        11.0,
        if active { CtWeight::SemiBold } else { CtWeight::Regular },
        if active { Color32::WHITE } else { Color32::from_rgb(0xC8, 0xC8, 0xD0) },
        bg,
    );
    resp.clicked()
}

fn paint_ai_avatar_category_drawer(
    ctx: &egui::Context,
    anchor: Rect,
    pill_widths: &[f32],
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let pop_bg = Color32::from_rgb(0x28, 0x28, 0x2C);
    let pop_w = anchor.width().max(240.0);
    let mut rows = 1_usize;
    let mut rx = 0.0_f32;
    let inner_w = pop_w - 20.0;
    for &pw in pill_widths {
        if rx + pw > inner_w && rx > 0.0 {
            rows += 1;
            rx = 0.0;
        }
        rx += pw + 6.0;
    }
    let pop_h = ((rows as f32) * 30.0 + 14.0).round();
    let pop_rect = Rect::from_min_size(anchor.min, Vec2::new(pop_w, pop_h));

    egui::Area::new(egui::Id::NULL.with("ed_av_cat_drawer_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_rect.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(pop_rect, CornerRadius::same(8), pop_bg);
            ui.painter().rect_stroke(
                pop_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            let mut dx = pop_rect.min.x + 10.0;
            let mut dy = pop_rect.min.y + 10.0;
            let max_x = pop_rect.max.x - 10.0;
            for (idx, &cat) in AI_AVATAR_CATEGORIES.iter().enumerate() {
                let pw = pill_widths[idx];
                if dx + pw > max_x && dx > pop_rect.min.x + 10.0 {
                    dx = pop_rect.min.x + 10.0;
                    dy += 30.0;
                }
                let pr = Rect::from_min_size(Pos2::new(dx, dy), Vec2::new(pw, 24.0));
                if paint_ai_avatar_category_pill(
                    ui,
                    pr,
                    pr,
                    egui::Id::NULL.with(("ed_av_drawer_pill", idx)),
                    cat.label(),
                    av_st.active_category == cat,
                    Color32::from_rgb(0x31, 0x31, 0x36),
                    cleartype_text,
                ) {
                    av_st.active_category = cat;
                    av_st.category_drawer_open = false;
                    av_st.grid_scroll_y = 0.0;
                }
                dx += pw + 6.0;
            }
        });
}

fn active_ai_avatar_ids(state: &EditorWorkspaceState) -> (Option<String>, Option<String>) {
    let s = state
        .selected_text_clip()
        .map(|c| c.effective_style(&state.caption_style));
    (
        s.and_then(|st| st.ai_avatar_id.clone()),
        s.and_then(|st| st.ai_avatar_custom_id.clone()),
    )
}

fn apply_selected_ai_avatar(state: &mut EditorWorkspaceState, avatar_id: &str) {
    if let Some(clip) = state.selected_text_clip_mut() {
        let st = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        st.set_ai_avatar(Some(avatar_id));
    }
}

fn paint_ai_avatar_choose_body(
    ui: &mut egui::Ui,
    viewport: Rect,
    inner_w: f32,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let presets = filter_ai_avatars_by_category(av_st.active_category);
    let is_my_avatars = av_st.active_category == AiAvatarCategory::MyAvatars;
    let show_create_card = av_st.active_category == AiAvatarCategory::Trending;
    let total_cards = presets.len() + usize::from(show_create_card);

    let col_gap = AiAvatarPanelMetrics::CARD_GAP;
    let row_gap = AiAvatarPanelMetrics::CARD_ROW_GAP;
    let col_w = ((inner_w - col_gap * 2.0) / 3.0).floor().max(62.0);
    let thumb_h = (col_w * AiAvatarPanelMetrics::CARD_HEIGHT_RATIO).round();
    let cell_h = thumb_h + 22.0;
    let all_rows = total_cards.div_ceil(3);
    let visible_rows = if av_st.grid_expanded {
        all_rows
    } else {
        all_rows.min(2)
    };

    let custom_rows = state.custom_ai_avatars.len().div_ceil(3);
    let grid_h = if is_my_avatars {
        142.0
            + if custom_rows > 0 {
                10.0 + (custom_rows as f32) * cell_h + ((custom_rows.saturating_sub(1)) as f32) * row_gap
            } else {
                0.0
            }
    } else if total_cards == 0 {
        0.0
    } else {
        (visible_rows as f32) * cell_h + ((visible_rows.saturating_sub(1)) as f32) * row_gap
    };
    let exp_btn_h = if !is_my_avatars && all_rows > 2 { 22.0 } else { 0.0 };

    // Estimate height including Frame + Background sections so wheel scroll covers everything cleanly.
    let frame_col_w = ((inner_w - 24.0) / 4.0).floor().max(46.0);
    let frame_card_h = (frame_col_w * 1.32).round();
    let frame_h = 26.0 + if av_st.frame_expanded { frame_card_h + 26.0 } else { 6.0 };
    let sw_size = ((inner_w - 7.0 * 6.0) / 8.0).floor().max(24.0);
    let color_rows = if av_st.bg_colors_expanded {
        (AI_AVATAR_BG_COLORS.len() + 2).div_ceil(8)
    } else {
        2
    };
    let img_card_sz = ((inner_w - 3.0 * 8.0) / 4.0).floor().max(46.0);
    let all_img_rows = (AI_AVATAR_BG_IMAGES.len() + 2).div_ceil(4);
    let img_rows = if av_st.bg_images_expanded {
        all_img_rows
    } else {
        all_img_rows.min(2)
    };
    let img_more_h = if all_img_rows > 2 { 24.0 } else { 0.0 };
    let bg_h = 26.0
        + if av_st.bg_expanded {
            24.0 + (color_rows as f32) * (sw_size + 6.0)
                + 24.0
                + 24.0
                + (img_rows as f32) * (img_card_sz + 8.0)
                + img_more_h
        } else {
            6.0
        };
    let total_h = grid_h + exp_btn_h + 10.0 + frame_h + bg_h + 12.0;
    let max_scroll = (total_h - viewport.height()).max(0.0);
    if ui.rect_contains_pointer(viewport) {
        let wy = ui.input(|i| i.smooth_scroll_delta.y);
        if wy.abs() > 0.1 {
            av_st.grid_scroll_y = (av_st.grid_scroll_y - wy * 0.85).clamp(0.0, max_scroll);
        }
    }
    av_st.grid_scroll_y = av_st.grid_scroll_y.clamp(0.0, max_scroll);

    let (selected_id, _) = active_ai_avatar_ids(state);
    let mut clicked_create = false;
    let mut clicked_preset: Option<&'static str> = None;
    let mut toggle_expand = false;

    ui.scope_builder(egui::UiBuilder::new().max_rect(viewport), |ui| {
        ui.set_clip_rect(viewport);
        if is_my_avatars {
            paint_my_avatars_section(
                ui,
                viewport,
                inner_w,
                col_w,
                thumb_h,
                cell_h,
                col_gap,
                row_gap,
                state,
                av_st,
                cleartype_text,
                panel_bg,
            );
        } else if total_cards > 0 {
            let max_slots = visible_rows * 3;
            for slot in 0..total_cards.min(max_slots) {
                let col = slot % 3;
                let row = slot / 3;
                let cx = (viewport.min.x + (col as f32) * (col_w + col_gap)).round();
                let cy = (viewport.min.y + (row as f32) * (cell_h + row_gap) - av_st.grid_scroll_y).round();
                let card_r = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(col_w, thumb_h));
                let label_y = (card_r.max.y + 9.0).round();
                if cy + cell_h < viewport.min.y || cy > viewport.max.y {
                    continue;
                }
                let hit = card_r.intersect(viewport);
                let resp = ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_av_card", av_st.active_category as u8, slot)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                if show_create_card && slot == 0 {
                    let cbg = if resp.hovered() {
                        Color32::from_rgb(0x34, 0x34, 0x39)
                    } else {
                        Color32::from_rgb(0x2A, 0x2A, 0x2E)
                    };
                    let cr = CornerRadius::same(AiAvatarPanelMetrics::CARD_CORNER_RADIUS);
                    ui.painter().rect_filled(card_r, cr, cbg);
                    ui.painter().rect_stroke(
                        card_r,
                        cr,
                        Stroke::new(1.0, Color32::from_rgb(0x35, 0x35, 0x3A)),
                        StrokeKind::Inside,
                    );
                    paint_add_portrait_glyph(ui.painter(), card_r.center(), Color32::from_rgb(0xE2, 0xE2, 0xE8));
                    cleartype_text.paint_center_w(
                        ui,
                        Pos2::new(card_r.center().x, (card_r.max.y + 11.0).round()),
                        "Create",
                        AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_SECONDARY),
                        panel_bg,
                    );
                    if resp.clicked() {
                        clicked_create = true;
                    }
                    continue;
                }

                let preset_idx = slot - usize::from(show_create_card);
                let preset = presets[preset_idx];
                let is_sel = selected_id.as_deref() == Some(preset.id);

                super::ai_avatar_thumbs::paint_ai_avatar_raster_thumbnail(
                    ui,
                    card_r,
                    preset,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                );
                let card_radius = CornerRadius::same(AiAvatarPanelMetrics::CARD_CORNER_RADIUS);
                if is_sel {
                    ui.painter().rect_stroke(
                        card_r,
                        card_radius,
                        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                        StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_stroke(
                        card_r,
                        card_radius,
                        Stroke::new(1.0, Color32::from_rgb(0x78, 0x78, 0x82)),
                        StrokeKind::Inside,
                    );
                }

                let fitted_name = truncate_label(
                    ui,
                    cleartype_text,
                    preset.name,
                    AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE,
                    col_w - 2.0,
                    panel_bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(cx, (card_r.max.y + 11.0).round()),
                    &fitted_name,
                    AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE,
                    CtWeight::Regular,
                    if is_sel {
                        Color32::WHITE
                    } else {
                        rgb(EditorPalette::TEXT_SECONDARY)
                    },
                    panel_bg,
                );
                let _ = label_y;
                if resp.clicked() {
                    clicked_preset = Some(preset.id);
                }
            }

            if !is_my_avatars && all_rows > 2 {
                let chev_y = (viewport.min.y + grid_h + 2.0 - av_st.grid_scroll_y).round();
                let chev_r = Rect::from_center_size(
                    Pos2::new(viewport.center().x, chev_y + 8.0),
                    Vec2::new(36.0, 18.0),
                );
                if chev_r.max.y >= viewport.min.y && chev_r.min.y <= viewport.max.y {
                    let cresp = ui.interact(
                        chev_r.intersect(viewport),
                        egui::Id::NULL.with("ed_av_grid_expand_btn"),
                        Sense::click(),
                    );
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    paint_drawer_chevron(
                        ui.painter(),
                        chev_r.center(),
                        av_st.grid_expanded,
                        if cresp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(0xB8, 0xB8, 0xC2)
                        },
                    );
                    if cresp.clicked() {
                        toggle_expand = true;
                    }
                }
            }
        }

        // Collapsible `Frame` section + collapsible `Background` (`Colors` + `Images`) directly below.
        let frame_start_y = (viewport.min.y + grid_h + exp_btn_h + 8.0 - av_st.grid_scroll_y).round();
        let next_y = paint_frame_section(
            ui,
            viewport,
            frame_start_y,
            inner_w,
            state,
            av_st,
            cleartype_text,
            panel_bg,
        );
        let _bg_end_y = paint_background_section(
            ui,
            viewport,
            next_y + 6.0,
            inner_w,
            state,
            av_st,
            cleartype_text,
            panel_bg,
        );
        if max_scroll > 0.5 && av_st.grid_scroll_y < max_scroll - 1.0 {
            super::text_yours_ui::paint_vertical_scroll_fade(
                ui.painter(),
                viewport.min.x,
                viewport.max.x,
                viewport.max.y - 18.0,
                viewport.max.y,
                10,
                210.0,
                panel_bg,
            );
        }
    });

    if clicked_create {
        av_st.active_category = AiAvatarCategory::MyAvatars;
        av_st.grid_scroll_y = 0.0;
    } else if let Some(pid) = clicked_preset {
        av_st.downloaded_ids.insert(pid.to_owned());
        apply_selected_ai_avatar(state, pid);
    } else if toggle_expand {
        av_st.grid_expanded = !av_st.grid_expanded;
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_frame_section(
    ui: &mut egui::Ui,
    viewport: Rect,
    start_y: f32,
    inner_w: f32,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> f32 {
    let hdr_r = Rect::from_min_size(Pos2::new(viewport.min.x, start_y), Vec2::new(72.0, 20.0));
    if hdr_r.max.y >= viewport.min.y && hdr_r.min.y <= viewport.max.y {
        let resp = ui.interact(
            hdr_r.intersect(viewport),
            egui::Id::NULL.with("ed_av_frame_sec_hdr"),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let col = if av_st.frame_expanded || resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xCC, 0xCC, 0xD2)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(hdr_r.min.x, hdr_r.center().y),
            "Frame",
            11.5,
            CtWeight::SemiBold,
            col,
            panel_bg,
        );
        let tw = cleartype_text.measure_width(ui, "Frame", 11.5, CtWeight::SemiBold, col, panel_bg);
        paint_drawer_chevron(
            ui.painter(),
            Pos2::new(hdr_r.min.x + tw + 10.0, hdr_r.center().y),
            av_st.frame_expanded,
            col,
        );
        if resp.hovered() {
            let tip_pos = Pos2::new(hdr_r.min.x + tw + 14.0, hdr_r.max.y + 4.0);
            let tip_bg = Color32::from_rgb(0x20, 0x20, 0x23);
            let tip_r = Rect::from_min_size(tip_pos, Vec2::new(40.0, 20.0));
            ui.painter().rect_filled(tip_r, CornerRadius::same(4), tip_bg);
            ui.painter().rect_stroke(
                tip_r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x43)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                tip_r.center(),
                if av_st.frame_expanded { "Hide" } else { "Show" },
                10.0,
                CtWeight::Regular,
                Color32::WHITE,
                tip_bg,
            );
        }
        if resp.clicked() {
            av_st.frame_expanded = !av_st.frame_expanded;
        }
    }

    let mut cur_y = start_y + 24.0;
    if !av_st.frame_expanded {
        return cur_y;
    }

    let cur_frame = state
        .selected_text_clip()
        .map(|c| c.effective_style(&state.caption_style).ai_avatar_frame)
        .unwrap_or_default();
    let preview_preset = active_ai_avatar_ids(state)
        .0
        .as_deref()
        .and_then(find_ai_avatar)
        .unwrap_or(&AI_AVATAR_PRESETS[0]);

    let gap = 8.0_f32;
    let cw = ((inner_w - gap * 3.0) / 4.0).floor().max(46.0);
    let ch = (cw * 1.32).round();
    let mut picked_frame: Option<AiAvatarFrameMode> = None;

    for (i, &mode) in AiAvatarFrameMode::ALL.iter().enumerate() {
        let cx = (viewport.min.x + (i as f32) * (cw + gap)).round();
        let card_r = Rect::from_min_size(Pos2::new(cx, cur_y), Vec2::new(cw, ch));
        let lbl_y = (card_r.max.y + 9.0).round();
        if card_r.max.y < viewport.min.y || card_r.min.y > viewport.max.y {
            continue;
        }
        let resp = ui.interact(
            card_r.intersect(viewport),
            egui::Id::NULL.with(("ed_av_frame_card", i)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let is_sel = cur_frame == mode;
        let card_bg = Color32::from_rgb(0x46, 0x46, 0x4C);
        ui.painter().rect_filled(card_r, CornerRadius::same(8), card_bg);

        paint_frame_card_preview(ui.painter(), card_r, mode, preview_preset);

        if is_sel {
            ui.painter().rect_stroke(
                card_r,
                CornerRadius::same(8),
                Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_stroke(
                card_r,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x88, 0x88, 0x92)),
                StrokeKind::Inside,
            );
        }
        let fitted = truncate_label(ui, cleartype_text, mode.label(), 9.5, cw + 4.0, panel_bg);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(card_r.center().x, lbl_y),
            &fitted,
            9.5,
            CtWeight::Regular,
            if is_sel { Color32::WHITE } else { Color32::from_rgb(0xCC, 0xCC, 0xD2) },
            panel_bg,
        );
        if resp.clicked() {
            picked_frame = Some(mode);
            av_st.downloaded_ids.insert(format!("frame_{i}"));
        }
    }

    if let Some(mode) = picked_frame {
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip
                .text_style
                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
            st.ai_avatar_frame = mode;
        }
    }

    cur_y += ch + 22.0;
    cur_y
}

fn paint_frame_card_preview(
    painter: &egui::Painter,
    card_r: Rect,
    mode: AiAvatarFrameMode,
    preset: &AiAvatarPresetSpec,
) {
    let crop_r = match mode {
        AiAvatarFrameMode::FullBody => card_r.shrink2(Vec2::new(6.0, 6.0)),
        AiAvatarFrameMode::HalfBody => Rect::from_min_max(
            Pos2::new(card_r.min.x + 2.0, card_r.min.y + 4.0),
            Pos2::new(card_r.max.x - 2.0, card_r.max.y + 24.0),
        ),
        AiAvatarFrameMode::CloseUp => Rect::from_min_max(
            Pos2::new(card_r.min.x - 4.0, card_r.min.y + 2.0),
            Pos2::new(card_r.max.x + 4.0, card_r.max.y + 44.0),
        ),
        AiAvatarFrameMode::CircleFrame => Rect::from_center_size(
            card_r.center(),
            Vec2::splat(card_r.width() * 0.72),
        ),
    };
    paint_avatar_portrait(painter, crop_r.intersect(card_r), preset, true);
    let guide_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(215, 215, 224, 150));
    match mode {
        AiAvatarFrameMode::CircleFrame => {
            let r = card_r.width() * 0.36;
            let pts: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let a = (k as f32 / 24.0) * std::f32::consts::TAU;
                    Pos2::new(card_r.center().x + r * a.cos(), card_r.center().y + r * a.sin())
                })
                .collect();
            painter.add(egui::Shape::dashed_line(&pts, guide_stroke, 2.5, 2.5));
        }
        _ => {
            let g = card_r.shrink(4.0);
            let pts = [g.left_top(), g.right_top(), g.right_bottom(), g.left_bottom(), g.left_top()];
            for seg in pts.windows(2) {
                painter.add(egui::Shape::dashed_line(seg, guide_stroke, 2.5, 2.5));
            }
        }
    }
}

fn paint_add_portrait_glyph(painter: &egui::Painter, center: Pos2, color: Color32) {
    let box_r = Rect::from_center_size(Pos2::new(center.x - 1.0, center.y), Vec2::new(15.0, 14.0));
    painter.rect_stroke(box_r, CornerRadius::same(2), Stroke::new(1.3, color), StrokeKind::Inside);
    painter.circle_stroke(Pos2::new(box_r.center().x, box_r.center().y - 1.8), 2.5, Stroke::new(1.2, color));
    painter.line_segment(
        [Pos2::new(box_r.min.x + 3.0, box_r.max.y - 2.0), Pos2::new(box_r.max.x - 3.0, box_r.max.y - 2.0)],
        Stroke::new(1.2, color),
    );
    let pc = Pos2::new(box_r.max.x + 1.5, box_r.max.y - 2.0);
    painter.circle_filled(pc, 4.2, Color32::from_rgb(0x2B, 0x2B, 0x30));
    painter.line_segment([Pos2::new(pc.x - 2.6, pc.y), Pos2::new(pc.x + 2.6, pc.y)], Stroke::new(1.3, color));
    painter.line_segment([Pos2::new(pc.x, pc.y - 2.6), Pos2::new(pc.x, pc.y + 2.6)], Stroke::new(1.3, color));
}

/// Paints a stylized CapCut studio presenter illustration inside `rect` (used in grid & Player).
pub(super) fn paint_avatar_portrait(
    painter: &egui::Painter,
    rect: Rect,
    preset: &AiAvatarPresetSpec,
    transparent_bg: bool,
) {
    let corner = CornerRadius::same(if transparent_bg { 0 } else { 8 });
    if !transparent_bg {
        let bg = Color32::from_rgb(preset.bg_rgb[0], preset.bg_rgb[1], preset.bg_rgb[2]);
        painter.rect_filled(rect, corner, bg);
    }
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;

    let outfit = Color32::from_rgb(preset.outfit_rgb[0], preset.outfit_rgb[1], preset.outfit_rgb[2]);
    let skin = Color32::from_rgb(preset.skin_rgb[0], preset.skin_rgb[1], preset.skin_rgb[2]);
    let hair = Color32::from_rgb(preset.hair_rgb[0], preset.hair_rgb[1], preset.hair_rgb[2]);

    // Torso / blazer shoulders.
    let torso_r = Rect::from_min_max(
        Pos2::new(cx - w * 0.34, rect.min.y + h * 0.56),
        Pos2::new(cx + w * 0.34, rect.max.y),
    );
    painter.rect_filled(torso_r.intersect(rect), CornerRadius::same((w * 0.16) as u8), outfit);

    // Collar / undershirt accent.
    let collar_r = Rect::from_min_max(
        Pos2::new(cx - w * 0.10, rect.min.y + h * 0.56),
        Pos2::new(cx + w * 0.10, rect.min.y + h * 0.78),
    );
    painter.rect_filled(
        collar_r.intersect(rect),
        CornerRadius::same(3),
        Color32::from_rgb(0xEC, 0xEE, 0xF2),
    );

    // Neck.
    let neck_r = Rect::from_center_size(
        Pos2::new(cx, rect.min.y + h * 0.53),
        Vec2::new(w * 0.13, h * 0.12),
    );
    painter.rect_filled(neck_r, CornerRadius::same(3), skin);

    // Hair / Hijab silhouette back layer.
    let head_c = Pos2::new(cx, rect.min.y + h * 0.35);
    let head_r = (w.min(h) * 0.21).max(6.0);
    if preset.has_hijab {
        painter.circle_filled(head_c, head_r * 1.32, hair);
        let drape_r = Rect::from_center_size(
            Pos2::new(cx, head_c.y + head_r * 1.05),
            Vec2::new(head_r * 2.5, head_r * 1.9),
        );
        painter.rect_filled(drape_r.intersect(rect), CornerRadius::same(8), hair);
    } else if preset.female {
        painter.circle_filled(Pos2::new(cx, head_c.y + head_r * 0.2), head_r * 1.24, hair);
    } else {
        painter.circle_filled(Pos2::new(cx, head_c.y - head_r * 0.28), head_r * 1.12, hair);
    }

    // Face.
    painter.circle_filled(head_c, head_r, skin);

    // Top hair bangs / cap detail.
    if !preset.has_hijab {
        painter.rect_filled(
            Rect::from_center_size(
                Pos2::new(cx, head_c.y - head_r * 0.72),
                Vec2::new(head_r * 1.95, head_r * 0.62),
            ),
            CornerRadius::same(5),
            hair,
        );
    }

    // Eyes, eyebrows & smile.
    let brow_col = if preset.has_hijab {
        Color32::from_rgb(0x28, 0x22, 0x22)
    } else {
        hair
    };
    let brow_stroke = Stroke::new((head_r * 0.085).max(1.0), brow_col);
    painter.line_segment(
        [
            Pos2::new(head_c.x - head_r * 0.50, head_c.y - head_r * 0.24),
            Pos2::new(head_c.x - head_r * 0.18, head_c.y - head_r * 0.27),
        ],
        brow_stroke,
    );
    painter.line_segment(
        [
            Pos2::new(head_c.x + head_r * 0.18, head_c.y - head_r * 0.27),
            Pos2::new(head_c.x + head_r * 0.50, head_c.y - head_r * 0.24),
        ],
        brow_stroke,
    );

    let eye_col = Color32::from_rgb(0x20, 0x1E, 0x22);
    painter.circle_filled(
        Pos2::new(head_c.x - head_r * 0.34, head_c.y - head_r * 0.05),
        (head_r * 0.11).max(1.2),
        eye_col,
    );
    painter.circle_filled(
        Pos2::new(head_c.x + head_r * 0.34, head_c.y - head_r * 0.05),
        (head_r * 0.11).max(1.2),
        eye_col,
    );
    painter.line_segment(
        [
            Pos2::new(head_c.x - head_r * 0.24, head_c.y + head_r * 0.38),
            Pos2::new(head_c.x + head_r * 0.24, head_c.y + head_r * 0.38),
        ],
        Stroke::new((head_r * 0.09).max(1.0), Color32::from_rgb(0xB4, 0x6A, 0x64)),
    );

    if matches!(preset.portrait_style, ::timeline::AiAvatarPortraitStyle::ParkBraidsHoodie) {
        for bx in [head_c.x - head_r * 0.92, head_c.x + head_r * 0.92] {
            for step in 0..4 {
                painter.circle_filled(
                    Pos2::new(bx, head_c.y + head_r * (0.42 + step as f32 * 0.38)),
                    (head_r * 0.18).max(1.4),
                    hair,
                );
            }
        }
    } else if matches!(preset.portrait_style, ::timeline::AiAvatarPortraitStyle::NeonGamingStream) {
        painter.circle_filled(
            Pos2::new(head_c.x - head_r * 1.05, head_c.y),
            (head_r * 0.24).max(1.8),
            Color32::from_rgb(0x1C, 0xDC, 0xE6),
        );
        painter.circle_filled(
            Pos2::new(head_c.x + head_r * 1.05, head_c.y),
            (head_r * 0.24).max(1.8),
            Color32::from_rgb(0xE0, 0x4C, 0xAC),
        );
    }

    // Optional stylish glasses (`Leo-Student`, `James-Game`, `Devon`).
    if preset.has_glasses {
        let g_stroke = Stroke::new((head_r * 0.10).max(1.1), Color32::from_rgb(0x18, 0x1A, 0x20));
        let l_r = Rect::from_center_size(
            Pos2::new(head_c.x - head_r * 0.36, head_c.y - head_r * 0.05),
            Vec2::new(head_r * 0.54, head_r * 0.44),
        );
        let r_r = Rect::from_center_size(
            Pos2::new(head_c.x + head_r * 0.36, head_c.y - head_r * 0.05),
            Vec2::new(head_r * 0.54, head_r * 0.44),
        );
        painter.rect_stroke(l_r, CornerRadius::same(2), g_stroke, StrokeKind::Inside);
        painter.rect_stroke(r_r, CornerRadius::same(2), g_stroke, StrokeKind::Inside);
        painter.line_segment([l_r.right_center(), r_r.left_center()], g_stroke);
    }
}

fn truncate_label(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    s: &str,
    size: f32,
    max_w: f32,
    bg: Color32,
) -> String {
    if cleartype_text.measure_width(ui, s, size, CtWeight::Regular, Color32::WHITE, bg) <= max_w {
        return s.to_owned();
    }
    let mut out = String::new();
    for ch in s.chars() {
        out.push(ch);
        let probe = format!("{out}...");
        if cleartype_text.measure_width(ui, &probe, size, CtWeight::Regular, Color32::WHITE, bg) > max_w {
            out.pop();
            return format!("{out}...");
        }
    }
    out
}

#[derive(Default)]
struct CustomBgImgPickState {
    picking: bool,
    picked: Option<String>,
}

fn custom_bg_img_pick_handle(ctx: &egui::Context) -> Arc<Mutex<CustomBgImgPickState>> {
    let id = egui::Id::NULL.with("ed_av_bg_custom_img_pick_arc");
    ctx.data(|d| d.get_temp::<Arc<Mutex<CustomBgImgPickState>>>(id))
        .unwrap_or_else(|| {
            let arc = Arc::new(Mutex::new(CustomBgImgPickState::default()));
            ctx.data_mut(|d| d.insert_temp(id, arc.clone()));
            arc
        })
}

#[allow(clippy::too_many_arguments)]
fn paint_background_section(
    ui: &mut egui::Ui,
    viewport: Rect,
    start_y: f32,
    inner_w: f32,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) -> f32 {
    let pick_arc = custom_bg_img_pick_handle(ui.ctx());
    if let Ok(mut guard) = pick_arc.lock() {
        if let Some(path) = guard.picked.take() {
            if let Some(clip) = state.selected_text_clip_mut() {
                let st = clip
                    .text_style
                    .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                st.ai_avatar_bg = AiAvatarBackground::CustomImage(path);
            }
            guard.picking = false;
        }
    }

    let hdr_r = Rect::from_min_size(Pos2::new(viewport.min.x, start_y), Vec2::new(108.0, 20.0));
    if hdr_r.max.y >= viewport.min.y && hdr_r.min.y <= viewport.max.y {
        let resp = ui.interact(
            hdr_r.intersect(viewport),
            egui::Id::NULL.with("ed_av_bg_sec_hdr"),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let col = if av_st.bg_expanded || resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xCC, 0xCC, 0xD2)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(hdr_r.min.x, hdr_r.center().y),
            "Background",
            11.5,
            CtWeight::SemiBold,
            col,
            panel_bg,
        );
        let tw = cleartype_text.measure_width(ui, "Background", 11.5, CtWeight::SemiBold, col, panel_bg);
        paint_drawer_chevron(
            ui.painter(),
            Pos2::new(hdr_r.min.x + tw + 10.0, hdr_r.center().y),
            av_st.bg_expanded,
            col,
        );
        if resp.hovered() {
            let tip_pos = Pos2::new(hdr_r.min.x + tw + 14.0, hdr_r.max.y + 4.0);
            let tip_bg = Color32::from_rgb(0x20, 0x20, 0x23);
            let tip_r = Rect::from_min_size(tip_pos, Vec2::new(40.0, 20.0));
            ui.painter().rect_filled(tip_r, CornerRadius::same(4), tip_bg);
            ui.painter().rect_stroke(
                tip_r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x43)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                tip_r.center(),
                if av_st.bg_expanded { "Hide" } else { "Show" },
                10.0,
                CtWeight::Regular,
                Color32::WHITE,
                tip_bg,
            );
        }
        if resp.clicked() {
            av_st.bg_expanded = !av_st.bg_expanded;
            av_st.bg_custom_color_open = false;
        }
    }

    let mut cur_y = start_y + 24.0;
    if !av_st.bg_expanded {
        return cur_y;
    }

    let cur_bg = state
        .selected_text_clip()
        .map(|c| c.effective_style(&state.caption_style).ai_avatar_bg.clone())
        .unwrap_or_default();

    // 1. `Colors` sub-section (`ins_074.png`, `ins_075.png`: 8-column rounded square swatches).
    if cur_y + 18.0 >= viewport.min.y && cur_y <= viewport.max.y {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(viewport.min.x, cur_y + 8.0),
            "Colors",
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0xBA, 0xBA, 0xC4),
            panel_bg,
        );
    }
    cur_y += 22.0;

    let sw_gap = 6.0_f32;
    let sw_size = ((inner_w - 7.0 * sw_gap) / 8.0).floor().max(24.0);
    let total_color_slots = 2 + AI_AVATAR_BG_COLORS.len();
    let vis_color_rows = if av_st.bg_colors_expanded {
        total_color_slots.div_ceil(8)
    } else {
        2
    };
    let max_color_slots = total_color_slots.min(vis_color_rows * 8);
    let mut set_bg: Option<AiAvatarBackground> = None;
    let mut spectrum_anchor: Option<Rect> = None;

    for slot in 0..max_color_slots {
        let col = slot % 8;
        let row = slot / 8;
        let sx = (viewport.min.x + (col as f32) * (sw_size + sw_gap)).round();
        let sy = (cur_y + (row as f32) * (sw_size + sw_gap)).round();
        let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::splat(sw_size));
        if sr.max.y < viewport.min.y || sr.min.y > viewport.max.y {
            continue;
        }
        let resp = ui.interact(
            sr.intersect(viewport),
            egui::Id::NULL.with(("ed_av_bg_color", slot)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        if slot == 0 {
            let is_none = matches!(cur_bg, AiAvatarBackground::None);
            ui.painter().rect_filled(sr, CornerRadius::same(5), Color32::from_rgb(0x36, 0x36, 0x3B));
            let nc = sr.center();
            let nr = sw_size * 0.24;
            ui.painter().circle_stroke(nc, nr, Stroke::new(1.4, Color32::from_rgb(0x9E, 0x9E, 0xA6)));
            ui.painter().line_segment(
                [Pos2::new(nc.x - nr * 0.68, nc.y - nr * 0.68), Pos2::new(nc.x + nr * 0.68, nc.y + nr * 0.68)],
                Stroke::new(1.4, Color32::from_rgb(0x9E, 0x9E, 0xA6)),
            );
            if is_none {
                ui.painter().rect_stroke(
                    sr,
                    CornerRadius::same(5),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                set_bg = Some(AiAvatarBackground::None);
                av_st.bg_custom_color_open = false;
            }
        } else if slot == 1 {
            paint_color_wheel_swatch(ui.painter(), sr);
            spectrum_anchor = Some(sr);
            if av_st.bg_custom_color_open {
                ui.painter().rect_stroke(
                    sr,
                    CornerRadius::same(5),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                av_st.bg_custom_color_open = !av_st.bg_custom_color_open;
            }
        } else {
            let [r, g, b] = AI_AVATAR_BG_COLORS[slot - 2];
            let rgba = [r, g, b, 255];
            let active = cur_bg == AiAvatarBackground::SolidColor(rgba);
            ui.painter().rect_filled(sr, CornerRadius::same(5), Color32::from_rgb(r, g, b));
            if active || resp.hovered() {
                ui.painter().rect_stroke(
                    sr,
                    CornerRadius::same(5),
                    Stroke::new(
                        if active { 1.8 } else { 1.0 },
                        if active { rgb(EditorPalette::BRAND_CYAN) } else { Color32::WHITE },
                    ),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                set_bg = Some(AiAvatarBackground::SolidColor(rgba));
                av_st.bg_custom_color_open = false;
            }
        }
    }

    cur_y += (vis_color_rows as f32) * (sw_size + sw_gap);

    // Centered chevron under Colors (`"Show more"` / `"Show less"`, `ins_074.png`).
    cur_y += paint_expand_more_chevron_row(
        ui,
        viewport,
        cur_y,
        &mut av_st.bg_colors_expanded,
        cleartype_text,
        "ed_av_bg_colors_more",
    );

    // 2. `Images` sub-section (`f_016.png`, `f_092.png`: 4-column studio cards `[⊘]`, `[🖼️+]`, preset interiors).
    if cur_y + 18.0 >= viewport.min.y && cur_y <= viewport.max.y {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(viewport.min.x, cur_y + 8.0),
            "Images",
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0xBA, 0xBA, 0xC4),
            panel_bg,
        );
    }
    cur_y += 22.0;

    let img_gap = 8.0_f32;
    let img_sz = ((inner_w - 3.0 * img_gap) / 4.0).floor().max(46.0);
    let img_total = 2 + AI_AVATAR_BG_IMAGES.len();
    let all_img_rows = img_total.div_ceil(4);
    let vis_img_rows = if av_st.bg_images_expanded {
        all_img_rows
    } else {
        all_img_rows.min(2)
    };
    let visible_slots = if av_st.bg_images_expanded {
        img_total
    } else {
        img_total.min(8)
    };
    let mut toggle_fav_bg: Option<&'static str> = None;

    for slot in 0..visible_slots {
        let col = slot % 4;
        let row = slot / 4;
        let ix = (viewport.min.x + (col as f32) * (img_sz + img_gap)).round();
        let iy = (cur_y + (row as f32) * (img_sz + img_gap)).round();
        let ir = Rect::from_min_size(Pos2::new(ix, iy), Vec2::splat(img_sz));
        if ir.max.y < viewport.min.y || ir.min.y > viewport.max.y {
            continue;
        }
        let hit = ir.intersect(viewport);

        if slot == 0 {
            let resp = ui.interact(hit, egui::Id::NULL.with("ed_av_bg_img_none"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().rect_filled(ir, CornerRadius::same(7), Color32::from_rgb(0x36, 0x36, 0x3B));
            let nc = ir.center();
            let nr = img_sz * 0.24;
            ui.painter().circle_stroke(nc, nr, Stroke::new(1.5, Color32::from_rgb(0xA0, 0xA0, 0xAA)));
            ui.painter().line_segment(
                [Pos2::new(nc.x - nr * 0.68, nc.y - nr * 0.68), Pos2::new(nc.x + nr * 0.68, nc.y + nr * 0.68)],
                Stroke::new(1.5, Color32::from_rgb(0xA0, 0xA0, 0xAA)),
            );
            if matches!(cur_bg, AiAvatarBackground::None) {
                ui.painter().rect_stroke(
                    ir,
                    CornerRadius::same(7),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                set_bg = Some(AiAvatarBackground::None);
            }
        } else if slot == 1 {
            let resp = ui.interact(hit, egui::Id::NULL.with("ed_av_bg_img_upload"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let bg_c = if resp.hovered() { Color32::from_rgb(0x3E, 0x3E, 0x44) } else { Color32::from_rgb(0x36, 0x36, 0x3B) };
            ui.painter().rect_filled(ir, CornerRadius::same(7), bg_c);
            paint_add_portrait_glyph(ui.painter(), ir.center(), Color32::from_rgb(0xD8, 0xD8, 0xE2));
            if matches!(cur_bg, AiAvatarBackground::CustomImage(_)) {
                ui.painter().rect_stroke(
                    ir,
                    CornerRadius::same(7),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                let arc = custom_bg_img_pick_handle(ui.ctx());
                let mut launch = false;
                if let Ok(mut g) = arc.lock() {
                    if !g.picking {
                        g.picking = true;
                        launch = true;
                    }
                }
                if launch {
                    let ctx_clone = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let picked = super::media_context_menu::pick_single_file_win32(
                            "Select Avatar Background Image",
                            "Image files (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files (*.*)\0*.*\0\0",
                        );
                        if let Ok(mut g) = arc.lock() {
                            g.picking = false;
                            g.picked = picked.map(|p| p.to_string_lossy().replace('\\', "/"));
                        }
                        ctx_clone.request_repaint();
                    });
                }
            }
        } else {
            let spec = &AI_AVATAR_BG_IMAGES[slot - 2];
            let star_r = Rect::from_center_size(
                Pos2::new(ir.center().x - 8.5, ir.max.y - 10.5),
                Vec2::splat(16.0),
            );
            let card_resp = ui.interact(
                hit,
                egui::Id::NULL.with(("ed_av_bg_img", spec.id)),
                Sense::click(),
            );
            let star_resp = ui.interact(
                star_r.intersect(viewport),
                egui::Id::NULL.with(("ed_av_bg_img_star", spec.id)),
                Sense::click(),
            );
            if card_resp.hovered() || star_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            paint_bg_image_thumbnail(ui.painter(), ir, spec);
            let active = matches!(&cur_bg, AiAvatarBackground::PresetImage(id) if id == spec.id);
            let is_fav = state.is_ai_bg_favorite(spec.id);

            ui.painter().circle_filled(
                star_r.center(),
                6.8,
                Color32::from_rgba_unmultiplied(18, 18, 22, 185),
            );
            paint_star_glyph(
                ui.painter(),
                star_r.center(),
                3.6,
                if is_fav { rgb(EditorPalette::BRAND_CYAN) } else { Color32::WHITE },
                is_fav,
            );
            if active {
                ui.painter().rect_stroke(
                    ir,
                    CornerRadius::same(7),
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            if star_resp.clicked() {
                toggle_fav_bg = Some(spec.id);
            } else if card_resp.clicked() {
                set_bg = Some(AiAvatarBackground::PresetImage(spec.id.to_owned()));
                av_st.downloaded_ids.insert(spec.id.to_owned());
            }
        }
    }

    if let Some(fid) = toggle_fav_bg {
        state.toggle_favorite_ai_bg(fid);
    }
    if let Some(new_bg) = set_bg {
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip
                .text_style
                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
            st.ai_avatar_bg = new_bg;
        }
    }
    if av_st.bg_custom_color_open {
        if let Some(anchor) = spectrum_anchor {
            paint_custom_bg_color_popover(ui.ctx(), anchor, state, av_st, cleartype_text);
        }
    }

    cur_y += (vis_img_rows as f32) * (img_sz + img_gap);
    if all_img_rows > 2 {
        cur_y += paint_expand_more_chevron_row(
            ui,
            viewport,
            cur_y,
            &mut av_st.bg_images_expanded,
            cleartype_text,
            "ed_av_bg_images_more",
        );
    }
    cur_y + 6.0
}

fn paint_expand_more_chevron_row(
    ui: &mut egui::Ui,
    viewport: Rect,
    cur_y: f32,
    expanded: &mut bool,
    cleartype_text: &mut ClearTypeTextCache,
    salt: &'static str,
) -> f32 {
    let more_r = Rect::from_center_size(Pos2::new(viewport.center().x, cur_y + 9.0), Vec2::new(36.0, 18.0));
    if more_r.max.y >= viewport.min.y && more_r.min.y <= viewport.max.y {
        let mresp = ui.interact(more_r.intersect(viewport), egui::Id::NULL.with(salt), Sense::click());
        if mresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let tip_bg = Color32::from_rgb(0x20, 0x20, 0x23);
            let tip_r = Rect::from_center_size(
                Pos2::new(more_r.center().x, more_r.max.y + 11.0),
                Vec2::new(68.0, 20.0),
            );
            ui.painter().rect_filled(tip_r, CornerRadius::same(4), tip_bg);
            ui.painter().rect_stroke(
                tip_r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x43)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                tip_r.center(),
                if *expanded { "Show less" } else { "Show more" },
                10.0,
                CtWeight::Regular,
                Color32::WHITE,
                tip_bg,
            );
        }
        paint_drawer_chevron(
            ui.painter(),
            more_r.center(),
            *expanded,
            if mresp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xB8, 0xB8, 0xC2) },
        );
        if mresp.clicked() {
            *expanded = !*expanded;
        }
    }
    24.0
}

fn paint_color_wheel_swatch(painter: &egui::Painter, rect: Rect) {
    let slices: [Color32; 6] = [
        Color32::from_rgb(0xF0, 0x4E, 0x4E),
        Color32::from_rgb(0xF2, 0xBA, 0x38),
        Color32::from_rgb(0x46, 0xCE, 0x5B),
        Color32::from_rgb(0x36, 0xBD, 0xE6),
        Color32::from_rgb(0x6D, 0x5B, 0xEB),
        Color32::from_rgb(0xEA, 0x4F, 0xAA),
    ];
    let sw = rect.width() / 6.0;
    for (i, col) in slices.into_iter().enumerate() {
        let strip = Rect::from_min_max(
            Pos2::new(rect.min.x + (i as f32) * sw, rect.min.y),
            Pos2::new(rect.min.x + ((i + 1) as f32) * sw, rect.max.y),
        );
        painter.rect_filled(strip, CornerRadius::same(if i == 0 || i == 5 { 4 } else { 0 }), col);
    }
}

fn paint_custom_bg_color_popover(
    ctx: &egui::Context,
    anchor: Rect,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let pop_bg = Color32::from_rgb(0x28, 0x28, 0x2C);
    let pop_r = Rect::from_min_size(Pos2::new(anchor.min.x, anchor.max.y + 4.0), Vec2::new(164.0, 94.0));
    egui::Area::new(egui::Id::NULL.with("ed_av_bg_custom_rgb_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(pop_r, CornerRadius::same(7), pop_bg);
            ui.painter().rect_stroke(
                pop_r,
                CornerRadius::same(7),
                Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x47)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(pop_r.min.x + 10.0, pop_r.min.y + 14.0),
                "Custom background color",
                10.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                pop_bg,
            );
            let presets: [[u8; 3]; 5] = [
                [0x00, 0xC1, 0xCD],
                [0x26, 0xA8, 0x5E],
                [0xE6, 0x4C, 0x65],
                [0xF0, 0xB4, 0x29],
                [0x7B, 0x61, 0xFF],
            ];
            for (i, rgb_val) in presets.into_iter().enumerate() {
                let pr = Rect::from_min_size(
                    Pos2::new(pop_r.min.x + 10.0 + (i as f32) * 30.0, pop_r.min.y + 30.0),
                    Vec2::splat(22.0),
                );
                let resp = ui.interact(pr, egui::Id::NULL.with(("ed_av_bg_cust_rgb", i)), Sense::click());
                ui.painter().rect_filled(
                    pr,
                    CornerRadius::same(4),
                    Color32::from_rgb(rgb_val[0], rgb_val[1], rgb_val[2]),
                );
                if resp.clicked() {
                    av_st.custom_bg_rgb = rgb_val;
                    if let Some(clip) = state.selected_text_clip_mut() {
                        let st = clip
                            .text_style
                            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                        st.ai_avatar_bg = AiAvatarBackground::SolidColor([rgb_val[0], rgb_val[1], rgb_val[2], 255]);
                    }
                    av_st.bg_custom_color_open = false;
                }
            }
            let apply_r = Rect::from_min_size(Pos2::new(pop_r.min.x + 10.0, pop_r.max.y - 26.0), Vec2::new(144.0, 20.0));
            let apply_resp = ui.interact(apply_r, egui::Id::NULL.with("ed_av_bg_cust_apply"), Sense::click());
            let cbg = rgb(EditorPalette::BRAND_CYAN);
            ui.painter().rect_filled(apply_r, CornerRadius::same(4), cbg);
            cleartype_text.paint_center_w(
                ui,
                apply_r.center(),
                "Apply",
                10.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0E, 0x16, 0x18),
                cbg,
            );
            if apply_resp.clicked() {
                let [r, g, b] = av_st.custom_bg_rgb;
                if let Some(clip) = state.selected_text_clip_mut() {
                    let st = clip
                        .text_style
                        .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                    st.ai_avatar_bg = AiAvatarBackground::SolidColor([r, g, b, 255]);
                }
                av_st.bg_custom_color_open = false;
            }
        });
}

/// Paints a studio interior backdrop artwork inside `rect` with configurable corner rounding.
pub(super) fn paint_bg_image_rect(
    painter: &egui::Painter,
    rect: Rect,
    spec: &AiAvatarBgImageSpec,
    corner: CornerRadius,
) {
    let wall = Color32::from_rgb(spec.wall_rgb[0], spec.wall_rgb[1], spec.wall_rgb[2]);
    let accent = Color32::from_rgb(spec.accent_rgb[0], spec.accent_rgb[1], spec.accent_rgb[2]);
    let floor = Color32::from_rgb(spec.floor_rgb[0], spec.floor_rgb[1], spec.floor_rgb[2]);
    painter.rect_filled(rect, corner, wall);
    let floor_r = Rect::from_min_max(
        Pos2::new(rect.min.x, rect.min.y + rect.height() * 0.68),
        rect.max,
    );
    painter.rect_filled(floor_r, corner, floor);
    let win_r = Rect::from_min_size(
        Pos2::new(rect.min.x + rect.width() * 0.14, rect.min.y + rect.height() * 0.14),
        Vec2::new(rect.width() * 0.34, rect.height() * 0.42),
    );
    painter.rect_filled(win_r, CornerRadius::same(3), accent);
    let desk_r = Rect::from_min_size(
        Pos2::new(rect.min.x + rect.width() * 0.56, rect.min.y + rect.height() * 0.48),
        Vec2::new(rect.width() * 0.32, rect.height() * 0.24),
    );
    painter.rect_filled(desk_r, CornerRadius::same(3), floor);
}

/// Paints a studio interior backdrop thumbnail inside `Background > Images` cards.
pub(super) fn paint_bg_image_thumbnail(
    painter: &egui::Painter,
    rect: Rect,
    spec: &AiAvatarBgImageSpec,
) {
    paint_bg_image_rect(painter, rect, spec, CornerRadius::same(7));
}

#[derive(Default)]
struct CustomPhotoAvatarPickState {
    picking: bool,
    picked: Option<String>,
}

fn custom_photo_pick_handle(ctx: &egui::Context) -> Arc<Mutex<CustomPhotoAvatarPickState>> {
    let id = egui::Id::NULL.with("ed_av_custom_photo_pick_arc");
    ctx.data(|d| d.get_temp::<Arc<Mutex<CustomPhotoAvatarPickState>>>(id))
        .unwrap_or_else(|| {
            let arc = Arc::new(Mutex::new(CustomPhotoAvatarPickState::default()));
            ctx.data_mut(|d| d.insert_temp(id, arc.clone()));
            arc
        })
}

fn launch_custom_photo_picker(ctx: &egui::Context) {
    let arc = custom_photo_pick_handle(ctx);
    let mut launch = false;
    if let Ok(mut guard) = arc.lock() {
        if !guard.picking {
            guard.picking = true;
            launch = true;
        }
    }
    if launch {
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let picked = super::media_context_menu::pick_single_file_win32(
                "Open",
                "Image files (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files (*.*)\0*.*\0\0",
            );
            if let Ok(mut guard) = arc.lock() {
                guard.picking = false;
                guard.picked = picked.map(|p| p.to_string_lossy().replace('\\', "/"));
            }
            ctx_clone.request_repaint();
        });
    }
}

fn poll_custom_photo_avatar_picker(ctx: &egui::Context, state: &mut EditorWorkspaceState) {
    let arc = custom_photo_pick_handle(ctx);
    let picked = arc.lock().ok().and_then(|mut g| g.picked.take());
    if let Some(path) = picked {
        let fname = path
            .rsplit('/')
            .next()
            .and_then(|n| n.split('.').next())
            .unwrap_or("Photo Avatar")
            .to_owned();
        let cid = state.add_custom_ai_avatar(
            fname,
            CustomAiAvatarSource::Photo,
            path,
            media::local_time_hms(),
        );
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip
                .text_style
                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
            st.set_custom_ai_avatar(Some(&cid));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_my_avatars_section(
    ui: &mut egui::Ui,
    viewport: Rect,
    inner_w: f32,
    col_w: f32,
    thumb_h: f32,
    cell_h: f32,
    col_gap: f32,
    row_gap: f32,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let mut y = (viewport.min.y - av_st.grid_scroll_y).round();
    let card_h = 64.0_f32;
    let gap = 10.0_f32;

    // 1. Banner 1: `Create with video [✦ 0]` (`ins_032.png`).
    let vid_r = Rect::from_min_size(Pos2::new(viewport.min.x, y), Vec2::new(inner_w, card_h));
    if vid_r.max.y >= viewport.min.y && vid_r.min.y <= viewport.max.y {
        let resp = ui.interact(
            vid_r.intersect(viewport),
            egui::Id::NULL.with("ed_av_create_video_banner"),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cbg = if resp.hovered() { Color32::from_rgb(0x36, 0x36, 0x3C) } else { Color32::from_rgb(0x2E, 0x2E, 0x33) };
        ui.painter().rect_filled(vid_r, CornerRadius::same(8), cbg);
        paint_add_portrait_glyph(ui.painter(), Pos2::new(vid_r.min.x + 24.0, vid_r.center().y), Color32::from_rgb(0xD8, 0xD8, 0xE2));
        let tx = vid_r.min.x + 44.0;
        let title_y = (vid_r.center().y - 8.0).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx, title_y),
            "Create with video",
            12.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            cbg,
        );
        let tw = cleartype_text.measure_width(ui, "Create with video", 12.0, CtWeight::SemiBold, Color32::WHITE, cbg);
        // Small credit pill badge (`[✦ 0]` matching `ins_032.png`).
        let badge_r = Rect::from_min_size(Pos2::new(tx + tw + 8.0, title_y - 7.0), Vec2::new(34.0, 14.0));
        ui.painter().rect_filled(badge_r, CornerRadius::same(3), Color32::from_rgb(0x23, 0x23, 0x28));
        ui.painter().rect_stroke(
            badge_r,
            CornerRadius::same(3),
            Stroke::new(0.8, Color32::from_rgb(0x52, 0x52, 0x5C)),
            StrokeKind::Inside,
        );
        cleartype_text.paint_center_w(
            ui,
            badge_r.center(),
            "✦ 0",
            9.5,
            CtWeight::SemiBold,
            rgb(EditorPalette::BRAND_CYAN),
            Color32::from_rgb(0x23, 0x23, 0x28),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx, (vid_r.center().y + 10.0).round()),
            "Create your AI avatar with a 10s video.",
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x98, 0x98, 0xA2),
            cbg,
        );
        paint_right_chevron(ui.painter(), Pos2::new(vid_r.max.x - 16.0, vid_r.center().y), Color32::from_rgb(0x9E, 0x9E, 0xA8));
        if resp.clicked() {
            av_st.video_wizard_open = true;
        }
    }
    y += card_h + gap;

    // 2. Banner 2: `Create with photo` (`ins_032.png`).
    let ph_r = Rect::from_min_size(Pos2::new(viewport.min.x, y), Vec2::new(inner_w, card_h));
    if ph_r.max.y >= viewport.min.y && ph_r.min.y <= viewport.max.y {
        let resp = ui.interact(
            ph_r.intersect(viewport),
            egui::Id::NULL.with("ed_av_create_photo_banner"),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cbg = if resp.hovered() { Color32::from_rgb(0x36, 0x36, 0x3C) } else { Color32::from_rgb(0x2E, 0x2E, 0x33) };
        ui.painter().rect_filled(ph_r, CornerRadius::same(8), cbg);
        paint_photo_glyph(ui.painter(), Pos2::new(ph_r.min.x + 24.0, ph_r.center().y), Color32::from_rgb(0xD8, 0xD8, 0xE2));
        let tx = ph_r.min.x + 44.0;
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx, (ph_r.center().y - 8.0).round()),
            "Create with photo",
            12.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            cbg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx, (ph_r.center().y + 10.0).round()),
            "Make your photo talk or sing.",
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x98, 0x98, 0xA2),
            cbg,
        );
        paint_right_chevron(ui.painter(), Pos2::new(ph_r.max.x - 16.0, ph_r.center().y), Color32::from_rgb(0x9E, 0x9E, 0xA8));
        if resp.clicked() {
            if state.ai_avatar_notice_accepted {
                launch_custom_photo_picker(ui.ctx());
            } else {
                av_st.notice_modal_open = true;
            }
        }
    }
    y += card_h + 12.0;

    // 3. Saved `CustomAiAvatar` 3-column grid below banners (`My avatars`).
    if state.custom_ai_avatars.is_empty() {
        return;
    }
    let (_, sel_custom) = active_ai_avatar_ids(state);
    let mut del_id: Option<String> = None;
    let mut sel_id: Option<String> = None;
    let avatars = state.custom_ai_avatars.clone();
    for (idx, cav) in avatars.iter().enumerate() {
        let col = idx % 3;
        let row = idx / 3;
        let cx = (viewport.min.x + (col as f32) * (col_w + col_gap)).round();
        let cy = (y + (row as f32) * (cell_h + row_gap)).round();
        let cr = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(col_w, thumb_h));
        if cr.max.y < viewport.min.y || cr.min.y > viewport.max.y {
            continue;
        }
        let del_r = Rect::from_center_size(Pos2::new(cr.max.x - 12.0, cr.min.y + 12.0), Vec2::splat(16.0));
        let resp = ui.interact(
            cr.intersect(viewport),
            egui::Id::NULL.with(("ed_av_custom_card", idx, &cav.id)),
            Sense::click(),
        );
        let dresp = ui.interact(
            del_r.intersect(viewport),
            egui::Id::NULL.with(("ed_av_custom_del", idx, &cav.id)),
            Sense::click(),
        );
        if resp.hovered() || dresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let is_sel = sel_custom.as_deref() == Some(cav.id.as_str());
        super::ai_avatar_thumbs::paint_ai_avatar_raster_thumbnail(
            ui,
            cr,
            &AI_AVATAR_PRESETS[idx % AI_AVATAR_PRESETS.len()],
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        );
        let badge_txt = match cav.source {
            CustomAiAvatarSource::Video => "VIDEO",
            CustomAiAvatarSource::Photo => "PHOTO",
        };
        let tag_r = Rect::from_min_size(Pos2::new(cr.min.x + 6.0, cr.min.y + 6.0), Vec2::new(38.0, 14.0));
        ui.painter().rect_filled(tag_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(16, 18, 22, 200));
        cleartype_text.paint_center_w(
            ui,
            tag_r.center(),
            badge_txt,
            8.5,
            CtWeight::SemiBold,
            rgb(EditorPalette::BRAND_CYAN),
            Color32::from_rgb(0x16, 0x18, 0x1C),
        );
        if is_sel {
            ui.painter().rect_stroke(
                cr,
                CornerRadius::same(AiAvatarPanelMetrics::CARD_CORNER_RADIUS),
                Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
        }
        if resp.hovered() || dresp.hovered() {
            ui.painter().circle_filled(del_r.center(), 7.5, Color32::from_rgba_unmultiplied(20, 20, 24, 210));
            cleartype_text.paint_center_w(ui, del_r.center(), "×", 11.0, CtWeight::SemiBold, Color32::WHITE, Color32::from_rgb(0x14, 0x14, 0x18));
        }
        let fitted = truncate_label(
            ui,
            cleartype_text,
            &cav.name,
            AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE,
            col_w - 2.0,
            panel_bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(cx, (cr.max.y + 11.0).round()),
            &fitted,
            AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE,
            CtWeight::Regular,
            if is_sel {
                Color32::WHITE
            } else {
                rgb(EditorPalette::TEXT_SECONDARY)
            },
            panel_bg,
        );
        if dresp.clicked() {
            del_id = Some(cav.id.clone());
        } else if resp.clicked() {
            sel_id = Some(cav.id.clone());
        }
    }

    if let Some(did) = del_id {
        state.remove_custom_ai_avatar(&did);
    } else if let Some(sid) = sel_id {
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip
                .text_style
                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
            st.set_custom_ai_avatar(Some(&sid));
        }
    }
}

fn paint_right_chevron(painter: &egui::Painter, c: Pos2, col: Color32) {
    painter.line_segment([Pos2::new(c.x - 2.5, c.y - 4.0), Pos2::new(c.x + 2.5, c.y)], Stroke::new(1.4, col));
    painter.line_segment([Pos2::new(c.x + 2.5, c.y), Pos2::new(c.x - 2.5, c.y + 4.0)], Stroke::new(1.4, col));
}

fn paint_photo_glyph(painter: &egui::Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, Vec2::new(16.0, 14.0));
    painter.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.3, col), StrokeKind::Inside);
    painter.circle_filled(Pos2::new(r.min.x + 4.5, r.min.y + 4.5), 1.5, col);
    painter.line_segment([Pos2::new(r.min.x + 2.5, r.max.y - 2.5), Pos2::new(r.min.x + 6.5, r.center().y)], Stroke::new(1.3, col));
    painter.line_segment([Pos2::new(r.min.x + 6.5, r.center().y), Pos2::new(r.max.x - 2.5, r.max.y - 2.5)], Stroke::new(1.3, col));
}

fn paint_ai_avatar_notice_modal(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const W: f32 = 340.0;
    const H: f32 = 248.0;
    let screen = ctx.content_rect();
    let modal_r = Rect::from_center_size(screen.center(), Vec2::new(W, H));
    let mbg = Color32::from_rgb(0x28, 0x28, 0x2B);

    egui::Area::new(egui::Id::NULL.with("ed_av_notice_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(modal_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(modal_r, CornerRadius::same(10), mbg);
            ui.painter().rect_stroke(
                modal_r,
                CornerRadius::same(10),
                Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x45)),
                StrokeKind::Inside,
            );
            let x0 = modal_r.min.x + 20.0;
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(x0, modal_r.min.y + 24.0),
                "Notice",
                14.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                mbg,
            );

            let body_lines = [
                "By using this feature, you confirm that you own or have",
                "permission to use the uploaded photo, video, or audio.",
                "You agree that your content will comply with laws, not",
                "infringe third-party rights, and adhere to AlurStudio's",
                "Community Guidelines. You take full responsibility for",
                "any infringement or misuse. We are not liable for",
                "unauthorized use of uploaded content. By using this",
                "feature, you agree to our Terms of Service and Privacy",
                "Policy, including indemnity provisions.",
            ];
            for (li, line) in body_lines.iter().enumerate() {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(x0, modal_r.min.y + 48.0 + (li as f32) * 16.5),
                    line,
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xC2, 0xC2, 0xCA),
                    mbg,
                );
            }

            let btn_y = modal_r.max.y - 40.0;
            let allow_r = Rect::from_min_size(Pos2::new(modal_r.max.x - 166.0, btn_y), Vec2::new(70.0, 26.0));
            let cancel_r = Rect::from_min_size(Pos2::new(modal_r.max.x - 88.0, btn_y), Vec2::new(70.0, 26.0));
            let allow_resp = ui.interact(allow_r, egui::Id::NULL.with("ed_av_notice_allow"), Sense::click());
            let cancel_resp = ui.interact(cancel_r, egui::Id::NULL.with("ed_av_notice_cancel"), Sense::click());
            if allow_resp.hovered() || cancel_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let cyan = if allow_resp.hovered() {
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(allow_r, CornerRadius::same(6), cyan);
            cleartype_text.paint_center_w(
                ui,
                allow_r.center(),
                "Allow",
                11.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0E, 0x16, 0x18),
                cyan,
            );
            let cbg = if cancel_resp.hovered() {
                Color32::from_rgb(0x4C, 0x4C, 0x52)
            } else {
                Color32::from_rgb(0x40, 0x40, 0x45)
            };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(6), cbg);
            cleartype_text.paint_center_w(ui, cancel_r.center(), "Cancel", 11.0, CtWeight::SemiBold, Color32::WHITE, cbg);

            if cancel_resp.clicked() {
                av_st.notice_modal_open = false;
            } else if allow_resp.clicked() {
                state.ai_avatar_notice_accepted = true;
                av_st.notice_modal_open = false;
                launch_custom_photo_picker(ctx);
            }
        });
}

#[derive(Default)]
struct CustomVideoPickState {
    picking: bool,
    picked: Option<String>,
}

fn custom_video_pick_handle(ctx: &egui::Context) -> Arc<Mutex<CustomVideoPickState>> {
    let id = egui::Id::NULL.with("ed_av_custom_video_pick_arc");
    ctx.data(|d| d.get_temp::<Arc<Mutex<CustomVideoPickState>>>(id))
        .unwrap_or_else(|| {
            let arc = Arc::new(Mutex::new(CustomVideoPickState::default()));
            ctx.data_mut(|d| d.insert_temp(id, arc.clone()));
            arc
        })
}

fn paint_create_video_avatar_wizard_modal(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let pick_arc = custom_video_pick_handle(ctx);
    if let Ok(mut g) = pick_arc.lock() {
        if let Some(p) = g.picked.take() {
            av_st.video_wizard_path = p;
            g.picking = false;
        }
    }

    const W: f32 = 620.0;
    const H: f32 = 500.0;
    let screen = ctx.content_rect();
    let modal_r = Rect::from_center_size(screen.center(), Vec2::new(W, H));
    let mbg = Color32::from_rgb(0x1E, 0x1E, 0x22);
    let cyan = rgb(EditorPalette::BRAND_CYAN);

    egui::Area::new(egui::Id::NULL.with("ed_av_video_wizard_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(modal_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(modal_r, CornerRadius::same(10), mbg);
            ui.painter().rect_stroke(
                modal_r,
                CornerRadius::same(10),
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x44)),
                StrokeKind::Inside,
            );

            // Top bar: `Create AI avatar` + `[×]` + Stepper `(1) Upload — (2) Consent — (3) Submit` (`modal_full_030.png`).
            let top_bg = Color32::from_rgb(0x21, 0x2A, 0x30);
            let hdr_r = Rect::from_min_size(modal_r.min, Vec2::new(W, 44.0));
            ui.painter().rect_filled(hdr_r, CornerRadius::same(10), top_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(hdr_r.min.x + 18.0, hdr_r.center().y),
                "Create AI avatar",
                12.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                top_bg,
            );

            let close_r = Rect::from_center_size(
                Pos2::new(hdr_r.max.x - 18.0, hdr_r.center().y),
                Vec2::splat(22.0),
            );
            let close_resp = ui.interact(close_r, egui::Id::NULL.with("ed_av_vwiz_close"), Sense::click());
            if close_resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_center_w(
                ui,
                close_r.center(),
                "×",
                16.0,
                CtWeight::Regular,
                if close_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xAA, 0xAA, 0xB4) },
                top_bg,
            );

            // Center stepper in header.
            let step_titles = ["Upload", "Consent", "Submit"];
            let step_x0 = (modal_r.center().x - 148.0).round();
            for (si, st_name) in step_titles.iter().enumerate() {
                let bx = step_x0 + (si as f32) * 108.0;
                let active = usize::from(av_st.video_wizard_step) == si;
                paint_step_badge(
                    ui,
                    cleartype_text,
                    Pos2::new(bx, hdr_r.center().y - 10.0),
                    &(si + 1).to_string(),
                    st_name,
                    active,
                    top_bg,
                );
                if si < 2 {
                    ui.painter().line_segment(
                        [Pos2::new(bx + 76.0, hdr_r.center().y), Pos2::new(bx + 100.0, hdr_r.center().y)],
                        Stroke::new(1.0, Color32::from_rgb(0x46, 0x4E, 0x56)),
                    );
                }
            }

            let bx0 = modal_r.min.x + 28.0;
            let bx1 = modal_r.max.x - 28.0;
            let body_top = hdr_r.max.y + 18.0;
            let footer_y = modal_r.max.y - 44.0;

            match av_st.video_wizard_step {
                0 => {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 10.0),
                        "Upload your video",
                        16.5,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        mbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 32.0),
                        "Create your AI avatar with a 10s–5m video. Your appearance and voice will be replicated.",
                        11.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xB6, 0xB6, 0xC0),
                        mbg,
                    );

                    // Two columns: Filming Tutorial card (left) + Dashed Drop Zone (right).
                    let card_top = body_top + 54.0;
                    let col_w = ((bx1 - bx0 - 20.0) * 0.5).floor();
                    let col_h = (footer_y - card_top - 22.0).max(180.0);

                    let tut_r = Rect::from_min_size(Pos2::new(bx0, card_top), Vec2::new(col_w, col_h));
                    ui.painter().rect_filled(tut_r, CornerRadius::same(8), Color32::BLACK);
                    let thumb_box = Rect::from_center_size(tut_r.center(), Vec2::new(col_w - 16.0, 148.0));
                    let tut_bg = Color32::from_rgb(0x28, 0x26, 0x3D);
                    ui.painter().rect_filled(thumb_box, CornerRadius::same(6), tut_bg);
                    paint_avatar_portrait(
                        ui.painter(),
                        Rect::from_min_size(
                            Pos2::new(thumb_box.max.x - 102.0, thumb_box.min.y + 8.0),
                            Vec2::new(88.0, 132.0),
                        ),
                        &AI_AVATAR_PRESETS[7],
                        true,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(thumb_box.min.x + 14.0, thumb_box.center().y - 18.0),
                        "AI Avatar",
                        13.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        tut_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(thumb_box.min.x + 14.0, thumb_box.center().y),
                        "Filming Tutorial",
                        13.0,
                        CtWeight::SemiBold,
                        cyan,
                        tut_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(thumb_box.min.x + 14.0, thumb_box.center().y + 22.0),
                        if av_st.video_wizard_tutorial_playing {
                            "Playing Step-by-step Guide..."
                        } else {
                            "Step-by-step Guide"
                        },
                        10.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xCC, 0xCC, 0xD6),
                        tut_bg,
                    );
                    let play_r = Rect::from_center_size(thumb_box.center(), Vec2::splat(36.0));
                    let play_resp = ui.interact(play_r, egui::Id::NULL.with("ed_av_tut_play"), Sense::click());
                    if play_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().circle_filled(play_r.center(), 17.0, Color32::from_rgba_unmultiplied(12, 12, 16, 200));
                    cleartype_text.paint_center_w(
                        ui,
                        play_r.center(),
                        if av_st.video_wizard_tutorial_playing { "❚❚" } else { "▶" },
                        12.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        Color32::from_rgb(0x0C, 0x0C, 0x10),
                    );
                    if play_resp.clicked() {
                        av_st.video_wizard_tutorial_playing = !av_st.video_wizard_tutorial_playing;
                    }

                    // Dashed Upload Drop Zone on right (`modal_full_030.png`).
                    let drop_r = Rect::from_min_size(Pos2::new(bx0 + col_w + 20.0, card_top), Vec2::new(col_w, col_h));
                    let drop_resp = ui.interact(drop_r, egui::Id::NULL.with("ed_av_vwiz_drop"), Sense::click());
                    if drop_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let d_bg = if drop_resp.hovered() { Color32::from_rgb(0x27, 0x27, 0x2C) } else { Color32::from_rgb(0x22, 0x22, 0x26) };
                    ui.painter().rect_filled(drop_r, CornerRadius::same(8), d_bg);
                    let pts = [drop_r.left_top(), drop_r.right_top(), drop_r.right_bottom(), drop_r.left_bottom(), drop_r.left_top()];
                    for seg in pts.windows(2) {
                        ui.painter().add(egui::Shape::dashed_line(seg, Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4E)), 3.0, 3.0));
                    }
                    let plus_c = Pos2::new(drop_r.center().x, drop_r.center().y - 34.0);
                    ui.painter().circle_filled(plus_c, 16.0, cyan);
                    cleartype_text.paint_center_w(ui, plus_c, "+", 18.0, CtWeight::SemiBold, Color32::from_rgb(0x0E, 0x16, 0x18), cyan);
                    cleartype_text.paint_center_w(
                        ui,
                        Pos2::new(drop_r.center().x, drop_r.center().y - 4.0),
                        if av_st.video_wizard_path.is_empty() {
                            "Drag and drop your video here"
                        } else {
                            "Video sample selected"
                        },
                        12.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        d_bg,
                    );
                    let sub_msg = if av_st.video_wizard_path.is_empty() {
                        "Requirements: MP4/MOV, 10s–5m, 720p–4K, < 1 GB."
                    } else {
                        av_st.video_wizard_path.rsplit('/').next().unwrap_or(&av_st.video_wizard_path)
                    };
                    cleartype_text.paint_center_w(
                        ui,
                        Pos2::new(drop_r.center().x, drop_r.center().y + 18.0),
                        sub_msg,
                        10.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0x98, 0x98, 0xA4),
                        d_bg,
                    );
                    if drop_resp.clicked() {
                        let mut launch = false;
                        if let Ok(mut g) = pick_arc.lock() {
                            if !g.picking {
                                g.picking = true;
                                launch = true;
                            }
                        }
                        if launch {
                            let ctx_clone = ctx.clone();
                            std::thread::spawn(move || {
                                let picked = super::media_context_menu::pick_single_file_win32(
                                    "Choose AI Avatar Training Video",
                                    "Video files (*.mp4;*.mov;*.mkv;*.avi)\0*.mp4;*.mov;*.mkv;*.avi\0All files (*.*)\0*.*\0\0",
                                );
                                if let Ok(mut g) = pick_arc.lock() {
                                    g.picking = false;
                                    g.picked = picked.map(|p| p.to_string_lossy().replace('\\', "/"));
                                }
                                ctx_clone.request_repaint();
                            });
                        }
                    }

                    // Bottom bar: Credits needed / Terms checkbox / Next (`modal_full_030.png`).
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, footer_y - 4.0),
                        "Credits needed  ✦ 0    •    Credits left: 500",
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0xB8, 0xB8, 0xC2),
                        mbg,
                    );
                    let chk_r = Rect::from_min_size(Pos2::new(bx0, footer_y + 10.0), Vec2::splat(14.0));
                    let chk_hit = Rect::from_min_size(Pos2::new(bx0, footer_y + 6.0), Vec2::new(390.0, 22.0));
                    let chk_resp = ui.interact(chk_hit, egui::Id::NULL.with("ed_av_vwiz_terms_chk"), Sense::click());
                    if chk_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        chk_r,
                        CornerRadius::same(3),
                        if av_st.video_wizard_terms_accepted { cyan } else { Color32::from_rgb(0x2E, 0x2E, 0x34) },
                    );
                    ui.painter().rect_stroke(
                        chk_r,
                        CornerRadius::same(3),
                        Stroke::new(1.0, Color32::from_rgb(0x66, 0x66, 0x72)),
                        StrokeKind::Inside,
                    );
                    if av_st.video_wizard_terms_accepted {
                        let tc = chk_r.center();
                        ui.painter().line_segment(
                            [Pos2::new(tc.x - 3.5, tc.y), Pos2::new(tc.x - 1.0, tc.y + 3.0)],
                            Stroke::new(1.6, Color32::from_rgb(0x0E, 0x16, 0x18)),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(tc.x - 1.0, tc.y + 3.0), Pos2::new(tc.x + 4.0, tc.y - 3.0)],
                            Stroke::new(1.6, Color32::from_rgb(0x0E, 0x16, 0x18)),
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(chk_r.max.x + 8.0, chk_r.center().y),
                        "I have read and agree to the Terms and Conditions of Custom AI Avatar Feature.",
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0xB4, 0xB4, 0xBE),
                        mbg,
                    );
                    if chk_resp.clicked() {
                        av_st.video_wizard_terms_accepted = !av_st.video_wizard_terms_accepted;
                    }

                    let next_r = Rect::from_min_size(Pos2::new(bx1 - 76.0, footer_y + 4.0), Vec2::new(76.0, 28.0));
                    let next_resp = ui.interact(next_r, egui::Id::NULL.with("ed_av_vwiz_next0"), Sense::click());
                    let enabled = av_st.video_wizard_terms_accepted;
                    let nbg = if enabled { cyan } else { Color32::from_rgb(0x2B, 0x4A, 0x4F) };
                    if enabled && next_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(next_r, CornerRadius::same(6), nbg);
                    cleartype_text.paint_center_w(
                        ui,
                        next_r.center(),
                        "Next",
                        11.0,
                        CtWeight::SemiBold,
                        if enabled { Color32::from_rgb(0x0E, 0x16, 0x18) } else { Color32::from_rgb(0x6C, 0x86, 0x8A) },
                        nbg,
                    );
                    if enabled && next_resp.clicked() {
                        av_st.video_wizard_step = 1;
                    }
                }
                1 => {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 12.0),
                        "Voice & Appearance Consent",
                        16.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        mbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 38.0),
                        "Name your custom AI avatar and confirm speaker authorization.",
                        11.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xB6, 0xB6, 0xC0),
                        mbg,
                    );
                    let inp_r = Rect::from_min_size(Pos2::new(bx0, body_top + 64.0), Vec2::new(320.0, 30.0));
                    ui.painter().rect_filled(inp_r, CornerRadius::same(6), Color32::from_rgb(0x28, 0x28, 0x2E));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(inp_r.shrink2(Vec2::new(8.0, 4.0))), |ui| {
                        ui.add_sized(
                            inp_r.shrink2(Vec2::new(8.0, 4.0)).size(),
                            egui::TextEdit::singleline(&mut av_st.video_wizard_avatar_name)
                                .id(egui::Id::NULL.with("ed_av_vwiz_name_inp"))
                                .frame(egui::Frame::NONE)
                                .hint_text("My Custom Avatar")
                                .font(FontId::new(11.5, FontFamily::Proportional))
                                .text_color(Color32::WHITE),
                        );
                    });
                    let c_chk_r = Rect::from_min_size(Pos2::new(bx0, body_top + 112.0), Vec2::splat(16.0));
                    let c_chk_resp = ui.interact(
                        c_chk_r,
                        egui::Id::NULL.with("ed_av_vwiz_consent_chk"),
                        Sense::click(),
                    );
                    if c_chk_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        c_chk_r,
                        CornerRadius::same(4),
                        if av_st.video_wizard_consent_checked {
                            cyan
                        } else {
                            Color32::from_rgb(0x28, 0x28, 0x2E)
                        },
                    );
                    ui.painter().rect_stroke(
                        c_chk_r,
                        CornerRadius::same(4),
                        Stroke::new(1.0, if av_st.video_wizard_consent_checked { cyan } else { Color32::from_rgb(0x55, 0x55, 0x62) }),
                        StrokeKind::Inside,
                    );
                    if av_st.video_wizard_consent_checked {
                        let tc = c_chk_r.center();
                        ui.painter().line_segment(
                            [Pos2::new(tc.x - 3.5, tc.y), Pos2::new(tc.x - 1.0, tc.y + 3.0)],
                            Stroke::new(1.6, Color32::from_rgb(0x0E, 0x16, 0x18)),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(tc.x - 1.0, tc.y + 3.0), Pos2::new(tc.x + 4.0, tc.y - 3.0)],
                            Stroke::new(1.6, Color32::from_rgb(0x0E, 0x16, 0x18)),
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(c_chk_r.max.x + 8.0, c_chk_r.center().y),
                        "I confirm speaker voice & likeness authorization for this custom avatar.",
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0xB4, 0xB4, 0xBE),
                        mbg,
                    );
                    if c_chk_resp.clicked() {
                        av_st.video_wizard_consent_checked = !av_st.video_wizard_consent_checked;
                    }

                    let back_r = Rect::from_min_size(Pos2::new(bx1 - 160.0, footer_y + 4.0), Vec2::new(72.0, 28.0));
                    let next_r = Rect::from_min_size(Pos2::new(bx1 - 76.0, footer_y + 4.0), Vec2::new(76.0, 28.0));
                    let back_resp = ui.interact(back_r, egui::Id::NULL.with("ed_av_vwiz_back1"), Sense::click());
                    let next_resp = ui.interact(next_r, egui::Id::NULL.with("ed_av_vwiz_next1"), Sense::click());
                    let consent_ok = av_st.video_wizard_consent_checked;
                    ui.painter().rect_filled(back_r, CornerRadius::same(6), Color32::from_rgb(0x36, 0x36, 0x3C));
                    cleartype_text.paint_center_w(ui, back_r.center(), "Back", 11.0, CtWeight::SemiBold, Color32::WHITE, Color32::from_rgb(0x36, 0x36, 0x3C));
                    let nbg = if consent_ok { cyan } else { Color32::from_rgb(0x2B, 0x4A, 0x4F) };
                    ui.painter().rect_filled(next_r, CornerRadius::same(6), nbg);
                    cleartype_text.paint_center_w(
                        ui,
                        next_r.center(),
                        "Next",
                        11.0,
                        CtWeight::SemiBold,
                        if consent_ok { Color32::from_rgb(0x0E, 0x16, 0x18) } else { Color32::from_rgb(0x6C, 0x86, 0x8A) },
                        nbg,
                    );
                    if back_resp.clicked() {
                        av_st.video_wizard_step = 0;
                    } else if consent_ok && next_resp.clicked() {
                        av_st.video_wizard_step = 2;
                    }
                }
                _ => {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 12.0),
                        "Submit Custom AI Avatar",
                        16.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        mbg,
                    );
                    let display_name = if av_st.video_wizard_avatar_name.trim().is_empty() {
                        "Studio Video Avatar"
                    } else {
                        av_st.video_wizard_avatar_name.trim()
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(bx0, body_top + 48.0),
                        &format!("Avatar Name: {display_name}   •   Credits: 0"),
                        12.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0xCC, 0xCC, 0xD6),
                        mbg,
                    );
                    let sub_r = Rect::from_min_size(Pos2::new(bx1 - 88.0, footer_y + 4.0), Vec2::new(88.0, 28.0));
                    let sub_resp = ui.interact(sub_r, egui::Id::NULL.with("ed_av_vwiz_submit"), Sense::click());
                    ui.painter().rect_filled(sub_r, CornerRadius::same(6), cyan);
                    cleartype_text.paint_center_w(ui, sub_r.center(), "Submit", 11.0, CtWeight::SemiBold, Color32::from_rgb(0x0E, 0x16, 0x18), cyan);
                    if sub_resp.clicked() {
                        let cid = state.add_custom_ai_avatar(
                            av_st.video_wizard_avatar_name.clone(),
                            CustomAiAvatarSource::Video,
                            av_st.video_wizard_path.clone(),
                            media::local_time_hms(),
                        );
                        if let Some(clip) = state.selected_text_clip_mut() {
                            let st = clip
                                .text_style
                                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
                            st.set_custom_ai_avatar(Some(&cid));
                        }
                        av_st.active_category = AiAvatarCategory::MyAvatars;
                        av_st.video_wizard_open = false;
                        av_st.video_wizard_step = 0;
                        av_st.video_wizard_avatar_name.clear();
                        av_st.video_wizard_path.clear();
                    }
                }
            }

            if close_resp.clicked() {
                av_st.video_wizard_open = false;
                av_st.video_wizard_step = 0;
            }
        });
}

fn custom_avatar_fallback_spec() -> AiAvatarPresetSpec {
    AiAvatarPresetSpec {
        id: "custom_avatar",
        name: "Custom Avatar",
        bg_rgb: [0x2A, 0x35, 0x48],
        skin_rgb: [0xD9, 0xA4, 0x82],
        hair_rgb: [0x24, 0x22, 0x2A],
        outfit_rgb: [0x38, 0x62, 0x7E],
        has_glasses: false,
        has_hijab: false,
        is_stylized: false,
        female: false,
        portrait_style: ::timeline::AiAvatarPortraitStyle::ClassicPresenter,
        default_voice_id: "adam_narration",
        categories: &[],
    }
}

fn resolve_ai_avatar_default_voice(preset_id: Option<&str>) -> &'static str {
    if let Some(pid) = preset_id {
        if let Some(preset) = find_ai_avatar(pid) {
            if let Some(v) = find_tts_voice(preset.default_voice_id) {
                return v.id;
            }
        }
    }
    TEXT_TO_SPEECH_VOICES
        .first()
        .map_or("adam_narration", |v| v.id)
}

fn ensure_selected_avatar_voice(state: &mut EditorWorkspaceState) {
    if let Some(clip) = state.selected_text_clip_mut() {
        let st = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        if st.tts_voice_id.is_none() && st.tts_custom_voice_id.is_none() {
            let vid = resolve_ai_avatar_default_voice(st.ai_avatar_id.as_deref());
            st.set_tts_voice(Some(vid));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_step2_add_speech_section(
    ui: &mut egui::Ui,
    vp: Rect,
    state: &mut EditorWorkspaceState,
    av_st: &mut TextAiAvatarUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    ensure_selected_avatar_voice(state);

    let style_snap = state
        .selected_text_clip()
        .map(|c| c.effective_style(&state.caption_style));
    let active_preset = style_snap
        .as_ref()
        .and_then(|s| s.ai_avatar_id.as_deref())
        .and_then(find_ai_avatar);
    let active_custom = style_snap
        .as_ref()
        .and_then(|s| s.ai_avatar_custom_id.as_deref())
        .and_then(|cid| state.custom_ai_avatars.iter().find(|c| c.id == cid))
        .cloned();
    let frame_mode = style_snap
        .as_ref()
        .map_or(AiAvatarFrameMode::HalfBody, |s| s.ai_avatar_frame);
    let active_voice_id = style_snap.as_ref().and_then(|s| s.tts_voice_id.clone());

    // 1. Selected AI avatar summary pill (`Change` -> back to Step 1).
    let card_r = Rect::from_min_size(vp.min, Vec2::new(vp.width(), 48.0));
    let card_bg = Color32::from_rgb(0x23, 0x23, 0x27);
    ui.painter().rect_filled(card_r, CornerRadius::same(8), card_bg);
    let thumb_r = Rect::from_min_size(Pos2::new(card_r.min.x + 6.0, card_r.min.y + 6.0), Vec2::splat(36.0));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if let Some(p) = active_preset {
        super::ai_avatar_thumbs::paint_ai_avatar_raster_thumbnail(ui, thumb_r, p, uv);
    } else if active_custom.is_some() {
        super::ai_avatar_thumbs::paint_ai_avatar_raster_thumbnail(ui, thumb_r, &custom_avatar_fallback_spec(), uv);
    } else {
        ui.painter().rect_filled(thumb_r, CornerRadius::same(6), Color32::from_rgb(0x2E, 0x2E, 0x34));
    }
    let title = active_preset
        .map(|p| p.name.to_owned())
        .or_else(|| active_custom.as_ref().map(|c| c.name.clone()))
        .unwrap_or_else(|| "No avatar selected".to_owned());
    let title_disp = truncate_label(ui, cleartype_text, &title, 11.5, (vp.width() - 120.0).max(40.0), card_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(thumb_r.max.x + 10.0, card_r.min.y + 16.0),
        &title_disp,
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(thumb_r.max.x + 10.0, card_r.min.y + 32.0),
        &format!("Frame: {}", frame_mode.label()),
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0x9E, 0x9E, 0xA8),
        card_bg,
    );
    let chg_r = Rect::from_min_size(
        Pos2::new(card_r.max.x - 62.0, card_r.center().y - 11.0),
        Vec2::new(54.0, 22.0),
    );
    let chg_resp = ui.interact(chg_r, egui::Id::NULL.with("ed_av_step2_change"), Sense::click());
    if chg_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let chg_bg = if chg_resp.hovered() {
        Color32::from_rgb(0x3A, 0x3A, 0x40)
    } else {
        Color32::from_rgb(0x2F, 0x2F, 0x35)
    };
    ui.painter().rect_filled(chg_r, CornerRadius::same(5), chg_bg);
    cleartype_text.paint_center_w(ui, chg_r.center(), "Change", 10.0, CtWeight::SemiBold, cyan, chg_bg);
    if chg_resp.clicked() {
        av_st.step = AiAvatarWizardStep::ChooseAvatar;
    }

    // 2. Speech script editor synced to the selected Text clip (`clip.text`).
    let mut y = card_r.max.y + 12.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(vp.min.x, y + 7.0),
        "Speech script",
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        panel_bg,
    );
    let mut script_buf = state
        .selected_text_clip()
        .map(|c| c.text.clone())
        .unwrap_or_default();
    let count_lbl = format!("{}/500", script_buf.chars().count().min(500));
    let count_w = cleartype_text.measure_width(
        ui,
        &count_lbl,
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0x88, 0x88, 0x92),
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(vp.max.x - count_w, y + 7.0),
        &count_lbl,
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(0x88, 0x88, 0x92),
        panel_bg,
    );
    y += 20.0;

    let script_box = Rect::from_min_size(Pos2::new(vp.min.x, y), Vec2::new(vp.width(), 82.0));
    let box_bg = Color32::from_rgb(0x25, 0x25, 0x29);
    ui.painter().rect_filled(script_box, CornerRadius::same(7), box_bg);
    ui.painter().rect_stroke(
        script_box,
        CornerRadius::same(7),
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3D)),
        StrokeKind::Inside,
    );
    if let Some(clip) = state.selected_text_clip_mut() {
        let ed_r = script_box.shrink2(Vec2::new(8.0, 6.0));
        let mut changed = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(ed_r), |ui| {
            let out = ui.add_sized(
                ed_r.size(),
                egui::TextEdit::multiline(&mut script_buf)
                    .id(egui::Id::NULL.with("ed_av_step2_script"))
                    .frame(egui::Frame::NONE)
                    .hint_text("Enter speech script for AI avatar...")
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .text_color(Color32::WHITE),
            );
            changed = out.changed();
        });
        if changed {
            if script_buf.chars().count() > 500 {
                script_buf = script_buf.chars().take(500).collect();
            }
            clip.text = script_buf;
        }
    } else {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(script_box.min.x + 10.0, script_box.center().y),
            "Select a text clip on timeline to edit speech",
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x88, 0x92),
            box_bg,
        );
    }

    // 3. Voice selector list powered by `TEXT_TO_SPEECH_VOICES`.
    y = script_box.max.y + 12.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(vp.min.x, y + 7.0),
        "Voice",
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        panel_bg,
    );
    let active_voice_lbl = active_voice_id
        .as_deref()
        .and_then(find_tts_voice)
        .map_or("Default", |v| v.name);
    let v_lbl_w = cleartype_text.measure_width(ui, active_voice_lbl, 10.5, CtWeight::SemiBold, cyan, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(vp.max.x - v_lbl_w, y + 7.0),
        active_voice_lbl,
        10.5,
        CtWeight::SemiBold,
        cyan,
        panel_bg,
    );
    y += 22.0;

    let voice_vp = Rect::from_min_max(Pos2::new(vp.min.x, y), vp.max);
    if !voice_vp.is_positive() {
        return;
    }
    let row_h = 30.0_f32;
    let row_gap = 4.0_f32;
    let total_vh = (TEXT_TO_SPEECH_VOICES.len() as f32) * (row_h + row_gap);
    let max_vs = (total_vh - voice_vp.height()).max(0.0);
    if ui.rect_contains_pointer(voice_vp) {
        let wy = ui.input(|i| i.smooth_scroll_delta.y);
        if wy.abs() > 0.1 {
            av_st.speech_scroll_y = (av_st.speech_scroll_y - wy * 0.85).clamp(0.0, max_vs);
        }
    }
    av_st.speech_scroll_y = av_st.speech_scroll_y.clamp(0.0, max_vs);

    let mut picked_voice_id: Option<&'static str> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(voice_vp), |ui| {
        ui.set_clip_rect(voice_vp);
        for (idx, voice) in TEXT_TO_SPEECH_VOICES.iter().enumerate() {
            let ry = (voice_vp.min.y - av_st.speech_scroll_y + (idx as f32) * (row_h + row_gap)).round();
            let row_r = Rect::from_min_size(Pos2::new(voice_vp.min.x, ry), Vec2::new(voice_vp.width(), row_h));
            if row_r.max.y < voice_vp.min.y || row_r.min.y > voice_vp.max.y {
                continue;
            }
            let resp = ui.interact(
                row_r.intersect(voice_vp),
                egui::Id::NULL.with(("ed_av_step2_voice", idx)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let selected = active_voice_id.as_deref() == Some(voice.id);
            let rbg = if selected {
                Color32::from_rgb(0x28, 0x34, 0x38)
            } else if resp.hovered() {
                Color32::from_rgb(0x2C, 0x2C, 0x32)
            } else {
                Color32::from_rgb(0x23, 0x23, 0x27)
            };
            ui.painter().rect_filled(row_r, CornerRadius::same(6), rbg);
            if selected {
                ui.painter().rect_stroke(
                    row_r,
                    CornerRadius::same(6),
                    Stroke::new(1.5, cyan),
                    StrokeKind::Inside,
                );
            }
            let dot_col = Color32::from_rgb(voice.avatar_rgb[0], voice.avatar_rgb[1], voice.avatar_rgb[2]);
            ui.painter().circle_filled(Pos2::new(row_r.min.x + 14.0, row_r.center().y), 6.0, dot_col);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(row_r.min.x + 26.0, row_r.center().y),
                voice.name,
                10.8,
                if selected { CtWeight::SemiBold } else { CtWeight::Regular },
                Color32::WHITE,
                rbg,
            );
            let tag = if voice.subtitle.is_empty() { voice.language } else { voice.subtitle };
            let tag_w = cleartype_text.measure_width(ui, tag, 9.5, CtWeight::Regular, Color32::from_rgb(0x88, 0x88, 0x92), rbg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(row_r.max.x - tag_w - 10.0, row_r.center().y),
                tag,
                9.5,
                CtWeight::Regular,
                Color32::from_rgb(0x88, 0x88, 0x92),
                rbg,
            );
            if resp.clicked() {
                picked_voice_id = Some(voice.id);
            }
        }
    });
    if let Some(vid) = picked_voice_id {
        if let Some(clip) = state.selected_text_clip_mut() {
            let st = clip
                .text_style
                .get_or_insert_with(::timeline::CaptionClip::default_text_style);
            st.set_tts_voice(Some(vid));
        }
    }
}

/// Resolved live Player AI Avatar composition layout for `playhead_secs`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PlayerAiAvatarOverlayLayout {
    pub clip_id: u64,
    pub frame_rect: Rect,
    pub avatar_rect: Rect,
    pub circle_clip: bool,
    pub frame_mode: AiAvatarFrameMode,
    pub bg: AiAvatarBackground,
    pub preset_id: Option<String>,
    pub custom_avatar_id: Option<String>,
    pub custom_avatar_name: Option<String>,
    pub applied: bool,
}

/// Resolves the active AI Avatar clip layout at `playhead_secs` inside `frame_rect`.
#[must_use]
pub(super) fn resolve_player_ai_avatar_layout(
    frame_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
) -> Option<PlayerAiAvatarOverlayLayout> {
    if !frame_rect.is_positive() {
        return None;
    }
    let mut active_text_clips: Vec<&::timeline::CaptionClip> = state
        .active_captions_at(playhead_secs)
        .into_iter()
        .filter(|c| c.is_text_overlay())
        .collect();
    if active_text_clips.is_empty() {
        return None;
    }
    // Prefer currently selected active clip when it has an AI avatar assigned.
    if let Some(sel_id) = state.selected_caption_clip_id {
        if let Some(pos) = active_text_clips.iter().position(|c| c.id == sel_id) {
            let sel = active_text_clips.remove(pos);
            active_text_clips.insert(0, sel);
        }
    }
    let (clip, style) = active_text_clips.into_iter().find_map(|c| {
        let st = c.effective_style(&state.caption_style);
        if st.ai_avatar_id.is_some() || st.ai_avatar_custom_id.is_some() {
            Some((c, st))
        } else {
            None
        }
    })?;

    let fw = frame_rect.width();
    let fh = frame_rect.height();
    let cx = frame_rect.center().x;
    let (avatar_rect, circle_clip) = match style.ai_avatar_frame {
        AiAvatarFrameMode::FullBody => {
            let h = (fh * 0.94).max(24.0);
            let w = (h * 0.56).min(fw * 0.85);
            let r = Rect::from_min_size(Pos2::new(cx - w * 0.5, frame_rect.max.y - h), Vec2::new(w, h));
            (r, false)
        }
        AiAvatarFrameMode::HalfBody => {
            let h = (fh * 1.18).max(28.0);
            let w = (h * 0.62).min(fw * 0.92);
            let r = Rect::from_min_size(
                Pos2::new(cx - w * 0.5, frame_rect.min.y + fh * 0.08),
                Vec2::new(w, h),
            );
            (r, false)
        }
        AiAvatarFrameMode::CloseUp => {
            let h = (fh * 1.55).max(32.0);
            let w = (h * 0.68).min(fw * 0.96);
            let r = Rect::from_min_size(
                Pos2::new(cx - w * 0.5, frame_rect.min.y - fh * 0.08),
                Vec2::new(w, h),
            );
            (r, false)
        }
        AiAvatarFrameMode::CircleFrame => {
            let diam = (fw.min(fh) * 0.54).clamp(48.0, 260.0);
            let center = if matches!(style.ai_avatar_bg, AiAvatarBackground::None) {
                Pos2::new(frame_rect.max.x - diam * 0.5 - fw * 0.06, frame_rect.max.y - diam * 0.5 - fh * 0.06)
            } else {
                frame_rect.center()
            };
            (Rect::from_center_size(center, Vec2::splat(diam)), true)
        }
    };
    let custom_name = style
        .ai_avatar_custom_id
        .as_deref()
        .and_then(|cid| state.custom_ai_avatars.iter().find(|c| c.id == cid))
        .map(|c| c.name.clone());

    Some(PlayerAiAvatarOverlayLayout {
        clip_id: clip.id,
        frame_rect,
        avatar_rect,
        circle_clip,
        frame_mode: style.ai_avatar_frame,
        bg: style.ai_avatar_bg.clone(),
        preset_id: style.ai_avatar_id.clone(),
        custom_avatar_id: style.ai_avatar_custom_id.clone(),
        custom_avatar_name: custom_name,
        applied: style.ai_avatar_applied,
    })
}

/// Composites the active AI Avatar background and presenter framing directly into the Player canvas.
pub(super) fn paint_player_ai_avatar_overlay(
    painter: &egui::Painter,
    frame_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
) {
    let Some(layout) = resolve_player_ai_avatar_layout(frame_rect, playhead_secs, state) else {
        return;
    };
    let clip_painter = painter.with_clip_rect(layout.frame_rect);

    match &layout.bg {
        AiAvatarBackground::None => {}
        AiAvatarBackground::SolidColor(rgba) => {
            let c = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
            clip_painter.rect_filled(layout.frame_rect, CornerRadius::ZERO, c);
        }
        AiAvatarBackground::PresetImage(id) => {
            if let Some(spec) = find_ai_avatar_bg_image(id) {
                paint_bg_image_rect(&clip_painter, layout.frame_rect, spec, CornerRadius::ZERO);
            }
        }
        AiAvatarBackground::CustomImage(_) => {
            clip_painter.rect_filled(layout.frame_rect, CornerRadius::ZERO, Color32::from_rgb(0x28, 0x38, 0x48));
        }
    }

    let custom_spec = custom_avatar_fallback_spec();
    let preset_ref = layout
        .preset_id
        .as_deref()
        .and_then(find_ai_avatar)
        .unwrap_or(&custom_spec);

    if layout.circle_clip {
        let diam = layout.avatar_rect.width().min(layout.avatar_rect.height());
        let center = layout.avatar_rect.center();
        let med_bg = Color32::from_rgb(preset_ref.bg_rgb[0], preset_ref.bg_rgb[1], preset_ref.bg_rgb[2]);
        clip_painter.circle_filled(center, diam * 0.5, med_bg);
        let inscribed = Rect::from_center_size(center, Vec2::splat(diam * 0.68));
        paint_avatar_portrait(&clip_painter.with_clip_rect(inscribed), inscribed, preset_ref, true);
        clip_painter.circle_stroke(
            center,
            diam * 0.5,
            Stroke::new(2.0, Color32::from_rgb(0xE8, 0xEA, 0xEE)),
        );
    } else {
        paint_avatar_portrait(&clip_painter, layout.avatar_rect, preset_ref, true);
    }
}
