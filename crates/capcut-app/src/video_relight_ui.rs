//! CapCut 10.0 `Video > Basic > Relight` inspector section & color picker popup.

use capcut_core::editor::{EditorPalette, TransformKeyframeGroup};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, KeyframeNavState, RelightKeyframeField, RelightLightSlot,
    RelightPresetRecord, UniformScaleCheckState,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::video_blend_ui::{paint_capcut_combo, paint_section_checkbox};
use crate::video_transform_ui::{
    paint_interactive_keyframe_cluster, paint_numeric_spinbox_split,
    paint_numeric_spinbox_split_prefix, paint_small_caret, VideoBasicAction,
    VideoInspectorFeedback,
};

/// Exact CapCut 10.0 `Eye contact (?)` tooltip (`Resources/po/en.po` `pc_eye_contact_guide`).
pub const EYE_CONTACT_TOOLTIP: &str =
    "Redirect your gaze to the camera, making your video more natural and engaging.";

/// Exact CapCut 10.0 `Remove flickers > Level (?)` tooltip (`pc_fast_for_weak_and_slow_for_strong`).
pub const REMOVE_FLICKERS_LEVEL_TOOLTIP: &str =
    "Select Weaker if picture changes fast. Select Stronger if picture changes slowly.";

/// Exact CapCut 10.0 `Motion blur (?)` tooltip (`pc_motion_blur_apply_fragment`).
pub const MOTION_BLUR_TOOLTIP: &str = "Motion blur uses an optical flow to create an apparent streaking of moving objects in a video. To apply motion blur to multiple clips, create a compound clip with these clips and apply motion blur to the compound clip.";

/// Built-in CapCut-matched `Canvas > Color` swatch palette (`VideoBackgroundSettingSubView.qml`).
pub const CANVAS_COLOR_SWATCHES: [[u8; 3]; 17] = [
    [0xFF, 0xFF, 0xFF],
    [0x00, 0x00, 0x00],
    [0x1E, 0x1E, 0x24],
    [0x48, 0x48, 0x52],
    [0x9A, 0x9A, 0xA4],
    [0xE6, 0x39, 0x46],
    [0xFF, 0x7A, 0x2E],
    [0xFF, 0xC8, 0x3D],
    [0x2A, 0x9D, 0x8F],
    [0x00, 0xC1, 0xCD],
    [0x26, 0x67, 0xFF],
    [0x7B, 0x2C, 0xBF],
    [0xFF, 0x5D, 0x8F],
    [0xF4, 0xD3, 0x5E],
    [0x1B, 0x3A, 0x4B],
    [0x3D, 0x2C, 0x2E],
    [0xD8, 0xE2, 0xDC],
];

/// Built-in `Canvas > Pattern` visual presets (`(label, top_rgb, bottom_rgb)`).
pub const CANVAS_PATTERN_PRESETS: [(&str, [u8; 3], [u8; 3]); 8] = [
    ("Dark Grid", [0x1C, 0x1E, 0x26], [0x2C, 0x30, 0x3E]),
    ("Sunset", [0xFF, 0x6B, 0x5B], [0x4A, 0x22, 0x5D]),
    ("Cyber", [0x0D, 0x1B, 0x3E], [0x00, 0xB8, 0xC8]),
    ("Bokeh", [0x3B, 0x25, 0x1E], [0xC9, 0x88, 0x4E]),
    ("Paper", [0xE8, 0xE2, 0xD5], [0xCF, 0xC6, 0xB4]),
    ("Stripes", [0x25, 0x25, 0x30], [0x3A, 0x3A, 0x4A]),
    ("Studio", [0x2A, 0x2E, 0x35], [0x11, 0x13, 0x17]),
    ("Pastel", [0xC6, 0xDF, 0xF5], [0xF5, 0xCE, 0xE2]),
];

struct RelightPreset {
    label: &'static str,
    tint: [u8; 3],
    downloadable: bool,
}

const FACIAL_PRESETS: [RelightPreset; 5] = [
    RelightPreset { label: "None", tint: [0x38, 0x38, 0x3D], downloadable: false },
    RelightPreset { label: "Warm A... Light", tint: [0xE6, 0xC6, 0x9E], downloadable: false },
    RelightPreset { label: "Soft L...e Face", tint: [0xDC, 0xDC, 0xDC], downloadable: false },
    RelightPreset { label: "Perme...Water", tint: [0xE4, 0xDF, 0xDA], downloadable: false },
    RelightPreset { label: "Mornin...nlight", tint: [0xEC, 0xCA, 0x9C], downloadable: false },
];

const AMBIENT_PRESETS: [RelightPreset; 9] = [
    RelightPreset { label: "None", tint: [0x38, 0x38, 0x3D], downloadable: false },
    RelightPreset { label: "Neon Bicolor", tint: [0x92, 0x7A, 0xD8], downloadable: false },
    RelightPreset { label: "Yellow...icolor", tint: [0xD8, 0xB8, 0x9E], downloadable: true },
    RelightPreset { label: "Teal Backlight", tint: [0xC9, 0x52, 0x3A], downloadable: true },
    RelightPreset { label: "Blue Backlight", tint: [0x4B, 0x8F, 0xB8], downloadable: true },
    RelightPreset { label: "Green ...klight", tint: [0x82, 0xB0, 0x78], downloadable: true },
    RelightPreset { label: "Red-P...troke", tint: [0xB8, 0x96, 0x8C], downloadable: true },
    RelightPreset { label: "Myster...Purple", tint: [0x8C, 0x6E, 0xD6], downloadable: true },
    RelightPreset { label: "Dark N... Green", tint: [0x6E, 0x98, 0x84], downloadable: true },
];

const CREATIVE_PRESETS: [RelightPreset; 7] = [
    RelightPreset { label: "None", tint: [0x38, 0x38, 0x3D], downloadable: false },
    RelightPreset { label: "Rainbo...t Spot", tint: [0x7E, 0x72, 0x9E], downloadable: true },
    RelightPreset { label: "Colore... Swipe", tint: [0x7C, 0x7C, 0xA8], downloadable: true },
    RelightPreset { label: "Multic...Switch", tint: [0x7A, 0x9A, 0xB4], downloadable: true },
    RelightPreset { label: "Metallic Laser", tint: [0xA4, 0x64, 0x8E], downloadable: true },
    RelightPreset { label: "Colore...tation", tint: [0x6E, 0xB0, 0x9A], downloadable: true },
    RelightPreset { label: "Multico...Flicker", tint: [0xBC, 0x7E, 0x6A], downloadable: true },
];

const PRESET_PRESETS: [RelightPreset; 2] = [
    RelightPreset { label: "None", tint: [0x38, 0x38, 0x3D], downloadable: false },
    RelightPreset { label: "Custom", tint: [0x38, 0x38, 0x3D], downloadable: true },
];

fn presets_for_tab(tab: u8) -> &'static [RelightPreset] {
    match tab {
        0 => &FACIAL_PRESETS,
        1 => &AMBIENT_PRESETS,
        2 => &CREATIVE_PRESETS,
        _ => &PRESET_PRESETS,
    }
}

/// Estimates vertical height of the `Relight` section for scroll clamping.
#[must_use]
pub fn estimate_relight_section_height(expanded: bool, tab: u8, saved_count: usize) -> f32 {
    if !expanded {
        return 44.0;
    }
    let count = if tab == 3 {
        1 + saved_count.max(1)
    } else {
        presets_for_tab(tab).len()
    };
    let rows = count.div_ceil(4) as f32;
    // Header (40) + Tabs (36) + Grid (rows * 82) + Light tabs (36) + Type/Object/Color (3*34) + 5 sliders (5*52) + Pos (38) + Save (42)
    40.0 + 36.0 + rows * 82.0 + 36.0 + 102.0 + 260.0 + 38.0 + 42.0
}

/// Estimates vertical height of the `Auto reframe` section for scroll clamping.
#[must_use]
pub fn estimate_auto_reframe_section_height(expanded: bool) -> f32 {
    if expanded {
        192.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `Remove flickers` section for scroll clamping.
#[must_use]
pub fn estimate_remove_flickers_section_height(expanded: bool) -> f32 {
    if expanded {
        110.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `AI movement` section for scroll clamping.
#[must_use]
pub fn estimate_ai_movement_section_height(expanded: bool) -> f32 {
    if expanded {
        // Header (40) + 2 rows grid (164) + 3 sliders (156) = 360
        360.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `Camera tracking` section for scroll clamping.
#[must_use]
pub fn estimate_camera_tracking_section_height(expanded: bool) -> f32 {
    if expanded {
        196.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `Motion blur` section for scroll clamping.
#[must_use]
pub fn estimate_motion_blur_section_height(expanded: bool) -> f32 {
    if expanded {
        // Header (40) + 2 sliders (104) + 2 combos (70) = 214
        214.0
    } else {
        44.0
    }
}

/// Estimates vertical height of the `Canvas` section for scroll clamping (`VideoBackgroundSettingSubView.qml`).
#[must_use]
pub fn estimate_canvas_section_height(expanded: bool, mode_idx: usize) -> f32 {
    if !expanded {
        return 44.0;
    }
    match mode_idx {
        1 => 154.0, // Blur: 4 blur tiles
        2 => 194.0, // Color: 18 swatch grid (3 rows)
        3 => 206.0, // Pattern: 8 pattern tiles (2 rows)
        4 => 170.0, // Brand backgrounds: 4 tiles + Import image button
        _ => 78.0,  // None
    }
}

/// Paints CapCut's interactive `< ◇ >` keyframe cluster wired to a real `RelightKeyframeField`.
#[allow(clippy::too_many_arguments)]
fn paint_relight_keyframe_cluster(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    field: RelightKeyframeField,
    state: &mut EditorWorkspaceState,
    feedback: &mut VideoInspectorFeedback,
) {
    let nav: KeyframeNavState = state.relight_keyframe_nav_state(field);
    let cy = rect.center().y.round();
    let cx = rect.center().x.round();

    let prev_r = Rect::from_min_max(rect.min, Pos2::new(cx - 5.5, rect.max.y));
    let mid_r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(12.0, rect.height()));
    let next_r = Rect::from_min_max(Pos2::new(cx + 5.5, rect.min.y), rect.max);

    let prev_resp = if nav.enabled && nav.has_prev {
        let r = ui
            .interact(prev_r, egui::Id::NULL.with((id, "prev")), Sense::click())
            .on_hover_text("Previous keyframe");
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        Some(r)
    } else {
        None
    };
    let mid_resp = if nav.enabled {
        let r = ui
            .interact(mid_r, egui::Id::NULL.with((id, "tog")), Sense::click())
            .on_hover_text(if nav.at_keyframe {
                "Delete keyframe"
            } else {
                "Add keyframe"
            });
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        Some(r)
    } else {
        None
    };
    let next_resp = if nav.enabled && nav.has_next {
        let r = ui
            .interact(next_r, egui::Id::NULL.with((id, "next")), Sense::click())
            .on_hover_text("Next keyframe");
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        Some(r)
    } else {
        None
    };

    let prev_c = if nav.enabled && nav.has_prev {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    } else {
        Color32::from_rgb(0x52, 0x52, 0x58)
    };
    let next_c = if nav.enabled && nav.has_next {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    } else {
        Color32::from_rgb(0x52, 0x52, 0x58)
    };
    ui.painter().line_segment(
        [Pos2::new(cx - 10.0, cy - 3.0), Pos2::new(cx - 13.0, cy)],
        Stroke::new(1.1, prev_c),
    );
    ui.painter().line_segment(
        [Pos2::new(cx - 13.0, cy), Pos2::new(cx - 10.0, cy + 3.0)],
        Stroke::new(1.1, prev_c),
    );
    ui.painter().line_segment(
        [Pos2::new(cx + 10.0, cy - 3.0), Pos2::new(cx + 13.0, cy)],
        Stroke::new(1.1, next_c),
    );
    ui.painter().line_segment(
        [Pos2::new(cx + 13.0, cy), Pos2::new(cx + 10.0, cy + 3.0)],
        Stroke::new(1.1, next_c),
    );

    let d = 3.8;
    let pts = vec![
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    if nav.at_keyframe {
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, rgb(EditorPalette::BRAND_CYAN), Stroke::NONE));
    } else {
        let dc = if nav.enabled {
            Color32::from_rgb(0xA4, 0xA4, 0xAE)
        } else {
            Color32::from_rgb(0x56, 0x56, 0x5C)
        };
        ui.painter()
            .add(egui::Shape::closed_line(pts, Stroke::new(1.2, dc)));
    }

    if prev_resp.is_some_and(|r| r.clicked()) && state.jump_relight_keyframe(field, false) {
        feedback.pause_playback = true;
        feedback.seeked_playhead = true;
    } else if next_resp.is_some_and(|r| r.clicked()) && state.jump_relight_keyframe(field, true) {
        feedback.pause_playback = true;
        feedback.seeked_playhead = true;
    } else if mid_resp.is_some_and(|r| r.clicked())
        && state.toggle_relight_keyframe_at_playhead(field)
    {
        feedback.pause_playback = true;
    }
}

/// Renders CapCut 10.0 `Video > Basic > Eye contact` (`VideoEyeCorrectView.qml`: non-collapsible
/// single row with checkbox, `Eye contact`, `(?)` tooltip, and `[Free]` badge).
#[allow(clippy::too_many_arguments)]
pub fn render_eye_contact_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    left_x: f32,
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

    let hdr_h = 44.0;
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();
    let fx = state.selected_basic_fx().cloned().unwrap_or_default();

    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.eye_contact_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_veye_chk", chk_rect, scroll_rect, chk_state)
    {
        state.mutate_selected_basic_fx(true, |b| b.eye_contact_enabled = next_enabled);
        feedback.pause_playback = true;
        feedback.toast = Some(if next_enabled {
            "Eye contact enabled (neural gaze redirection requires cloud AI)"
        } else {
            "Eye contact disabled"
        });
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(
        ui,
        "Eye contact",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, hdr_cy),
        "Eye contact",
        11.5,
        CtWeight::Medium,
        text_primary,
        panel_bg,
    );

    let help_x = (lbl_x + lbl_w + 5.0).round();
    let help_r = Rect::from_min_size(Pos2::new(help_x, (hdr_cy - 5.0).round()), Vec2::splat(10.0));
    let hhit = help_r.expand(3.0).intersect(scroll_rect);
    if hhit.is_positive() {
        ui.interact(hhit, egui::Id::NULL.with("ed_veye_help"), Sense::hover())
            .on_hover_text(EYE_CONTACT_TOOLTIP);
    }
    ui.painter().image(
        editor_icons.help_tip.id(),
        help_r,
        uv,
        Color32::from_rgb(0x88, 0x88, 0x90),
    );

    let badge_x = (help_x + 15.0).round();
    let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
    let bw = cleartype_text.measure_width(ui, "Free", 9.5, CtWeight::SemiBold, Color32::WHITE, bfill)
        + 10.0;
    let brect = Rect::from_min_size(
        Pos2::new(badge_x, (hdr_cy - 7.0).round()),
        Vec2::new(bw.round(), 14.0),
    );
    ui.painter()
        .rect_filled(brect, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(
        ui,
        brect.center(),
        "Free",
        9.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        bfill,
    );

    *y += hdr_h;
}

/// Renders CapCut 10.0 `Video > Basic > Relight`.
#[allow(clippy::too_many_arguments)]
pub fn render_relight_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    saved_relight_presets: &[RelightPresetRecord],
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

    let hdr_h = if state.relight_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.relight_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vrelight_chk", chk_rect, scroll_rect, chk_state)
    {
        state.relight_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.relight_enabled = next_enabled);
        if next_enabled {
            state.relight_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Relight", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Relight", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.relight_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vrelight_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.relight_expanded = !state.relight_expanded;
        }
    }

    let kf_w = 34.0;
    let kf_hdr = Rect::from_min_size(Pos2::new(right_x - kf_w, (hdr_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
    paint_relight_keyframe_cluster(ui, "ed_vrelight_kf_hdr", kf_hdr, RelightKeyframeField::All, state, feedback);

    *y += hdr_h;
    if !state.relight_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.relight_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. Category pills: `Facial`, `Ambient`, `Creative`, `Presets` ---
    let mut px = left_x;
    let py = y.round();
    for (idx, label) in ["Facial", "Ambient", "Creative", "Presets"].into_iter().enumerate() {
        let pw = (cleartype_text.measure_width(ui, label, 11.0, CtWeight::Medium, text_primary, panel_bg) + 22.0).max(52.0);
        let prect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pw, 24.0));
        let active = fx.relight_tab == idx as u8;
        let phit = prect.intersect(scroll_rect);
        let presp = if controls_enabled && phit.is_positive() {
            Some(ui.interact(phit, egui::Id::NULL.with(("ed_vrelight_tab", idx)), Sense::click()))
        } else {
            None
        };
        if presp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let pbg = if active { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x2E, 0x2E, 0x33) };
        ui.painter().rect_filled(prect, CornerRadius::same(12), pbg);
        let pfg = if active { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) };
        cleartype_text.paint_center_w(ui, prect.center(), label, 11.0, CtWeight::Medium, pfg, pbg);
        if presp.is_some_and(|r| r.clicked()) {
            state.relight_tab = idx as u8;
            state.mutate_selected_basic_fx(false, |b| b.relight_tab = idx as u8);
            feedback.pause_playback = true;
        }
        px += pw + 8.0;
    }
    *y += 36.0;

    // --- 2. 4-column thumbnail grid (built-in or saved Presets tab) ---
    let tile_gap = 8.0;
    let tile_w = ((content_w - tile_gap * 3.0) / 4.0).floor().max(48.0);
    if fx.relight_tab == 3 {
        let total = 1 + saved_relight_presets.len().max(1);
        let rows = total.div_ceil(4);
        for idx in 0..total {
            let row = idx / 4;
            let col = idx % 4;
            let tx = left_x + (col as f32) * (tile_w + tile_gap);
            let ty = y.round() + (row as f32) * 82.0;
            let trect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_w));
            let selected = fx.relight_preset_idx == idx;
            let (label, tint) = if idx == 0 {
                ("None", [0x38, 0x38, 0x3D])
            } else if let Some(saved) = saved_relight_presets.get(idx - 1) {
                (saved.name.as_str(), saved.color_rgb)
            } else {
                ("Custom", [0x38, 0x38, 0x3D])
            };
            let thit = trect.intersect(scroll_rect);
            let tresp = if controls_enabled && thit.is_positive() {
                Some(ui.interact(thit, egui::Id::NULL.with(("ed_vrelight_saved", idx)), Sense::click()))
            } else {
                None
            };
            if tresp.as_ref().is_some_and(egui::Response::hovered) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().rect(
                trect,
                CornerRadius::same(6),
                Color32::from_rgb(tint[0], tint[1], tint[2]),
                if selected { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
                StrokeKind::Inside,
            );
            if idx == 0 {
                let c = trect.center();
                ui.painter().circle_stroke(c, 9.0, Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
                ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y + 6.0)], Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
            }
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(trect.center().x, trect.max.y + 11.0),
                label,
                10.0,
                CtWeight::Regular,
                if selected { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
                panel_bg,
            );
            if tresp.is_some_and(|r| r.clicked()) {
                let saved_clone = idx.checked_sub(1).and_then(|si| saved_relight_presets.get(si)).cloned();
                state.mutate_selected_basic_fx(true, |b| {
                    b.relight_preset_idx = idx;
                    if let Some(sp) = &saved_clone {
                        sp.apply_to_light(b.active_relight_light_mut());
                    }
                });
                feedback.pause_playback = true;
            }
        }
        *y += (rows as f32) * 82.0;
    } else {
        let presets = presets_for_tab(fx.relight_tab);
        let rows = presets.len().div_ceil(4);
        for (idx, preset) in presets.iter().enumerate() {
            let row = idx / 4;
            let col = idx % 4;
            let tx = left_x + (col as f32) * (tile_w + tile_gap);
            let ty = y.round() + (row as f32) * 82.0;
            let trect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_w));
            let selected = fx.relight_preset_idx == idx;
            let thit = trect.intersect(scroll_rect);
            let tresp = if controls_enabled && thit.is_positive() {
                Some(ui.interact(thit, egui::Id::NULL.with(("ed_vrelight_tile", fx.relight_tab, idx)), Sense::click()))
            } else {
                None
            };
            if tresp.as_ref().is_some_and(egui::Response::hovered) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let tile_bg = Color32::from_rgb(preset.tint[0], preset.tint[1], preset.tint[2]);
            ui.painter().rect(
                trect,
                CornerRadius::same(6),
                tile_bg,
                if selected { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
                StrokeKind::Inside,
            );
            if idx == 0 {
                let c = trect.center();
                ui.painter().circle_stroke(c, 9.0, Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
                ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y + 6.0)], Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
            } else if preset.downloadable {
                let dc = Pos2::new(trect.max.x - 11.0, trect.max.y - 11.0);
                ui.painter().circle_filled(dc, 8.0, Color32::from_rgba_unmultiplied(0x18, 0x18, 0x1A, 180));
                let dst = Stroke::new(1.3, Color32::WHITE);
                ui.painter().line_segment([Pos2::new(dc.x, dc.y - 3.5), Pos2::new(dc.x, dc.y + 2.5)], dst);
                ui.painter().line_segment([Pos2::new(dc.x - 2.5, dc.y), Pos2::new(dc.x, dc.y + 2.5)], dst);
                ui.painter().line_segment([Pos2::new(dc.x + 2.5, dc.y), Pos2::new(dc.x, dc.y + 2.5)], dst);
                ui.painter().line_segment([Pos2::new(dc.x - 3.0, dc.y + 4.0), Pos2::new(dc.x + 3.0, dc.y + 4.0)], dst);
            }
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(trect.center().x, trect.max.y + 11.0),
                preset.label,
                10.0,
                CtWeight::Regular,
                if selected { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
                panel_bg,
            );
            if tresp.is_some_and(|r| r.clicked()) {
                let tint = preset.tint;
                let tab = fx.relight_tab;
                state.mutate_selected_basic_fx(true, |b| {
                    b.relight_preset_idx = idx;
                    if idx > 0 {
                        let l = b.active_relight_light_mut();
                        l.color_rgb = tint;
                        l.type_idx = usize::from(tab == 0);
                        l.intensity = if tab == 2 { 55.0 } else { 42.0 };
                        l.radius = if tab == 0 { 68.0 } else { 60.0 };
                    }
                });
                feedback.pause_playback = true;
            }
        }
        *y += (rows as f32) * 82.0;
    }

    // --- 3. Light slot pills (`Light 1`, `Light 2`, `+`) + `↺` Reset ---
    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let light_count = fx.relight_lights.len().clamp(1, 3);
    let ly = y.round();
    let mut lx = left_x;
    for li in 0..light_count {
        let ltxt = format!("Light {}", li + 1);
        let lrect = Rect::from_min_size(Pos2::new(lx, ly), Vec2::new(56.0, 24.0));
        let active = fx.relight_light_idx == li;
        let lhit = lrect.intersect(scroll_rect);
        let lresp = if controls_enabled && lhit.is_positive() {
            Some(ui.interact(lhit, egui::Id::NULL.with(("ed_vrelight_lbtn", li)), Sense::click()))
        } else {
            None
        };
        if lresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let lbg = if active { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x2E, 0x2E, 0x33) };
        ui.painter().rect_filled(lrect, CornerRadius::same(5), lbg);
        cleartype_text.paint_center_w(ui, lrect.center(), &ltxt, 11.0, CtWeight::Medium, if active { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) }, lbg);
        if lresp.is_some_and(|r| r.clicked()) {
            state.mutate_selected_basic_fx(false, |b| b.relight_light_idx = li);
        }
        lx += 64.0;
    }
    if light_count < 3 {
        let plus_r = Rect::from_center_size(Pos2::new(lx + 10.0, ly + 12.0), Vec2::splat(20.0));
        let phit = plus_r.intersect(scroll_rect);
        let presp = if controls_enabled && phit.is_positive() {
            Some(ui.interact(phit, egui::Id::NULL.with("ed_vrelight_ladd"), Sense::click()))
        } else {
            None
        };
        if presp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().circle_filled(plus_r.center(), 9.5, Color32::from_rgb(0x36, 0x36, 0x3C));
        let pst = Stroke::new(1.4, Color32::from_rgb(0xC8, 0xC8, 0xD0));
        ui.painter().line_segment([Pos2::new(plus_r.center().x - 4.0, plus_r.center().y), Pos2::new(plus_r.center().x + 4.0, plus_r.center().y)], pst);
        ui.painter().line_segment([Pos2::new(plus_r.center().x, plus_r.center().y - 4.0), Pos2::new(plus_r.center().x, plus_r.center().y + 4.0)], pst);
        if presp.is_some_and(|r| r.clicked()) {
            state.mutate_selected_basic_fx(true, |b| {
                if b.relight_lights.len() < 3 {
                    let next_slot = b.relight_lights.len();
                    b.relight_lights.push(RelightLightSlot::secondary_fill(next_slot));
                    b.relight_light_idx = next_slot;
                }
            });
            feedback.pause_playback = true;
        }
    }
    let reset_r = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (ly + 3.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vrelight_lreset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.mutate_selected_basic_fx(true, |b| {
            let idx = b.relight_light_idx;
            *b.active_relight_light_mut() = if idx == 0 {
                RelightLightSlot::default()
            } else {
                RelightLightSlot::secondary_fill(idx)
            };
        });
        feedback.pause_playback = true;
    }
    *y += 36.0;

    // --- 4. `Type`, `Object`, `Color` ---
    let light = state
        .selected_basic_fx()
        .map_or_else(RelightLightSlot::default, |b| b.active_relight_light());
    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);

    let type_rect = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, type_rect.center().y.round()), "Type", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(nt) = paint_capcut_combo(ui, "ed_vrelight_type", scroll_rect, type_rect, controls_enabled, light.type_idx, false, &[0usize, 1], |i| if i == 0 { "Point" } else { "Directional" }, fg_color, text_primary, cleartype_text) {
        state.mutate_selected_basic_fx(true, |b| b.active_relight_light_mut().type_idx = nt);
        feedback.pause_playback = true;
    }
    *y += 34.0;

    let obj_rect = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, obj_rect.center().y.round()), "Object", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(no) = paint_capcut_combo(ui, "ed_vrelight_obj", scroll_rect, obj_rect, controls_enabled, light.object_idx, false, &[0usize, 1, 2], |i| match i { 0 => "People", 1 => "Background", _ => "Both" }, fg_color, text_primary, cleartype_text) {
        state.mutate_selected_basic_fx(true, |b| b.active_relight_light_mut().object_idx = no);
        feedback.pause_playback = true;
    }
    *y += 34.0;

    // `Color` swatch button + `< ◇ >`
    let col_rect = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(72.0, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, col_rect.center().y.round()), "Color", 11.0, CtWeight::Regular, fg_color, panel_bg);
    let cpop_id = egui::Id::NULL.with("ed_vrelight_col_open");
    let mut cpop_open = controls_enabled && ui.ctx().data(|d| d.get_temp::<bool>(cpop_id)).unwrap_or(false);
    let chit = col_rect.intersect(scroll_rect);
    let cresp = if controls_enabled && chit.is_positive() {
        Some(ui.interact(chit, egui::Id::NULL.with("ed_vrelight_col_btn"), Sense::click()))
    } else {
        None
    };
    if cresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if cresp.as_ref().is_some_and(egui::Response::clicked) {
        cpop_open = !cpop_open;
        ui.ctx().data_mut(|d| d.insert_temp(cpop_id, cpop_open));
    }
    ui.painter().rect_filled(col_rect, CornerRadius::same(4), Color32::from_rgb(0x33, 0x33, 0x37));
    let swatch_r = Rect::from_min_size(Pos2::new(col_rect.min.x + 3.0, col_rect.min.y + 3.0), Vec2::new(col_rect.width() - 20.0, col_rect.height() - 6.0));
    ui.painter().rect_filled(swatch_r, CornerRadius::same(3), Color32::from_rgb(light.color_rgb[0], light.color_rgb[1], light.color_rgb[2]));
    let ccx = col_rect.max.x - 9.0;
    let ccy = col_rect.center().y;
    let cst = Stroke::new(1.3, Color32::from_rgb(0xC0, 0xC0, 0xC6));
    if cpop_open {
        ui.painter().line_segment([Pos2::new(ccx - 2.8, ccy + 1.4), Pos2::new(ccx, ccy - 1.4)], cst);
        ui.painter().line_segment([Pos2::new(ccx, ccy - 1.4), Pos2::new(ccx + 2.8, ccy + 1.4)], cst);
        if let Some(new_rgb) = paint_color_picker_popup(ui, "ed_vrelight_cpicker", light.color_rgb, col_rect, cpop_id, text_primary, cleartype_text) {
            state.mutate_selected_basic_fx(true, |b| b.active_relight_light_mut().color_rgb = new_rgb);
            feedback.pause_playback = true;
        }
    } else {
        ui.painter().line_segment([Pos2::new(ccx - 2.8, ccy - 1.4), Pos2::new(ccx, ccy + 1.4)], cst);
        ui.painter().line_segment([Pos2::new(ccx, ccy + 1.4), Pos2::new(ccx + 2.8, ccy - 1.4)], cst);
    }
    paint_relight_keyframe_cluster(ui, "ed_vrelight_col_kf", Rect::from_min_size(Pos2::new(right_x - kf_w, y.round()), Vec2::new(kf_w, 24.0)), RelightKeyframeField::All, state, feedback);
    *y += 34.0;

    // --- 5. `Intensity`, `Radius`, `Distance`, `Position`, `Highlights`, `Brightness` ---
    let mut intensity = light.intensity;
    if paint_relight_slider(ui, "ed_vrelight_int", "Intensity", &mut intensity, 35.0, Some(RelightKeyframeField::Intensity), scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.set_selected_relight_value(RelightKeyframeField::Intensity, intensity, None, false);
        feedback.pause_playback = true;
    }

    let mut radius = light.radius;
    if paint_relight_slider(ui, "ed_vrelight_rad", "Radius", &mut radius, 60.0, Some(RelightKeyframeField::Radius), scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.set_selected_relight_value(RelightKeyframeField::Radius, radius, None, false);
        feedback.pause_playback = true;
    }

    let mut dist = light.distance;
    if paint_relight_slider(ui, "ed_vrelight_dist", "Distance", &mut dist, 60.0, Some(RelightKeyframeField::Distance), scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.set_selected_relight_value(RelightKeyframeField::Distance, dist, None, false);
        feedback.pause_playback = true;
    }

    // `Position` X/Y + `< ◇ >`
    let pos_cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, pos_cy), "Position", 11.0, CtWeight::Regular, fg_color, panel_bg);
    let kf_pos = Rect::from_min_size(Pos2::new(right_x - kf_w, y.round()), Vec2::new(kf_w, 22.0));
    paint_relight_keyframe_cluster(ui, "ed_vrelight_pos_kf", kf_pos, RelightKeyframeField::Position, state, feedback);
    let boxes_left = (left_x + 86.0).min(kf_pos.min.x - 150.0).max(left_x + 56.0);
    let avail = (kf_pos.min.x - 6.0 - boxes_left).max(110.0);
    let bw = ((avail - 6.0) * 0.5).floor().max(52.0);
    if controls_enabled {
        let xr = paint_numeric_spinbox_split_prefix(ui, "ed_vrelight_px", Rect::from_min_size(Pos2::new(boxes_left.round(), y.round()), Vec2::new(bw, 22.0)), light.pos_x, false, -2000.0..=2000.0, 1.0, 0, "", "X", cleartype_text, state);
        if let Some(nv) = xr.new_value {
            state.set_selected_relight_value(RelightKeyframeField::Position, nv.round(), None, xr.record_undo);
            feedback.pause_playback = true;
        }
        let yr = paint_numeric_spinbox_split_prefix(ui, "ed_vrelight_py", Rect::from_min_size(Pos2::new((boxes_left + bw + 6.0).round(), y.round()), Vec2::new(bw, 22.0)), light.pos_y, false, -2000.0..=2000.0, 1.0, 0, "", "Y", cleartype_text, state);
        if let Some(nv) = yr.new_value {
            state.set_selected_relight_value(RelightKeyframeField::Position, light.pos_x, Some(nv.round()), yr.record_undo);
            feedback.pause_playback = true;
        }
    }
    *y += 38.0;

    let mut hl = light.highlights;
    if paint_relight_slider(ui, "ed_vrelight_hl", "Highlights", &mut hl, 20.0, Some(RelightKeyframeField::Highlights), scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.set_selected_relight_value(RelightKeyframeField::Highlights, hl, None, false);
        feedback.pause_playback = true;
    }

    let mut br = light.brightness;
    if paint_relight_slider(ui, "ed_vrelight_br", "Brightness", &mut br, 80.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.mutate_selected_basic_fx(false, |b| b.active_relight_light_mut().brightness = br);
        feedback.pause_playback = true;
    }

    // --- 6. `Save as preset` button with `Free` pill ---
    let sbtn_w = 96.0;
    let sbtn_r = Rect::from_min_size(Pos2::new((right_x - sbtn_w).round(), y.round()), Vec2::new(sbtn_w, 26.0));
    let shit = sbtn_r.intersect(scroll_rect);
    let sresp = if controls_enabled && shit.is_positive() {
        Some(ui.interact(shit, egui::Id::NULL.with("ed_vrelight_save"), Sense::click()))
    } else {
        None
    };
    if sresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sbg = if sresp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x46, 0x46, 0x4C)
    } else {
        Color32::from_rgb(0x38, 0x38, 0x3D)
    };
    ui.painter().rect_filled(sbtn_r, CornerRadius::same(5), sbg);
    cleartype_text.paint_center_w(ui, sbtn_r.center(), "Save as preset", 11.0, CtWeight::Medium, fg_color, sbg);
    let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
    let pill_r = Rect::from_min_size(Pos2::new(sbtn_r.max.x - 28.0, sbtn_r.min.y - 7.0), Vec2::new(28.0, 14.0));
    ui.painter().rect_filled(pill_r, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(ui, pill_r.center(), "Free", 9.0, CtWeight::SemiBold, Color32::WHITE, bfill);
    if sresp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::SaveRelightPreset);
    }

    *y += 42.0;
}

#[allow(clippy::too_many_arguments)]
fn paint_relight_slider(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    val: &mut f32,
    default_val: f32,
    kf_field: Option<RelightKeyframeField>,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    panel_bg: Color32,
    fg_color: Color32,
    controls_enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
    state: &mut EditorWorkspaceState,
    feedback: &mut VideoInspectorFeedback,
) -> bool {
    let mut changed = false;
    let sy = y.round();
    let lw = cleartype_text.measure_width(ui, label, 11.0, CtWeight::Regular, fg_color, panel_bg);
    if controls_enabled {
        let lhit = Rect::from_min_size(Pos2::new(left_x, sy - 2.0), Vec2::new(lw + 6.0, 16.0)).intersect(scroll_rect);
        if lhit.is_positive() {
            let lr = ui.interact(lhit, egui::Id::NULL.with((id, "lbl")), Sense::click());
            if lr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if lr.double_clicked() {
                *val = default_val;
                changed = true;
            }
        }
    }
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (sy + 6.0).round()), label, 11.0, CtWeight::Regular, fg_color, panel_bg);

    let row_y = (sy + 18.0).round();
    let kf_w = 34.0;
    let kf_rect = Rect::from_min_size(Pos2::new(right_x - kf_w, row_y), Vec2::new(kf_w, 22.0));
    if let Some(field) = kf_field {
        paint_relight_keyframe_cluster(ui, &format!("{id}_kf"), kf_rect, field, state, feedback);
    }

    let box_w = 70.0;
    let box_x = if kf_field.is_some() {
        (kf_rect.min.x - 6.0 - box_w).round()
    } else {
        (right_x - box_w).round()
    };
    let box_rect = Rect::from_min_size(Pos2::new(box_x, row_y), Vec2::new(box_w, 22.0));
    if controls_enabled {
        let sr = paint_numeric_spinbox_split(ui, id, box_rect, *val, false, 0.0..=100.0, 1.0, 0, "", cleartype_text, state);
        if let Some(nv) = sr.new_value {
            *val = nv.round().clamp(0.0, 100.0);
            changed = true;
        }
    } else {
        ui.painter().rect_filled(box_rect, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1A));
    }

    let slider_rect = Rect::from_min_size(Pos2::new(left_x, row_y), Vec2::new((box_rect.min.x - 14.0 - left_x).max(40.0), 22.0));
    if controls_enabled {
        let shit = slider_rect.intersect(scroll_rect);
        if shit.is_positive() {
            let sr = ui.interact(shit, egui::Id::NULL.with((id, "sl")), Sense::click_and_drag());
            if sr.hovered() || sr.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if (sr.clicked() || sr.dragged())
                && let Some(p) = sr.interact_pointer_pos()
            {
                let t = ((p.x - (slider_rect.min.x + 5.0)) / (slider_rect.width() - 10.0).max(1.0)).clamp(0.0, 1.0);
                let next = (t * 100.0).round();
                if (next - *val).abs() > 0.01 {
                    *val = next;
                    changed = true;
                }
            }
        }
    }
    let cy = slider_rect.center().y.round();
    let track = Rect::from_min_size(Pos2::new(slider_rect.min.x, cy - 1.0), Vec2::new(slider_rect.width(), 2.0));
    ui.painter().rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x46, 0x46, 0x4A));
    let frac = (*val / 100.0).clamp(0.0, 1.0);
    let kx = (slider_rect.min.x + 5.0 + frac * (slider_rect.width() - 10.0)).round();
    ui.painter().rect_filled(Rect::from_min_max(track.min, Pos2::new(kx, track.max.y)), CornerRadius::same(1), Color32::from_rgb(0xD8, 0xD8, 0xDE));
    ui.painter().rect_filled(Rect::from_center_size(Pos2::new(kx, cy), Vec2::new(7.0, 13.0)), CornerRadius::same(3), Color32::WHITE);
    *y += 52.0;
    changed
}

fn paint_color_picker_popup(
    ui: &mut egui::Ui,
    id_prefix: &str,
    cur_rgb: [u8; 3],
    anchor: Rect,
    popup_id: egui::Id,
    text_primary: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<[u8; 3]> {
    let mut picked: Option<[u8; 3]> = None;
    let screen = ui.ctx().content_rect();
    let pw = 236.0;
    let ph = 304.0;
    let px = (anchor.center().x - pw * 0.5).clamp(screen.min.x + 8.0, (screen.max.x - pw - 8.0).max(8.0));
    let py = if anchor.max.y + 4.0 + ph <= screen.max.y - 8.0 {
        anchor.max.y + 4.0
    } else {
        (anchor.min.y - 4.0 - ph).max(screen.min.y + 8.0)
    };
    let popup_rect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pw, ph));
    let bg = Color32::from_rgb(0x24, 0x24, 0x28);

    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        || ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p)))
    {
        ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
        return None;
    }

    const SWATCHES: [[u8; 3]; 27] = [
        [0xFF, 0xFF, 0xFF], [0xC0, 0xC0, 0xC0], [0x80, 0x80, 0x80], [0x48, 0x48, 0x48], [0x00, 0x00, 0x00],
        [0xFF, 0xCC, 0x00], [0xFF, 0x88, 0x00], [0xFF, 0x1E, 0x56], [0xB4, 0x00, 0xFF],
        [0x00, 0x99, 0xFF], [0x00, 0xB8, 0x2E], [0xFF, 0xD6, 0xEC], [0xFF, 0x9E, 0xC6], [0xFF, 0x62, 0xA8],
        [0xFF, 0x00, 0x7A], [0xD4, 0x00, 0x7A], [0x9C, 0x00, 0x62], [0x6E, 0x00, 0x48],
        [0xFF, 0xB8, 0xC6], [0xFF, 0x7A, 0x88], [0xFF, 0x62, 0x6A], [0xE6, 0x00, 0x00], [0xB4, 0x16, 0x16],
        [0x9C, 0x00, 0x24], [0xFF, 0xBE, 0xA6], [0xFF, 0x9C, 0x7A], [0xFF, 0x7A, 0x2E],
    ];

    let hue_id = egui::Id::NULL.with((id_prefix, "hue"));
    let mut hue_t = ui.ctx().data(|d| d.get_temp::<f32>(hue_id)).unwrap_or(0.58);
    let hue_rgb = |h: f32| -> [f32; 3] {
        let h6 = (h.clamp(0.0, 1.0) * 6.0) % 6.0;
        let x = 1.0 - (h6 % 2.0 - 1.0).abs();
        match h6 as u32 {
            0 => [1.0, x, 0.0],
            1 => [x, 1.0, 0.0],
            2 => [0.0, 1.0, x],
            3 => [0.0, x, 1.0],
            4 => [x, 0.0, 1.0],
            _ => [1.0, 0.0, x],
        }
    };

    egui::Area::new(egui::Id::NULL.with(id_prefix))
        .order(egui::Order::Debug)
        .fixed_pos(popup_rect.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)), StrokeKind::Inside);

            let pad = 12.0;
            let iw = rect.width() - pad * 2.0;
            let base_h = hue_rgb(hue_t);
            let base_col = Color32::from_rgb(
                (base_h[0] * 255.0).round() as u8,
                (base_h[1] * 255.0).round() as u8,
                (base_h[2] * 255.0).round() as u8,
            );
            let sv_r = Rect::from_min_size(Pos2::new(rect.min.x + pad, rect.min.y + 12.0), Vec2::new(iw, 96.0));
            let sv_resp = ui.interact(sv_r, egui::Id::NULL.with((id_prefix, "sv")), Sense::click_and_drag());
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(sv_r.left_top(), Color32::WHITE);
            mesh.colored_vertex(sv_r.right_top(), base_col);
            mesh.colored_vertex(sv_r.right_bottom(), Color32::BLACK);
            mesh.colored_vertex(sv_r.left_bottom(), Color32::BLACK);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(mesh);
            if (sv_resp.clicked() || sv_resp.dragged())
                && let Some(p) = sv_resp.interact_pointer_pos()
            {
                let tx = ((p.x - sv_r.min.x) / sv_r.width()).clamp(0.0, 1.0);
                let ty = ((p.y - sv_r.min.y) / sv_r.height()).clamp(0.0, 1.0);
                let v = 1.0 - ty;
                let r = (v * ((1.0 - tx) + tx * base_h[0]) * 255.0).round() as u8;
                let g = (v * ((1.0 - tx) + tx * base_h[1]) * 255.0).round() as u8;
                let b = (v * ((1.0 - tx) + tx * base_h[2]) * 255.0).round() as u8;
                picked = Some([r, g, b]);
            }

            // Interactive Hue bar
            let hue_r = Rect::from_min_size(Pos2::new(rect.min.x + pad + 26.0, sv_r.max.y + 12.0), Vec2::new(iw - 26.0, 14.0));
            let hue_resp = ui.interact(hue_r, egui::Id::NULL.with((id_prefix, "hue_bar")), Sense::click_and_drag());
            if (hue_resp.clicked() || hue_resp.dragged())
                && let Some(p) = hue_resp.interact_pointer_pos()
            {
                hue_t = ((p.x - hue_r.min.x) / hue_r.width()).clamp(0.0, 1.0);
                ui.ctx().data_mut(|d| d.insert_temp(hue_id, hue_t));
                let nh = hue_rgb(hue_t);
                picked = Some([
                    (nh[0] * 255.0).round() as u8,
                    (nh[1] * 255.0).round() as u8,
                    (nh[2] * 255.0).round() as u8,
                ]);
            }
            let stops = [
                Color32::from_rgb(0xFF, 0x00, 0x00),
                Color32::from_rgb(0xFF, 0xFF, 0x00),
                Color32::from_rgb(0x00, 0xFF, 0x00),
                Color32::from_rgb(0x00, 0xFF, 0xFF),
                Color32::from_rgb(0x00, 0x00, 0xFF),
                Color32::from_rgb(0xFF, 0x00, 0xFF),
                Color32::from_rgb(0xFF, 0x00, 0x00),
            ];
            let seg_w = hue_r.width() / 6.0;
            for i in 0..6 {
                let x0 = hue_r.min.x + (i as f32) * seg_w;
                let mut hm = egui::Mesh::default();
                hm.colored_vertex(Pos2::new(x0, hue_r.min.y), stops[i]);
                hm.colored_vertex(Pos2::new(x0 + seg_w, hue_r.min.y), stops[i + 1]);
                hm.colored_vertex(Pos2::new(x0 + seg_w, hue_r.max.y), stops[i + 1]);
                hm.colored_vertex(Pos2::new(x0, hue_r.max.y), stops[i]);
                hm.add_triangle(0, 1, 2);
                hm.add_triangle(0, 2, 3);
                ui.painter().add(hm);
            }
            let hx = (hue_r.min.x + hue_t * hue_r.width()).round();
            ui.painter().circle_stroke(Pos2::new(hx, hue_r.center().y), 5.5, Stroke::new(1.5, Color32::WHITE));

            let show_rgb = picked.unwrap_or(cur_rgb);
            let hex_r = Rect::from_min_size(Pos2::new(rect.min.x + pad, hue_r.max.y + 12.0), Vec2::new(iw, 22.0));
            ui.painter().rect_filled(hex_r, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1A));
            let hex_txt = format!("Hex   {:02X}{:02X}{:02X}", show_rgb[0], show_rgb[1], show_rgb[2]);
            cleartype_text.paint_left_center_w(ui, Pos2::new(hex_r.min.x + 8.0, hex_r.center().y), &hex_txt, 11.0, CtWeight::Regular, text_primary, Color32::from_rgb(0x18, 0x18, 0x1A));

            cleartype_text.paint_left_center_w(ui, Pos2::new(rect.min.x + pad, hex_r.max.y + 18.0), "My colors", 11.0, CtWeight::Regular, text_primary, bg);
            let gy = hex_r.max.y + 32.0;
            for (idx, sw) in SWATCHES.into_iter().enumerate() {
                let col = (idx + 1) % 9;
                let row = (idx + 1) / 9;
                let sr = Rect::from_min_size(Pos2::new(rect.min.x + pad + (col as f32) * 24.0, gy + (row as f32) * 24.0), Vec2::splat(18.0));
                let sresp = ui.interact(sr, egui::Id::NULL.with((id_prefix, "sw", idx)), Sense::click());
                if sresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(sr, CornerRadius::same(3), Color32::from_rgb(sw[0], sw[1], sw[2]));
                if sresp.clicked() {
                    picked = Some(sw);
                }
            }
        });
    picked
}

/// Renders CapCut 10.0 `Video > Basic > Auto reframe` (`[✓] Auto reframe 💎 ▲`,
/// `Aspect ratio`, `Image stabilization`, `Camera moving speed`, `Apply`).
#[allow(clippy::too_many_arguments)]
pub fn render_auto_reframe_section(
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

    let hdr_h = if state.auto_reframe_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.auto_reframe_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_varef_chk", chk_rect, scroll_rect, chk_state)
    {
        state.auto_reframe_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.auto_reframe_enabled = next_enabled);
        if next_enabled {
            state.auto_reframe_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Auto reframe", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Auto reframe", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.auto_reframe_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_varef_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.auto_reframe_expanded = !state.auto_reframe_expanded;
        }
    }

    *y += hdr_h;
    if !state.auto_reframe_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.auto_reframe_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 86.0);
    let combo_w = (right_x - combo_x).max(100.0);

    let r1 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r1.center().y.round()), "Aspect ratio", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(nr) = paint_capcut_combo(ui, "ed_varef_ratio", scroll_rect, r1, controls_enabled, fx.auto_reframe_ratio_idx, false, &[0usize, 1, 2, 3, 4, 5, 6, 7], |i| match i {
        0 => "Original", 1 => "16:9", 2 => "4:3", 3 => "2:1", 4 => "1.85:1", 5 => "9:16", 6 => "3:4", _ => "1:1"
    }, fg_color, text_primary, cleartype_text) {
        state.auto_reframe_ratio_idx = nr;
        state.mutate_selected_basic_fx(true, |b| b.auto_reframe_ratio_idx = nr);
    }
    *y += 34.0;

    let r2 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r2.center().y.round()), "Image stabilization", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(ns) = paint_capcut_combo(ui, "ed_varef_stab", scroll_rect, r2, controls_enabled, fx.auto_reframe_stab_idx, false, &[0usize, 1, 2], |i| match i {
        0 => "Default", 1 => "Flexible", _ => "Stable"
    }, fg_color, text_primary, cleartype_text) {
        state.auto_reframe_stab_idx = ns;
        state.mutate_selected_basic_fx(true, |b| b.auto_reframe_stab_idx = ns);
    }
    *y += 34.0;

    let r3 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (*y + 9.0).round()), "Camera moving", 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (*y + 24.0).round()), "speed", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(nsp) = paint_capcut_combo(ui, "ed_varef_spd", scroll_rect, r3, controls_enabled, fx.auto_reframe_speed_idx, false, &[0usize, 1, 2], |i| match i {
        0 => "Default", 1 => "Slow", _ => "Fast"
    }, fg_color, text_primary, cleartype_text) {
        state.auto_reframe_speed_idx = nsp;
        state.mutate_selected_basic_fx(true, |b| b.auto_reframe_speed_idx = nsp);
    }
    *y += 46.0;

    let btn_w = 72.0;
    let btn_r = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, 26.0));
    let bhit = btn_r.intersect(scroll_rect);
    let bresp = if controls_enabled && bhit.is_positive() {
        Some(ui.interact(bhit, egui::Id::NULL.with("ed_varef_apply"), Sense::click()))
    } else {
        None
    };
    if bresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bbg = if bresp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x46, 0x46, 0x4C)
    } else {
        Color32::from_rgb(0x3A, 0x3A, 0x40)
    };
    ui.painter().rect_filled(btn_r, CornerRadius::same(4), bbg);
    cleartype_text.paint_center_w(ui, btn_r.center(), "Apply", 11.0, CtWeight::Medium, fg_color, bbg);
    if bresp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RunAutoReframe);
    }
    *y += 38.0;
}

/// Renders CapCut 10.0 `Video > Basic > Remove flickers` (`[✓] Remove flickers 💎 ▲`,
/// `Mode` combo & `Level ?` combo).
#[allow(clippy::too_many_arguments)]
pub fn render_remove_flickers_section(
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

    let hdr_h = if state.remove_flickers_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.remove_flickers_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vremflk_chk", chk_rect, scroll_rect, chk_state)
    {
        state.remove_flickers_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.remove_flickers_enabled = next_enabled);
        if next_enabled {
            state.remove_flickers_expanded = true;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Remove flickers", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Remove flickers", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.remove_flickers_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vremflk_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.remove_flickers_expanded = !state.remove_flickers_expanded;
        }
    }

    *y += hdr_h;
    if !state.remove_flickers_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.remove_flickers_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);

    let r1 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r1.center().y.round()), "Mode", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(nm) = paint_capcut_combo(ui, "ed_vremflk_mode", scroll_rect, r1, controls_enabled, fx.remove_flickers_mode_idx, false, &[0usize, 1], |i| if i == 0 { "Flashlight" } else { "Time-lapse" }, fg_color, text_primary, cleartype_text) {
        state.remove_flickers_mode_idx = nm;
        state.mutate_selected_basic_fx(true, |b| b.remove_flickers_mode_idx = nm);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
    *y += 34.0;

    let r2 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    let r2_cy = r2.center().y.round();
    let lw = cleartype_text.measure_width(ui, "Level", 11.0, CtWeight::Regular, fg_color, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r2_cy), "Level", 11.0, CtWeight::Regular, fg_color, panel_bg);
    let flk_help_r = Rect::from_min_size(Pos2::new((left_x + lw + 5.0).round(), (r2_cy - 5.0).round()), Vec2::splat(10.0));
    let flk_hhit = flk_help_r.expand(3.0).intersect(scroll_rect);
    if flk_hhit.is_positive() {
        ui.interact(flk_hhit, egui::Id::NULL.with("ed_vremflk_help"), Sense::hover())
            .on_hover_text(REMOVE_FLICKERS_LEVEL_TOOLTIP);
    }
    ui.painter().image(
        editor_icons.help_tip.id(),
        flk_help_r,
        uv,
        if controls_enabled { Color32::from_rgb(0x88, 0x88, 0x90) } else { Color32::from_rgba_unmultiplied(0x88, 0x88, 0x90, 90) },
    );
    if let Some(nl) = paint_capcut_combo(ui, "ed_vremflk_lvl", scroll_rect, r2, controls_enabled, fx.remove_flickers_level_idx, false, &[0usize, 1, 2], |i| match i {
        0 => "Weak", 1 => "Recommended", _ => "Strong"
    }, fg_color, text_primary, cleartype_text) {
        state.remove_flickers_level_idx = nl;
        state.mutate_selected_basic_fx(true, |b| b.remove_flickers_level_idx = nl);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
    *y += 36.0;
}

const AI_MOVEMENT_PRESETS: [(&str, [u8; 3]); 5] = [
    ("None", [0x38, 0x38, 0x3D]),
    ("Dynamic", [0xB8, 0xB8, 0xBC]),
    ("Zoom", [0xC6, 0xBC, 0xBE]),
    ("Shake", [0xA8, 0xB0, 0xB8]),
    ("Soft", [0xAC, 0xAA, 0xAC]),
];

/// Renders CapCut 10.0 `Video > Basic > AI movement` (`[✓] AI movement 💎 ▲` + `↺`,
/// 5-tile preset grid, and `Scale`, `Rotation`, `Distance` sliders).
#[allow(clippy::too_many_arguments)]
pub fn render_ai_movement_section(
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

    let hdr_h = if state.ai_movement_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.ai_movement_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vaimov_chk", chk_rect, scroll_rect, chk_state)
    {
        state.ai_movement_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| {
            b.ai_movement_enabled = next_enabled;
            if next_enabled && b.ai_movement_preset_idx == 0 {
                b.ai_movement_preset_idx = 1;
            }
        });
        if next_enabled {
            state.ai_movement_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "AI movement", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "AI movement", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.ai_movement_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vaimov_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.ai_movement_expanded = !state.ai_movement_expanded;
        }
    }

    let reset_r = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vaimov_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.ai_movement_preset_idx = 0;
        state.ai_movement_scale = 50.0;
        state.ai_movement_rotation = 50.0;
        state.ai_movement_distance = 50.0;
        state.mutate_selected_basic_fx(true, |b| {
            b.ai_movement_preset_idx = 0;
            b.ai_movement_scale = 50.0;
            b.ai_movement_rotation = 50.0;
            b.ai_movement_distance = 50.0;
        });
        feedback.pause_playback = true;
    }

    *y += hdr_h;
    if !state.ai_movement_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.ai_movement_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- 1. 4-column thumbnail grid (5 tiles = 2 rows) ---
    let tile_gap = 8.0;
    let tile_w = ((content_w - tile_gap * 3.0) / 4.0).floor().max(48.0);
    for (idx, (label, tint)) in AI_MOVEMENT_PRESETS.into_iter().enumerate() {
        let row = idx / 4;
        let col = idx % 4;
        let tx = left_x + (col as f32) * (tile_w + tile_gap);
        let ty = y.round() + (row as f32) * 82.0;
        let trect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_w));
        let selected = fx.ai_movement_preset_idx == idx;
        let thit = trect.intersect(scroll_rect);
        let tresp = if controls_enabled && thit.is_positive() {
            Some(ui.interact(thit, egui::Id::NULL.with(("ed_vaimov_tile", idx)), Sense::click()))
        } else {
            None
        };
        if tresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect(
            trect,
            CornerRadius::same(6),
            Color32::from_rgb(tint[0], tint[1], tint[2]),
            if selected { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
            StrokeKind::Inside,
        );
        if idx == 0 {
            let c = trect.center();
            ui.painter().circle_stroke(c, 9.0, Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
            ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y + 6.0)], Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
        }
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(trect.center().x, trect.max.y + 11.0),
            label,
            10.0,
            CtWeight::Regular,
            if selected { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
            panel_bg,
        );
        if tresp.is_some_and(|r| r.clicked()) {
            state.ai_movement_preset_idx = idx;
            state.mutate_selected_basic_fx(true, |b| b.ai_movement_preset_idx = idx);
            feedback.pause_playback = true;
        }
    }
    *y += 164.0;

    // --- 2. `Scale`, `Rotation`, `Distance` sliders ---
    let mut sc = fx.ai_movement_scale;
    if paint_relight_slider(ui, "ed_vaimov_sc", "Scale", &mut sc, 50.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.ai_movement_scale = sc;
        state.mutate_selected_basic_fx(false, |b| b.ai_movement_scale = sc);
        feedback.pause_playback = true;
    }

    let mut rot = fx.ai_movement_rotation;
    if paint_relight_slider(ui, "ed_vaimov_rot", "Rotation", &mut rot, 50.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.ai_movement_rotation = rot;
        state.mutate_selected_basic_fx(false, |b| b.ai_movement_rotation = rot);
        feedback.pause_playback = true;
    }

    let mut dist = fx.ai_movement_distance;
    if paint_relight_slider(ui, "ed_vaimov_dist", "Distance", &mut dist, 50.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.ai_movement_distance = dist;
        state.mutate_selected_basic_fx(false, |b| b.ai_movement_distance = dist);
        feedback.pause_playback = true;
    }
}

/// Renders CapCut 10.0 `Video > Basic > Camera tracking` (`[✓] Camera tracking 💎 ▲` + `↺`,
/// `Select an object to track.`, 4 target cards `Face`/`Body`/`Hand`/`Custom`, and `Start`).
#[allow(clippy::too_many_arguments)]
pub fn render_camera_tracking_section(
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

    let hdr_h = if state.camera_tracking_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.camera_tracking_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vcamtrk_chk", chk_rect, scroll_rect, chk_state)
    {
        state.camera_tracking_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.camera_tracking_enabled = next_enabled);
        if next_enabled {
            state.camera_tracking_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Camera tracking", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Camera tracking", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let badge_x = (lbl_x + lbl_w + 6.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.camera_tracking_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vcamtrk_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.camera_tracking_expanded = !state.camera_tracking_expanded;
        }
    }

    let reset_r = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vcamtrk_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.camera_tracking_target_idx = 0;
        state.mutate_selected_basic_fx(true, |b| {
            b.camera_tracking_target_idx = 0;
            b.camera_tracking_roi = [0.5, 0.42, 0.26, 0.30];
            b.camera_tracking_applied = false;
        });
        feedback.pause_playback = true;
    }

    *y += hdr_h;
    if !state.camera_tracking_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.camera_tracking_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, (*y + 8.0).round()), "Select an object to track.", 11.0, CtWeight::Regular, fg_color, panel_bg);
    *y += 26.0;

    let tile_gap = 8.0;
    let tile_w = ((content_w - tile_gap * 3.0) / 4.0).floor().max(48.0);
    for (idx, label) in ["Face", "Body", "Hand", "Custom"].into_iter().enumerate() {
        let tx = left_x + (idx as f32) * (tile_w + tile_gap);
        let trect = Rect::from_min_size(Pos2::new(tx, y.round()), Vec2::splat(tile_w));
        let selected = fx.camera_tracking_target_idx == idx;
        let thit = trect.intersect(scroll_rect);
        let tresp = if controls_enabled && thit.is_positive() {
            Some(ui.interact(thit, egui::Id::NULL.with(("ed_vcamtrk_tile", idx)), Sense::click()))
        } else {
            None
        };
        if tresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect(
            trect,
            CornerRadius::same(6),
            Color32::from_rgb(0x38, 0x38, 0x3D),
            if selected { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
            StrokeKind::Inside,
        );

        let c = trect.center();
        let ic = if controls_enabled { Color32::from_rgb(0xDC, 0xDC, 0xE2) } else { Color32::from_rgba_unmultiplied(0xDC, 0xDC, 0xE2, 85) };
        let st = Stroke::new(1.4, ic);
        match idx {
            0 => {
                // Face oval
                let pts = vec![
                    Pos2::new(c.x, c.y - 8.5),
                    Pos2::new(c.x + 6.5, c.y - 4.0),
                    Pos2::new(c.x + 5.5, c.y + 4.5),
                    Pos2::new(c.x, c.y + 8.5),
                    Pos2::new(c.x - 5.5, c.y + 4.5),
                    Pos2::new(c.x - 6.5, c.y - 4.0),
                ];
                ui.painter().add(egui::Shape::closed_line(pts, st));
            }
            1 => {
                // Body hourglass
                let pts = vec![
                    Pos2::new(c.x - 5.5, c.y - 7.5),
                    Pos2::new(c.x + 5.5, c.y - 7.5),
                    Pos2::new(c.x + 3.5, c.y),
                    Pos2::new(c.x + 6.5, c.y + 7.5),
                    Pos2::new(c.x - 6.5, c.y + 7.5),
                    Pos2::new(c.x - 3.5, c.y),
                ];
                ui.painter().add(egui::Shape::closed_line(pts, st));
            }
            2 => {
                // Hand
                ui.painter().rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y + 2.5), Vec2::new(9.0, 8.0)), CornerRadius::same(3), st, StrokeKind::Inside);
                for dx in [-3.2_f32, -1.0, 1.2, 3.4] {
                    ui.painter().line_segment([Pos2::new(c.x + dx, c.y - 1.5), Pos2::new(c.x + dx, c.y - 8.0)], st);
                }
            }
            _ => {
                // Custom box with center dot
                ui.painter().rect_stroke(Rect::from_center_size(c, Vec2::splat(14.0)), CornerRadius::same(2), st, StrokeKind::Inside);
                ui.painter().circle_filled(c, 2.0, ic);
            }
        }
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(trect.center().x, trect.max.y + 11.0),
            label,
            10.0,
            CtWeight::Regular,
            if selected { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
            panel_bg,
        );
        if tresp.is_some_and(|r| r.clicked()) {
            state.camera_tracking_target_idx = idx;
            let preset_roi = match idx {
                0 => [0.50, 0.34, 0.24, 0.26], // Face (upper center)
                1 => [0.50, 0.52, 0.36, 0.56], // Body
                2 => [0.54, 0.58, 0.20, 0.22], // Hand
                _ => [0.50, 0.50, 0.28, 0.28], // Custom
            };
            state.mutate_selected_basic_fx(true, |b| {
                b.camera_tracking_target_idx = idx;
                b.camera_tracking_roi = preset_roi;
            });
            feedback.pause_playback = true;
        }
    }
    *y += tile_w + 30.0;

    let btn_w = 76.0;
    let btn_r = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, 26.0));
    let bhit = btn_r.intersect(scroll_rect);
    let bresp = if controls_enabled && bhit.is_positive() {
        Some(ui.interact(bhit, egui::Id::NULL.with("ed_vcamtrk_start"), Sense::click()))
    } else {
        None
    };
    let hovered = bresp.as_ref().is_some_and(egui::Response::hovered);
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
    ui.painter().rect_filled(btn_r, CornerRadius::same(5), btn_bg);
    cleartype_text.paint_center_w(
        ui,
        btn_r.center(),
        "Start",
        11.5,
        CtWeight::SemiBold,
        if controls_enabled { Color32::WHITE } else { Color32::from_rgb(0x88, 0x88, 0x90) },
        btn_bg,
    );
    if bresp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RunCameraTracking);
    }
    *y += 38.0;
}

/// Renders CapCut 10.0 `Video > Basic > Motion blur` (`[✓] Motion blur ? 💎 ▲` + `↺`,
/// `Blur`, `Blend`, `Direction`, `Speed`).
#[allow(clippy::too_many_arguments)]
pub fn render_motion_blur_section(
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

    let hdr_h = if state.motion_blur_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.motion_blur_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vmotblur_chk", chk_rect, scroll_rect, chk_state)
    {
        state.motion_blur_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.motion_blur_enabled = next_enabled);
        if next_enabled {
            state.motion_blur_expanded = true;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Motion blur", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Motion blur", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let help_x = (lbl_x + lbl_w + 5.0).round();
    let mb_help_r = Rect::from_min_size(Pos2::new(help_x, (hdr_cy - 5.0).round()), Vec2::splat(10.0));
    let mb_hhit = mb_help_r.expand(3.0).intersect(scroll_rect);
    if mb_hhit.is_positive() {
        ui.interact(mb_hhit, egui::Id::NULL.with("ed_vmotblur_help"), Sense::hover())
            .on_hover_text(MOTION_BLUR_TOOLTIP);
    }
    ui.painter().image(
        editor_icons.help_tip.id(),
        mb_help_r,
        uv,
        Color32::from_rgb(0x88, 0x88, 0x90),
    );
    let badge_x = (help_x + 15.0).round();
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(badge_x, (hdr_cy - 7.0).round()), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let caret_x = badge_x + 20.0;
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.motion_blur_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vmotblur_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.motion_blur_expanded = !state.motion_blur_expanded;
        }
    }

    let reset_r = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vmotblur_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.motion_blur_blur = 100.0;
        state.motion_blur_blend = 0.0;
        state.motion_blur_dir_idx = 0;
        state.motion_blur_speed_idx = 0;
        state.mutate_selected_basic_fx(true, |b| {
            b.motion_blur_blur = 100.0;
            b.motion_blur_blend = 0.0;
            b.motion_blur_dir_idx = 0;
            b.motion_blur_speed_idx = 0;
        });
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    *y += hdr_h;
    if !state.motion_blur_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.motion_blur_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    let mut blur = fx.motion_blur_blur;
    if paint_relight_slider(ui, "ed_vmotblur_blur", "Blur", &mut blur, 100.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.motion_blur_blur = blur;
        state.mutate_selected_basic_fx(false, |b| b.motion_blur_blur = blur);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let mut blend = fx.motion_blur_blend;
    if paint_relight_slider(ui, "ed_vmotblur_blend", "Blend", &mut blend, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback) {
        state.motion_blur_blend = blend;
        state.mutate_selected_basic_fx(false, |b| b.motion_blur_blend = blend);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }

    let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
    let combo_w = (right_x - combo_x).max(100.0);

    let r1 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r1.center().y.round()), "Direction", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(nd) = paint_capcut_combo(ui, "ed_vmotblur_dir", scroll_rect, r1, controls_enabled, fx.motion_blur_dir_idx, false, &[0usize, 1, 2], |i| match i {
        0 => "Both", 1 => "Forward", _ => "Backward"
    }, fg_color, text_primary, cleartype_text) {
        state.motion_blur_dir_idx = nd;
        state.mutate_selected_basic_fx(true, |b| b.motion_blur_dir_idx = nd);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
    *y += 34.0;

    let r2 = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r2.center().y.round()), "Speed", 11.0, CtWeight::Regular, fg_color, panel_bg);
    if let Some(ns) = paint_capcut_combo(ui, "ed_vmotblur_spd", scroll_rect, r2, controls_enabled, fx.motion_blur_speed_idx, false, &[0usize, 1, 2, 3], |i| match i {
        0 => "Once", 1 => "Twice", 2 => "4 times", _ => "6 times"
    }, fg_color, text_primary, cleartype_text) {
        state.motion_blur_speed_idx = ns;
        state.mutate_selected_basic_fx(true, |b| b.motion_blur_speed_idx = ns);
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshFxCache);
    }
    *y += 36.0;
}

/// Renders CapCut 10.0 `Video > Basic > Canvas` (`VideoBackgroundSettingSubView.qml`:
/// `[✓] Canvas ▲` + `Apply to all`, full-width combo `None` / `Blur` / `Color` / `Pattern` /
/// `Brand backgrounds`, plus interactive Blur 4-tile grid, Color rainbow+17 swatches, Pattern 8-tile
/// grid, and Brand image picker).
#[allow(clippy::too_many_arguments)]
pub fn render_canvas_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    scroll_rect: Rect,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let hdr_h = if state.canvas_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if fx.canvas_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vcanvas_chk", chk_rect, scroll_rect, chk_state)
    {
        state.canvas_enabled = next_enabled;
        state.mutate_selected_basic_fx(true, |b| b.canvas_enabled = next_enabled);
        if next_enabled {
            state.canvas_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Canvas", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Canvas", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let caret_x = (lbl_x + lbl_w + 8.0).round();
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.canvas_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vcanvas_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.canvas_expanded = !state.canvas_expanded;
        }
    }

    let btn_w = 68.0;
    let btn_rect = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), (hdr_cy - 11.0).round()), Vec2::new(btn_w, 22.0));
    let bhit = btn_rect.intersect(scroll_rect);
    let bresp = if bhit.is_positive() {
        Some(ui.interact(bhit, egui::Id::NULL.with("ed_vcanvas_apply_all"), Sense::click()))
    } else {
        None
    };
    let hovered = bresp.as_ref().is_some_and(egui::Response::hovered);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if hovered { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x38, 0x38, 0x3D) };
    ui.painter().rect_filled(btn_rect, CornerRadius::same(4), btn_bg);
    cleartype_text.paint_center_w(ui, btn_rect.center(), "Apply to all", 10.5, CtWeight::Regular, text_primary, btn_bg);
    if bresp.is_some_and(|r| r.clicked()) && state.apply_canvas_to_all() {
        feedback.pause_playback = true;
        feedback.toast = Some("Canvas applied to all clips");
    }

    *y += hdr_h;
    if !state.canvas_expanded {
        return;
    }

    let fx = state.selected_basic_fx().cloned().unwrap_or_default();
    let controls_enabled = fx.canvas_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };
    let combo_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 24.0));
    if let Some(nm) = paint_capcut_combo(ui, "ed_vcanvas_mode", scroll_rect, combo_rect, controls_enabled, fx.canvas_mode_idx, false, &[0usize, 1, 2, 3, 4], |i| match i {
        0 => "None", 1 => "Blur", 2 => "Color", 3 => "Pattern", _ => "Brand backgrounds"
    }, fg_color, text_primary, cleartype_text) {
        state.canvas_mode_idx = nm;
        state.mutate_selected_basic_fx(true, |b| b.canvas_mode_idx = nm);
        feedback.pause_playback = true;
    }
    *y += 34.0;

    // --- Canvas sub-panels matching `VideoBackgroundSettingSubView.qml` ---
    match fx.canvas_mode_idx {
        // 1: Blur (4 blur strength tiles: 1/16, 6/16, 12/16, 16/16)
        1 => {
            let gap = 8.0;
            let tw = ((content_w - gap * 3.0) / 4.0).floor().max(48.0);
            let th = 54.0;
            let labels = ["Subtle", "Light", "Medium", "Strong"];
            let shades = [0x58u8, 0x4C, 0x40, 0x34];
            for idx in 0..4usize {
                let tx = left_x + (idx as f32) * (tw + gap);
                let trect = Rect::from_min_size(Pos2::new(tx, y.round()), Vec2::new(tw, th));
                let sel = fx.canvas_blur_idx == idx;
                let thit = trect.intersect(scroll_rect);
                let tresp = if controls_enabled && thit.is_positive() {
                    Some(ui.interact(thit, egui::Id::NULL.with(("ed_vcanvas_blur", idx)), Sense::click()))
                } else {
                    None
                };
                if tresp.as_ref().is_some_and(egui::Response::hovered) {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let s = shades[idx];
                ui.painter().rect(
                    trect,
                    CornerRadius::same(6),
                    Color32::from_rgb(s, s + 4, s + 10),
                    if sel { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
                    StrokeKind::Inside,
                );
                // Soft concentric blur rings icon inside tile
                let c = trect.center();
                let ring_r = 6.0 + (idx as f32) * 3.5;
                ui.painter().circle_filled(c, ring_r, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28));
                ui.painter().circle_filled(c, ring_r * 0.55, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 52));
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(trect.center().x, trect.max.y + 11.0),
                    labels[idx],
                    10.0,
                    CtWeight::Regular,
                    if sel { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
                    panel_bg,
                );
                if tresp.is_some_and(|r| r.clicked()) {
                    state.mutate_selected_basic_fx(true, |b| b.canvas_blur_idx = idx);
                    feedback.pause_playback = true;
                }
            }
            *y += th + 26.0;
        }
        // 2: Color (Index 0 = Rainbow custom color picker + 17 CapCut swatches, 30×30)
        2 => {
            let sw_sz = 30.0;
            let gap = 8.0;
            let cols = ((content_w + gap) / (sw_sz + gap)).floor().max(6.0) as usize;
            let cpop_id = egui::Id::NULL.with("ed_vcanvas_col_open");
            let mut cpop_open = controls_enabled && ui.ctx().data(|d| d.get_temp::<bool>(cpop_id)).unwrap_or(false);
            let mut rainbow_rect = Rect::NOTHING;

            for slot in 0..=CANVAS_COLOR_SWATCHES.len() {
                let row = slot / cols;
                let col = slot % cols;
                let sx = left_x + (col as f32) * (sw_sz + gap);
                let sy = y.round() + (row as f32) * (sw_sz + gap);
                let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::splat(sw_sz));
                let shit = sr.intersect(scroll_rect);
                let sresp = if controls_enabled && shit.is_positive() {
                    Some(ui.interact(shit, egui::Id::NULL.with(("ed_vcanvas_sw", slot)), Sense::click()))
                } else {
                    None
                };
                if sresp.as_ref().is_some_and(egui::Response::hovered) {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if slot == 0 {
                    rainbow_rect = sr;
                    let mut m = egui::Mesh::default();
                    m.colored_vertex(sr.left_top(), Color32::from_rgb(0xFF, 0x4D, 0x6D));
                    m.colored_vertex(sr.right_top(), Color32::from_rgb(0xFF, 0xD1, 0x66));
                    m.colored_vertex(sr.right_bottom(), Color32::from_rgb(0x06, 0xD6, 0xA0));
                    m.colored_vertex(sr.left_bottom(), Color32::from_rgb(0x43, 0x61, 0xEE));
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    ui.painter().add(m);
                    ui.painter().rect_stroke(sr, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgb(0x52, 0x52, 0x5A)), StrokeKind::Inside);
                    if sresp.is_some_and(|r| r.clicked()) {
                        cpop_open = !cpop_open;
                        ui.ctx().data_mut(|d| d.insert_temp(cpop_id, cpop_open));
                    }
                } else {
                    let sw = CANVAS_COLOR_SWATCHES[slot - 1];
                    let sel = fx.canvas_color_rgb == sw;
                    ui.painter().rect(
                        sr,
                        CornerRadius::same(4),
                        Color32::from_rgb(sw[0], sw[1], sw[2]),
                        if sel { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)) },
                        StrokeKind::Inside,
                    );
                    if sresp.is_some_and(|r| r.clicked()) {
                        state.mutate_selected_basic_fx(true, |b| b.canvas_color_rgb = sw);
                        feedback.pause_playback = true;
                    }
                }
            }
            if cpop_open
                && let Some(new_rgb) = paint_color_picker_popup(ui, "ed_vcanvas_cpicker", fx.canvas_color_rgb, rainbow_rect, cpop_id, text_primary, cleartype_text)
            {
                state.mutate_selected_basic_fx(true, |b| b.canvas_color_rgb = new_rgb);
                feedback.pause_playback = true;
            }
            let total_rows = (CANVAS_COLOR_SWATCHES.len() + 1).div_ceil(cols);
            *y += (total_rows as f32) * (sw_sz + gap) + 6.0;
        }
        // 3: Pattern (8 procedural visual pattern tiles in 4x2 grid)
        3 => {
            let gap = 8.0;
            let tw = ((content_w - gap * 3.0) / 4.0).floor().max(48.0);
            let th = 44.0;
            for (idx, (label, c1, c2)) in CANVAS_PATTERN_PRESETS.into_iter().enumerate() {
                let row = idx / 4;
                let col = idx % 4;
                let tx = left_x + (col as f32) * (tw + gap);
                let ty = y.round() + (row as f32) * (th + 22.0);
                let trect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::new(tw, th));
                let sel = fx.canvas_pattern_idx == idx;
                let thit = trect.intersect(scroll_rect);
                let tresp = if controls_enabled && thit.is_positive() {
                    Some(ui.interact(thit, egui::Id::NULL.with(("ed_vcanvas_pat", idx)), Sense::click()))
                } else {
                    None
                };
                if tresp.as_ref().is_some_and(egui::Response::hovered) {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let mut m = egui::Mesh::default();
                let top_c = Color32::from_rgb(c1[0], c1[1], c1[2]);
                let bot_c = Color32::from_rgb(c2[0], c2[1], c2[2]);
                m.colored_vertex(trect.left_top(), top_c);
                m.colored_vertex(trect.right_top(), top_c);
                m.colored_vertex(trect.right_bottom(), bot_c);
                m.colored_vertex(trect.left_bottom(), bot_c);
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                ui.painter().add(m);
                ui.painter().rect_stroke(
                    trect,
                    CornerRadius::same(5),
                    if sel { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)) },
                    StrokeKind::Inside,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(trect.center().x, trect.max.y + 10.0),
                    label,
                    9.5,
                    CtWeight::Regular,
                    if sel { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
                    panel_bg,
                );
                if tresp.is_some_and(|r| r.clicked()) {
                    state.mutate_selected_basic_fx(true, |b| b.canvas_pattern_idx = idx);
                    feedback.pause_playback = true;
                }
            }
            *y += 2.0 * (th + 22.0) + 4.0;
        }
        // 4: Brand backgrounds (Import custom background image + status)
        4 => {
            let imp_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 28.0));
            let ihit = imp_rect.intersect(scroll_rect);
            let iresp = if controls_enabled && ihit.is_positive() {
                Some(ui.interact(ihit, egui::Id::NULL.with("ed_vcanvas_brand_imp"), Sense::click()))
            } else {
                None
            };
            if iresp.as_ref().is_some_and(egui::Response::hovered) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let ibg = if iresp.as_ref().is_some_and(egui::Response::hovered) {
                Color32::from_rgb(0x42, 0x42, 0x48)
            } else {
                Color32::from_rgb(0x34, 0x34, 0x3A)
            };
            ui.painter().rect_filled(imp_rect, CornerRadius::same(5), ibg);
            let btn_lbl = fx
                .canvas_brand_image_path
                .as_deref()
                .and_then(|p| std::path::Path::new(p).file_name().and_then(|n| n.to_str()))
                .map_or_else(|| "+ Import brand background image".to_owned(), |n| format!("Brand: {n}"));
            cleartype_text.paint_center_w(ui, imp_rect.center(), &btn_lbl, 11.0, CtWeight::Medium, fg_color, ibg);
            if iresp.is_some_and(|r| r.clicked()) {
                feedback.pause_playback = true;
                feedback.action = Some(VideoBasicAction::PickCanvasBrandImage);
            }
            *y += 40.0;
        }
        _ => {
            *y += 4.0;
        }
    }
}

const STROKE_PRESETS: [(&str, bool, [u8; 3]); 8] = [
    ("None", false, [0x38, 0x38, 0x3D]),
    ("Paper Stroke", true, [0x9C, 0x9C, 0xA2]),
    ("Luminescence", true, [0x7E, 0x8A, 0xA4]),
    ("Hand-drawn", true, [0xA4, 0xA4, 0xAA]),
    ("Strai...troke", false, [0x9E, 0x9E, 0xA4]),
    ("Solid...troke", false, [0xA2, 0xA2, 0xA8]),
    ("Offset Stroke", false, [0xA0, 0xA0, 0xA6]),
    ("Dotte...troke", false, [0x9E, 0x9E, 0xA4]),
];

/// Renders CapCut 10.0 `Video > Remove BG > Stroke` (`[✓] Stroke ▲` + 8-tile 4-column grid).
#[allow(clippy::too_many_arguments)]
pub fn render_remove_bg_stroke_section(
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
    let hdr_h = if state.remove_bg_stroke_expanded { 38.0 } else { 40.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if state.remove_bg_stroke_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vremovebg_stroke_chk", chk_rect, scroll_rect, chk_state)
    {
        state.remove_bg_stroke_enabled = next_enabled;
        if next_enabled {
            state.remove_bg_stroke_expanded = true;
            if state.remove_bg_stroke_idx == 0 {
                state.remove_bg_stroke_idx = 1;
            }
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::RefreshAutoRemovalStroke);
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Stroke", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Stroke", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let caret_x = (lbl_x + lbl_w + 8.0).round();
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.remove_bg_stroke_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vremovebg_stroke_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.remove_bg_stroke_expanded = !state.remove_bg_stroke_expanded;
        }
    }

    *y += hdr_h;
    if !state.remove_bg_stroke_expanded {
        return;
    }

    let controls_enabled = state.remove_bg_stroke_enabled;
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    let tile_gap = 8.0;
    let tile_w = ((content_w - tile_gap * 3.0) / 4.0).floor().max(48.0);
    for (idx, (label, is_pro, tint)) in STROKE_PRESETS.into_iter().enumerate() {
        let row = idx / 4;
        let col = idx % 4;
        let tx = left_x + (col as f32) * (tile_w + tile_gap);
        let ty = y.round() + (row as f32) * 82.0;
        let trect = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(tile_w));
        let selected = state.remove_bg_stroke_idx == idx;
        let thit = trect.intersect(scroll_rect);
        let tresp = if controls_enabled && thit.is_positive() {
            Some(ui.interact(thit, egui::Id::NULL.with(("ed_vremovebg_stroke_tile", idx)), Sense::click()))
        } else {
            None
        };
        if tresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect(
            trect,
            CornerRadius::same(6),
            Color32::from_rgb(tint[0], tint[1], tint[2]),
            if selected { Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)) } else { Stroke::NONE },
            StrokeKind::Inside,
        );
        if idx == 0 {
            let c = trect.center();
            ui.painter().circle_stroke(c, 9.0, Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
            ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y + 6.0)], Stroke::new(1.3, Color32::from_rgb(0xB4, 0xB4, 0xBC)));
        } else {
            if is_pro {
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(trect.min.x + 4.0, trect.min.y + 4.0), Vec2::splat(13.0)),
                    uv,
                    Color32::WHITE,
                );
            }
            let dc = Pos2::new(trect.max.x - 11.0, trect.max.y - 11.0);
            ui.painter().circle_filled(dc, 8.0, Color32::from_rgba_unmultiplied(0x18, 0x18, 0x1A, 180));
            let dst = Stroke::new(1.3, Color32::WHITE);
            ui.painter().line_segment([Pos2::new(dc.x, dc.y - 3.5), Pos2::new(dc.x, dc.y + 2.5)], dst);
            ui.painter().line_segment([Pos2::new(dc.x - 2.5, dc.y), Pos2::new(dc.x, dc.y + 2.5)], dst);
            ui.painter().line_segment([Pos2::new(dc.x + 2.5, dc.y), Pos2::new(dc.x, dc.y + 2.5)], dst);
            ui.painter().line_segment([Pos2::new(dc.x - 3.0, dc.y + 4.0), Pos2::new(dc.x + 3.0, dc.y + 4.0)], dst);
        }
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(trect.center().x, trect.max.y + 11.0),
            label,
            10.0,
            CtWeight::Regular,
            if selected { fg_color } else { Color32::from_rgb(0x98, 0x98, 0xA0) },
            panel_bg,
        );
        if tresp.is_some_and(|r| r.clicked()) {
            state.remove_bg_stroke_idx = idx;
            feedback.pause_playback = true;
            feedback.action = Some(VideoBasicAction::RefreshAutoRemovalStroke);
        }
    }
    *y += 168.0;
    if state.remove_bg_stroke_idx > 0 {
        let prev_sz = state.remove_bg_stroke_size;
        let prev_sp = state.remove_bg_stroke_spacing;
        let prev_tx = state.remove_bg_stroke_texture;

        let mut sz = state.remove_bg_stroke_size;
        paint_relight_slider(ui, "ed_vremovebg_st_sz", "Size", &mut sz, 35.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback);
        state.remove_bg_stroke_size = sz;

        let mut sp = state.remove_bg_stroke_spacing;
        paint_relight_slider(ui, "ed_vremovebg_st_sp", "Spacing", &mut sp, 25.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback);
        state.remove_bg_stroke_spacing = sp;

        let mut tx = state.remove_bg_stroke_texture;
        paint_relight_slider(ui, "ed_vremovebg_st_tx", "Object texture", &mut tx, 60.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback);
        state.remove_bg_stroke_texture = tx;

        if (sz - prev_sz).abs() > 0.4 || (sp - prev_sp).abs() > 0.4 || (tx - prev_tx).abs() > 0.4 {
            feedback.action = Some(VideoBasicAction::RefreshAutoRemovalStroke);
        }
    }
}

/// Renders CapCut `10.1.0.4336` `Video > Remove BG > Custom removal`
/// (`VideoMattingSettingSubView.qml`: `[✓] Custom removal ▲` + `"Processing XX%"` + `↺`,
/// 4 exact REA SVG tool buttons `Smart brush 💎✓` / `Smart eraser 💎✓` | `Brush` / `Eraser`,
/// `Size` slider `1..=100` default `20`, and `Apply` button).
#[allow(clippy::too_many_arguments)]
pub fn render_custom_removal_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    custom_removal_phase: Option<::timeline::AutoRemovalPhase>,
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
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        div_color,
    );

    let chk_state = state
        .custom_removal_inspector_summary()
        .unwrap_or(if state.custom_removal_enabled {
            UniformScaleCheckState::Checked
        } else {
            UniformScaleCheckState::Unchecked
        });
    let mut is_checked = chk_state == UniformScaleCheckState::Checked;
    state.custom_removal_enabled = is_checked;

    let hdr_h = if state.custom_removal_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vcustrem_chk", chk_rect, scroll_rect, chk_state)
    {
        if state.set_custom_removal_enabled(next_enabled) {
            is_checked = next_enabled;
        } else {
            state.custom_removal_enabled = next_enabled;
            if next_enabled {
                state.custom_removal_expanded = true;
            }
            is_checked = next_enabled;
        }
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::ToggleCustomRemoval(next_enabled));
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl = ::timeline::CUSTOM_REMOVAL_LABEL;
    let lbl_w = cleartype_text.measure_width(ui, lbl, 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), lbl, 11.5, CtWeight::Medium, text_primary, panel_bg);
    let caret_x = (lbl_x + lbl_w + 8.0).round();
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.custom_removal_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vcustrem_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.custom_removal_expanded = !state.custom_removal_expanded;
        }
    }

    let reset_r = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vcustrem_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        let _ = state.reset_custom_removal();
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::ResetCustomRemoval);
    }

    // Right-aligned live CapCut summary (`"Queued for processing"` / `"Processing 76%"`) left of `↺`.
    let summary_text = ::timeline::format_custom_removal_summary(custom_removal_phase);
    if !summary_text.is_empty() {
        let summary_col = Color32::from_rgb(0x9A, 0x9A, 0xA2);
        let sw = cleartype_text.measure_width(
            ui,
            &summary_text,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
        let min_x = (caret_x + 14.0).round();
        let sx = (reset_r.min.x - 10.0 - sw).max(min_x).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sx, hdr_cy),
            &summary_text,
            11.0,
            CtWeight::Regular,
            summary_col,
            panel_bg,
        );
    }

    *y += hdr_h;
    if !state.custom_removal_expanded {
        return is_checked;
    }

    let clip_fx = state.selected_timeline_clip().map(|c| &c.meta.basic_fx);
    let active_tool = clip_fx.map_or(state.custom_removal_tool, |f| f.custom_removal_tool);
    let active_size = clip_fx.map_or(state.custom_removal_size, |f| f.custom_removal_size);
    state.custom_removal_tool = active_tool;
    state.custom_removal_size = active_size.clamp(
        ::timeline::CUSTOM_REMOVAL_SIZE_MIN,
        ::timeline::CUSTOM_REMOVAL_SIZE_MAX,
    );

    let controls_enabled = is_checked;
    let is_processing = custom_removal_phase.is_some();
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // CapCut `VideoMattingSettingSubView.qml:1409`: `Alt+P` toggles Smart brush <-> Smart eraser.
    if controls_enabled
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::P))
    {
        let toggled = ::timeline::toggle_custom_removal_alt_tool(active_tool);
        state.custom_removal_tool = toggled;
        let _ = state.mutate_selected_basic_fx(false, |b| b.custom_removal_tool = toggled);
    }

    // --- 4 Tool buttons: Smart brush (💎✓), Smart eraser (💎✓) | Brush, Eraser ---
    // Exact CapCut `10.1.0.4336` REA SVG textures (`aiRoto.svg`, `aiEraser.svg`, `generalRoto.svg`, `eraser.svg`).
    let tools_y = y.round();
    let offsets = [0.0_f32, 42.0, 96.0, 138.0];
    let tips = ::timeline::CUSTOM_REMOVAL_TOOL_TIPS;
    let tool_tex_ids = [
        editor_icons.rmbg_smart_brush.id(),
        editor_icons.rmbg_smart_eraser.id(),
        editor_icons.rmbg_brush.id(),
        editor_icons.rmbg_eraser.id(),
    ];
    for idx in 0..4u8 {
        if idx == 2 {
            let sx = (left_x + 81.0).round();
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(sx, tools_y + 8.0), Vec2::new(1.0, 10.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x3F, 0x3F, 0x45),
            );
        }
        let brect = Rect::from_min_size(
            Pos2::new((left_x + offsets[idx as usize]).round(), tools_y),
            Vec2::splat(26.0),
        );
        let selected = active_tool == idx;
        let bhit = brect.intersect(scroll_rect);
        let bresp = if controls_enabled && bhit.is_positive() {
            Some(
                ui.interact(bhit, egui::Id::NULL.with(("ed_vcustrem_tool", idx)), Sense::click())
                    .on_hover_text(tips[idx as usize]),
            )
        } else {
            None
        };
        let hovered = bresp.as_ref().is_some_and(egui::Response::hovered);
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let bbg = if selected && controls_enabled {
            Color32::from_rgb(0x12, 0x12, 0x14)
        } else if hovered {
            Color32::from_rgb(0x44, 0x44, 0x49)
        } else {
            Color32::from_rgb(0x38, 0x38, 0x3C)
        };
        ui.painter().rect_filled(brect, CornerRadius::same(4), bbg);

        let icon_rect = Rect::from_center_size(brect.center(), Vec2::splat(16.0));
        let icon_tint = if controls_enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 85)
        };
        ui.painter()
            .image(tool_tex_ids[idx as usize], icon_rect, uv, icon_tint);

        if idx == 0 || idx == 1 {
            ui.painter().image(
                editor_icons.voiceover_vip_subscribed.id(),
                Rect::from_min_size(
                    Pos2::new(brect.max.x - 6.0, brect.min.y - 3.0),
                    Vec2::splat(12.0),
                ),
                uv,
                if controls_enabled {
                    Color32::WHITE
                } else {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                },
            );
        }
        if bresp.is_some_and(|r| r.clicked()) {
            state.custom_removal_tool = idx;
            let _ = state.mutate_selected_basic_fx(false, |b| b.custom_removal_tool = idx);
            feedback.pause_playback = true;
        }
    }
    *y += 38.0;

    let mut sz = state.custom_removal_size;
    let prev_sz = sz;
    paint_relight_slider(
        ui,
        "ed_vcustrem_sz",
        "Size",
        &mut sz,
        ::timeline::CUSTOM_REMOVAL_SIZE_DEFAULT,
        None,
        scroll_rect,
        left_x,
        right_x,
        y,
        panel_bg,
        fg_color,
        controls_enabled,
        cleartype_text,
        state,
        feedback,
    );
    sz = sz.clamp(
        ::timeline::CUSTOM_REMOVAL_SIZE_MIN,
        ::timeline::CUSTOM_REMOVAL_SIZE_MAX,
    );
    state.custom_removal_size = sz;
    if (sz - prev_sz).abs() > 0.05 {
        let _ = state.mutate_selected_basic_fx(false, |b| b.custom_removal_size = sz);
    }

    let btn_w = 78.0;
    let btn_r = Rect::from_min_size(
        Pos2::new((right_x - btn_w).round(), y.round()),
        Vec2::new(btn_w, 24.0),
    );
    let apply_enabled = controls_enabled && !is_processing;
    let bhit = btn_r.intersect(scroll_rect);
    let bresp = if apply_enabled && bhit.is_positive() {
        Some(ui.interact(bhit, egui::Id::NULL.with("ed_vcustrem_apply"), Sense::click()))
    } else {
        None
    };
    let apply_hovered = bresp.as_ref().is_some_and(egui::Response::hovered);
    if apply_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bbg = if apply_hovered {
        Color32::from_rgb(0x46, 0x46, 0x4C)
    } else if apply_enabled {
        Color32::from_rgb(0x36, 0x36, 0x3C)
    } else {
        Color32::from_rgb(0x2E, 0x2E, 0x33)
    };
    let apply_fg = if apply_enabled {
        Color32::from_rgb(0xEA, 0xEA, 0xF0)
    } else {
        Color32::from_rgb(0x74, 0x74, 0x7C)
    };
    ui.painter().rect_filled(btn_r, CornerRadius::same(4), bbg);
    cleartype_text.paint_center_w(ui, btn_r.center(), "Apply", 11.0, CtWeight::Medium, apply_fg, bbg);
    if bresp.is_some_and(|r| r.clicked()) {
        feedback.pause_playback = true;
        feedback.action = Some(VideoBasicAction::ApplyCustomRemoval);
    }
    *y += 38.0;
    is_checked
}

/// Renders CapCut 10.0 `Video > Remove BG > Chroma key` (`[✓] Chroma key ▲` + `↺` + `< ◇ >`,
/// `Color picker` eyedropper + hint, `Intensity`, `Shadow`, `Feather edge [Free]`, `Clean up edge [💎]`).
#[allow(clippy::too_many_arguments)]
pub fn render_chroma_key_section(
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

    let hdr_h = if state.chroma_key_expanded { 40.0 } else { 44.0 };
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, hdr_h));
    let hdr_cy = hdr_rect.center().y.round();

    let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
    let chk_state = if state.chroma_key_enabled {
        UniformScaleCheckState::Checked
    } else {
        UniformScaleCheckState::Unchecked
    };
    if let Some(next_enabled) =
        paint_section_checkbox(ui, "ed_vchroma_chk", chk_rect, scroll_rect, chk_state)
    {
        state.chroma_key_enabled = next_enabled;
        if next_enabled {
            state.chroma_key_expanded = true;
        }
        feedback.pause_playback = true;
    }

    let lbl_x = (chk_rect.max.x + 8.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Chroma key", 11.5, CtWeight::Medium, text_primary, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Chroma key", 11.5, CtWeight::Medium, text_primary, panel_bg);
    let caret_x = (lbl_x + lbl_w + 8.0).round();
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.chroma_key_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(
        Pos2::new(lbl_x - 2.0, hdr_rect.min.y + 6.0),
        Pos2::new(caret_x + 12.0, hdr_rect.max.y - 6.0),
    )
    .intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_vchroma_fold"), Sense::click());
        if fold_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fold_resp.clicked() {
            state.chroma_key_expanded = !state.chroma_key_expanded;
        }
    }

    let kf_w = 34.0;
    let kf_hdr = Rect::from_min_size(Pos2::new(right_x - kf_w, (hdr_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(ui, "ed_vchroma_kf_hdr", kf_hdr, KeyframeNavState::default(), TransformKeyframeGroup::Opacity, state, feedback);

    let reset_r = Rect::from_min_size(Pos2::new((kf_hdr.min.x - 24.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vchroma_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.chroma_key_color_picked = false;
        state.chroma_key_intensity = 20.0;
        state.chroma_key_shadow = 0.0;
        state.chroma_key_feather = 0.0;
        state.chroma_key_cleanup = 0.0;
        feedback.pause_playback = true;
    }

    *y += hdr_h;
    if !state.chroma_key_expanded {
        return;
    }

    let picker_enabled = state.chroma_key_enabled;
    let picker_fg = if picker_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    // --- `Color picker` row ---
    let py = y.round();
    let pcy = (py + 12.0).round();
    let plw = cleartype_text.measure_width(ui, "Color picker", 11.0, CtWeight::Regular, picker_fg, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, pcy), "Color picker", 11.0, CtWeight::Regular, picker_fg, panel_bg);

    let eye_r = Rect::from_min_size(Pos2::new((left_x + plw + 8.0).round(), py), Vec2::splat(24.0));
    let ehit = eye_r.intersect(scroll_rect);
    let eresp = if picker_enabled && ehit.is_positive() {
        Some(ui.interact(ehit, egui::Id::NULL.with("ed_vchroma_pick"), Sense::click()).on_hover_text("Color picker"))
    } else {
        None
    };
    if eresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let ebg = if state.chroma_key_color_picked {
        rgb(EditorPalette::BRAND_CYAN)
    } else if eresp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x46, 0x46, 0x4C)
    } else {
        Color32::from_rgb(0x38, 0x38, 0x3C)
    };
    ui.painter().rect_filled(eye_r, CornerRadius::same(4), ebg);
    let ec = eye_r.center();
    let est = Stroke::new(1.3, if state.chroma_key_color_picked { Color32::from_rgb(0x10, 0x10, 0x12) } else { picker_fg });
    ui.painter().line_segment([Pos2::new(ec.x - 4.5, ec.y + 4.5), Pos2::new(ec.x + 2.5, ec.y - 2.5)], est);
    ui.painter().line_segment([Pos2::new(ec.x + 0.5, ec.y - 4.5), Pos2::new(ec.x + 4.5, ec.y - 0.5)], est);
    ui.painter().line_segment([Pos2::new(ec.x + 2.5, ec.y - 2.5), Pos2::new(ec.x + 5.0, ec.y - 5.0)], est);
    if eresp.is_some_and(|r| r.clicked()) {
        state.chroma_key_color_picked = !state.chroma_key_color_picked;
        feedback.pause_playback = true;
    }

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((eye_r.max.x + 12.0).round(), pcy),
        "Pick the color then adjust its intensity.",
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0x88, 0x88, 0x90),
        panel_bg,
    );
    *y += 34.0;

    let sliders_enabled = state.chroma_key_enabled && state.chroma_key_color_picked;
    let s_fg = if sliders_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };

    let mut int = state.chroma_key_intensity;
    paint_relight_slider(ui, "ed_vchroma_int", "Intensity", &mut int, 20.0, None, scroll_rect, left_x, right_x, y, panel_bg, s_fg, sliders_enabled, cleartype_text, state, feedback);
    state.chroma_key_intensity = int;

    let mut sh = state.chroma_key_shadow;
    paint_relight_slider(ui, "ed_vchroma_sh", "Shadow", &mut sh, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, s_fg, sliders_enabled, cleartype_text, state, feedback);
    state.chroma_key_shadow = sh;

    // `Feather edge` + `Free` pill
    let fe_lbl_y = (*y + 6.0).round();
    let fe_w = cleartype_text.measure_width(ui, "Feather edge", 11.0, CtWeight::Regular, s_fg, panel_bg);
    let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
    let fe_brect = Rect::from_min_size(Pos2::new((left_x + fe_w + 6.0).round(), fe_lbl_y - 7.0), Vec2::new(28.0, 14.0));
    ui.painter().rect_filled(fe_brect, CornerRadius::same(4), bfill);
    cleartype_text.paint_center_w(ui, fe_brect.center(), "Free", 9.0, CtWeight::SemiBold, Color32::WHITE, bfill);
    let mut fe = state.chroma_key_feather;
    paint_relight_slider(ui, "ed_vchroma_fe", "Feather edge", &mut fe, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, s_fg, sliders_enabled, cleartype_text, state, feedback);
    state.chroma_key_feather = fe;

    // `Clean up edge` + 💎 badge
    let cu_lbl_y = (*y + 6.0).round();
    let cu_w = cleartype_text.measure_width(ui, "Clean up edge", 11.0, CtWeight::Regular, s_fg, panel_bg);
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new((left_x + cu_w + 6.0).round(), cu_lbl_y - 7.0), Vec2::splat(14.0)),
        uv,
        Color32::WHITE,
    );
    let mut cu = state.chroma_key_cleanup;
    paint_relight_slider(ui, "ed_vchroma_cu", "Clean up edge", &mut cu, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, s_fg, sliders_enabled, cleartype_text, state, feedback);
    state.chroma_key_cleanup = cu;
}

/// Renders CapCut 10.0 `Video > Mask > Mask settings` (`Position`, `Rotation`, `Size`, `Feather`,
/// `Round corners`) & `Track mask` (`Direction`, `Track`).
#[allow(clippy::too_many_arguments)]
pub fn render_mask_settings_and_track(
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
    controls_enabled: bool,
    feedback: &mut VideoInspectorFeedback,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let fg_color = if controls_enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);

    // --- 1. `Mask settings ▲` header + Invert + Reset + `< ◇ >` ---
    let hdr_h = 34.0;
    let hdr_cy = (*y + 15.0).round();
    let lbl_w = cleartype_text.measure_width(ui, "Mask settings", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
    let caret_x = (left_x + lbl_w + 8.0).round();
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, hdr_cy), "Mask settings", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
    paint_small_caret(ui.painter(), Pos2::new(caret_x, hdr_cy), state.mask_settings_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let fold_hit = Rect::from_min_max(Pos2::new(left_x, *y + 4.0), Pos2::new(caret_x + 12.0, *y + 26.0)).intersect(scroll_rect);
    if fold_hit.is_positive() {
        let fr = ui.interact(fold_hit, egui::Id::NULL.with("ed_vmask_set_fold"), Sense::click());
        if fr.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if fr.clicked() {
            state.mask_settings_expanded = !state.mask_settings_expanded;
        }
    }

    let kf_w = 34.0;
    let kf_hdr = Rect::from_min_size(Pos2::new(right_x - kf_w, (hdr_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(ui, "ed_vmask_kf_hdr", kf_hdr, KeyframeNavState::default(), TransformKeyframeGroup::Opacity, state, feedback);

    let reset_r = Rect::from_min_size(Pos2::new((kf_hdr.min.x - 24.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let rhit = reset_r.intersect(scroll_rect);
    let rresp = if rhit.is_positive() {
        Some(ui.interact(rhit, egui::Id::NULL.with("ed_vmask_set_reset"), Sense::click()).on_hover_text("Reset"))
    } else {
        None
    };
    let rtint = if rresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    };
    ui.painter().image(editor_icons.insp_reset.id(), reset_r, uv, rtint);
    if rresp.is_some_and(|r| r.clicked()) {
        state.mask_inverted = false;
        state.mask_pos_x = 0.0;
        state.mask_pos_y = 0.0;
        state.mask_rot = 0.0;
        state.mask_size_w = 540.0;
        state.mask_size_h = 538.0;
        state.mask_feather = 0.0;
        state.mask_round_corners = 0.0;
        feedback.pause_playback = true;
    }

    // Reverse/Invert mask icon button
    let inv_r = Rect::from_min_size(Pos2::new((reset_r.min.x - 24.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
    let ihit = inv_r.intersect(scroll_rect);
    let iresp = if ihit.is_positive() {
        Some(ui.interact(ihit, egui::Id::NULL.with("ed_vmask_invert"), Sense::click()).on_hover_text("Invert mask"))
    } else {
        None
    };
    if iresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let ic = if state.mask_inverted { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0xC8, 0xC8, 0xD0) };
    ui.painter().rect_stroke(inv_r.shrink(3.0), CornerRadius::same(2), Stroke::new(1.3, ic), StrokeKind::Inside);
    ui.painter().circle_filled(inv_r.center(), 3.2, ic);
    if iresp.is_some_and(|r| r.clicked()) {
        state.mask_inverted = !state.mask_inverted;
        feedback.pause_playback = true;
    }

    *y += hdr_h;
    if state.mask_settings_expanded {
        // `Position` X/Y + `< ◇ >`
        let pos_cy = (*y + 11.0).round();
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, pos_cy), "Position", 11.0, CtWeight::Regular, fg_color, panel_bg);
        let kf_pos = Rect::from_min_size(Pos2::new(right_x - kf_w, y.round()), Vec2::new(kf_w, 22.0));
        paint_interactive_keyframe_cluster(ui, "ed_vmask_pos_kf", kf_pos, KeyframeNavState::default(), TransformKeyframeGroup::Opacity, state, feedback);
        let boxes_left = (left_x + 86.0).min(kf_pos.min.x - 150.0).max(left_x + 56.0);
        let avail = (kf_pos.min.x - 6.0 - boxes_left).max(110.0);
        let bw = ((avail - 6.0) * 0.5).floor().max(52.0);
        if controls_enabled {
            let xr = paint_numeric_spinbox_split_prefix(ui, "ed_vmask_px", Rect::from_min_size(Pos2::new(boxes_left.round(), y.round()), Vec2::new(bw, 22.0)), state.mask_pos_x, false, -4000.0..=4000.0, 1.0, 0, "", "X", cleartype_text, state);
            if let Some(nv) = xr.new_value {
                state.mask_pos_x = nv.round();
            }
            let yr = paint_numeric_spinbox_split_prefix(ui, "ed_vmask_py", Rect::from_min_size(Pos2::new((boxes_left + bw + 6.0).round(), y.round()), Vec2::new(bw, 22.0)), state.mask_pos_y, false, -4000.0..=4000.0, 1.0, 0, "", "Y", cleartype_text, state);
            if let Some(nv) = yr.new_value {
                state.mask_pos_y = nv.round();
            }
        }
        *y += 36.0;

        // `Rotation` `0.0°` + dial + `< ◇ >`
        let rot_cy = (*y + 11.0).round();
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, rot_cy), "Rotation", 11.0, CtWeight::Regular, fg_color, panel_bg);
        let kf_rot = Rect::from_min_size(Pos2::new(right_x - kf_w, y.round()), Vec2::new(kf_w, 22.0));
        paint_interactive_keyframe_cluster(ui, "ed_vmask_rot_kf", kf_rot, KeyframeNavState::default(), TransformKeyframeGroup::Opacity, state, feedback);
        let rot_w = (kf_rot.min.x - 36.0 - boxes_left).clamp(68.0, 92.0);
        let rot_box = Rect::from_min_size(Pos2::new(boxes_left.round(), y.round()), Vec2::new(rot_w, 22.0));
        if controls_enabled {
            let rr = paint_numeric_spinbox_split(ui, "ed_vmask_rot", rot_box, state.mask_rot, false, -180.0..=180.0, 0.5, 1, "°", cleartype_text, state);
            if let Some(nv) = rr.new_value {
                state.mask_rot = (nv * 10.0).round() / 10.0;
            }
        }
        let dc = Pos2::new((rot_box.max.x + 28.0).min(kf_rot.min.x - 16.0), rot_cy);
        ui.painter().circle(dc, 9.0, Color32::from_rgb(0x2B, 0x2B, 0x2F), Stroke::new(1.0, Color32::from_rgb(0x44, 0x43, 0x47)));
        let rad = state.mask_rot.to_radians();
        ui.painter().line_segment([Pos2::new(dc.x + rad.cos() * 3.0, dc.y + rad.sin() * 3.0), Pos2::new(dc.x + rad.cos() * 7.0, dc.y + rad.sin() * 7.0)], Stroke::new(1.6, text_primary));
        *y += 36.0;

        // `Size` W + link + H + `< ◇ >`
        let sz_cy = (*y + 11.0).round();
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, sz_cy), "Size", 11.0, CtWeight::Regular, fg_color, panel_bg);
        let kf_sz = Rect::from_min_size(Pos2::new(right_x - kf_w, y.round()), Vec2::new(kf_w, 22.0));
        paint_interactive_keyframe_cluster(ui, "ed_vmask_sz_kf", kf_sz, KeyframeNavState::default(), TransformKeyframeGroup::Opacity, state, feedback);
        let sz_avail = (kf_sz.min.x - 6.0 - boxes_left).max(120.0);
        let link_w = 18.0;
        let sz_bw = ((sz_avail - link_w - 4.0) * 0.5).floor().max(48.0);
        if controls_enabled {
            let wr = paint_numeric_spinbox_split_prefix(ui, "ed_vmask_sw", Rect::from_min_size(Pos2::new(boxes_left.round(), y.round()), Vec2::new(sz_bw, 22.0)), state.mask_size_w, false, 1.0..=4000.0, 1.0, 0, "", "W", cleartype_text, state);
            if let Some(nv) = wr.new_value {
                state.mask_size_w = nv.round();
            }
            let lnk_r = Rect::from_min_size(Pos2::new((boxes_left + sz_bw + 2.0).round(), y.round()), Vec2::new(link_w, 22.0));
            let lnk_resp = ui.interact(lnk_r, egui::Id::NULL.with("ed_vmask_sz_lnk"), Sense::click());
            if lnk_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let lc = if state.mask_size_linked { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0x88, 0x88, 0x90) };
            ui.painter().rect_stroke(lnk_r.shrink2(Vec2::new(4.0, 3.0)), CornerRadius::same(3), Stroke::new(1.1, lc), StrokeKind::Inside);
            if lnk_resp.clicked() {
                state.mask_size_linked = !state.mask_size_linked;
            }
            let hr = paint_numeric_spinbox_split_prefix(ui, "ed_vmask_sh", Rect::from_min_size(Pos2::new((lnk_r.max.x + 2.0).round(), y.round()), Vec2::new(sz_bw, 22.0)), state.mask_size_h, false, 1.0..=4000.0, 1.0, 0, "", "H", cleartype_text, state);
            if let Some(nv) = hr.new_value {
                state.mask_size_h = nv.round();
            }
        }
        *y += 38.0;

        // `Feather` & `Round corners`
        let mut fe = state.mask_feather;
        paint_relight_slider(ui, "ed_vmask_fe", "Feather", &mut fe, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback);
        state.mask_feather = fe;

        let mut rc = state.mask_round_corners;
        paint_relight_slider(ui, "ed_vmask_rc", "Round corners", &mut rc, 0.0, None, scroll_rect, left_x, right_x, y, panel_bg, fg_color, controls_enabled, cleartype_text, state, feedback);
        state.mask_round_corners = rc;
    }

    // --- 2. `Track mask ▲` section ---
    ui.painter().rect_filled(Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)), CornerRadius::ZERO, div_color);
    let tr_cy = (*y + 20.0).round();
    let tr_w = cleartype_text.measure_width(ui, "Track mask", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
    let tr_cx = (left_x + tr_w + 8.0).round();
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, tr_cy), "Track mask", 11.5, CtWeight::SemiBold, text_primary, panel_bg);
    paint_small_caret(ui.painter(), Pos2::new(tr_cx, tr_cy), state.mask_track_expanded, Color32::from_rgb(0xA4, 0xA4, 0xAC));
    let tr_hit = Rect::from_min_max(Pos2::new(left_x, *y + 8.0), Pos2::new(tr_cx + 12.0, *y + 32.0)).intersect(scroll_rect);
    if tr_hit.is_positive() {
        let tr_resp = ui.interact(tr_hit, egui::Id::NULL.with("ed_vmask_trk_fold"), Sense::click());
        if tr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if tr_resp.clicked() {
            state.mask_track_expanded = !state.mask_track_expanded;
        }
    }
    *y += 38.0;

    if state.mask_track_expanded {
        let combo_x = (left_x + (content_w * 0.36).round()).max(left_x + 64.0);
        let combo_w = (right_x - combo_x).max(100.0);
        let dir_r = Rect::from_min_size(Pos2::new(combo_x, y.round()), Vec2::new(combo_w, 24.0));
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, dir_r.center().y.round()), "Direction", 11.0, CtWeight::Regular, fg_color, panel_bg);
        if let Some(nd) = paint_capcut_combo(ui, "ed_vmask_trk_dir", scroll_rect, dir_r, controls_enabled, state.mask_track_dir_idx, false, &[0usize, 1, 2], |i| match i {
            0 => "Both", 1 => "Forward", _ => "Backward"
        }, fg_color, text_primary, cleartype_text) {
            state.mask_track_dir_idx = nd;
        }
        *y += 36.0;

        let tbtn_w = 76.0;
        let tbtn_r = Rect::from_min_size(Pos2::new((right_x - tbtn_w).round(), y.round()), Vec2::new(tbtn_w, 26.0));
        let thit = tbtn_r.intersect(scroll_rect);
        let tresp = if controls_enabled && thit.is_positive() {
            Some(ui.interact(thit, egui::Id::NULL.with("ed_vmask_trk_go"), Sense::click()))
        } else {
            None
        };
        if tresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let tbg = if tresp.as_ref().is_some_and(egui::Response::hovered) { Color32::from_rgb(0x46, 0x46, 0x4C) } else { Color32::from_rgb(0x38, 0x38, 0x3D) };
        ui.painter().rect_filled(tbtn_r, CornerRadius::same(4), tbg);
        cleartype_text.paint_center_w(ui, tbtn_r.center(), "Track", 11.0, CtWeight::Medium, fg_color, tbg);
        if tresp.is_some_and(|r| r.clicked()) {
            feedback.pause_playback = true;
        }
        *y += 38.0;
    }
}
