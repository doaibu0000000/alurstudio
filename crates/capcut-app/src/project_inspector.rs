//! CapCut `10.2.0.4372`-matched `Project | Details` Inspector (`FunctionAssistantIndependentView.qml`,
//! `FunctionAssistantAIRecommendWelcomeView.qml`, `FunctionAssistantFixedRecommendView.qml`,
//! `FunctionAssistantPanelGroup.qml`, `FunctionAssistantAutoAdjustPanel.qml`, and
//! `FunctionAssistantGuideWindow.qml`).
//!
//! Shown in Panel 2 whenever the Timeline contains clips and no clip is currently selected.

use capcut_core::editor::{
    EditorLayoutMetrics, EditorPalette, MediaAssetKind, ProjectInspectorTab, VideoBasicSubTab,
    VideoInspectorTab,
};
use timeline::{
    COLOR_MATCH_DIALOG_LOCAL_HINT, COLOR_MATCH_DIALOG_TITLE, COLOR_MATCH_DIALOG_VIDEO_HINT,
    EditorWorkspaceState, GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY, GLOBAL_AUTO_ADJUST_HOVERTIP,
    GLOBAL_AUTO_ADJUST_MODIFIED_APPLY, GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
    GLOBAL_AUTO_ADJUST_TITLE, GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED, GLOBAL_AUTO_ADJUST_UNDO_BODY,
    GLOBAL_AUTO_ADJUST_UNDO_CANCEL, GLOBAL_AUTO_ADJUST_UNDO_CONFIRM,
    GLOBAL_AUTO_ADJUST_UNDO_TITLE, GLOBAL_COLOR_MATCH_CHANGE_REF_TOOLTIP,
    GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY, GLOBAL_COLOR_MATCH_HOVERTIP, GLOBAL_COLOR_MATCH_TITLE,
    GLOBAL_COLOR_MATCH_UNDO_BODY, GLOBAL_COLOR_MATCH_UNDO_CANCEL, GLOBAL_COLOR_MATCH_UNDO_CONFIRM,
    GLOBAL_COLOR_MATCH_UNDO_TITLE, GLOBAL_QUALITY_CHECKED, GLOBAL_QUALITY_CHECKING,
    GLOBAL_QUALITY_DETECTING, GLOBAL_QUALITY_HOVERTIP, GLOBAL_QUALITY_TAGS, GLOBAL_QUALITY_TITLE,
    GLOBAL_QUALITY_UNDO_BODY, GLOBAL_QUALITY_UNDO_CANCEL, GLOBAL_QUALITY_UNDO_CONFIRM,
    GLOBAL_QUALITY_UNDO_TITLE, GLOBAL_VOICE_CHOOSING, GLOBAL_VOICE_DEFAULT_INTENSITY,
    GLOBAL_VOICE_DETECTED, GLOBAL_VOICE_DETECTING, GLOBAL_VOICE_HOVERTIP, GLOBAL_VOICE_TAG_ENHANCE,
    GLOBAL_VOICE_TAG_REDUCE_NOISE, GLOBAL_VOICE_TITLE, GLOBAL_VOICE_UNDO_BODY,
    GLOBAL_VOICE_UNDO_CANCEL, GLOBAL_VOICE_UNDO_CONFIRM, GLOBAL_VOICE_UNDO_TITLE,
    GLOBAL_VOLUME_FAILED_PREFIX, GLOBAL_VOLUME_FAILED_RETRY, GLOBAL_VOLUME_FAILED_SUFFIX,
    GLOBAL_VOLUME_HOVERTIP, GLOBAL_VOLUME_TITLE, GLOBAL_VOLUME_UNDO_BODY,
    GLOBAL_VOLUME_UNDO_CANCEL, GLOBAL_VOLUME_UNDO_CONFIRM, GLOBAL_VOLUME_UNDO_TITLE,
    GlobalAutoAdjustSummary, GlobalColorMatchSummary, GlobalEnhanceVoiceSummary, TimelineClip,
    snap_enhance_voice_intensity,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

const GLOBAL_AUTO_ADJUST_REMOVE_MODAL_ID: &str = "ed_proj_auto_adj_remove_confirm_open";
const GLOBAL_COLOR_MATCH_REMOVE_MODAL_ID: &str = "ed_proj_color_match_remove_confirm_open";
const GLOBAL_VOLUME_REMOVE_MODAL_ID: &str = "ed_proj_volume_remove_confirm_open";
const GLOBAL_VOICE_REMOVE_MODAL_ID: &str = "ed_proj_voice_remove_confirm_open";
const GLOBAL_QUALITY_REMOVE_MODAL_ID: &str = "ed_proj_quality_remove_confirm_open";
const GLOBAL_AUTO_ADJUST_GUIDE_HOVER_ID: &str = "ed_proj_auto_adj_guide_hover_since";
const GLOBAL_AUTO_ADJUST_GUIDE_TEX_ID: &str = "ed_proj_auto_adj_guide_textures";
const GLOBAL_COLOR_MATCH_GUIDE_TEX_ID: &str = "ed_proj_color_match_guide_textures";
const GLOBAL_VOLUME_GUIDE_TEX_ID: &str = "ed_proj_volume_guide_bg_texture";
const GLOBAL_VOICE_GUIDE_TEX_ID: &str = "ed_proj_voice_guide_bg_texture";
const GLOBAL_QUALITY_GUIDE_TEX_ID: &str = "ed_proj_quality_guide_textures";
const GLOBAL_COLOR_MATCH_REF_THUMB_ID: &str = "ed_proj_color_match_ref_thumb";
const GLOBAL_AUTO_ADJUST_DRAG_PREV_ID: &str = "ed_proj_ge_colors_drag_prev";
const GLOBAL_AUTO_ADJUST_EDIT_ID: &str = "ed_proj_ge_colors_spinbox_edit";
const GLOBAL_COLOR_MATCH_DRAG_PREV_ID: &str = "ed_proj_ge_cm_drag_prev";
const GLOBAL_COLOR_MATCH_EDIT_ID: &str = "ed_proj_ge_cm_spinbox_edit";
const GLOBAL_VOICE_DRAG_PREV_ID: &str = "ed_proj_ge_voice_drag_prev";
const GLOBAL_VOICE_EDIT_ID: &str = "ed_proj_ge_voice_spinbox_edit";
const SELECT_SOURCE_FRAME_OPEN_ID: &str = "ed_proj_src_frame_open";
const SELECT_SOURCE_FRAME_CLIP_MODE_ID: &str = "ed_proj_src_frame_clip_mode";

/// Exact CapCut `FunctionAssistantPanelGroup.qml:172` guide popup hover delay (`interval: 300`).
pub(crate) const GLOBAL_AUTO_ADJUST_GUIDE_DELAY_SECS: f64 = 0.30;

/// Live worker progress/failure bridge & mutation feedback for
/// `Project > Global edits > Make volume consistent` (`FunctionAssistantLoudnessNormalizeView.qml`).
#[derive(Debug, Clone, Copy)]
pub struct GlobalVolumeUiStatus {
    /// Aggregate EBU R128 + denoise progress across active eligible clips (`0.0..=100.0`).
    pub progress_pct: f32,
    /// `true` when at least one eligible audio clip failed loudness analysis or denoising.
    pub has_failed: bool,
    /// Output flag set when the user clicks `"Retry"` on the failed-clips banner.
    pub retry_clicked: bool,
    /// Output flag set when the user applies `Make volume consistent` (so caller refreshes live audio).
    pub audio_changed: bool,
}

impl Default for GlobalVolumeUiStatus {
    fn default() -> Self {
        Self {
            progress_pct: 100.0,
            has_failed: false,
            retry_clicked: false,
            audio_changed: false,
        }
    }
}

/// Live worker progress/failure bridge & mutation feedback for
/// `Project > Global edits > Make voice clearer` (`FunctionAssistantEnhanceVoicePanel.qml`).
#[derive(Debug, Clone)]
pub struct GlobalVoiceUiStatus {
    /// Aggregate neural/FFmpeg Enhance voice progress across active eligible clips (`0.0..=100.0`).
    pub progress_pct: f32,
    /// `true` when at least one eligible audio clip failed Enhance voice processing.
    pub has_failed: bool,
    /// Merged clip waveform peaks (`audioWave: !waveform_peaks.is_empty()`) for the `32px`
    /// `SoundWaveRenderer` bar inside `analyzeComponent` while `progress_pct < 100`.
    pub waveform_peaks: Vec<f32>,
    /// Output flag set when the user clicks `"Retry"` / `"Apply"` to clear prior failures.
    pub retry_clicked: bool,
    /// Output flag set when the user applies, adjusts intensity, or removes `Make voice clearer`.
    pub audio_changed: bool,
}

impl Default for GlobalVoiceUiStatus {
    fn default() -> Self {
        Self {
            progress_pct: 100.0,
            has_failed: false,
            waveform_peaks: Vec::new(),
            retry_clicked: false,
            audio_changed: false,
        }
    }
}

/// Thumbnail entry for `Project > Global edits > Make video clearer`'s `analyzeComponent`
/// (`FunctionAssistantEnhanceQualityPanel.qml:204-237`: `32×32`, `radius: 4`, `spacing: 2`,
/// clickable to jump the playhead to that clip).
#[derive(Clone)]
pub struct GlobalQualityClipThumb {
    pub clip_id: u64,
    pub start_secs: f64,
    pub texture: Option<egui::TextureHandle>,
}

/// Live worker progress/failure bridge & mutation feedback for
/// `Project > Global edits > Make video clearer` (`FunctionAssistantEnhanceQualityPanel.qml`).
#[derive(Clone)]
pub struct GlobalQualityUiStatus {
    /// Aggregate Enhance quality / Optical flow progress across active eligible clips (`0.0..=100.0`).
    pub progress_pct: f32,
    /// `true` when at least one eligible visual clip failed quality enhancement processing.
    pub has_failed: bool,
    /// Active eligible clip thumbnails (`imageListModel`) rendered inside `analyzeComponent`
    /// while `progress_pct < 100`.
    pub clip_thumbs: Vec<GlobalQualityClipThumb>,
    /// Output flag set when the user clicks `"Retry"` / `"Apply"` to clear prior failures.
    pub retry_clicked: bool,
    /// Output flag set when the user applies `Make video clearer` (so caller starts workers).
    pub quality_changed: bool,
    /// Output clip ID when the user clicks a `32×32` clip thumbnail inside `analyzeComponent`.
    pub jump_to_clip_id: Option<u64>,
}

impl Default for GlobalQualityUiStatus {
    fn default() -> Self {
        Self {
            progress_pct: 100.0,
            has_failed: false,
            clip_thumbs: Vec::new(),
            retry_clicked: false,
            quality_changed: false,
            jump_to_clip_id: None,
        }
    }
}

/// Returns `true` when any modal owned by `Project > Global edits` is open
/// (`"Remove color adjustments?"`, `"Remove audio adjustments?"`, `"Remove quality enhancement?"`,
/// or `Select source frame`).
pub fn is_project_inspector_modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_REMOVE_MODAL_ID))
            .unwrap_or(false)
            || d.get_temp::<bool>(egui::Id::NULL.with(GLOBAL_COLOR_MATCH_REMOVE_MODAL_ID))
                .unwrap_or(false)
            || d.get_temp::<bool>(egui::Id::NULL.with(GLOBAL_VOLUME_REMOVE_MODAL_ID))
                .unwrap_or(false)
            || d.get_temp::<bool>(egui::Id::NULL.with(GLOBAL_VOICE_REMOVE_MODAL_ID))
                .unwrap_or(false)
            || d.get_temp::<bool>(egui::Id::NULL.with(GLOBAL_QUALITY_REMOVE_MODAL_ID))
                .unwrap_or(false)
            || d.get_temp::<bool>(egui::Id::NULL.with(SELECT_SOURCE_FRAME_OPEN_ID))
                .unwrap_or(false)
    })
}

/// Opens CapCut's `Select source frame` modal initialized to the current playhead fraction.
/// When `clip_mode == true`, confirming applies to the selected clip (`Video > Adjust > Color match`);
/// when `clip_mode == false`, confirming applies globally (`Project > Global edits > Make colors consistent`).
pub(crate) fn open_select_source_frame_modal(
    ctx: &egui::Context,
    state: &EditorWorkspaceState,
    clip_mode: bool,
) {
    let total_dur = state.timeline_duration_secs();
    let init_t = if total_dur > 1e-4 {
        (state.timeline_playhead_secs / total_dur).clamp(0.0, 1.0) as f32
    } else {
        0.25
    };
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with(SELECT_SOURCE_FRAME_OPEN_ID), true);
        d.insert_temp(egui::Id::NULL.with(SELECT_SOURCE_FRAME_CLIP_MODE_ID), clip_mode);
        d.insert_temp(egui::Id::NULL.with("ed_proj_src_frame_tab"), 0usize);
        d.insert_temp(egui::Id::NULL.with("ed_proj_src_frame_t"), init_t);
        d.remove_temp::<(u64, u64, usize)>(egui::Id::NULL.with("ed_proj_src_frame_tex_key"));
    });
    ctx.request_repaint();
}

/// Closes the `FunctionAssistantGuideWindow` hover popup timer cleanly.
fn clear_auto_adjust_guide_hover(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp::<Option<(u8, f64, f64)>>(
            egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_GUIDE_HOVER_ID),
            None,
        );
    });
}

#[derive(Clone)]
struct GlobalAutoAdjustSpinBoxEdit {
    buffer: String,
    just_focused: bool,
}

#[derive(Clone)]
struct GlobalAutoAdjustGuideTextures {
    before: egui::TextureHandle,
    after: egui::TextureHandle,
}

#[derive(Clone)]
struct CachedColorMatchRefThumb {
    path: String,
    sig: u64,
    texture: Option<egui::TextureHandle>,
}

/// Resolves and caches a crisp `108x108` center-cropped, rounded-corner thumbnail texture for
/// `state.color_match_reference_path` (used by both `Make colors consistent`'s `22x22` `targetImage`
/// and `Video > Adjust > Color match`'s `54x54` thumbnail button).
pub(crate) fn resolve_color_match_ref_thumbnail(
    ctx: &egui::Context,
    ref_path: &str,
) -> Option<egui::TextureHandle> {
    let path = std::path::Path::new(ref_path);
    let sig = crate::editor::video_basic_render::file_content_signature(path);
    let key = egui::Id::NULL.with(GLOBAL_COLOR_MATCH_REF_THUMB_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<CachedColorMatchRefThumb>(key))
        && cached.path == ref_path
        && cached.sig == sig
    {
        return cached.texture;
    }

    let tex = media::decode_video_frame_at(path, 0.0, None).map(|frame| {
        let sw = frame.width.max(1) as usize;
        let sh = frame.height.max(1) as usize;
        let side = sw.min(sh).max(1);
        let sx0 = (sw - side) / 2;
        let sy0 = (sh - side) / 2;
        let dst_side = 108usize;
        let mut rgba = vec![0u8; dst_side * dst_side * 4];
        let rad = 11.0_f32;
        let half = dst_side as f32 * 0.5;
        for y in 0..dst_side {
            let sy = sy0 + (y * side / dst_side).min(side - 1);
            let py = (y as f32 + 0.5 - half).abs() - (half - rad);
            for x in 0..dst_side {
                let sx = sx0 + (x * side / dst_side).min(side - 1);
                let sp = (sy * sw + sx) * 4;
                let dp = (y * dst_side + x) * 4;
                let px = (x as f32 + 0.5 - half).abs() - (half - rad);
                let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
                let mask_a = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[dp] = frame.rgba[sp];
                rgba[dp + 1] = frame.rgba[sp + 1];
                rgba[dp + 2] = frame.rgba[sp + 2];
                rgba[dp + 3] = ((u16::from(frame.rgba[sp + 3]) * u16::from(mask_a)) / 255) as u8;
            }
        }
        ctx.load_texture(
            "ed_proj_color_match_ref_thumb_tex",
            egui::ColorImage::from_rgba_unmultiplied([dst_side, dst_side], &rgba),
            egui::TextureOptions::LINEAR,
        )
    });

    ctx.data_mut(|d| {
        d.insert_temp(
            key,
            CachedColorMatchRefThumb {
                path: ref_path.to_owned(),
                sig,
                texture: tex.clone(),
            },
        );
    });
    tex
}

/// Renders the `Project | Details` header tab strip and, when `Project` is active, CapCut's
/// `Smart suggestions` + `Global edits` body (`FunctionAssistantIndependentView.qml`).
///
/// Returns `Some(body_rect)` when `state.project_inspector_tab == ProjectInspectorTab::Details`
/// so the caller can render the standard Project Details metadata body + `Modify` footer inside it.
#[allow(clippy::too_many_arguments)]
pub fn show_project_inspector_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    scroll_y: &mut f32,
    volume_status: &mut GlobalVolumeUiStatus,
    voice_status: &mut GlobalVoiceUiStatus,
    quality_status: &mut GlobalQualityUiStatus,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    on_toast: &mut Option<String>,
) -> Option<Rect> {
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

    let is_project_tab = state.project_inspector_tab == ProjectInspectorTab::Project;

    // Panel shell: keep the `32px` tab header flat dark (`PANEL_HEADER_BG`) with a `1px` `HAIRLINE_DARK`
    // divider below it; start the soft `#00BFFF` radial ambient glow strictly inside `body_rect`
    // so it matches CapCut 9.9 (`Project | Details`) and shows subtly behind the top `Global edits` cards.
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
    if is_project_tab {
        paint_smart_suggestions_glow(ui.painter(), body_rect);
    }
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.min.x, (header_rect.max.y - 1.0).round()),
            Vec2::new(rect.width(), 1.0),
        ),
        CornerRadius::ZERO,
        rgb(EditorPalette::HAIRLINE_DARK),
    );

    // Header tabs: `Project` | `Details` (`VESettingPanelMainTabControl.qml`).
    let tab_bg = header_bg;
    let tab_cy = header_rect.center().y.round();
    let mut tx = (header_rect.min.x + 12.0).round();
    for (tab, label) in [
        (ProjectInspectorTab::Project, "Project"),
        (ProjectInspectorTab::Details, "Details"),
    ] {
        let active = state.project_inspector_tab == tab;
        let base_fg = if active {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            rgb(EditorPalette::TEXT_SECONDARY)
        };
        let tw = cleartype_text.measure_width(ui, label, 12.0, CtWeight::SemiBold, base_fg, tab_bg);
        let trect = Rect::from_min_size(
            Pos2::new(tx - 4.0, header_rect.min.y + 4.0),
            Vec2::new((tw + 8.0).round(), header_rect.height() - 8.0),
        );
        let resp = ui.interact(trect, egui::Id::NULL.with(("ed_pinsp_tab", tab as u8)), Sense::click());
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
            Pos2::new(tx, tab_cy),
            label,
            12.0,
            if active { CtWeight::SemiBold } else { CtWeight::Regular },
            fg,
            tab_bg,
        );
        if resp.clicked() {
            state.project_inspector_tab = tab;
        }
        tx += tw + 22.0;
    }

    if !is_project_tab {
        clear_auto_adjust_guide_hover(ui.ctx());
        return Some(body_rect);
    }

    // --- `Project` Tab: `FunctionAssistantIndependentView.qml` ---
    let mut auto_adj_summary = state.global_auto_adjust_summary();
    if auto_adj_summary.enabled_clip_count == 0 && state.global_edits[0] {
        state.global_edits[0] = false;
        auto_adj_summary = state.global_auto_adjust_summary();
    }
    let mut color_match_summary = state.global_color_match_summary();
    if color_match_summary.enabled_clip_count == 0 && state.global_edits[1] {
        state.global_edits[1] = false;
        color_match_summary = state.global_color_match_summary();
    }
    let mut volume_summary = state.global_volume_consistent_summary();
    if volume_summary.any_enabled_count == 0 && state.global_edits[2] {
        state.global_edits[2] = false;
        state.global_volume_loudness_auto_ids.clear();
        state.global_volume_denoise_auto_ids.clear();
        volume_summary = state.global_volume_consistent_summary();
    }
    let mut voice_summary = state.global_enhance_voice_summary();
    if voice_summary.enabled_clip_count == 0 && state.global_edits[3] {
        state.global_edits[3] = false;
        state.global_voice_auto_ids.clear();
        voice_summary = state.global_enhance_voice_summary();
    }
    let mut quality_summary = state.global_enhance_quality_summary();
    if quality_summary.any_enabled_count == 0 && state.global_edits[4] {
        state.global_edits[4] = false;
        state.global_quality_enhance_auto_ids.clear();
        state.global_quality_optical_flow_auto_ids.clear();
        quality_summary = state.global_enhance_quality_summary();
    }

    let items: [(&str, &egui::TextureHandle, bool); 6] = [
        (GLOBAL_EDIT_ROWS[0].0, &editor_icons.proj_auto_adjust, GLOBAL_EDIT_ROWS[0].1),
        (GLOBAL_EDIT_ROWS[1].0, &editor_icons.proj_color_match, GLOBAL_EDIT_ROWS[1].1),
        (GLOBAL_EDIT_ROWS[2].0, &editor_icons.proj_loudness, GLOBAL_EDIT_ROWS[2].1),
        (GLOBAL_EDIT_ROWS[3].0, &editor_icons.proj_enhance_voice, GLOBAL_EDIT_ROWS[3].1),
        (GLOBAL_EDIT_ROWS[4].0, &editor_icons.proj_enhance_quality, GLOBAL_EDIT_ROWS[4].1),
        (GLOBAL_EDIT_ROWS[5].0, &editor_icons.proj_retouch, GLOBAL_EDIT_ROWS[5].1),
    ];

    let left_x = (body_rect.min.x + 12.0).round();
    let right_x = (body_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);
    let settings_w = (content_w - 44.0 - 12.0).max(80.0);
    let measure_modified_lines = |ui: &egui::Ui, ct: &mut ClearTypeTextCache| -> usize {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let apply_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let blend = Color32::from_rgb(0x2E, 0x31, 0x33);
        let pw = ct.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend,
        );
        let aw = ct.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            11.0,
            CtWeight::Medium,
            apply_fg,
            blend,
        );
        if pw + aw <= settings_w { 1usize } else { 2usize }
    };
    let modified_banner_lines = if auto_adj_summary.show_modified() {
        measure_modified_lines(ui, cleartype_text)
    } else {
        0usize
    };
    let cm_modified_banner_lines = if color_match_summary.show_modified() {
        measure_modified_lines(ui, cleartype_text)
    } else {
        0usize
    };
    let vol_show_modified =
        volume_summary.show_modified(volume_status.progress_pct, volume_status.has_failed);
    let vol_modified_banner_lines = if vol_show_modified {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let link_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let blend = Color32::from_rgb(0x2E, 0x31, 0x33);
        let (prefix, link, suffix) = if volume_status.has_failed {
            (
                GLOBAL_VOLUME_FAILED_PREFIX,
                GLOBAL_VOLUME_FAILED_RETRY,
                GLOBAL_VOLUME_FAILED_SUFFIX,
            )
        } else {
            (
                GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
                GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
                "",
            )
        };
        let pw = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend);
        let lw = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Medium, link_fg, blend);
        let sw = if suffix.is_empty() {
            0.0
        } else {
            cleartype_text.measure_width(ui, suffix, 11.0, CtWeight::Regular, muted_fg, blend)
        };
        if pw + lw + sw <= settings_w { 1usize } else { 2usize }
    } else {
        0usize
    };
    let auto_adj_extra_h = if auto_adj_summary.show_settings() {
        if auto_adj_summary.show_modified() {
            20.0 + (modified_banner_lines as f32) * 15.0 + 22.0 + 8.0
        } else {
            // `FunctionAssistantPanelGroup.qml:325-336`: `20 + 22 = 42px` -> `82px` total card height.
            42.0
        }
    } else {
        0.0
    };
    let color_match_extra_h = if color_match_summary.show_settings() {
        if color_match_summary.show_modified() {
            20.0 + (cm_modified_banner_lines as f32) * 15.0 + 22.0 + 8.0
        } else {
            // `FunctionAssistantColorCorrectionPanel.qml`: `20 + 22 = 42px` -> `82px` total card height.
            42.0
        }
    } else {
        0.0
    };
    // `FunctionAssistantLoudnessNormalizeView.qml`: `showSettings: false`; expands only for modified/failed banner.
    let volume_extra_h = if vol_show_modified {
        20.0 + (vol_modified_banner_lines as f32) * 15.0
    } else {
        0.0
    };
    let voice_show_analyze = voice_summary.show_analyze(voice_status.progress_pct);
    let voice_show_settings = voice_summary.show_settings(voice_status.progress_pct);
    let voice_show_modified =
        voice_summary.show_modified(voice_status.progress_pct, voice_status.has_failed);
    let voice_modified_banner_lines = if voice_show_modified {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let link_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let blend = Color32::from_rgb(0x2E, 0x31, 0x33);
        let (prefix, link, suffix) = if voice_status.has_failed {
            (
                GLOBAL_VOLUME_FAILED_PREFIX,
                GLOBAL_VOLUME_FAILED_RETRY,
                GLOBAL_VOLUME_FAILED_SUFFIX,
            )
        } else {
            (
                GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
                GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
                "",
            )
        };
        let pw = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend);
        let lw = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Medium, link_fg, blend);
        let sw = if suffix.is_empty() {
            0.0
        } else {
            cleartype_text.measure_width(ui, suffix, 11.0, CtWeight::Regular, muted_fg, blend)
        };
        if pw + lw + sw <= settings_w { 1usize } else { 2usize }
    } else {
        0usize
    };
    let voice_analyze_layout = if voice_show_analyze {
        Some(measure_global_voice_analyze_layout(
            ui,
            settings_w,
            voice_status.progress_pct,
            !voice_status.waveform_peaks.is_empty(),
            cleartype_text,
        ))
    } else {
        None
    };
    let voice_extra_h = if let Some(ref layout) = voice_analyze_layout {
        layout.total_h
    } else if voice_show_settings {
        if voice_show_modified {
            20.0 + (voice_modified_banner_lines as f32) * 15.0 + 22.0 + 8.0
        } else {
            42.0
        }
    } else {
        0.0
    };
    let quality_show_analyze = quality_summary.show_analyze(quality_status.progress_pct);
    let quality_show_modified =
        quality_summary.show_modified(quality_status.progress_pct, quality_status.has_failed);
    let quality_modified_banner_lines = if quality_show_modified {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let link_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let blend = Color32::from_rgb(0x2E, 0x31, 0x33);
        let (prefix, link, suffix) = if quality_status.has_failed {
            (
                GLOBAL_VOLUME_FAILED_PREFIX,
                GLOBAL_VOLUME_FAILED_RETRY,
                GLOBAL_VOLUME_FAILED_SUFFIX,
            )
        } else {
            (
                GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
                GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
                "",
            )
        };
        let pw = cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend);
        let lw = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Medium, link_fg, blend);
        let sw = if suffix.is_empty() {
            0.0
        } else {
            cleartype_text.measure_width(ui, suffix, 11.0, CtWeight::Regular, muted_fg, blend)
        };
        if pw + lw + sw <= settings_w { 1usize } else { 2usize }
    } else {
        0usize
    };
    let quality_analyze_layout = if quality_show_analyze {
        Some(measure_global_quality_analyze_layout(
            ui,
            settings_w,
            quality_status.progress_pct,
            !quality_status.clip_thumbs.is_empty(),
            cleartype_text,
        ))
    } else {
        None
    };
    // `FunctionAssistantEnhanceQualityPanel.qml`: `showSettings: false`; expands for `analyzeComponent`
    // while `< 100%` or modified/failed banner once `>= 100%`.
    let quality_extra_h = if let Some(ref layout) = quality_analyze_layout {
        layout.total_h
    } else if quality_show_modified {
        20.0 + (quality_modified_banner_lines as f32) * 15.0
    } else {
        0.0
    };
    let total_h = 34.0
        + 24.0
        + 34.0
        + 58.0
        + 20.0
        + 26.0
        + (items.len() as f32) * 44.0
        + auto_adj_extra_h
        + color_match_extra_h
        + volume_extra_h
        + voice_extra_h
        + quality_extra_h
        + 12.0;
    let max_scroll = (total_h - body_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| body_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }

    let glow_blend_bg = Color32::from_rgb(0x21, 0x33, 0x39);
    let modal_open = is_project_inspector_modal_open(ui.ctx());
    let mut guide_hover_anchor: Option<(u8, Rect)> = None;
    let mut instant_tooltip: Option<(Pos2, &'static str)> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        let mut y = (body_rect.min.y + 34.0 - *scroll_y).round();

        // 1. `Smart suggestions` + purple Pro diamond (`FunctionAssistantAIRecommendWelcomeView.qml` L25-56).
        let ss_label = "Smart suggestions";
        let ss_fg = Color32::from_rgb(0x88, 0x90, 0x95);
        let ss_w = cleartype_text.measure_width(ui, ss_label, 13.5, CtWeight::SemiBold, ss_fg, glow_blend_bg);
        let ss_cy = (y + 8.0).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, ss_cy),
            ss_label,
            13.5,
            CtWeight::SemiBold,
            ss_fg,
            glow_blend_bg,
        );
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new((left_x + ss_w + 6.0).round(), (ss_cy - 7.0).round()), Vec2::splat(14.0)),
            uv,
            Color32::WHITE,
        );
        y += 24.0;

        // 2. Headline (`"Find out how your video can be improved"`, `LVFont.H5Headline16`).
        let headline = "Find out how your video can be improved";
        let head_fg = Color32::from_rgb(0xF2, 0xF2, 0xF5);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (y + 10.0).round()),
            headline,
            14.5,
            CtWeight::SemiBold,
            head_fg,
            glow_blend_bg,
        );
        y += 34.0;

        // 3. Rounded `âœ¦ Analyze` pill (`radius: 16, height: 32, #0FFFFFFF, 1px #FFFFFF14`).
        let btn_label = "Analyze";
        let btn_fg = Color32::from_rgb(0x28, 0xE2, 0xE8);
        let btn_tw = cleartype_text.measure_width(ui, btn_label, 12.0, CtWeight::SemiBold, btn_fg, glow_blend_bg);
        let btn_w = (12.0 + 16.0 + 5.0 + btn_tw + 14.0).round();
        let btn_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(btn_w, 32.0));
        let btn_resp = ui.interact(btn_rect, egui::Id::NULL.with("ed_proj_analyze_btn"), Sense::click());
        let btn_fill = if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28)
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 16)
        };
        ui.painter().rect(
            btn_rect,
            CornerRadius::same(16),
            btn_fill,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20)),
            StrokeKind::Inside,
        );
        ui.painter().image(
            editor_icons.proj_analyze_star.id(),
            Rect::from_min_size(
                Pos2::new((btn_rect.min.x + 12.0).round(), (btn_rect.center().y - 8.0).round()),
                Vec2::splat(16.0),
            ),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((btn_rect.min.x + 33.0).round(), btn_rect.center().y.round()),
            btn_label,
            12.0,
            CtWeight::SemiBold,
            btn_fg,
            Color32::from_rgb(0x2A, 0x3C, 0x42),
        );
        if btn_resp.clicked() {
            *on_toast = Some("Analyzing timeline for smart suggestions...".to_owned());
        }
        y += 58.0;

        // 4. `1px` `Line_Level2` separator (`FunctionAssistantFixedRecommendView.qml` L133).
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 1.0)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 22),
        );
        y += 20.0;

        // 5. `Global edits` + purple Pro diamond.
        let ge_label = "Global edits";
        let ge_fg = Color32::from_rgb(0x9E, 0x9E, 0xA4);
        let ge_w = cleartype_text.measure_width(ui, ge_label, 13.5, CtWeight::Medium, ge_fg, panel_bg);
        let ge_cy = (y + 8.0).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, ge_cy),
            ge_label,
            13.5,
            CtWeight::Medium,
            ge_fg,
            panel_bg,
        );
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new((left_x + ge_w + 6.0).round(), (ge_cy - 7.0).round()), Vec2::splat(14.0)),
            uv,
            Color32::WHITE,
        );
        y += 26.0;

        // 6. Global edits cards (`FunctionAssistantPanelGroup.qml`: `height: 40`, `radius: 8`, `spacing: 4`,
        //    translucent `rgba(255,255,255,11)` fill + crisp `1px` `rgba(255,255,255,21)` border).
        for (idx, &(label, icon_tex, has_chevron)) in items.iter().enumerate() {
            if idx == 0 {
                // CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustPanel.qml` (`Make colors better`)
                let card_h = 40.0 + auto_adj_extra_h;
                let card_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
                let header_rect_row = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
                let chk_rect = Rect::from_min_size(
                    Pos2::new(
                        (header_rect_row.max.x - 12.0 - 12.0).round(),
                        (header_rect_row.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let chk_hit = chk_rect.expand(5.0).intersect(body_rect);
                let chk_resp = if chk_hit.is_positive() {
                    ui.interact(chk_hit, egui::Id::NULL.with(("ed_proj_ge_chk", idx)), Sense::click())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_proj_ge_chk", idx)), Sense::hover())
                };

                let text_fg = if auto_adj_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                let label_w = cleartype_text.measure_width(
                    ui,
                    label,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    Color32::from_rgb(0x2E, 0x31, 0x33),
                );
                let guide_zone = Rect::from_min_max(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), header_rect_row.min.y),
                    Pos2::new(
                        (header_rect_row.min.x + 44.0 + label_w)
                            .min(chk_rect.min.x - 8.0)
                            .round(),
                        header_rect_row.max.y,
                    ),
                )
                .intersect(body_rect);
                let guide_resp = if guide_zone.is_positive() {
                    ui.interact(guide_zone, egui::Id::NULL.with("ed_proj_ge_auto_guide_zone"), Sense::hover())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_proj_ge_auto_guide_zone"), Sense::hover())
                };

                let card_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11);
                let text_blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
                ui.painter().rect(
                    card_rect,
                    CornerRadius::same(8),
                    card_fill,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                    StrokeKind::Inside,
                );
                let icon_tint = if auto_adj_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    Color32::WHITE
                };
                ui.painter().image(
                    icon_tex.id(),
                    Rect::from_min_size(
                        Pos2::new((header_rect_row.min.x + 12.0).round(), (header_rect_row.center().y - 12.0).round()),
                        Vec2::splat(24.0),
                    ),
                    uv,
                    icon_tint,
                );
                // `FunctionAssistantPanelGroup.qml:120-124`: `left: funImage.right; leftMargin: 8` -> `x = 12 + 24 + 8 = 44`.
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((header_rect_row.min.x + 44.0).round(), header_rect_row.center().y.round()),
                    label,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    text_blend_bg,
                );

                paint_global_auto_adjust_checkbox(ui.painter(), chk_rect, auto_adj_summary);

                if chk_resp.hovered() && !modal_open {
                    if !auto_adj_summary.is_disabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    instant_tooltip = Some((
                        Pos2::new(chk_rect.center().x, chk_rect.max.y),
                        auto_adj_summary.checkbox_tooltip(),
                    ));
                }
                if guide_resp.hovered() && !chk_resp.hovered() && !modal_open {
                    guide_hover_anchor = Some((0u8, header_rect_row));
                }

                if chk_resp.clicked() && !auto_adj_summary.is_disabled {
                    clear_auto_adjust_guide_hover(ui.ctx());
                    if auto_adj_summary.is_mix {
                        if state.apply_global_auto_adjust() {
                            ui.ctx().request_repaint();
                        }
                    } else if auto_adj_summary.needs_remove_confirmation() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_REMOVE_MODAL_ID),
                                true,
                            );
                        });
                        ui.ctx().request_repaint();
                    } else if state.apply_global_auto_adjust() {
                        ui.ctx().request_repaint();
                    }
                    auto_adj_summary = state.global_auto_adjust_summary();
                }

                if auto_adj_summary.show_settings() {
                    paint_global_auto_adjust_settings(
                        ui,
                        card_rect,
                        body_rect,
                        state,
                        auto_adj_summary,
                        modified_banner_lines,
                        cleartype_text,
                    );
                }

                y += card_h + 4.0;
                continue;
            }

            if idx == 1 {
                // CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionPanel.qml` (`Make colors consistent`)
                let card_h = 40.0 + color_match_extra_h;
                let card_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
                let header_rect_row = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
                let chk_rect = Rect::from_min_size(
                    Pos2::new(
                        (header_rect_row.max.x - 12.0 - 12.0).round(),
                        (header_rect_row.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let chk_hit = chk_rect.expand(5.0).intersect(body_rect);
                let chk_resp = if chk_hit.is_positive() {
                    ui.interact(chk_hit, egui::Id::NULL.with(("ed_proj_ge_chk", idx)), Sense::click())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_proj_ge_chk", idx)), Sense::hover())
                };

                let text_fg = if color_match_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                let label_w = cleartype_text.measure_width(
                    ui,
                    label,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    Color32::from_rgb(0x2E, 0x31, 0x33),
                );
                let guide_zone = Rect::from_min_max(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), header_rect_row.min.y),
                    Pos2::new(
                        (header_rect_row.min.x + 44.0 + label_w)
                            .min(chk_rect.min.x - 8.0)
                            .round(),
                        header_rect_row.max.y,
                    ),
                )
                .intersect(body_rect);
                let guide_resp = if guide_zone.is_positive() {
                    ui.interact(guide_zone, egui::Id::NULL.with("ed_proj_ge_cm_guide_zone"), Sense::hover())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_proj_ge_cm_guide_zone"), Sense::hover())
                };

                let card_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11);
                let text_blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
                ui.painter().rect(
                    card_rect,
                    CornerRadius::same(8),
                    card_fill,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                    StrokeKind::Inside,
                );
                let icon_tint = if color_match_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    Color32::WHITE
                };
                ui.painter().image(
                    icon_tex.id(),
                    Rect::from_min_size(
                        Pos2::new((header_rect_row.min.x + 12.0).round(), (header_rect_row.center().y - 12.0).round()),
                        Vec2::splat(24.0),
                    ),
                    uv,
                    icon_tint,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((header_rect_row.min.x + 44.0).round(), header_rect_row.center().y.round()),
                    label,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    text_blend_bg,
                );

                paint_global_tri_state_checkbox(
                    ui.painter(),
                    chk_rect,
                    color_match_summary.is_disabled,
                    color_match_summary.is_mix,
                    color_match_summary.is_checked,
                );

                if chk_resp.hovered() && !modal_open {
                    if !color_match_summary.is_disabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    instant_tooltip = Some((
                        Pos2::new(chk_rect.center().x, chk_rect.max.y),
                        color_match_summary.checkbox_tooltip(),
                    ));
                }
                if guide_resp.hovered() && !chk_resp.hovered() && !modal_open {
                    guide_hover_anchor = Some((1u8, header_rect_row));
                }

                if chk_resp.clicked() && !color_match_summary.is_disabled {
                    clear_auto_adjust_guide_hover(ui.ctx());
                    if color_match_summary.is_mix {
                        if state.color_match_reference_path.is_some() {
                            if state.apply_global_color_match(None) {
                                ui.ctx().request_repaint();
                            }
                        } else {
                            open_select_source_frame_modal(ui.ctx(), state, false);
                        }
                    } else if color_match_summary.needs_remove_confirmation() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                egui::Id::NULL.with(GLOBAL_COLOR_MATCH_REMOVE_MODAL_ID),
                                true,
                            );
                        });
                        ui.ctx().request_repaint();
                    } else {
                        open_select_source_frame_modal(ui.ctx(), state, false);
                    }
                    color_match_summary = state.global_color_match_summary();
                }

                if color_match_summary.show_settings() {
                    if let Some(tip) = paint_global_color_match_settings(
                        ui,
                        card_rect,
                        body_rect,
                        state,
                        color_match_summary,
                        cm_modified_banner_lines,
                        modal_open,
                        cleartype_text,
                    ) {
                        instant_tooltip = Some(tip);
                    }
                }

                y += card_h + 4.0;
                continue;
            }

            if idx == 2 {
                // CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeView.qml` (`Make volume consistent`)
                let card_h = 40.0 + volume_extra_h;
                let card_rect =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
                let header_rect_row =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
                let chk_rect = Rect::from_min_size(
                    Pos2::new(
                        (header_rect_row.max.x - 12.0 - 12.0).round(),
                        (header_rect_row.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let chk_hit = chk_rect.expand(5.0).intersect(body_rect);
                let chk_resp = if chk_hit.is_positive() {
                    ui.interact(
                        chk_hit,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::click(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::hover(),
                    )
                };

                let text_fg = if volume_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                let row_title = volume_summary.title_for_progress(volume_status.progress_pct);
                let label_w = cleartype_text.measure_width(
                    ui,
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    Color32::from_rgb(0x2E, 0x31, 0x33),
                );
                let guide_zone = Rect::from_min_max(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), header_rect_row.min.y),
                    Pos2::new(
                        (header_rect_row.min.x + 44.0 + label_w)
                            .min(chk_rect.min.x - 8.0)
                            .round(),
                        header_rect_row.max.y,
                    ),
                )
                .intersect(body_rect);
                let guide_resp = if guide_zone.is_positive() {
                    ui.interact(
                        guide_zone,
                        egui::Id::NULL.with("ed_proj_ge_vol_guide_zone"),
                        Sense::hover(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with("ed_proj_ge_vol_guide_zone"),
                        Sense::hover(),
                    )
                };

                let card_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11);
                let text_blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
                ui.painter().rect(
                    card_rect,
                    CornerRadius::same(8),
                    card_fill,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                    StrokeKind::Inside,
                );
                let icon_tint = if volume_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    Color32::WHITE
                };
                ui.painter().image(
                    icon_tex.id(),
                    Rect::from_min_size(
                        Pos2::new(
                            (header_rect_row.min.x + 12.0).round(),
                            (header_rect_row.center().y - 12.0).round(),
                        ),
                        Vec2::splat(24.0),
                    ),
                    uv,
                    icon_tint,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(
                        (header_rect_row.min.x + 44.0).round(),
                        header_rect_row.center().y.round(),
                    ),
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    text_blend_bg,
                );

                paint_global_tri_state_checkbox(
                    ui.painter(),
                    chk_rect,
                    volume_summary.is_disabled,
                    volume_summary.is_mix,
                    volume_summary.is_checked,
                );

                if chk_resp.hovered() && !modal_open {
                    if !volume_summary.is_disabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    instant_tooltip = Some((
                        Pos2::new(chk_rect.center().x, chk_rect.max.y),
                        volume_summary.checkbox_tooltip(),
                    ));
                }
                if guide_resp.hovered() && !chk_resp.hovered() && !modal_open {
                    guide_hover_anchor = Some((2u8, header_rect_row));
                }

                if chk_resp.clicked() && !volume_summary.is_disabled {
                    clear_auto_adjust_guide_hover(ui.ctx());
                    if volume_summary.is_mix {
                        volume_status.retry_clicked = true;
                        if state.apply_global_volume_consistent() {
                            volume_status.audio_changed = true;
                            ui.ctx().request_repaint();
                        }
                    } else if volume_summary.needs_remove_confirmation() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                egui::Id::NULL.with(GLOBAL_VOLUME_REMOVE_MODAL_ID),
                                true,
                            );
                        });
                        ui.ctx().request_repaint();
                    } else {
                        volume_status.retry_clicked = true;
                        if state.apply_global_volume_consistent() {
                            volume_status.audio_changed = true;
                            ui.ctx().request_repaint();
                        } else {
                            *on_toast = Some(GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED.to_owned());
                        }
                    }
                    volume_summary = state.global_volume_consistent_summary();
                }

                if volume_summary
                    .show_modified(volume_status.progress_pct, volume_status.has_failed)
                {
                    paint_global_volume_modified_banner(
                        ui,
                        card_rect,
                        body_rect,
                        state,
                        volume_status,
                        vol_modified_banner_lines,
                        cleartype_text,
                    );
                }

                y += card_h + 4.0;
                continue;
            }

            if idx == 3 {
                // CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoicePanel.qml` (`Make voice clearer`)
                let card_h = 40.0 + voice_extra_h;
                let card_rect =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
                let header_rect_row =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
                let chk_rect = Rect::from_min_size(
                    Pos2::new(
                        (header_rect_row.max.x - 12.0 - 12.0).round(),
                        (header_rect_row.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let chk_hit = chk_rect.expand(5.0).intersect(body_rect);
                let chk_resp = if chk_hit.is_positive() {
                    ui.interact(
                        chk_hit,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::click(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::hover(),
                    )
                };

                let text_fg = if voice_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                let row_title = voice_summary.title_for_progress(voice_status.progress_pct);
                let label_w = cleartype_text.measure_width(
                    ui,
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    Color32::from_rgb(0x2E, 0x31, 0x33),
                );
                let guide_zone = Rect::from_min_max(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), header_rect_row.min.y),
                    Pos2::new(
                        (header_rect_row.min.x + 44.0 + label_w)
                            .min(chk_rect.min.x - 8.0)
                            .round(),
                        header_rect_row.max.y,
                    ),
                )
                .intersect(body_rect);
                let guide_resp = if guide_zone.is_positive() {
                    ui.interact(
                        guide_zone,
                        egui::Id::NULL.with("ed_proj_ge_voice_guide_zone"),
                        Sense::hover(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with("ed_proj_ge_voice_guide_zone"),
                        Sense::hover(),
                    )
                };

                let card_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11);
                let text_blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
                ui.painter().rect(
                    card_rect,
                    CornerRadius::same(8),
                    card_fill,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                    StrokeKind::Inside,
                );
                let icon_tint = if voice_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    Color32::WHITE
                };
                ui.painter().image(
                    icon_tex.id(),
                    Rect::from_min_size(
                        Pos2::new(
                            (header_rect_row.min.x + 12.0).round(),
                            (header_rect_row.center().y - 12.0).round(),
                        ),
                        Vec2::splat(24.0),
                    ),
                    uv,
                    icon_tint,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(
                        (header_rect_row.min.x + 44.0).round(),
                        header_rect_row.center().y.round(),
                    ),
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    text_blend_bg,
                );

                paint_global_tri_state_checkbox(
                    ui.painter(),
                    chk_rect,
                    voice_summary.is_disabled,
                    voice_summary.is_mix,
                    voice_summary.is_checked,
                );

                if chk_resp.hovered() && !modal_open {
                    if !voice_summary.is_disabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    instant_tooltip = Some((
                        Pos2::new(chk_rect.center().x, chk_rect.max.y),
                        voice_summary.checkbox_tooltip(),
                    ));
                }
                if guide_resp.hovered() && !chk_resp.hovered() && !modal_open {
                    guide_hover_anchor = Some((3u8, header_rect_row));
                }

                if chk_resp.clicked() && !voice_summary.is_disabled {
                    clear_auto_adjust_guide_hover(ui.ctx());
                    if voice_summary.is_mix {
                        voice_status.retry_clicked = true;
                        if state.apply_global_enhance_voice() {
                            voice_status.audio_changed = true;
                            ui.ctx().request_repaint();
                        }
                    } else if voice_summary.needs_remove_confirmation() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                egui::Id::NULL.with(GLOBAL_VOICE_REMOVE_MODAL_ID),
                                true,
                            );
                        });
                        ui.ctx().request_repaint();
                    } else {
                        voice_status.retry_clicked = true;
                        if state.apply_global_enhance_voice() {
                            voice_status.audio_changed = true;
                            ui.ctx().request_repaint();
                        } else {
                            *on_toast = Some(GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED.to_owned());
                        }
                    }
                    voice_summary = state.global_enhance_voice_summary();
                }

                if let Some(ref layout) = voice_analyze_layout {
                    paint_global_voice_analyze(
                        ui,
                        card_rect,
                        voice_status,
                        layout,
                        cleartype_text,
                    );
                } else if voice_summary.show_settings(voice_status.progress_pct) {
                    paint_global_voice_settings(
                        ui,
                        card_rect,
                        body_rect,
                        state,
                        voice_summary,
                        voice_status,
                        voice_modified_banner_lines,
                        cleartype_text,
                    );
                }

                y += card_h + 4.0;
                continue;
            }

            if idx == 4 {
                // CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityPanel.qml` (`Make video clearer`)
                let card_h = 40.0 + quality_extra_h;
                let card_rect =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
                let header_rect_row =
                    Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
                let chk_rect = Rect::from_min_size(
                    Pos2::new(
                        (header_rect_row.max.x - 12.0 - 12.0).round(),
                        (header_rect_row.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let chk_hit = chk_rect.expand(5.0).intersect(body_rect);
                let chk_resp = if chk_hit.is_positive() {
                    ui.interact(
                        chk_hit,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::click(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with(("ed_proj_ge_chk", idx)),
                        Sense::hover(),
                    )
                };

                let text_fg = if quality_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                let row_title = quality_summary.title_for_progress(quality_status.progress_pct);
                let label_w = cleartype_text.measure_width(
                    ui,
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    Color32::from_rgb(0x2E, 0x31, 0x33),
                );
                let guide_zone = Rect::from_min_max(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), header_rect_row.min.y),
                    Pos2::new(
                        (header_rect_row.min.x + 44.0 + label_w)
                            .min(chk_rect.min.x - 8.0)
                            .round(),
                        header_rect_row.max.y,
                    ),
                )
                .intersect(body_rect);
                let guide_resp = if guide_zone.is_positive() {
                    ui.interact(
                        guide_zone,
                        egui::Id::NULL.with("ed_proj_ge_quality_guide_zone"),
                        Sense::hover(),
                    )
                } else {
                    ui.interact(
                        Rect::NOTHING,
                        egui::Id::NULL.with("ed_proj_ge_quality_guide_zone"),
                        Sense::hover(),
                    )
                };

                let card_fill = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11);
                let text_blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
                ui.painter().rect(
                    card_rect,
                    CornerRadius::same(8),
                    card_fill,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                    StrokeKind::Inside,
                );
                let icon_tint = if quality_summary.is_disabled {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                } else {
                    Color32::WHITE
                };
                ui.painter().image(
                    icon_tex.id(),
                    Rect::from_min_size(
                        Pos2::new(
                            (header_rect_row.min.x + 12.0).round(),
                            (header_rect_row.center().y - 12.0).round(),
                        ),
                        Vec2::splat(24.0),
                    ),
                    uv,
                    icon_tint,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(
                        (header_rect_row.min.x + 44.0).round(),
                        header_rect_row.center().y.round(),
                    ),
                    &row_title,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    text_blend_bg,
                );

                paint_global_tri_state_checkbox(
                    ui.painter(),
                    chk_rect,
                    quality_summary.is_disabled,
                    quality_summary.is_mix,
                    quality_summary.is_checked,
                );

                if chk_resp.hovered() && !modal_open {
                    if !quality_summary.is_disabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    instant_tooltip = Some((
                        Pos2::new(chk_rect.center().x, chk_rect.max.y),
                        quality_summary.checkbox_tooltip(),
                    ));
                }
                if guide_resp.hovered() && !chk_resp.hovered() && !modal_open {
                    guide_hover_anchor = Some((4u8, header_rect_row));
                }

                if chk_resp.clicked() && !quality_summary.is_disabled {
                    clear_auto_adjust_guide_hover(ui.ctx());
                    if quality_summary.is_mix {
                        quality_status.retry_clicked = true;
                        if state.apply_global_enhance_quality() {
                            quality_status.quality_changed = true;
                            ui.ctx().request_repaint();
                        }
                    } else if quality_summary.needs_remove_confirmation() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                egui::Id::NULL.with(GLOBAL_QUALITY_REMOVE_MODAL_ID),
                                true,
                            );
                        });
                        ui.ctx().request_repaint();
                    } else {
                        quality_status.retry_clicked = true;
                        if state.apply_global_enhance_quality() {
                            quality_status.quality_changed = true;
                            ui.ctx().request_repaint();
                        } else {
                            *on_toast = Some(GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED.to_owned());
                        }
                    }
                    quality_summary = state.global_enhance_quality_summary();
                }

                if let Some(ref layout) = quality_analyze_layout {
                    paint_global_quality_analyze(
                        ui,
                        card_rect,
                        body_rect,
                        quality_status,
                        layout,
                        cleartype_text,
                    );
                } else if quality_summary
                    .show_modified(quality_status.progress_pct, quality_status.has_failed)
                {
                    paint_global_quality_modified_banner(
                        ui,
                        card_rect,
                        body_rect,
                        state,
                        quality_status,
                        quality_modified_banner_lines,
                        cleartype_text,
                    );
                }

                y += card_h + 4.0;
                continue;
            }

            let card_h = 40.0;
            let card_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, card_h));
            let header_rect_row = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 40.0));
            let hit = header_rect_row.intersect(body_rect);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_proj_ge", idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_proj_ge", idx)), Sense::hover())
            };
            let card_fill = if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 22)
            } else {
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 11)
            };
            let text_blend_bg = if resp.hovered() {
                Color32::from_rgb(0x36, 0x3A, 0x3C)
            } else {
                Color32::from_rgb(0x2E, 0x31, 0x33)
            };
            ui.painter().rect(
                card_rect,
                CornerRadius::same(8),
                card_fill,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21)),
                StrokeKind::Inside,
            );
            ui.painter().image(
                icon_tex.id(),
                Rect::from_min_size(
                    Pos2::new((header_rect_row.min.x + 12.0).round(), (header_rect_row.center().y - 12.0).round()),
                    Vec2::splat(24.0),
                ),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((header_rect_row.min.x + 44.0).round(), header_rect_row.center().y.round()),
                label,
                12.0,
                CtWeight::Medium,
                rgb(EditorPalette::TEXT_PRIMARY),
                text_blend_bg,
            );

            if has_chevron {
                // Submenu row (`Retouch face`): right-pointing chevron `>` instead of checkbox.
                let cx = (header_rect_row.max.x - 18.0).round();
                let cy = header_rect_row.center().y.round();
                let chev_stroke = Stroke::new(1.3, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 150));
                ui.painter().line_segment([Pos2::new(cx - 2.0, cy - 3.5), Pos2::new(cx + 1.5, cy)], chev_stroke);
                ui.painter().line_segment([Pos2::new(cx + 1.5, cy), Pos2::new(cx - 2.0, cy + 3.5)], chev_stroke);
                if resp.clicked() {
                    let playhead = state.timeline_playhead_secs;
                    let is_visual = |c: &&timeline::TimelineClip| {
                        state.effective_clip_kind(c) != Some(MediaAssetKind::Audio)
                    };
                    let target_clip_id = state
                        .timeline_clips
                        .iter()
                        .filter(is_visual)
                        .filter(|c| c.start_secs <= playhead && playhead <= c.end_secs())
                        .min_by_key(|c| c.track_index)
                        .or_else(|| state.timeline_clips.iter().find(is_visual))
                        .map(|c| c.id);
                    if let Some(clip_id) = target_clip_id {
                        state.select_single_timeline_clip(clip_id);
                        state.video_inspector_tab = VideoInspectorTab::Video;
                        state.video_sub_tab = VideoBasicSubTab::Retouch;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(egui::Id::NULL.with("ed_vret_top_pill"), 0usize);
                            d.insert_temp(egui::Id::NULL.with(("ed_vret_auto", "chk")), true);
                            d.insert_temp(egui::Id::NULL.with("ed_vret_focus_auto"), true);
                        });
                    } else {
                        *on_toast = Some("Add a video or image clip first".to_owned());
                    }
                }
            } else {
                // Right `12Ã—12` rounded (`r=3`) checkbox (`CheckButtonOff` `#FFFFFF33` / `CheckButtonOn` `#00C1CD`).
                let chk_rect = Rect::from_min_size(
                    Pos2::new((header_rect_row.max.x - 12.0 - 12.0).round(), (header_rect_row.center().y - 6.0).round()),
                    Vec2::splat(12.0),
                );
                let checked = state.global_edits[idx];
                if checked {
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
                if resp.clicked() {
                    state.global_edits[idx] = !checked;
                    *on_toast = Some(if state.global_edits[idx] {
                        format!("{label} applied")
                    } else {
                        format!("{label} removed")
                    });
                }
            }

            y += card_h + 4.0;
        }
    });

    if let Some((anchor, tip_text)) = instant_tooltip {
        crate::editor::paint_instant_lv_tooltip(
            ui,
            anchor,
            ui.ctx().content_rect(),
            tip_text,
            cleartype_text,
        );
    }

    // CapCut `FunctionAssistantGuideWindow.qml` (`300ms` delayed hover preview card).
    if let Some((guide_kind, anchor_row)) = guide_hover_anchor {
        let now = ui.input(|i| i.time);
        let since = ui.ctx().data_mut(|d| {
            let id = egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_GUIDE_HOVER_ID);
            let next_triple = match d.get_temp::<Option<(u8, f64, f64)>>(id).flatten() {
                Some((k, first, last)) if k == guide_kind && (now - last) <= 0.45 && now >= first => {
                    (k, first, now)
                }
                _ => (guide_kind, now, now),
            };
            d.insert_temp(id, Some(next_triple));
            next_triple.1
        });
        let elapsed = (now - since).max(0.0);
        if elapsed >= GLOBAL_AUTO_ADJUST_GUIDE_DELAY_SECS {
            paint_global_edit_guide_window(
                ui,
                guide_kind,
                rect,
                anchor_row,
                elapsed - GLOBAL_AUTO_ADJUST_GUIDE_DELAY_SECS,
                cleartype_text,
            );
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
    } else {
        clear_auto_adjust_guide_hover(ui.ctx());
    }

    None
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantPanelGroup.qml:142-151` 4-state `12Ã—12` checkbox
/// (`disabled`, `CheckButtonMix.svg`, `CheckButtonOn.svg`, `new_color_table_CheckButtonOff.svg`).
fn paint_global_auto_adjust_checkbox(
    painter: &egui::Painter,
    chk_rect: Rect,
    summary: GlobalAutoAdjustSummary,
) {
    paint_global_tri_state_checkbox(
        painter,
        chk_rect,
        summary.is_disabled,
        summary.is_mix,
        summary.is_checked,
    );
}

fn paint_global_tri_state_checkbox(
    painter: &egui::Painter,
    chk_rect: Rect,
    is_disabled: bool,
    is_mix: bool,
    is_checked: bool,
) {
    if is_disabled {
        painter.rect_filled(
            chk_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28),
        );
        return;
    }
    if is_mix {
        painter.rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = chk_rect.center();
        painter.line_segment(
            [Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)],
            Stroke::new(1.5, Color32::WHITE),
        );
    } else if is_checked {
        painter.rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = chk_rect.center();
        painter.line_segment(
            [Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)],
            Stroke::new(1.4, Color32::WHITE),
        );
        painter.line_segment(
            [Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)],
            Stroke::new(1.4, Color32::WHITE),
        );
    } else {
        painter.rect_filled(
            chk_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 58),
        );
    }
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantPanelGroup.qml:315-383` expanded `settingsItem`
/// (`leftMargin: 44, rightMargin: 12`), optional `"Project has been modified. Apply"` banner,
/// and `ParamSettingSliderViewEx` (`0..=100`, default `50`, mixed `"-"`, double-click reset).
#[allow(clippy::too_many_arguments)]
fn paint_global_auto_adjust_settings(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    summary: GlobalAutoAdjustSummary,
    modified_banner_lines: usize,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);

    // `1px` `LVColor.Line_Level2` top divider anchored at `leftMargin: 44, rightMargin: 12`.
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(settings_left, (card_rect.min.y + 40.0).round()),
            Vec2::new(settings_w, 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let mut slider_top = (card_rect.min.y + 49.0).round();
    if summary.show_modified() {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let apply_base_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let prefix_w = cleartype_text.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
        let apply_w = cleartype_text.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            11.0,
            CtWeight::Medium,
            apply_base_fg,
            blend_bg,
        );
        let line1_cy = (slider_top + 7.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(settings_left, line1_cy),
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
        let (apply_x, apply_cy) = if modified_banner_lines <= 1 {
            ((settings_left + prefix_w).round(), line1_cy)
        } else {
            (settings_left, (line1_cy + 15.0).round())
        };
        let apply_rect = Rect::from_min_size(
            Pos2::new(apply_x - 2.0, apply_cy - 8.0),
            Vec2::new((apply_w + 4.0).round(), 16.0),
        );
        let apply_hit = apply_rect.intersect(body_rect);
        let apply_resp = if apply_hit.is_positive() {
            ui.interact(apply_hit, egui::Id::NULL.with("ed_proj_ge_colors_apply_link"), Sense::click())
        } else {
            ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_proj_ge_colors_apply_link"), Sense::hover())
        };
        let apply_fg = if apply_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::WHITE
        } else {
            apply_base_fg
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(apply_x, apply_cy),
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            11.0,
            CtWeight::Medium,
            apply_fg,
            blend_bg,
        );
        if apply_resp.clicked() && state.apply_global_auto_adjust() {
            ui.ctx().request_repaint();
        }
        slider_top += (modified_banner_lines as f32) * 15.0 + 12.0;
    }

    // `ParamSettingSliderViewEx` (`height: 22`, `0..=100`, default `50`).
    let sy = (slider_top + 11.0).round();
    let box_h = 22.0;
    let btn_w = 14.0;
    let gap = 3.0;
    let val_w = 40.0;
    let total_spin_w = val_w + gap + btn_w;
    let spin_left = (settings_right - total_spin_w).round();
    let val_r = Rect::from_min_size(
        Pos2::new(spin_left, (sy - box_h * 0.5).round()),
        Vec2::new(val_w, box_h),
    );
    let btn_r = Rect::from_min_size(
        Pos2::new((val_r.max.x + gap).round(), (sy - box_h * 0.5).round()),
        Vec2::new(btn_w, box_h),
    );
    let track_min = settings_left;
    let track_max = (spin_left - 10.0).max(track_min + 28.0);
    let knob_min_x = track_min + 4.0;
    let knob_max_x = (track_max - 4.0).max(knob_min_x + 1.0);

    let mut display_intensity = summary.intensity.min(100);
    let mut display_is_mix = summary.intensity_is_mix;
    let drag_prev_id = egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_DRAG_PREV_ID);

    let sl_hit = Rect::from_min_max(
        Pos2::new(track_min - 2.0, sy - 9.0),
        Pos2::new(track_max + 2.0, sy + 9.0),
    )
    .intersect(body_rect);
    if sl_hit.is_positive() {
        let s_resp = ui.interact(
            sl_hit,
            egui::Id::NULL.with(("ed_proj_ge_colors", "sl")),
            Sense::click_and_drag(),
        );
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.double_clicked() {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
            });
            if state.reset_global_auto_adjust_intensity() {
                ui.ctx().request_repaint();
            }
            display_intensity = GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY;
            display_is_mix = false;
        } else {
            if s_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if let Some(p) = s_resp
                .interact_pointer_pos()
                .filter(|_| s_resp.clicked() || s_resp.dragged())
            {
                let t = ((p.x - knob_min_x) / (knob_max_x - knob_min_x).max(1.0)).clamp(0.0, 1.0);
                let next_val = (t * 100.0).round().clamp(0.0, 100.0) as u8;
                let record_undo = s_resp.clicked() && !s_resp.dragged();
                if state.set_global_auto_adjust_intensity(next_val, record_undo) {
                    ui.ctx().request_repaint();
                }
                display_intensity = next_val;
                display_is_mix = false;
            }
            if s_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }

    let knob_val = if display_is_mix {
        GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY
    } else {
        display_intensity
    };
    let frac = (f32::from(knob_val) / 100.0).clamp(0.0, 1.0);
    let kx = (knob_min_x + frac * (knob_max_x - knob_min_x)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(track_max, sy + 1.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x40, 0x40, 0x40),
    );
    ui.painter().line_segment(
        [Pos2::new(track_min, sy - 3.0), Pos2::new(track_min, sy + 3.0)],
        Stroke::new(1.2, Color32::from_rgb(0xE8, 0xE8, 0xEC)),
    );
    if !display_is_mix && kx > track_min + 4.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(kx, sy + 1.0)),
            CornerRadius::same(1),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
        );
    }
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(8.0, 12.0)),
        CornerRadius::same(3),
        Color32::WHITE,
    );

    // Editable `#1A1A1C` value box (`"-"` when mixed) + `#3B3B3E` stepper pill.
    let val_bg = Color32::from_rgb(0x1A, 0x1A, 0x1C);
    let btn_bg = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    let val_fg = Color32::from_rgb(0xF0, 0xF0, 0xF4);
    let edit_key = egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_EDIT_ID);
    let mut active_edit = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key).flatten());

    if let Some(mut edit) = active_edit.take() {
        let edit_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect(
            val_r,
            CornerRadius::same(4),
            edit_bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(val_r.min.x + 3.0, val_r.min.y + 2.0),
            Pos2::new((val_r.max.x - 3.0).max(val_r.min.x + 12.0), val_r.max.y - 2.0),
        );
        let te_id = egui::Id::NULL.with(("ed_proj_ge_colors", "val_te"));
        if edit.just_focused {
            ui.memory_mut(|m| m.request_focus(te_id));
            let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            let ccr = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(edit.buffer.chars().count()),
            );
            state_te.cursor.set_char_range(Some(ccr));
            state_te.store(ui.ctx(), te_id);
            edit.just_focused = false;
        }
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut edit.buffer)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg),
        );
        let (enter, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if esc {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else if enter || te_resp.lost_focus() {
            if let Ok(parsed) = edit.buffer.trim().parse::<i32>() {
                let clamped = parsed.clamp(0, 100) as u8;
                if state.set_global_auto_adjust_intensity(clamped, true) {
                    ui.ctx().request_repaint();
                }
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, Some(edit));
            });
        }
    } else {
        ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
        let val_hit = val_r.intersect(body_rect);
        if val_hit.is_positive() {
            let v_resp = ui.interact(
                val_hit,
                egui::Id::NULL.with(("ed_proj_ge_colors", "valbox")),
                Sense::click(),
            );
            if v_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
            }
            if v_resp.clicked() {
                let init_buf = if display_is_mix {
                    String::new()
                } else {
                    display_intensity.to_string()
                };
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_key,
                        Some(GlobalAutoAdjustSpinBoxEdit {
                            buffer: init_buf,
                            just_focused: true,
                        }),
                    );
                });
            }
        }
        let txt = if display_is_mix {
            "-".to_owned()
        } else {
            display_intensity.to_string()
        };
        cleartype_text.paint_center_w(
            ui,
            val_r.center().round(),
            &txt,
            10.5,
            CtWeight::Regular,
            val_fg,
            val_bg,
        );
    }

    ui.painter().rect_filled(btn_r, CornerRadius::same(4), btn_bg);
    let btn_hit = btn_r.intersect(body_rect);
    if btn_hit.is_positive() {
        let b_resp = ui.interact(
            btn_hit,
            egui::Id::NULL.with(("ed_proj_ge_colors", "spin")),
            Sense::click_and_drag(),
        );
        if b_resp.hovered() || b_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if b_resp.clicked() {
            let cy = btn_r.center().y;
            let py = b_resp.interact_pointer_pos().map_or(cy, |p| p.y);
            let step = if ui.input(|i| i.modifiers.shift) { 10 } else { 1 };
            let base = if display_is_mix {
                GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY
            } else {
                display_intensity
            };
            let next = if py < cy {
                base.saturating_add(step).min(100)
            } else {
                base.saturating_sub(step)
            };
            if state.set_global_auto_adjust_intensity(next, true) {
                ui.ctx().request_repaint();
            }
        } else {
            if b_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if b_resp.dragged() {
                let dy = b_resp.drag_delta().y;
                if dy.abs() > 0.5 {
                    let base = if display_is_mix {
                        f32::from(GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY)
                    } else {
                        f32::from(display_intensity)
                    };
                    let next = (base - dy * 0.5).round().clamp(0.0, 100.0) as u8;
                    if state.set_global_auto_adjust_intensity(next, false) {
                        ui.ctx().request_repaint();
                    }
                }
            }
            if b_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }
    let ax = btn_r.center().x;
    let ay = btn_r.center().y;
    let st = Stroke::new(1.35, Color32::from_rgb(0xE8, 0xE8, 0xEC));
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay - 2.2), Pos2::new(ax, ay - 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay - 4.4), Pos2::new(ax + 2.3, ay - 2.2)], st);
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay + 2.2), Pos2::new(ax, ay + 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay + 4.4), Pos2::new(ax + 2.3, ay + 2.2)], st);
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionPanel.qml` expanded `settingsItem`
/// (`leftMargin: 44, rightMargin: 12`), optional `"Project has been modified. Apply"` banner,
/// `22Ã—22` `targetImage` reference thumbnail (`"Change reference frame"` tooltip, click reopens
/// `Select source frame`), and `ParamSettingSliderViewEx` (`0..=100`, default `50`, mixed `"-"`).
#[allow(clippy::too_many_arguments)]
fn paint_global_color_match_settings(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    summary: GlobalColorMatchSummary,
    modified_banner_lines: usize,
    modal_open: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<(Pos2, &'static str)> {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut tooltip_out: Option<(Pos2, &'static str)> = None;

    // `1px` `LVColor.Line_Level2` top divider anchored at `leftMargin: 44, rightMargin: 12`.
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(settings_left, (card_rect.min.y + 40.0).round()),
            Vec2::new(settings_w, 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let mut row_top = (card_rect.min.y + 49.0).round();
    if summary.show_modified() {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let apply_base_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let prefix_w = cleartype_text.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
        let apply_w = cleartype_text.measure_width(
            ui,
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            11.0,
            CtWeight::Medium,
            apply_base_fg,
            blend_bg,
        );
        let line1_cy = (row_top + 7.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(settings_left, line1_cy),
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
        let (apply_x, apply_cy) = if modified_banner_lines <= 1 {
            ((settings_left + prefix_w).round(), line1_cy)
        } else {
            (settings_left, (line1_cy + 15.0).round())
        };
        let apply_rect = Rect::from_min_size(
            Pos2::new(apply_x - 2.0, apply_cy - 8.0),
            Vec2::new((apply_w + 4.0).round(), 16.0),
        );
        let apply_hit = apply_rect.intersect(body_rect);
        let apply_resp = if apply_hit.is_positive() {
            ui.interact(apply_hit, egui::Id::NULL.with("ed_proj_ge_cm_apply_link"), Sense::click())
        } else {
            ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_proj_ge_cm_apply_link"), Sense::hover())
        };
        let apply_fg = if apply_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::WHITE
        } else {
            apply_base_fg
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(apply_x, apply_cy),
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            11.0,
            CtWeight::Medium,
            apply_fg,
            blend_bg,
        );
        if apply_resp.clicked() {
            if state.color_match_reference_path.is_some() {
                if state.apply_global_color_match(None) {
                    ui.ctx().request_repaint();
                }
            } else {
                open_select_source_frame_modal(ui.ctx(), state, false);
            }
        }
        row_top += (modified_banner_lines as f32) * 15.0 + 12.0;
    }

    // Left `22Ã—22` rounded (`r=2`) reference thumbnail (`targetImage`) at `left: 44`.
    let thumb_rect = Rect::from_min_size(Pos2::new(settings_left, row_top), Vec2::splat(22.0));
    let thumb_hit = thumb_rect.intersect(body_rect);
    let thumb_resp = if thumb_hit.is_positive() {
        ui.interact(thumb_hit, egui::Id::NULL.with("ed_proj_ge_cm_ref_thumb"), Sense::click())
    } else {
        ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_proj_ge_cm_ref_thumb"), Sense::hover())
    };
    ui.painter().rect_filled(thumb_rect, CornerRadius::same(2), Color32::from_rgb(0x18, 0x18, 0x1B));
    let ref_thumb = state
        .color_match_reference_path
        .as_deref()
        .and_then(|p| resolve_color_match_ref_thumbnail(ui.ctx(), p));
    if let Some(ref tex) = ref_thumb {
        ui.painter().image(tex.id(), thumb_rect, uv, Color32::WHITE);
    } else {
        // Subtle fallback gradient swatch if reference image was moved off disk.
        let c = thumb_rect.center();
        ui.painter().circle_filled(Pos2::new(c.x - 3.0, c.y), 4.0, Color32::from_rgb(0xE0, 0xA8, 0x58));
        ui.painter().circle_filled(Pos2::new(c.x + 3.0, c.y), 4.0, Color32::from_rgb(0x48, 0xB8, 0xC8));
    }
    let thumb_border = if thumb_resp.hovered() && !modal_open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        tooltip_out = Some((
            Pos2::new(thumb_rect.center().x, thumb_rect.max.y),
            GLOBAL_COLOR_MATCH_CHANGE_REF_TOOLTIP,
        ));
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36)
    };
    ui.painter().rect_stroke(
        thumb_rect,
        CornerRadius::same(2),
        Stroke::new(1.0, thumb_border),
        StrokeKind::Inside,
    );
    if thumb_resp.clicked() {
        open_select_source_frame_modal(ui.ctx(), state, false);
    }

    // Right `ParamSettingSliderViewEx` (`height: 22`, `0..=100`, default `50`) at `thumb.right + 8` (`left: 74`).
    let sy = (row_top + 11.0).round();
    let box_h = 22.0;
    let btn_w = 14.0;
    let gap = 3.0;
    let val_w = 40.0;
    let total_spin_w = val_w + gap + btn_w;
    let spin_left = (settings_right - total_spin_w).round();
    let val_r = Rect::from_min_size(
        Pos2::new(spin_left, (sy - box_h * 0.5).round()),
        Vec2::new(val_w, box_h),
    );
    let btn_r = Rect::from_min_size(
        Pos2::new((val_r.max.x + gap).round(), (sy - box_h * 0.5).round()),
        Vec2::new(btn_w, box_h),
    );
    let track_min = (thumb_rect.max.x + 8.0).round();
    let track_max = (spin_left - 10.0).max(track_min + 24.0);
    let knob_min_x = track_min + 4.0;
    let knob_max_x = (track_max - 4.0).max(knob_min_x + 1.0);

    let mut display_intensity = summary.intensity.min(100);
    let mut display_is_mix = summary.intensity_is_mix;
    let drag_prev_id = egui::Id::NULL.with(GLOBAL_COLOR_MATCH_DRAG_PREV_ID);

    let sl_hit = Rect::from_min_max(
        Pos2::new(track_min - 2.0, sy - 9.0),
        Pos2::new(track_max + 2.0, sy + 9.0),
    )
    .intersect(body_rect);
    if sl_hit.is_positive() {
        let s_resp = ui.interact(
            sl_hit,
            egui::Id::NULL.with(("ed_proj_ge_cm", "sl")),
            Sense::click_and_drag(),
        );
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.double_clicked() {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
            });
            if state.reset_global_color_match_intensity() {
                ui.ctx().request_repaint();
            }
            display_intensity = GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY;
            display_is_mix = false;
        } else {
            if s_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if let Some(p) = s_resp
                .interact_pointer_pos()
                .filter(|_| s_resp.clicked() || s_resp.dragged())
            {
                let t = ((p.x - knob_min_x) / (knob_max_x - knob_min_x).max(1.0)).clamp(0.0, 1.0);
                let next_val = (t * 100.0).round().clamp(0.0, 100.0) as u8;
                let record_undo = s_resp.clicked() && !s_resp.dragged();
                if state.set_global_color_match_intensity(next_val, record_undo) {
                    ui.ctx().request_repaint();
                }
                display_intensity = next_val;
                display_is_mix = false;
            }
            if s_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }

    let knob_val = if display_is_mix {
        GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY
    } else {
        display_intensity
    };
    let frac = (f32::from(knob_val) / 100.0).clamp(0.0, 1.0);
    let kx = (knob_min_x + frac * (knob_max_x - knob_min_x)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(track_max, sy + 1.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x40, 0x40, 0x40),
    );
    ui.painter().line_segment(
        [Pos2::new(track_min, sy - 3.0), Pos2::new(track_min, sy + 3.0)],
        Stroke::new(1.2, Color32::from_rgb(0xE8, 0xE8, 0xEC)),
    );
    if !display_is_mix && kx > track_min + 4.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(kx, sy + 1.0)),
            CornerRadius::same(1),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
        );
    }
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(8.0, 12.0)),
        CornerRadius::same(3),
        Color32::WHITE,
    );

    // Editable `#1A1A1C` value box (`"-"` when mixed) + `#3B3B3E` stepper pill.
    let val_bg = Color32::from_rgb(0x1A, 0x1A, 0x1C);
    let btn_bg = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    let val_fg = Color32::from_rgb(0xF0, 0xF0, 0xF4);
    let edit_key = egui::Id::NULL.with(GLOBAL_COLOR_MATCH_EDIT_ID);
    let mut active_edit = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key).flatten());

    if let Some(mut edit) = active_edit.take() {
        let edit_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect(
            val_r,
            CornerRadius::same(4),
            edit_bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(val_r.min.x + 3.0, val_r.min.y + 2.0),
            Pos2::new((val_r.max.x - 3.0).max(val_r.min.x + 12.0), val_r.max.y - 2.0),
        );
        let te_id = egui::Id::NULL.with(("ed_proj_ge_cm", "val_te"));
        if edit.just_focused {
            ui.memory_mut(|m| m.request_focus(te_id));
            let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            let ccr = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(edit.buffer.chars().count()),
            );
            state_te.cursor.set_char_range(Some(ccr));
            state_te.store(ui.ctx(), te_id);
            edit.just_focused = false;
        }
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut edit.buffer)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg),
        );
        let (enter, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if esc {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else if enter || te_resp.lost_focus() {
            if let Ok(parsed) = edit.buffer.trim().parse::<i32>() {
                let clamped = parsed.clamp(0, 100) as u8;
                if state.set_global_color_match_intensity(clamped, true) {
                    ui.ctx().request_repaint();
                }
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, Some(edit));
            });
        }
    } else {
        ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
        let val_hit = val_r.intersect(body_rect);
        if val_hit.is_positive() {
            let v_resp = ui.interact(
                val_hit,
                egui::Id::NULL.with(("ed_proj_ge_cm", "valbox")),
                Sense::click(),
            );
            if v_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
            }
            if v_resp.clicked() {
                let init_buf = if display_is_mix {
                    String::new()
                } else {
                    display_intensity.to_string()
                };
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_key,
                        Some(GlobalAutoAdjustSpinBoxEdit {
                            buffer: init_buf,
                            just_focused: true,
                        }),
                    );
                });
            }
        }
        let txt = if display_is_mix {
            "-".to_owned()
        } else {
            display_intensity.to_string()
        };
        cleartype_text.paint_center_w(
            ui,
            val_r.center().round(),
            &txt,
            10.5,
            CtWeight::Regular,
            val_fg,
            val_bg,
        );
    }

    ui.painter().rect_filled(btn_r, CornerRadius::same(4), btn_bg);
    let btn_hit = btn_r.intersect(body_rect);
    if btn_hit.is_positive() {
        let b_resp = ui.interact(
            btn_hit,
            egui::Id::NULL.with(("ed_proj_ge_cm", "spin")),
            Sense::click_and_drag(),
        );
        if b_resp.hovered() || b_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if b_resp.clicked() {
            let cy = btn_r.center().y;
            let py = b_resp.interact_pointer_pos().map_or(cy, |p| p.y);
            let step = if ui.input(|i| i.modifiers.shift) { 10 } else { 1 };
            let base = if display_is_mix {
                GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY
            } else {
                display_intensity
            };
            let next = if py < cy {
                base.saturating_add(step).min(100)
            } else {
                base.saturating_sub(step)
            };
            if state.set_global_color_match_intensity(next, true) {
                ui.ctx().request_repaint();
            }
        } else {
            if b_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if b_resp.dragged() {
                let dy = b_resp.drag_delta().y;
                if dy.abs() > 0.5 {
                    let base = if display_is_mix {
                        f32::from(GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY)
                    } else {
                        f32::from(display_intensity)
                    };
                    let next = (base - dy * 0.5).round().clamp(0.0, 100.0) as u8;
                    if state.set_global_color_match_intensity(next, false) {
                        ui.ctx().request_repaint();
                    }
                }
            }
            if b_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }
    let ax = btn_r.center().x;
    let ay = btn_r.center().y;
    let st = Stroke::new(1.35, Color32::from_rgb(0xE8, 0xE8, 0xEC));
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay - 2.2), Pos2::new(ax, ay - 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay - 4.4), Pos2::new(ax + 2.3, ay - 2.2)], st);
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay + 2.2), Pos2::new(ax, ay + 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay + 4.4), Pos2::new(ax + 2.3, ay + 2.2)], st);

    tooltip_out
}

/// Generates a crisp `172Ã—96` scenic landscape RGBA image and its real `apply_auto_adjust_rgba_frame`
/// enhanced counterpart with antialiased `radius: 8` corner alpha masking for
/// `FunctionAssistantGuideWindow.qml`.
fn resolve_global_auto_adjust_guide_textures(ctx: &egui::Context) -> GlobalAutoAdjustGuideTextures {
    let key = egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_GUIDE_TEX_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<GlobalAutoAdjustGuideTextures>(key)) {
        return cached;
    }

    let (w, h) = (172usize, 96usize);
    let mut before_rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / (h as f32 - 1.0);
        for x in 0..w {
            let fx = x as f32 / (w as f32 - 1.0);
            // Muted overcast landscape (sky, distant hill ridge, warm cottage + roof, meadow road)
            let hill_y = 0.56 + 0.05 * (fx * 5.2).sin() + 0.03 * (fx * 11.0).cos();
            let (mut r, mut g, mut b) = if fy < hill_y {
                // Pale overcast sky with soft cloud gradient
                let sky_t = (fy / hill_y.max(0.01)).clamp(0.0, 1.0);
                let cloud = ((fx * 7.5).sin() * (fy * 9.0).cos()).max(0.0) * 14.0;
                (
                    72.0 + sky_t * 58.0 + cloud,
                    88.0 + sky_t * 56.0 + cloud,
                    104.0 + sky_t * 52.0 + cloud,
                )
            } else {
                // Muted meadow + sunlit path
                let ground_t = ((fy - hill_y) / (1.0 - hill_y).max(0.01)).clamp(0.0, 1.0);
                let tex = (((x * 17 + y * 31) % 13) as f32 - 6.0) * 1.4;
                (
                    58.0 + ground_t * 24.0 + tex,
                    74.0 + ground_t * 26.0 + tex,
                    56.0 + ground_t * 14.0 + tex,
                )
            };

            // Scenic house silhouette (center-left) so auto-adjust lift + saturation pops visibly
            let in_wall = fx >= 0.34 && fx <= 0.60 && fy >= 0.45 && fy <= 0.72;
            let roof_dx = (fx - 0.47).abs();
            let in_roof = fy >= 0.32 && fy < 0.46 && roof_dx <= (fy - 0.31) * 1.15;
            if in_wall {
                let shade = if fx > 0.50 { 0.84 } else { 1.0 };
                r = 148.0 * shade;
                g = 142.0 * shade;
                b = 132.0 * shade;
                // Warm lit window
                if fx >= 0.39 && fx <= 0.45 && fy >= 0.53 && fy <= 0.62 {
                    r = 178.0;
                    g = 152.0;
                    b = 98.0;
                }
            } else if in_roof {
                r = 122.0;
                g = 76.0;
                b = 64.0;
            }

            let p = (y * w + x) * 4;
            before_rgba[p] = r.clamp(0.0, 255.0) as u8;
            before_rgba[p + 1] = g.clamp(0.0, 255.0) as u8;
            before_rgba[p + 2] = b.clamp(0.0, 255.0) as u8;
            before_rgba[p + 3] = 255;
        }
    }

    let mut after_rgba = vec![0u8; before_rgba.len()];
    timeline::apply_auto_adjust_rgba_frame(&before_rgba, w, h, 100, &mut after_rgba);

    // Apply crisp antialiased `radius: 8` rounded-rect alpha mask to both preview images.
    let rad = 8.0_f32;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - hh).abs() - (hh - rad);
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - rad);
            let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            let p = (y * w + x) * 4 + 3;
            before_rgba[p] = alpha;
            after_rgba[p] = alpha;
        }
    }

    let before = ctx.load_texture(
        "ed_proj_auto_adj_guide_before",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &before_rgba),
        egui::TextureOptions::LINEAR,
    );
    let after = ctx.load_texture(
        "ed_proj_auto_adj_guide_after",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &after_rgba),
        egui::TextureOptions::LINEAR,
    );
    let bundle = GlobalAutoAdjustGuideTextures { before, after };
    ctx.data_mut(|d| d.insert_temp(key, bundle.clone()));
    bundle
}

/// Generates a crisp `172Ã—96` cool-overcast landscape RGBA image and its real `LensIIColorMatch`
/// golden-sunset-matched counterpart (`apply_color_match_rgba_frame`) with antialiased `radius: 8`
/// corner alpha masking for `Make colors consistent`'s `FunctionAssistantGuideWindow.qml`.
fn resolve_global_color_match_guide_textures(ctx: &egui::Context) -> GlobalAutoAdjustGuideTextures {
    let key = egui::Id::NULL.with(GLOBAL_COLOR_MATCH_GUIDE_TEX_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<GlobalAutoAdjustGuideTextures>(key)) {
        return cached;
    }

    let (w, h) = (172usize, 96usize);
    let mut before_rgba = vec![0u8; w * h * 4];
    let mut ref_rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / (h as f32 - 1.0);
        for x in 0..w {
            let fx = x as f32 / (w as f32 - 1.0);
            let hill_y = 0.56 + 0.05 * (fx * 5.2).sin() + 0.03 * (fx * 11.0).cos();
            let (r, g, b) = if fy < hill_y {
                let sky_t = (fy / hill_y.max(0.01)).clamp(0.0, 1.0);
                let cloud = ((fx * 7.5).sin() * (fy * 9.0).cos()).max(0.0) * 14.0;
                (
                    68.0 + sky_t * 52.0 + cloud,
                    92.0 + sky_t * 58.0 + cloud,
                    124.0 + sky_t * 60.0 + cloud,
                )
            } else {
                let ground_t = ((fy - hill_y) / (1.0 - hill_y).max(0.01)).clamp(0.0, 1.0);
                let tex = (((x * 17 + y * 31) % 13) as f32 - 6.0) * 1.4;
                (
                    52.0 + ground_t * 22.0 + tex,
                    74.0 + ground_t * 26.0 + tex,
                    82.0 + ground_t * 16.0 + tex,
                )
            };
            let p = (y * w + x) * 4;
            before_rgba[p] = r.clamp(0.0, 255.0) as u8;
            before_rgba[p + 1] = g.clamp(0.0, 255.0) as u8;
            before_rgba[p + 2] = b.clamp(0.0, 255.0) as u8;
            before_rgba[p + 3] = 255;

            // Golden-hour sunset reference palette
            let (rr, rg, rb) = if fy < 0.58 {
                let t = (fy / 0.58).clamp(0.0, 1.0);
                (238.0 - t * 28.0, 154.0 + t * 26.0, 82.0 - t * 18.0)
            } else {
                let t = ((fy - 0.58) / 0.42).clamp(0.0, 1.0);
                (136.0 - t * 34.0, 96.0 - t * 22.0, 56.0 - t * 16.0)
            };
            ref_rgba[p] = rr.clamp(0.0, 255.0) as u8;
            ref_rgba[p + 1] = rg.clamp(0.0, 255.0) as u8;
            ref_rgba[p + 2] = rb.clamp(0.0, 255.0) as u8;
            ref_rgba[p + 3] = 255;
        }
    }

    let src_feat = timeline::extract_color_match_feature(&before_rgba, w, h);
    let ref_feat = timeline::extract_color_match_feature(&ref_rgba, w, h);
    let lut = timeline::build_color_match_lut(&src_feat, &ref_feat);
    let mut after_rgba = vec![0u8; before_rgba.len()];
    timeline::apply_color_match_rgba_frame(&before_rgba, w, h, &lut, 90, &mut after_rgba);

    let rad = 8.0_f32;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - hh).abs() - (hh - rad);
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - rad);
            let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            let p = (y * w + x) * 4 + 3;
            before_rgba[p] = alpha;
            after_rgba[p] = alpha;
        }
    }

    let before = ctx.load_texture(
        "ed_proj_color_match_guide_before",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &before_rgba),
        egui::TextureOptions::LINEAR,
    );
    let after = ctx.load_texture(
        "ed_proj_color_match_guide_after",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &after_rgba),
        egui::TextureOptions::LINEAR,
    );
    let bundle = GlobalAutoAdjustGuideTextures { before, after };
    ctx.data_mut(|d| d.insert_temp(key, bundle.clone()));
    bundle
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeView.qml` expanded banner
/// (`showModified: checked && (modified || failed) && progress >= 100`, `showSettings: false`):
/// renders either `"Project has been modified. Apply"` or `"Couldn't apply to some clips. Retry."`.
#[allow(clippy::too_many_arguments)]
fn paint_global_volume_modified_banner(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    volume_status: &mut GlobalVolumeUiStatus,
    banner_lines: usize,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);

    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(settings_left, (card_rect.min.y + 40.0).round()),
            Vec2::new(settings_w, 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let row_top = (card_rect.min.y + 49.0).round();
    let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
    let link_base_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
    let is_failed = volume_status.has_failed;
    let (prefix, link_txt, suffix, link_id_str) = if is_failed {
        (
            GLOBAL_VOLUME_FAILED_PREFIX,
            GLOBAL_VOLUME_FAILED_RETRY,
            GLOBAL_VOLUME_FAILED_SUFFIX,
            "ed_proj_ge_vol_retry_link",
        )
    } else {
        (
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            "",
            "ed_proj_ge_vol_apply_link",
        )
    };

    let prefix_w =
        cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend_bg);
    let link_w =
        cleartype_text.measure_width(ui, link_txt, 11.0, CtWeight::Medium, link_base_fg, blend_bg);
    let line1_cy = (row_top + 7.5).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(settings_left, line1_cy),
        prefix,
        11.0,
        CtWeight::Regular,
        muted_fg,
        blend_bg,
    );
    let (link_x, link_cy) = if banner_lines <= 1 {
        ((settings_left + prefix_w).round(), line1_cy)
    } else {
        (settings_left, (line1_cy + 15.0).round())
    };
    let link_rect = Rect::from_min_size(
        Pos2::new(link_x - 2.0, link_cy - 8.0),
        Vec2::new((link_w + 4.0).round(), 16.0),
    );
    let link_hit = link_rect.intersect(body_rect);
    let link_resp = if link_hit.is_positive() {
        ui.interact(link_hit, egui::Id::NULL.with(link_id_str), Sense::click())
    } else {
        ui.interact(Rect::NOTHING, egui::Id::NULL.with(link_id_str), Sense::hover())
    };
    let link_fg = if link_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        link_base_fg
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(link_x, link_cy),
        link_txt,
        11.0,
        CtWeight::Medium,
        link_fg,
        blend_bg,
    );
    if !suffix.is_empty() {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((link_x + link_w).round(), link_cy),
            suffix,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
    }
    if link_resp.clicked() {
        volume_status.retry_clicked = true;
        if state.apply_global_volume_consistent() {
            volume_status.audio_changed = true;
        }
        ui.ctx().request_repaint();
    }
}

/// Generates a crisp `172×96` warm live-concert video frame with antialiased `radius: 8` corner
/// alpha masking matching CapCut `10.2.0.4372`'s `FunctionPanel/resources/function_assistant/loudness.webp`.
fn resolve_global_volume_guide_bg_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let key = egui::Id::NULL.with(GLOBAL_VOLUME_GUIDE_TEX_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return cached;
    }

    let (w, h) = (172usize, 96usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / (h as f32 - 1.0);
        for x in 0..w {
            let fx = x as f32 / (w as f32 - 1.0);
            // Warm backlit concert glow + silhouetted crowd + smiling foreground speaker/performer
            let glow = (1.0 - ((fx - 0.50).powi(2) * 1.4 + (fy - 0.16).powi(2) * 2.1).sqrt())
                .clamp(0.0, 1.0);
            let mut r = 82.0 + glow * 158.0;
            let mut g = 60.0 + glow * 134.0;
            let mut b = 54.0 + glow * 116.0;

            // Soft bokeh stage lights across upper background
            for &(bx, by, rad_b) in &[(0.18_f32, 0.22_f32, 0.12_f32), (0.82, 0.18, 0.14), (0.64, 0.12, 0.10)] {
                let d = ((fx - bx).hypot((fy - by) * 0.65) / rad_b).clamp(0.0, 1.0);
                let l = (1.0 - d) * (1.0 - d) * 34.0;
                r += l;
                g += l * 0.88;
                b += l * 0.72;
            }

            // Crowd silhouettes on left & right sides
            let crowd_l = fx < 0.26 && fy > 0.36 + 0.08 * (fx * 18.0).sin();
            let crowd_r = fx > 0.76 && fy > 0.34 + 0.09 * (fx * 16.0).cos();
            if crowd_l || crowd_r {
                r *= 0.42;
                g *= 0.38;
                b *= 0.42;
            }

            // Center portrait silhouette (warm golden-lit shoulders & head)
            let head_d = ((fx - 0.52) / 0.14).hypot((fy - 0.39) / 0.22);
            let shoulder_d = ((fx - 0.50) / 0.26).hypot((fy - 0.88) / 0.34);
            if head_d < 1.0 {
                let shade = 0.75 + 0.25 * (1.0 - head_d);
                r = (196.0 * shade).min(242.0);
                g = (146.0 * shade).min(204.0);
                b = (122.0 * shade).min(176.0);
            } else if shoulder_d < 1.0 {
                r = 76.0;
                g = 56.0;
                b = 58.0;
            }

            let p = (y * w + x) * 4;
            rgba[p] = r.clamp(0.0, 255.0) as u8;
            rgba[p + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[p + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[p + 3] = 255;
        }
    }

    let rad = 8.0_f32;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - hh).abs() - (hh - rad);
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - rad);
            let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[(y * w + x) * 4 + 3] = alpha;
        }
    }

    let tex = ctx.load_texture(
        "ed_proj_volume_guide_bg",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}

/// Generates a crisp `172×96` bright cyan-blue studio portrait frame with antialiased `radius: 8`
/// corner alpha masking matching CapCut `10.2.0.4372`'s `FunctionPanel/resources/function_assistant/enhance_voice.webp`.
fn resolve_global_voice_guide_bg_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let key = egui::Id::NULL.with(GLOBAL_VOICE_GUIDE_TEX_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return cached;
    }

    let (w, h) = (172usize, 96usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / (h as f32 - 1.0);
        for x in 0..w {
            let fx = x as f32 / (w as f32 - 1.0);
            // Bright cyan-blue studio backdrop (`enhance_voice.webp`)
            let vignette = 1.0 - ((fx - 0.50).powi(2) * 0.45 + (fy - 0.45).powi(2) * 0.40);
            let mut r = (36.0 + 38.0 * vignette).clamp(24.0, 96.0);
            let mut g = (172.0 + 46.0 * vignette).clamp(140.0, 226.0);
            let mut b = (212.0 + 34.0 * vignette).clamp(182.0, 248.0);

            // Soft studio spotlight ring on upper-left background
            let spot = (1.0 - ((fx - 0.25).hypot((fy - 0.22) * 0.85) / 0.36).clamp(0.0, 1.0)).powi(2);
            r += spot * 28.0;
            g += spot * 22.0;
            b += spot * 14.0;

            // Portrait speaker silhouette (warm skin tones + crisp collar/jacket)
            let head_d = ((fx - 0.50) / 0.145).hypot((fy - 0.37) / 0.23);
            let hair_d = ((fx - 0.50) / 0.165).hypot((fy - 0.31) / 0.22);
            let shoulder_d = ((fx - 0.50) / 0.27).hypot((fy - 0.90) / 0.36);
            if head_d < 1.0 {
                let shade = 0.82 + 0.18 * (1.0 - head_d);
                r = (224.0 * shade).min(246.0);
                g = (174.0 * shade).min(212.0);
                b = (146.0 * shade).min(184.0);
                if fy < 0.27 + 0.04 * ((fx - 0.50) * 9.0).cos() {
                    r = 44.0;
                    g = 36.0;
                    b = 34.0;
                }
            } else if hair_d < 1.0 && fy < 0.44 {
                r = 44.0;
                g = 36.0;
                b = 34.0;
            } else if shoulder_d < 1.0 {
                r = 56.0 + (1.0 - shoulder_d) * 26.0;
                g = 62.0 + (1.0 - shoulder_d) * 26.0;
                b = 72.0 + (1.0 - shoulder_d) * 28.0;
            }

            let p = (y * w + x) * 4;
            rgba[p] = r.clamp(0.0, 255.0) as u8;
            rgba[p + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[p + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[p + 3] = 255;
        }
    }

    let rad = 8.0_f32;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - hh).abs() - (hh - rad);
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - rad);
            let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[(y * w + x) * 4 + 3] = alpha;
        }
    }

    let tex = ctx.load_texture(
        "ed_proj_voice_guide_bg",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}

struct GlobalVoiceAnalyzeLayout {
    audio_wave: bool,
    present_lines: Vec<String>,
    choosing_lines: Vec<String>,
    show_tags: bool,
    tags_two_rows: bool,
    total_h: f32,
}

fn wrap_voice_analyze_lines(
    ui: &egui::Ui,
    text: &str,
    max_w: f32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Vec<String> {
    let fg = Color32::from_rgb(0xB0, 0xFB, 0xFE);
    let bg = Color32::from_rgb(0x2E, 0x31, 0x33);
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty()
            && cleartype_text.measure_width(ui, &candidate, 11.5, CtWeight::Medium, fg, bg) > max_w
        {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
        } else {
            cur = candidate;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn measure_global_voice_analyze_layout(
    ui: &egui::Ui,
    settings_w: f32,
    progress_pct: f32,
    audio_wave: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> GlobalVoiceAnalyzeLayout {
    let present_lines = if audio_wave {
        let txt = if progress_pct < 30.0 {
            GLOBAL_VOICE_DETECTING
        } else {
            GLOBAL_VOICE_DETECTED
        };
        wrap_voice_analyze_lines(ui, txt, settings_w, cleartype_text)
    } else {
        Vec::new()
    };
    let show_choosing = !audio_wave || progress_pct >= 30.0;
    let choosing_lines = if show_choosing {
        wrap_voice_analyze_lines(ui, GLOBAL_VOICE_CHOOSING, settings_w, cleartype_text)
    } else {
        Vec::new()
    };
    let show_tags = progress_pct > 60.0;
    let mut tags_two_rows = false;
    let mut col_h = 0.0_f32;
    if audio_wave {
        col_h += 12.0 + 16.0 * (present_lines.len() as f32);
        col_h += 32.0; // `SoundWaveRenderer` (`height: 32`)
    }
    if show_choosing {
        col_h += 12.0 + 16.0 * (choosing_lines.len() as f32);
    }
    if show_tags {
        let fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let bg = Color32::from_rgb(0x2E, 0x31, 0x33);
        let w1 = cleartype_text.measure_width(ui, GLOBAL_VOICE_TAG_ENHANCE, 10.0, CtWeight::Regular, fg, bg) + 12.0;
        let w2 = cleartype_text.measure_width(ui, GLOBAL_VOICE_TAG_REDUCE_NOISE, 10.0, CtWeight::Regular, fg, bg) + 12.0;
        tags_two_rows = (w1 + 4.0 + w2) > settings_w;
        col_h += if tags_two_rows { 44.0 } else { 20.0 };
    }
    let mut total_h = col_h + 8.0;
    if progress_pct < 30.0 {
        total_h += 4.0;
    }
    GlobalVoiceAnalyzeLayout {
        audio_wave,
        present_lines,
        choosing_lines,
        show_tags,
        tags_two_rows,
        total_h,
    }
}

/// Paints CapCut `10.2.0.4372` `noneloading.svg` / `runloading.svg` / `finishloading.svg` (`20×20`).
fn paint_voice_loading_icon(
    painter: &egui::Painter,
    center: Pos2,
    state: u8,
    time_secs: f64,
) {
    match state {
        0 => {
            // `noneloading.svg`: muted ring
            painter.circle_stroke(
                center,
                7.0,
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 64)),
            );
        }
        1 => {
            // `runloading.svg`: spinning `#00C1CD` 270° arc (`duration: 1000ms`)
            painter.circle_stroke(
                center,
                7.0,
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 38)),
            );
            let start = ((time_secs % 1.0) as f32) * std::f32::consts::TAU;
            let arc_len = std::f32::consts::TAU * 0.72;
            let segs = 18usize;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = start + arc_len * (i as f32 / segs as f32);
                pts.push(Pos2::new(center.x + 7.0 * a.cos(), center.y + 7.0 * a.sin()));
            }
            painter.add(Shape::line(pts, Stroke::new(1.8, rgb(EditorPalette::BRAND_CYAN))));
        }
        _ => {
            // `finishloading.svg`: 50% white filled circle with dark cutout checkmark
            painter.circle_filled(
                center,
                7.5,
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128),
            );
            let chk = Stroke::new(1.5, Color32::from_rgb(0x2B, 0x2D, 0x30));
            painter.line_segment(
                [Pos2::new(center.x - 3.0, center.y + 0.2), Pos2::new(center.x - 0.8, center.y + 2.4)],
                chk,
            );
            painter.line_segment(
                [Pos2::new(center.x - 0.8, center.y + 2.4), Pos2::new(center.x + 3.2, center.y - 2.0)],
                chk,
            );
        }
    }
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoicePanel.qml:83-295` `analyzeComponent`:
/// live step spinners, detecting/detected copy, `32px` `SoundWaveRenderer` waveform strip (when
/// `audioWave == true`), feature-selection copy, and `["Enhance voice", "Reduce noise"]` tag pills.
fn paint_global_voice_analyze(
    ui: &mut egui::Ui,
    card_rect: Rect,
    voice_status: &GlobalVoiceUiStatus,
    layout: &GlobalVoiceAnalyzeLayout,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
    let top_y = (card_rect.min.y + 40.0).round();
    let p = voice_status.progress_pct.clamp(0.0, 100.0);
    let now = ui.input(|i| i.time);

    // Top `1px` `Line_Level2` divider at `leftMargin: 44, rightMargin: 12`.
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(settings_left, top_y), Vec2::new(settings_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let icon_cx = (card_rect.min.x + 2.0 + 21.0).round();
    let active_fg = Color32::from_rgb(0xB0, 0xFB, 0xFE);
    let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
    let mut cur_y = top_y;

    if layout.audio_wave {
        // Step 1 loading icon (`topMargin: 6`, `20×20`).
        let step1_state = if p <= 0.0 {
            0
        } else if p < 30.0 {
            1
        } else {
            2
        };
        let step1_cy = (top_y + 6.0 + 10.0).round();
        paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step1_cy), step1_state, now);

        // `1px` vertical `Line_Level2` connector (`height: 20 + 16 * presentText.lineCount`).
        let conn_y0 = (step1_cy + 11.0).round();
        let conn_h = 20.0 + 16.0 * (layout.present_lines.len() as f32);
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(icon_cx, conn_y0), Vec2::new(1.0, conn_h)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
        );

        // Step 1 detecting/detected text (`height: 12 + 16 * lineCount`).
        let t1_fg = if p > 0.0 && p < 30.0 { active_fg } else { muted_fg };
        let t1_box_h = 12.0 + 16.0 * (layout.present_lines.len() as f32);
        let t1_start_y = cur_y + 6.0;
        for (i, line) in layout.present_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(settings_left, (t1_start_y + 8.0 + (i as f32) * 16.0).round()),
                line,
                11.5,
                CtWeight::Medium,
                t1_fg,
                blend_bg,
            );
        }
        cur_y += t1_box_h;

        // `32px` `SoundWaveRenderer` bar (`Track_Steel`, `radius: 4`).
        let wave_rect =
            Rect::from_min_size(Pos2::new(settings_left, cur_y.round()), Vec2::new(settings_w, 32.0));
        let steel_bg = Color32::from_rgb(0x2B, 0x3D, 0x42);
        ui.painter().rect_filled(wave_rect, CornerRadius::same(4), steel_bg);
        let peaks = &voice_status.waveform_peaks;
        if !peaks.is_empty() {
            let n = peaks.len();
            let inner_x0 = wave_rect.min.x + 6.0;
            let inner_w = (wave_rect.width() - 12.0).max(8.0);
            let step_x = inner_w / (n.saturating_sub(1).max(1) as f32);
            let cy = wave_rect.center().y;
            let scan_frac = (p / 30.0).clamp(0.0, 1.0);
            for (bi, &pk) in peaks.iter().enumerate() {
                let frac = bi as f32 / (n.saturating_sub(1).max(1) as f32);
                let bx = (inner_x0 + (bi as f32) * step_x).round();
                let half_h = (pk.clamp(0.08, 1.0) * 11.0).max(1.5);
                let bar_c = if frac <= scan_frac {
                    Color32::from_rgba_unmultiplied(0x6C, 0xEA, 0xF0, 220)
                } else {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
                };
                ui.painter().line_segment(
                    [Pos2::new(bx, cy - half_h), Pos2::new(bx, cy + half_h)],
                    Stroke::new(1.8, bar_c),
                );
            }
            if p < 30.0 {
                let sx = (inner_x0 + scan_frac * inner_w).round();
                ui.painter().line_segment(
                    [Pos2::new(sx, wave_rect.min.y + 3.0), Pos2::new(sx, wave_rect.max.y - 3.0)],
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                );
            }
        }
        cur_y += 32.0;

        // Step 2 loading icon (visible when `progress >= 30`).
        if p >= 30.0 {
            let step2_cy = (conn_y0 + conn_h + 11.0).round();
            let step2_state = if p < 100.0 { 1 } else { 2 };
            paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step2_cy), step2_state, now);
        }
    } else {
        // `!audioWave`: single spinning `runloading` icon while `< 100`.
        let step_cy = (top_y + 6.0 + 10.0).round();
        let state = if p < 100.0 { 1 } else { 2 };
        paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step_cy), state, now);
    }

    // Text 2: `"Selected one or both of the features below. Applying them now…"`.
    if !layout.choosing_lines.is_empty() {
        let t2_fg = if p < 100.0 { active_fg } else { muted_fg };
        let t2_box_h = 12.0 + 16.0 * (layout.choosing_lines.len() as f32);
        let t2_start_y = cur_y + 6.0;
        for (i, line) in layout.choosing_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(settings_left, (t2_start_y + 8.0 + (i as f32) * 16.0).round()),
                line,
                11.5,
                CtWeight::Medium,
                t2_fg,
                blend_bg,
            );
        }
        cur_y += t2_box_h;
    }

    // `Flow` of `20px` rounded-4 bordered tag pills (`visible: progress > 60`).
    if layout.show_tags {
        let tags = [GLOBAL_VOICE_TAG_ENHANCE, GLOBAL_VOICE_TAG_REDUCE_NOISE];
        let mut px = settings_left;
        let mut py = cur_y.round();
        for (ti, tag) in tags.iter().enumerate() {
            let tw =
                cleartype_text.measure_width(ui, tag, 10.0, CtWeight::Regular, muted_fg, blend_bg);
            let pill_w = (tw + 12.0).round();
            if ti > 0 && layout.tags_two_rows {
                px = settings_left;
                py += 24.0;
            }
            let pill_r = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pill_w, 20.0));
            ui.painter().rect_stroke(
                pill_r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 31)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                pill_r.center().round(),
                tag,
                10.0,
                CtWeight::Regular,
                muted_fg,
                blend_bg,
            );
            px += pill_w + 4.0;
        }
    }

    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoicePanel.qml` expanded `settingsItem`
/// (`showSettings: checked && progress >= 100`): optional modified/failed banner + `ParamSettingSliderView`
/// (`sliderType: Degree`, `degreeTable: [0, 25, 50, 75, 100]`, `stepSize: 25`, default `75`, mixed `"-"`).
#[allow(clippy::too_many_arguments)]
fn paint_global_voice_settings(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    summary: GlobalEnhanceVoiceSummary,
    voice_status: &mut GlobalVoiceUiStatus,
    banner_lines: usize,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);

    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(settings_left, (card_rect.min.y + 40.0).round()),
            Vec2::new(settings_w, 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let mut slider_top = (card_rect.min.y + 49.0).round();
    if summary.show_modified(voice_status.progress_pct, voice_status.has_failed) {
        let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let link_base_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
        let (prefix, link_txt, suffix, link_id_str) = if voice_status.has_failed {
            (
                GLOBAL_VOLUME_FAILED_PREFIX,
                GLOBAL_VOLUME_FAILED_RETRY,
                GLOBAL_VOLUME_FAILED_SUFFIX,
                "ed_proj_ge_voice_retry_link",
            )
        } else {
            (
                GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
                GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
                "",
                "ed_proj_ge_voice_apply_link",
            )
        };
        let prefix_w =
            cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend_bg);
        let link_w = cleartype_text.measure_width(
            ui,
            link_txt,
            11.0,
            CtWeight::Medium,
            link_base_fg,
            blend_bg,
        );
        let line1_cy = (slider_top + 7.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(settings_left, line1_cy),
            prefix,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
        let (link_x, link_cy) = if banner_lines <= 1 {
            ((settings_left + prefix_w).round(), line1_cy)
        } else {
            (settings_left, (line1_cy + 15.0).round())
        };
        let link_rect = Rect::from_min_size(
            Pos2::new(link_x - 2.0, link_cy - 8.0),
            Vec2::new((link_w + 4.0).round(), 16.0),
        );
        let link_hit = link_rect.intersect(body_rect);
        let link_resp = if link_hit.is_positive() {
            ui.interact(link_hit, egui::Id::NULL.with(link_id_str), Sense::click())
        } else {
            ui.interact(Rect::NOTHING, egui::Id::NULL.with(link_id_str), Sense::hover())
        };
        let link_fg = if link_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::WHITE
        } else {
            link_base_fg
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(link_x, link_cy),
            link_txt,
            11.0,
            CtWeight::Medium,
            link_fg,
            blend_bg,
        );
        if !suffix.is_empty() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((link_x + link_w).round(), link_cy),
                suffix,
                11.0,
                CtWeight::Regular,
                muted_fg,
                blend_bg,
            );
        }
        if link_resp.clicked() {
            voice_status.retry_clicked = true;
            if state.apply_global_enhance_voice() {
                voice_status.audio_changed = true;
            }
            ui.ctx().request_repaint();
        }
        slider_top += (banner_lines as f32) * 15.0 + 12.0;
    }

    // `ParamSettingSliderView` (`Degree`: `[0, 25, 50, 75, 100]`, `stepSize: 25`, default `75`).
    let sy = (slider_top + 11.0).round();
    let box_h = 22.0;
    let btn_w = 14.0;
    let gap = 3.0;
    let val_w = 40.0;
    let total_spin_w = val_w + gap + btn_w;
    let spin_left = (settings_right - total_spin_w).round();
    let val_r = Rect::from_min_size(
        Pos2::new(spin_left, (sy - box_h * 0.5).round()),
        Vec2::new(val_w, box_h),
    );
    let btn_r = Rect::from_min_size(
        Pos2::new((val_r.max.x + gap).round(), (sy - box_h * 0.5).round()),
        Vec2::new(btn_w, box_h),
    );
    let track_min = settings_left;
    let track_max = (spin_left - 10.0).max(track_min + 28.0);
    let knob_min_x = track_min + 4.0;
    let knob_max_x = (track_max - 4.0).max(knob_min_x + 1.0);

    let mut display_intensity = snap_enhance_voice_intensity(f32::from(summary.intensity));
    let mut display_is_mix = summary.intensity_is_mix;
    let drag_prev_id = egui::Id::NULL.with(GLOBAL_VOICE_DRAG_PREV_ID);

    let sl_hit = Rect::from_min_max(
        Pos2::new(track_min - 2.0, sy - 9.0),
        Pos2::new(track_max + 2.0, sy + 9.0),
    )
    .intersect(body_rect);
    if sl_hit.is_positive() {
        let s_resp = ui.interact(
            sl_hit,
            egui::Id::NULL.with(("ed_proj_ge_voice", "sl")),
            Sense::click_and_drag(),
        );
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.double_clicked() {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
            });
            if state.reset_global_enhance_voice_intensity() {
                voice_status.audio_changed = true;
                ui.ctx().request_repaint();
            }
            display_intensity = GLOBAL_VOICE_DEFAULT_INTENSITY;
            display_is_mix = false;
        } else {
            if s_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if let Some(p) = s_resp
                .interact_pointer_pos()
                .filter(|_| s_resp.clicked() || s_resp.dragged())
            {
                let t = ((p.x - knob_min_x) / (knob_max_x - knob_min_x).max(1.0)).clamp(0.0, 1.0);
                let next_val = snap_enhance_voice_intensity(t * 100.0);
                let record_undo = s_resp.clicked() && !s_resp.dragged();
                if state.set_global_enhance_voice_intensity(next_val, record_undo) {
                    voice_status.audio_changed = true;
                    ui.ctx().request_repaint();
                }
                display_intensity = next_val;
                display_is_mix = false;
            }
            if s_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }

    let knob_val = if display_is_mix {
        GLOBAL_VOICE_DEFAULT_INTENSITY
    } else {
        display_intensity
    };
    let frac = (f32::from(knob_val) / 100.0).clamp(0.0, 1.0);
    let kx = (knob_min_x + frac * (knob_max_x - knob_min_x)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(track_max, sy + 1.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x40, 0x40, 0x40),
    );
    // 5 crisp degree ticks (`[0, 25, 50, 75, 100]`, `VESpinBoxSlider.SliderType.Degree`).
    for ti in 0..5usize {
        let tf = ti as f32 / 4.0;
        let tx = (knob_min_x + tf * (knob_max_x - knob_min_x)).round();
        let tc = if !display_is_mix && tf <= frac + 0.005 {
            Color32::from_rgb(0xFA, 0xFA, 0xFA)
        } else {
            Color32::from_rgb(0x78, 0x78, 0x7E)
        };
        ui.painter().line_segment(
            [Pos2::new(tx, sy - 3.0), Pos2::new(tx, sy + 3.0)],
            Stroke::new(1.2, tc),
        );
    }
    if !display_is_mix && kx > track_min + 4.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(track_min, sy - 1.0), Pos2::new(kx, sy + 1.0)),
            CornerRadius::same(1),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
        );
    }
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(8.0, 12.0)),
        CornerRadius::same(3),
        Color32::WHITE,
    );

    // Editable `#1A1A1C` value box (`"-"` when mixed) + `#3B3B3E` stepper (`stepSize = 25`).
    let val_bg = Color32::from_rgb(0x1A, 0x1A, 0x1C);
    let btn_bg = Color32::from_rgb(0x3B, 0x3B, 0x3E);
    let val_fg = Color32::from_rgb(0xF0, 0xF0, 0xF4);
    let edit_key = egui::Id::NULL.with(GLOBAL_VOICE_EDIT_ID);
    let mut active_edit = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key).flatten());

    if let Some(mut edit) = active_edit.take() {
        let edit_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect(
            val_r,
            CornerRadius::same(4),
            edit_bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(val_r.min.x + 3.0, val_r.min.y + 2.0),
            Pos2::new((val_r.max.x - 3.0).max(val_r.min.x + 12.0), val_r.max.y - 2.0),
        );
        let te_id = egui::Id::NULL.with(("ed_proj_ge_voice", "val_te"));
        if edit.just_focused {
            ui.memory_mut(|m| m.request_focus(te_id));
            let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            let ccr = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(edit.buffer.chars().count()),
            );
            state_te.cursor.set_char_range(Some(ccr));
            state_te.store(ui.ctx(), te_id);
            edit.just_focused = false;
        }
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut edit.buffer)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg),
        );
        let (enter, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if esc {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else if enter || te_resp.lost_focus() {
            if let Ok(parsed) = edit.buffer.trim().parse::<f32>() {
                let snapped = snap_enhance_voice_intensity(parsed);
                if state.set_global_enhance_voice_intensity(snapped, true) {
                    voice_status.audio_changed = true;
                    ui.ctx().request_repaint();
                }
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, None);
            });
        } else {
            ui.ctx().data_mut(|d| {
                d.insert_temp::<Option<GlobalAutoAdjustSpinBoxEdit>>(edit_key, Some(edit));
            });
        }
    } else {
        ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
        let val_hit = val_r.intersect(body_rect);
        if val_hit.is_positive() {
            let v_resp = ui.interact(
                val_hit,
                egui::Id::NULL.with(("ed_proj_ge_voice", "valbox")),
                Sense::click(),
            );
            if v_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
            }
            if v_resp.clicked() {
                let init_buf = if display_is_mix {
                    String::new()
                } else {
                    display_intensity.to_string()
                };
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_key,
                        Some(GlobalAutoAdjustSpinBoxEdit {
                            buffer: init_buf,
                            just_focused: true,
                        }),
                    );
                });
            }
        }
        let txt = if display_is_mix {
            "-".to_owned()
        } else {
            display_intensity.to_string()
        };
        cleartype_text.paint_center_w(
            ui,
            val_r.center().round(),
            &txt,
            10.5,
            CtWeight::Regular,
            val_fg,
            val_bg,
        );
    }

    ui.painter().rect_filled(btn_r, CornerRadius::same(4), btn_bg);
    let btn_hit = btn_r.intersect(body_rect);
    if btn_hit.is_positive() {
        let b_resp = ui.interact(
            btn_hit,
            egui::Id::NULL.with(("ed_proj_ge_voice", "spin")),
            Sense::click_and_drag(),
        );
        if b_resp.hovered() || b_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if b_resp.clicked() {
            let cy = btn_r.center().y;
            let py = b_resp.interact_pointer_pos().map_or(cy, |p| p.y);
            let base = if display_is_mix {
                GLOBAL_VOICE_DEFAULT_INTENSITY
            } else {
                display_intensity
            };
            let next = if py < cy {
                base.saturating_add(25).min(100)
            } else {
                base.saturating_sub(25)
            };
            if state.set_global_enhance_voice_intensity(next, true) {
                voice_status.audio_changed = true;
                ui.ctx().request_repaint();
            }
        } else {
            if b_resp.drag_started() {
                let snap = state.timeline_clips.clone();
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, Some(snap));
                });
            }
            if b_resp.dragged() {
                let dy = b_resp.drag_delta().y;
                if dy.abs() > 3.0 {
                    let base = if display_is_mix {
                        f32::from(GLOBAL_VOICE_DEFAULT_INTENSITY)
                    } else {
                        f32::from(display_intensity)
                    };
                    let next = snap_enhance_voice_intensity((base - dy * 2.5).clamp(0.0, 100.0));
                    if state.set_global_enhance_voice_intensity(next, false) {
                        voice_status.audio_changed = true;
                        ui.ctx().request_repaint();
                    }
                }
            }
            if b_resp.drag_stopped() {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(drag_prev_id).flatten());
                ui.ctx().data_mut(|d| {
                    d.insert_temp::<Option<Vec<TimelineClip>>>(drag_prev_id, None);
                });
                if let Some(prev_clips) = prev
                    && state.timeline_clips != prev_clips
                {
                    state.record_timeline_undo_snapshot(prev_clips);
                }
            }
        }
    }
    let ax = btn_r.center().x;
    let ay = btn_r.center().y;
    let st = Stroke::new(1.35, Color32::from_rgb(0xE8, 0xE8, 0xEC));
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay - 2.2), Pos2::new(ax, ay - 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay - 4.4), Pos2::new(ax + 2.3, ay - 2.2)], st);
    ui.painter().line_segment([Pos2::new(ax - 2.3, ay + 2.2), Pos2::new(ax, ay + 4.4)], st);
    ui.painter().line_segment([Pos2::new(ax, ay + 4.4), Pos2::new(ax + 2.3, ay + 2.2)], st);
}

/// Generates a crisp `172×96` warm studio portrait pair (soft blurred `before` vs crisp HD
/// detail `after`) with antialiased `radius: 8` corner alpha masking matching CapCut `10.2.0.4372`'s
/// `FunctionPanel/resources/function_assistant/enhance_quality.webp`.
fn resolve_global_quality_guide_textures(ctx: &egui::Context) -> GlobalAutoAdjustGuideTextures {
    let key = egui::Id::NULL.with(GLOBAL_QUALITY_GUIDE_TEX_ID);
    if let Some(cached) = ctx.data(|d| d.get_temp::<GlobalAutoAdjustGuideTextures>(key)) {
        return cached;
    }

    let (w, h) = (172usize, 96usize);
    let mut sharp_rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = y as f32 / (h as f32 - 1.0);
        for x in 0..w {
            let fx = x as f32 / (w as f32 - 1.0);
            // Warm studio backdrop with soft golden rim light (`enhance_quality.webp`)
            let rim = (1.0 - ((fx - 0.62).powi(2) * 1.4 + (fy - 0.24).powi(2) * 1.9).sqrt())
                .clamp(0.0, 1.0);
            let mut r = 74.0 + rim * 124.0;
            let mut g = 58.0 + rim * 96.0;
            let mut b = 52.0 + rim * 74.0;

            // Fine architectural vertical wall texture so HD clarity pops across the split line
            let slat = (((x as f32) * 0.85).sin() * 6.0) + (((y as f32) * 0.65).cos() * 3.0);
            r += slat;
            g += slat * 0.9;
            b += slat * 0.8;

            // Crisp portrait head, eyes/brows, hair strands, and jacket lapel
            let head_d = ((fx - 0.48) / 0.145).hypot((fy - 0.39) / 0.235);
            let hair_d = ((fx - 0.48) / 0.175).hypot((fy - 0.32) / 0.245);
            let shoulder_d = ((fx - 0.48) / 0.29).hypot((fy - 0.92) / 0.36);
            if head_d < 1.0 {
                let shade = 0.80 + 0.20 * (1.0 - head_d) + 0.08 * (fx - 0.40);
                r = (224.0 * shade).min(248.0);
                g = (176.0 * shade).min(216.0);
                b = (148.0 * shade).min(188.0);
                let eye_l = ((fx - 0.425) / 0.022).hypot((fy - 0.37) / 0.028);
                let eye_r = ((fx - 0.535) / 0.022).hypot((fy - 0.37) / 0.028);
                if eye_l < 1.0 || eye_r < 1.0 {
                    r = 42.0;
                    g = 34.0;
                    b = 32.0;
                }
                if fy < 0.27 + 0.045 * ((fx - 0.48) * 11.0).cos() {
                    let strand = ((fx * 90.0).sin() * 14.0).clamp(-12.0, 14.0);
                    r = 48.0 + strand;
                    g = 36.0 + strand * 0.8;
                    b = 32.0 + strand * 0.7;
                }
            } else if hair_d < 1.0 && fy < 0.47 {
                let strand = ((fx * 85.0 + fy * 30.0).sin() * 14.0).clamp(-12.0, 14.0);
                r = 46.0 + strand;
                g = 34.0 + strand * 0.8;
                b = 30.0 + strand * 0.7;
            } else if shoulder_d < 1.0 {
                let weave = ((((x + y) % 4) as f32) - 1.5) * 5.0;
                r = 66.0 + weave + (1.0 - shoulder_d) * 28.0;
                g = 72.0 + weave + (1.0 - shoulder_d) * 26.0;
                b = 84.0 + weave + (1.0 - shoulder_d) * 30.0;
            }

            let p = (y * w + x) * 4;
            sharp_rgba[p] = r.clamp(0.0, 255.0) as u8;
            sharp_rgba[p + 1] = g.clamp(0.0, 255.0) as u8;
            sharp_rgba[p + 2] = b.clamp(0.0, 255.0) as u8;
            sharp_rgba[p + 3] = 255;
        }
    }

    // 2-pass separable box blur (`radius = 2`) produces a clearly soft/blurry `before` frame.
    let mut tmp_rgba = vec![0u8; sharp_rgba.len()];
    let mut before_rgba = vec![0u8; sharp_rgba.len()];
    for pass in 0..2 {
        let src = if pass == 0 { &sharp_rgba } else { &before_rgba };
        for y in 0..h {
            for x in 0..w {
                let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for dx in -2isize..=2 {
                    let sx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                    let p = (y * w + sx) * 4;
                    sr += u32::from(src[p]);
                    sg += u32::from(src[p + 1]);
                    sb += u32::from(src[p + 2]);
                    cnt += 1;
                }
                let dp = (y * w + x) * 4;
                tmp_rgba[dp] = (sr / cnt) as u8;
                tmp_rgba[dp + 1] = (sg / cnt) as u8;
                tmp_rgba[dp + 2] = (sb / cnt) as u8;
                tmp_rgba[dp + 3] = 255;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for dy in -2isize..=2 {
                    let sy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                    let p = (sy * w + x) * 4;
                    sr += u32::from(tmp_rgba[p]);
                    sg += u32::from(tmp_rgba[p + 1]);
                    sb += u32::from(tmp_rgba[p + 2]);
                    cnt += 1;
                }
                let dp = (y * w + x) * 4;
                before_rgba[dp] = (sr / cnt) as u8;
                before_rgba[dp + 1] = (sg / cnt) as u8;
                before_rgba[dp + 2] = (sb / cnt) as u8;
                before_rgba[dp + 3] = 255;
            }
        }
    }

    // Apply crisp antialiased `radius: 8` corner alpha mask to both frames.
    let rad = 8.0_f32;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - hh).abs() - (hh - rad);
        for x in 0..w {
            let px = (x as f32 + 0.5 - hw).abs() - (hw - rad);
            let dist = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            let p = (y * w + x) * 4 + 3;
            before_rgba[p] = alpha;
            sharp_rgba[p] = alpha;
        }
    }

    let before = ctx.load_texture(
        "ed_proj_quality_guide_before",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &before_rgba),
        egui::TextureOptions::LINEAR,
    );
    let after = ctx.load_texture(
        "ed_proj_quality_guide_after",
        egui::ColorImage::from_rgba_unmultiplied([w, h], &sharp_rgba),
        egui::TextureOptions::LINEAR,
    );
    let bundle = GlobalAutoAdjustGuideTextures { before, after };
    ctx.data_mut(|d| d.insert_temp(key, bundle.clone()));
    bundle
}

struct GlobalQualityAnalyzeLayout {
    has_thumbs: bool,
    present_lines: Vec<String>,
    detecting_lines: Vec<String>,
    show_tags: bool,
    tag_rows: usize,
    total_h: f32,
}

fn measure_global_quality_analyze_layout(
    ui: &egui::Ui,
    settings_w: f32,
    progress_pct: f32,
    has_thumbs: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> GlobalQualityAnalyzeLayout {
    let present_lines = if has_thumbs {
        let txt = if progress_pct < 30.0 {
            GLOBAL_QUALITY_CHECKING
        } else {
            GLOBAL_QUALITY_CHECKED
        };
        wrap_voice_analyze_lines(ui, txt, settings_w, cleartype_text)
    } else {
        Vec::new()
    };
    let show_detecting = !has_thumbs || progress_pct >= 30.0;
    let detecting_lines = if show_detecting {
        wrap_voice_analyze_lines(ui, GLOBAL_QUALITY_DETECTING, settings_w, cleartype_text)
    } else {
        Vec::new()
    };
    let show_tags = progress_pct > 60.0;
    let mut tag_rows = 0usize;
    let mut col_h = 0.0_f32;
    if has_thumbs {
        col_h += 12.0 + 16.0 * (present_lines.len() as f32);
        col_h += 32.0; // `analyzeContext` (`32×32` rounded-4 clip thumbnails row)
    }
    if show_detecting {
        col_h += 12.0 + 16.0 * (detecting_lines.len() as f32);
    }
    if show_tags {
        let fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
        let bg = Color32::from_rgb(0x2E, 0x31, 0x33);
        let mut cur_x = 0.0_f32;
        tag_rows = 1;
        for tag in GLOBAL_QUALITY_TAGS {
            let pill_w = (cleartype_text.measure_width(ui, tag, 10.0, CtWeight::Regular, fg, bg)
                + 12.0)
                .round();
            if cur_x > 0.0 && cur_x + pill_w > settings_w {
                tag_rows += 1;
                cur_x = pill_w + 4.0;
            } else {
                cur_x += pill_w + 4.0;
            }
        }
        col_h += (tag_rows as f32) * 20.0 + ((tag_rows.saturating_sub(1)) as f32) * 4.0;
    }
    let mut total_h = col_h + 8.0;
    if progress_pct < 30.0 {
        total_h += 4.0;
    }
    GlobalQualityAnalyzeLayout {
        has_thumbs,
        present_lines,
        detecting_lines,
        show_tags,
        tag_rows,
        total_h,
    }
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityPanel.qml:52-282` `analyzeComponent`:
/// live step spinners, checking/checked copy, clickable `32×32` rounded-4 clip thumbnail strip
/// (`imageListModel`), feature-selection copy, and `["Enhance quality", "Stabilize", "Optical flow"]`
/// tag pills (`progress > 60`).
#[allow(clippy::too_many_arguments)]
fn paint_global_quality_analyze(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    quality_status: &mut GlobalQualityUiStatus,
    layout: &GlobalQualityAnalyzeLayout,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);
    let top_y = (card_rect.min.y + 40.0).round();
    let p = quality_status.progress_pct.clamp(0.0, 100.0);
    let now = ui.input(|i| i.time);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    // Top `1px` `Line_Level2` divider at `leftMargin: 44, rightMargin: 12`.
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(settings_left, top_y), Vec2::new(settings_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let icon_cx = (card_rect.min.x + 2.0 + 21.0).round();
    let active_fg = Color32::from_rgb(0xB0, 0xFB, 0xFE);
    let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
    let mut cur_y = top_y;

    if layout.has_thumbs {
        // Step 1 loading icon (`topMargin: 6`, `20×20`).
        let step1_state = if p <= 0.0 {
            0
        } else if p < 30.0 {
            1
        } else {
            2
        };
        let step1_cy = (top_y + 6.0 + 10.0).round();
        paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step1_cy), step1_state, now);

        // `1px` vertical `Line_Level2` connector (`height: 20 + 16 * presentText.lineCount`).
        let conn_y0 = (step1_cy + 11.0).round();
        let conn_h = 20.0 + 16.0 * (layout.present_lines.len() as f32);
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(icon_cx, conn_y0), Vec2::new(1.0, conn_h)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
        );

        // Step 1 checking/checked text (`height: 12 + 16 * lineCount`).
        let t1_fg = if p > 0.0 && p < 30.0 { active_fg } else { muted_fg };
        let t1_box_h = 12.0 + 16.0 * (layout.present_lines.len() as f32);
        let t1_start_y = cur_y + 6.0;
        for (i, line) in layout.present_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(settings_left, (t1_start_y + 8.0 + (i as f32) * 16.0).round()),
                line,
                11.5,
                CtWeight::Medium,
                t1_fg,
                blend_bg,
            );
        }
        cur_y += t1_box_h;

        // `32px` row of `32×32` rounded-4 clip thumbnails (`spacing: 2`), clickable to jump playhead.
        let max_thumbs = (((settings_w + 2.0) / 34.0).floor() as usize).max(1);
        let mut tx = settings_left;
        let ty = cur_y.round();
        for (ti, thumb) in quality_status.clip_thumbs.iter().take(max_thumbs).enumerate() {
            let tr = Rect::from_min_size(Pos2::new(tx, ty), Vec2::splat(32.0));
            let hit = tr.intersect(body_rect);
            let resp = if hit.is_positive() {
                ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_proj_ge_quality_thumb", ti)),
                    Sense::click(),
                )
            } else {
                ui.interact(
                    Rect::NOTHING,
                    egui::Id::NULL.with(("ed_proj_ge_quality_thumb", ti)),
                    Sense::hover(),
                )
            };
            if let Some(ref tex) = thumb.texture {
                ui.painter().image(tex.id(), tr, uv, Color32::WHITE);
            } else {
                ui.painter().rect_filled(tr, CornerRadius::same(4), Color32::from_rgb(0x2B, 0x3D, 0x42));
                cleartype_text.paint_center_w(
                    ui,
                    tr.center().round(),
                    "HD",
                    10.0,
                    CtWeight::SemiBold,
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 160),
                    Color32::from_rgb(0x2B, 0x3D, 0x42),
                );
            }
            let border_c = if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28)
            };
            ui.painter().rect_stroke(
                tr,
                CornerRadius::same(4),
                Stroke::new(1.0, border_c),
                StrokeKind::Inside,
            );
            if resp.clicked() {
                quality_status.jump_to_clip_id = Some(thumb.clip_id);
            }
            tx += 34.0;
        }
        cur_y += 32.0;

        // Step 2 loading icon (visible when `progress >= 30`).
        if p >= 30.0 {
            let step2_cy = (conn_y0 + conn_h + 11.0).round();
            let step2_state = if p < 100.0 { 1 } else { 2 };
            paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step2_cy), step2_state, now);
        }
    } else {
        // No clip thumbnails: single spinning `runloading` icon while `< 100`.
        let step_cy = (top_y + 6.0 + 10.0).round();
        let state = if p < 100.0 { 1 } else { 2 };
        paint_voice_loading_icon(ui.painter(), Pos2::new(icon_cx, step_cy), state, now);
    }

    // Text 2: `"Selected the most suitable features from the options below. Applying them now…"`.
    if !layout.detecting_lines.is_empty() {
        let t2_fg = if p < 100.0 { active_fg } else { muted_fg };
        let t2_box_h = 12.0 + 16.0 * (layout.detecting_lines.len() as f32);
        let t2_start_y = cur_y + 6.0;
        for (i, line) in layout.detecting_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(settings_left, (t2_start_y + 8.0 + (i as f32) * 16.0).round()),
                line,
                11.5,
                CtWeight::Medium,
                t2_fg,
                blend_bg,
            );
        }
        cur_y += t2_box_h;
    }

    // `Flow` of `20px` rounded-4 bordered tag pills (`visible: progress > 60`).
    if layout.show_tags && layout.tag_rows > 0 {
        let mut px = settings_left;
        let mut py = cur_y.round();
        for tag in GLOBAL_QUALITY_TAGS {
            let tw =
                cleartype_text.measure_width(ui, tag, 10.0, CtWeight::Regular, muted_fg, blend_bg);
            let pill_w = (tw + 12.0).round();
            if px > settings_left && (px + pill_w) > settings_right + 1.0 {
                px = settings_left;
                py += 24.0;
            }
            let pill_r = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pill_w, 20.0));
            ui.painter().rect_stroke(
                pill_r,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 31)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                pill_r.center().round(),
                tag,
                10.0,
                CtWeight::Regular,
                muted_fg,
                blend_bg,
            );
            px += pill_w + 4.0;
        }
    }

    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// Paints CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityPanel.qml` expanded banner
/// (`showModified: checked && (modified || failed) && progress >= 100`, `showSettings: false`):
/// renders either `"Project has been modified. Apply"` or `"Couldn't apply to some clips. Retry."`.
#[allow(clippy::too_many_arguments)]
fn paint_global_quality_modified_banner(
    ui: &mut egui::Ui,
    card_rect: Rect,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    quality_status: &mut GlobalQualityUiStatus,
    banner_lines: usize,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let settings_left = (card_rect.min.x + 44.0).round();
    let settings_right = (card_rect.max.x - 12.0).round();
    let settings_w = (settings_right - settings_left).max(60.0);
    let blend_bg = Color32::from_rgb(0x2E, 0x31, 0x33);

    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(settings_left, (card_rect.min.y + 40.0).round()),
            Vec2::new(settings_w, 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 21),
    );

    let row_top = (card_rect.min.y + 49.0).round();
    let muted_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128);
    let link_base_fg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xD9);
    let (prefix, link_txt, suffix, link_id_str) = if quality_status.has_failed {
        (
            GLOBAL_VOLUME_FAILED_PREFIX,
            GLOBAL_VOLUME_FAILED_RETRY,
            GLOBAL_VOLUME_FAILED_SUFFIX,
            "ed_proj_ge_quality_retry_link",
        )
    } else {
        (
            GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX,
            GLOBAL_AUTO_ADJUST_MODIFIED_APPLY,
            "",
            "ed_proj_ge_quality_apply_link",
        )
    };

    let prefix_w =
        cleartype_text.measure_width(ui, prefix, 11.0, CtWeight::Regular, muted_fg, blend_bg);
    let link_w =
        cleartype_text.measure_width(ui, link_txt, 11.0, CtWeight::Medium, link_base_fg, blend_bg);
    let line1_cy = (row_top + 7.5).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(settings_left, line1_cy),
        prefix,
        11.0,
        CtWeight::Regular,
        muted_fg,
        blend_bg,
    );
    let (link_x, link_cy) = if banner_lines <= 1 {
        ((settings_left + prefix_w).round(), line1_cy)
    } else {
        (settings_left, (line1_cy + 15.0).round())
    };
    let link_rect = Rect::from_min_size(
        Pos2::new(link_x - 2.0, link_cy - 8.0),
        Vec2::new((link_w + 4.0).round(), 16.0),
    );
    let link_hit = link_rect.intersect(body_rect);
    let link_resp = if link_hit.is_positive() {
        ui.interact(link_hit, egui::Id::NULL.with(link_id_str), Sense::click())
    } else {
        ui.interact(Rect::NOTHING, egui::Id::NULL.with(link_id_str), Sense::hover())
    };
    let link_fg = if link_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        link_base_fg
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(link_x, link_cy),
        link_txt,
        11.0,
        CtWeight::Medium,
        link_fg,
        blend_bg,
    );
    if !suffix.is_empty() {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((link_x + link_w).round(), link_cy),
            suffix,
            11.0,
            CtWeight::Regular,
            muted_fg,
            blend_bg,
        );
    }
    if link_resp.clicked() {
        quality_status.retry_clicked = true;
        let _ = state.apply_global_enhance_quality();
        quality_status.quality_changed = true;
        ui.ctx().request_repaint();
    }
}

/// Renders CapCut `10.2.0.4372` `FunctionAssistantGuideWindow.qml` (`182px` total = `176px`
/// `#3B3B3B` rounded-8 card + `6×12` right-pointing `polygon.svg` pointer, `172×96` rounded-8
/// animated preview + exact `en.po` hovertip).
fn paint_global_edit_guide_window(
    ui: &egui::Ui,
    guide_kind: u8,
    panel_rect: Rect,
    anchor_row: Rect,
    anim_secs: f64,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let (area_key, text_lines): (&str, [&str; 2]) = match guide_kind {
        1 => {
            debug_assert_eq!(
                GLOBAL_COLOR_MATCH_HOVERTIP,
                "Make colors consistent across all clips in one click"
            );
            (
                "ed_proj_color_match_guide_window",
                ["Make colors consistent", "across all clips in one click"],
            )
        }
        2 => {
            debug_assert_eq!(
                GLOBAL_VOLUME_HOVERTIP,
                "Adjust all clips to the same loudness in one click"
            );
            (
                "ed_proj_volume_guide_window",
                ["Adjust all clips to the same", "loudness in one click"],
            )
        }
        3 => {
            debug_assert_eq!(
                GLOBAL_VOICE_HOVERTIP,
                "Enhance voices in all clips with one click"
            );
            (
                "ed_proj_voice_guide_window",
                ["Enhance voices in all clips", "with one click"],
            )
        }
        4 => {
            debug_assert_eq!(
                GLOBAL_QUALITY_HOVERTIP,
                "Enhance the quality of all clips in one click"
            );
            (
                "ed_proj_quality_guide_window",
                ["Enhance the quality of all clips", "in one click"],
            )
        }
        _ => {
            debug_assert_eq!(
                GLOBAL_AUTO_ADJUST_HOVERTIP,
                "Enhance colors for all clips in one click"
            );
            (
                "ed_proj_auto_adj_guide_window",
                ["Enhance colors for all clips", "in one click"],
            )
        }
    };
    let total_w = 182.0_f32;
    let card_w = 176.0_f32;
    let preview_w = 172.0_f32;
    let preview_h = 96.0_f32;
    let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    let text_fg = rgb(EditorPalette::TEXT_PRIMARY);
    let text_h = (text_lines.len() as f32) * 16.0;
    let card_h = preview_h + text_h + 18.0;

    let bounds = ui.ctx().content_rect();
    let x = (panel_rect.min.x - total_w - 6.0)
        .clamp(bounds.min.x + 4.0, (bounds.max.x - total_w - 4.0).max(bounds.min.x + 4.0))
        .round();
    let y = (anchor_row.center().y - card_h * 0.5)
        .clamp(bounds.min.y + 4.0, (bounds.max.y - card_h - 4.0).max(bounds.min.y + 4.0))
        .round();

    egui::Area::new(egui::Id::NULL.with(area_key))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(x, y))
        .movable(false)
        .constrain(false)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (full_r, _) = ui.allocate_exact_size(Vec2::new(total_w, card_h), Sense::hover());
            let card_r = Rect::from_min_size(full_r.min, Vec2::new(card_w, card_h));
            let shadow = egui::Shadow {
                offset: [0, 4],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            };
            ui.painter().add(shadow.as_shape(card_r, CornerRadius::same(8)));
            ui.painter().rect_filled(card_r, CornerRadius::same(8), card_bg);

            // Right-pointing `6×12` pointer (`polygon.svg`) vertically centered on the card.
            let py = card_r.center().y.round();
            let px = card_r.max.x;
            ui.painter().add(Shape::convex_polygon(
                vec![
                    Pos2::new(px, py - 6.0),
                    Pos2::new(px + 6.0, py),
                    Pos2::new(px, py + 6.0),
                ],
                card_bg,
                Stroke::NONE,
            ));

            // `172×96` animated preview (`topMargin: 2, leftMargin: 2`).
            let img_r = Rect::from_min_size(
                Pos2::new((card_r.min.x + 2.0).round(), (card_r.min.y + 2.0).round()),
                Vec2::new(preview_w, preview_h),
            );
            if guide_kind == 3 {
                let bg_tex = resolve_global_voice_guide_bg_texture(ui.ctx());
                ui.painter().image(
                    bg_tex.id(),
                    img_r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                // Glowing cyan-to-magenta voice waveform pill (`enhance_voice.webp`) at bottom center.
                let pill_w = 108.0_f32;
                let pill_h = 22.0_f32;
                let pill_r = Rect::from_min_size(
                    Pos2::new(
                        (img_r.center().x - pill_w * 0.5).round(),
                        (img_r.max.y - pill_h - 6.0).round(),
                    ),
                    Vec2::new(pill_w, pill_h),
                );
                ui.painter().rect_filled(
                    pill_r.expand(2.0),
                    CornerRadius::same(7),
                    Color32::from_rgba_unmultiplied(0xC0, 0x58, 0xE8, 72),
                );
                // Two-stop cyan -> magenta pill base
                let left_pill = Rect::from_min_max(pill_r.min, Pos2::new(pill_r.center().x, pill_r.max.y));
                let right_pill = Rect::from_min_max(Pos2::new(pill_r.center().x, pill_r.min.y), pill_r.max);
                ui.painter().rect_filled(
                    left_pill,
                    CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 },
                    Color32::from_rgba_unmultiplied(0x2E, 0xC8, 0xE8, 212),
                );
                ui.painter().rect_filled(
                    right_pill,
                    CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 },
                    Color32::from_rgba_unmultiplied(0xB8, 0x56, 0xE6, 212),
                );
                ui.painter().rect_stroke(
                    pill_r,
                    CornerRadius::same(6),
                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(0xD8, 0xF4, 0xFF, 235)),
                    StrokeKind::Inside,
                );
                // Smoothly animate noisy background spikes -> clean crisp centered vocal wave.
                let clean_t = (0.5 - 0.5 * (anim_secs * 1.9).cos() as f32).clamp(0.0, 1.0);
                let noisy: [f32; 22] = [
                    0.46, 0.34, 0.52, 0.38, 0.62, 0.44, 0.72, 0.56, 0.88, 0.70, 0.94,
                    0.78, 0.64, 0.48, 0.54, 0.36, 0.44, 0.50, 0.38, 0.46, 0.32, 0.40,
                ];
                let clean: [f32; 22] = [
                    0.10, 0.12, 0.14, 0.18, 0.34, 0.54, 0.78, 0.90, 0.66, 0.84, 0.96,
                    0.76, 0.88, 0.62, 0.42, 0.24, 0.14, 0.12, 0.10, 0.10, 0.10, 0.10,
                ];
                let bar_count = noisy.len();
                let inner_x0 = pill_r.min.x + 8.0;
                let inner_w = pill_r.width() - 16.0;
                let step_x = inner_w / (bar_count.saturating_sub(1).max(1) as f32);
                let cy = pill_r.center().y;
                for bi in 0..bar_count {
                    let amp = noisy[bi] + (clean[bi] - noisy[bi]) * clean_t;
                    let half_h = (amp * 7.5).max(1.2);
                    let bx = (inner_x0 + (bi as f32) * step_x).round();
                    ui.painter().line_segment(
                        [Pos2::new(bx, cy - half_h), Pos2::new(bx, cy + half_h)],
                        Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 240)),
                    );
                }
            } else if guide_kind == 2 {
                let bg_tex = resolve_global_volume_guide_bg_texture(ui.ctx());
                ui.painter().image(
                    bg_tex.id(),
                    img_r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                // Glowing cyan-to-periwinkle audio loudness pill (`loudness.webp`) at bottom center.
                let pill_w = 108.0_f32;
                let pill_h = 22.0_f32;
                let pill_r = Rect::from_min_size(
                    Pos2::new(
                        (img_r.center().x - pill_w * 0.5).round(),
                        (img_r.max.y - pill_h - 6.0).round(),
                    ),
                    Vec2::new(pill_w, pill_h),
                );
                ui.painter().rect_filled(
                    pill_r.expand(2.0),
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(0x32, 0xD8, 0xF5, 72),
                );
                ui.painter().rect(
                    pill_r,
                    CornerRadius::same(5),
                    Color32::from_rgba_unmultiplied(0x32, 0xB8, 0xE6, 208),
                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(0x9C, 0xF0, 0xFF, 235)),
                    StrokeKind::Inside,
                );
                // Smoothly animate uneven waveform spikes -> uniform balanced loudness bars.
                let level_t = (0.5 - 0.5 * (anim_secs * 1.9).cos() as f32).clamp(0.0, 1.0);
                let uneven: [f32; 22] = [
                    0.22, 0.40, 0.88, 0.96, 0.64, 0.28, 0.16, 0.20, 0.18, 0.32, 0.92,
                    0.82, 0.45, 0.18, 0.14, 0.22, 0.38, 0.84, 0.94, 0.56, 0.26, 0.20,
                ];
                let bar_count = uneven.len();
                let inner_x0 = pill_r.min.x + 8.0;
                let inner_w = pill_r.width() - 16.0;
                let step_x = inner_w / (bar_count.saturating_sub(1).max(1) as f32);
                let cy = pill_r.center().y;
                for (bi, &raw_amp) in uneven.iter().enumerate() {
                    let target_amp = 0.54 + 0.08 * ((bi as f32 * 0.9).sin());
                    let amp = raw_amp + (target_amp - raw_amp) * level_t;
                    let half_h = (amp * 7.5).max(1.5);
                    let bx = (inner_x0 + (bi as f32) * step_x).round();
                    ui.painter().line_segment(
                        [Pos2::new(bx, cy - half_h), Pos2::new(bx, cy + half_h)],
                        Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 235)),
                    );
                }
            } else {
                let textures = if guide_kind == 4 {
                    resolve_global_quality_guide_textures(ui.ctx())
                } else if guide_kind == 1 {
                    resolve_global_color_match_guide_textures(ui.ctx())
                } else {
                    resolve_global_auto_adjust_guide_textures(ui.ctx())
                };
                let split_t = (0.5 + 0.36 * (anim_secs * 1.6).sin() as f32).clamp(0.12, 0.88);
                let split_x = (img_r.min.x + img_r.width() * split_t).round();
                let left_r = Rect::from_min_max(img_r.min, Pos2::new(split_x, img_r.max.y));
                let right_r = Rect::from_min_max(Pos2::new(split_x, img_r.min.y), img_r.max);
                ui.painter().image(
                    textures.before.id(),
                    left_r,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(split_t, 1.0)),
                    Color32::WHITE,
                );
                ui.painter().image(
                    textures.after.id(),
                    right_r,
                    Rect::from_min_max(Pos2::new(split_t, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui.painter().line_segment(
                    [Pos2::new(split_x, img_r.min.y + 2.0), Pos2::new(split_x, img_r.max.y - 2.0)],
                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 220)),
                );
            }

            // `guideText`: `LVFont.SubtitleMedium12`, `White0_Text_Primary`, `top: player_image.bottom + 8`.
            for (li, line) in text_lines.iter().enumerate() {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(
                        (card_r.min.x + 8.0).round(),
                        (img_r.max.y + 16.0 + (li as f32) * 16.0).round(),
                    ),
                    line,
                    12.0,
                    CtWeight::Medium,
                    text_fg,
                    card_bg,
                );
            }
        });
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// Renders CapCut `10.2.0.4372`'s `"Remove color adjustments?"` confirmation dialog
/// (`VECreator.dll @ 0x183e92726..0x183e92908`: `pc_recommend_undo_auto_adjust_title`,
/// `pc_recommend_undo_auto_adjust_info`, `pc_recommend_undo_auto_adjust_btn`,
/// `pc_recommend_undo_auto_adjust_cancel`).
pub fn show_global_auto_adjust_remove_modal(
    ui: &egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let open_id = egui::Id::NULL.with(GLOBAL_AUTO_ADJUST_REMOVE_MODAL_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return;
    }

    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_proj_auto_adj_remove_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 280.0_f32;
    let modal_h = 202.0_f32;
    let modal_pos = Pos2::new(
        (full.center().x - modal_w * 0.5).round(),
        (full.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x32, 0x33, 0x33);
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_proj_auto_adj_remove_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter().image(
                editor_icons.export_warning_badge.id(),
                icon_rect,
                uv,
                Color32::WHITE,
            );

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 20.0).round()),
                GLOBAL_AUTO_ADJUST_UNDO_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            debug_assert_eq!(
                GLOBAL_AUTO_ADJUST_UNDO_BODY,
                "Color adjustments that were applied automatically will be removed."
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 44.0).round()),
                "Color adjustments that were applied",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 58.0).round()),
                "automatically will be removed.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            let btn_w = 120.0_f32;
            let btn_h = 24.0_f32;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_proj_auto_adj_remove_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                GLOBAL_AUTO_ADJUST_UNDO_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_proj_auto_adj_remove_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter().rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                GLOBAL_AUTO_ADJUST_UNDO_CANCEL,
                11.5,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let _ = state.remove_global_auto_adjust();
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    } else if cancel {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    }
}

/// Renders CapCut `10.2.0.4372`'s `"Remove color adjustments?"` confirmation dialog for
/// `Make colors consistent` (`VECreator.dll @ 0x183e9ad2e..0x183e9ae5a`:
/// `pc_recommend_undo_color_match_title`, `pc_recommend_undo_color_match_info`,
/// `pc_recommend_undo_color_match_btn`, `pc_recommend_undo_color_match_cancel`).
pub fn show_global_color_match_remove_modal(
    ui: &egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let open_id = egui::Id::NULL.with(GLOBAL_COLOR_MATCH_REMOVE_MODAL_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return;
    }

    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_proj_cm_remove_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 280.0_f32;
    let modal_h = 202.0_f32;
    let modal_pos = Pos2::new(
        (full.center().x - modal_w * 0.5).round(),
        (full.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x32, 0x33, 0x33);
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_proj_cm_remove_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter().image(
                editor_icons.export_warning_badge.id(),
                icon_rect,
                uv,
                Color32::WHITE,
            );

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 20.0).round()),
                GLOBAL_COLOR_MATCH_UNDO_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            debug_assert_eq!(
                GLOBAL_COLOR_MATCH_UNDO_BODY,
                "Color adjustments applied to all clips will be removed."
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 44.0).round()),
                "Color adjustments applied to all clips",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 58.0).round()),
                "will be removed.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            let btn_w = 120.0_f32;
            let btn_h = 24.0_f32;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_proj_cm_remove_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                GLOBAL_COLOR_MATCH_UNDO_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_proj_cm_remove_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter().rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                GLOBAL_COLOR_MATCH_UNDO_CANCEL,
                11.5,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let _ = state.remove_global_color_match();
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    } else if cancel {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    }
}

/// Renders CapCut `10.2.0.4372`'s `"Remove audio adjustments?"` confirmation dialog for
/// `Make volume consistent` (`VECreator.dll @ 0x183eb37e2..0x183eb3b38`:
/// `pc_recommend_undo_volume_title`, `pc_recommend_undo_volume_info`,
/// `pc_recommend_undo_volume_btn`, `pc_recommend_undo_volume_cancel`).
///
/// Returns `true` when the user confirms `"Remove"` and audio adjustments were removed.
pub fn show_global_volume_remove_modal(
    ui: &egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let open_id = egui::Id::NULL.with(GLOBAL_VOLUME_REMOVE_MODAL_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return false;
    }

    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_proj_vol_remove_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 280.0_f32;
    let modal_h = 216.0_f32;
    let modal_pos = Pos2::new(
        (full.center().x - modal_w * 0.5).round(),
        (full.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x32, 0x33, 0x33);
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_proj_vol_remove_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter().image(
                editor_icons.export_warning_badge.id(),
                icon_rect,
                uv,
                Color32::WHITE,
            );

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 20.0).round()),
                GLOBAL_VOLUME_UNDO_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            debug_assert_eq!(
                GLOBAL_VOLUME_UNDO_BODY,
                "Loudness normalization and noise reduction that were applied automatically will be removed."
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 44.0).round()),
                "Loudness normalization and noise",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 58.0).round()),
                "reduction that were applied",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 72.0).round()),
                "automatically will be removed.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            let btn_w = 120.0_f32;
            let btn_h = 24.0_f32;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_proj_vol_remove_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                GLOBAL_VOLUME_UNDO_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_proj_vol_remove_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter().rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                GLOBAL_VOLUME_UNDO_CANCEL,
                11.5,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let removed = state.remove_global_volume_consistent();
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
        return removed;
    } else if cancel {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    }
    false
}

/// Renders CapCut `10.2.0.4372`'s `"Remove audio adjustments?"` confirmation dialog for
/// `Make voice clearer` (`VECreator.dll @ 0x183e8cdd2..0x183e8cf53`:
/// `pc_recommend_undo_voice_title`, `pc_recommend_undo_voice_info`,
/// `pc_recommend_undo_voice_btn`, `pc_recommend_undo_voice_cancel`).
///
/// Returns `true` when the user confirms `"Remove"` and audio adjustments were removed.
pub fn show_global_voice_remove_modal(
    ui: &egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let open_id = egui::Id::NULL.with(GLOBAL_VOICE_REMOVE_MODAL_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return false;
    }

    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_proj_voice_remove_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 280.0_f32;
    let modal_h = 216.0_f32;
    let modal_pos = Pos2::new(
        (full.center().x - modal_w * 0.5).round(),
        (full.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x32, 0x33, 0x33);
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_proj_voice_remove_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter().image(
                editor_icons.export_warning_badge.id(),
                icon_rect,
                uv,
                Color32::WHITE,
            );

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 20.0).round()),
                GLOBAL_VOICE_UNDO_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            debug_assert_eq!(
                GLOBAL_VOICE_UNDO_BODY,
                "Voice enhancement and noise reduction that were applied automatically will be removed."
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 44.0).round()),
                "Voice enhancement and noise",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 58.0).round()),
                "reduction that were applied",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 72.0).round()),
                "automatically will be removed.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            let btn_w = 120.0_f32;
            let btn_h = 24.0_f32;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_proj_voice_remove_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                GLOBAL_VOICE_UNDO_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_proj_voice_remove_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter().rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                GLOBAL_VOICE_UNDO_CANCEL,
                11.5,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let removed = state.remove_global_enhance_voice();
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
        return removed;
    } else if cancel {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    }
    false
}

/// Renders CapCut `10.2.0.4372`'s `"Remove quality enhancement?"` confirmation dialog for
/// `Make video clearer` (`VECreator.dll @ 0x183e85ee0..0x183e8600c`:
/// `pc_recommend_undo_quality_title`, `pc_recommend_undo_quality_info`,
/// `pc_recommend_undo_quality_btn`, `pc_recommend_undo_quality_cancel`).
///
/// Returns `true` when the user confirms `"Remove"` and quality enhancements were removed.
pub fn show_global_quality_remove_modal(
    ui: &egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let open_id = egui::Id::NULL.with(GLOBAL_QUALITY_REMOVE_MODAL_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return false;
    }

    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_proj_quality_remove_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(full.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 280.0_f32;
    let modal_h = 202.0_f32;
    let modal_pos = Pos2::new(
        (full.center().x - modal_w * 0.5).round(),
        (full.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x32, 0x33, 0x33);
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    egui::Area::new(egui::Id::NULL.with("ed_proj_quality_remove_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .movable(false)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            let cx = rect.center().x.round();
            let icon_rect = Rect::from_min_size(
                Pos2::new((cx - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            ui.painter().image(
                editor_icons.export_warning_badge.id(),
                icon_rect,
                uv,
                Color32::WHITE,
            );

            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 20.0).round()),
                GLOBAL_QUALITY_UNDO_TITLE,
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            debug_assert_eq!(
                GLOBAL_QUALITY_UNDO_BODY,
                "Quality enhancement that were applied automatically will be removed."
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 44.0).round()),
                "Quality enhancement that were",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 58.0).round()),
                "applied automatically will be removed.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            let btn_w = 120.0_f32;
            let btn_h = 24.0_f32;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("ed_proj_quality_remove_confirm_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.is_pointer_button_down_on() {
                rgb(EditorPalette::BRAND_CYAN_PRESSED)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(ok_rect.center().x.round(), (ok_rect.center().y - 0.5).round()),
                GLOBAL_QUALITY_UNDO_CONFIRM,
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_proj_quality_remove_cancel_btn"),
                Sense::click(),
            );
            let can_bg = if can_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter().rect_filled(can_rect, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(can_rect.center().x.round(), (can_rect.center().y - 0.5).round()),
                GLOBAL_QUALITY_UNDO_CANCEL,
                11.5,
                CtWeight::Medium,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let removed = state.remove_global_enhance_quality();
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
        return removed;
    } else if cancel {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        ui.ctx().request_repaint();
    }
    false
}


/// Persists the selected color-match reference frame or local image to CapCut's exact
/// `%1\color_match_%2.png` filename pattern inside the draft folder (or temp cache when unsaved).
fn save_color_match_reference_png(
    state: &EditorWorkspaceState,
    ui_state: &mut crate::editor::EditorUiState,
    active_tab: usize,
    sample_secs: f64,
    target_clip: Option<&TimelineClip>,
    target_asset: Option<&capcut_core::editor::ImportedMediaAsset>,
    local_path: &str,
) -> Option<String> {
    let base_dir = if let Some(ref folder) = state.draft_folder_name
        && !state.details.projects_root.is_empty()
        && std::path::Path::new(&state.details.projects_root).is_dir()
    {
        std::path::Path::new(&state.details.projects_root).join(folder)
    } else {
        std::env::temp_dir().join("alurstudio_color_match")
    };
    let _ = std::fs::create_dir_all(&base_dir);
    let ts_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1u128, |d| d.as_millis());
    let dst_png = base_dir.join(format!("color_match_{ts_ms}.png"));

    let mut rgba_payload: Option<(u32, u32, Vec<u8>)> = None;
    if active_tab == 1 {
        let p = std::path::Path::new(local_path);
        if p.is_file() {
            if let Some(frame) = media::decode_video_frame_at(p, 0.0, None) {
                rgba_payload = Some((frame.width, frame.height, frame.rgba));
            } else if std::fs::copy(p, &dst_png).is_ok() {
                return Some(dst_png.to_string_lossy().replace('\\', "/"));
            }
        }
    } else if let (Some(clip), Some(asset)) = (target_clip, target_asset) {
        let src_t = (clip.trim_in_secs + (sample_secs - clip.start_secs).max(0.0))
            .clamp(0.0, asset.duration_secs.max(0.05));
        if asset.kind == MediaAssetKind::Photo {
            if let Some(img) = ui_state.media_photo_images.get(&asset.id) {
                let [w, h] = img.resolution();
                rgba_payload = Some((w as u32, h as u32, img.as_raw().to_vec()));
            }
        } else if let Some((cache_gen, frame_idx)) =
            ui_state.scrub_cache.lookup_nearest_key(asset.id, src_t, 2.0)
            && let Some(img) = ui_state.scrub_cache.frame_image(asset.id, cache_gen, frame_idx)
        {
            let [w, h] = img.resolution();
            rgba_payload = Some((w as u32, h as u32, img.as_raw().to_vec()));
        }
        if rgba_payload.is_none()
            && let Some((_, _, img)) = ui_state.timeline_clip_images.get(&clip.id)
        {
            let [w, h] = img.resolution();
            rgba_payload = Some((w as u32, h as u32, img.as_raw().to_vec()));
        }
        if rgba_payload.is_none() {
            let p = std::path::Path::new(&asset.path);
            if p.is_file()
                && let Some(frame) = media::decode_video_frame_at(p, src_t, None)
                    .or_else(|| media::decode_video_frame_at(p, 0.0, None))
            {
                rgba_payload = Some((frame.width, frame.height, frame.rgba));
            }
        }
    }

    // Deterministic synthetic warm-reference fallback when media path is offline/headless-test.
    let (w, h, rgba) = rgba_payload.unwrap_or_else(|| {
        let (fw, fh) = (64usize, 36usize);
        let mut buf = vec![0u8; fw * fh * 4];
        for y in 0..fh {
            let fy = y as f32 / (fh - 1) as f32;
            for x in 0..fw {
                let fx = x as f32 / (fw - 1) as f32;
                let p = (y * fw + x) * 4;
                buf[p] = (180.0 + 48.0 * fx) as u8;
                buf[p + 1] = (140.0 + 40.0 * (1.0 - fy)) as u8;
                buf[p + 2] = (92.0 + 36.0 * fy) as u8;
                buf[p + 3] = 255;
            }
        }
        (fw as u32, fh as u32, buf)
    });

    if crate::editor::write_rgba_png(&dst_png, w, h, &rgba) {
        Some(dst_png.to_string_lossy().replace('\\', "/"))
    } else {
        None
    }
}

/// Renders CapCut's `Select source frame` modal dialog triggered by
/// `Project > Global edits > Make colors consistent` or `Video > Adjust > Color match`.
#[allow(clippy::too_many_arguments)]
pub fn show_select_source_frame_dialog(
    ui: &mut egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut crate::editor::EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<String> {
    let open_id = egui::Id::NULL.with(SELECT_SOURCE_FRAME_OPEN_ID);
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return None;
    }

    let clip_mode_id = egui::Id::NULL.with(SELECT_SOURCE_FRAME_CLIP_MODE_ID);
    let clip_mode = ui.ctx().data(|d| d.get_temp::<bool>(clip_mode_id)).unwrap_or(false);
    let tab_id = egui::Id::NULL.with("ed_proj_src_frame_tab");
    let t_id = egui::Id::NULL.with("ed_proj_src_frame_t");
    let tex_id = egui::Id::NULL.with("ed_proj_src_frame_tex");
    let tex_key_id = egui::Id::NULL.with("ed_proj_src_frame_tex_key");
    let local_path_id = egui::Id::NULL.with("ed_proj_src_frame_local_path");
    let local_tex_id = egui::Id::NULL.with("ed_proj_src_frame_local_tex");
    let local_res_id = egui::Id::NULL.with("ed_proj_src_frame_local_res");

    let mut active_tab = ui.ctx().data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
    let mut t = ui.ctx().data(|d| d.get_temp::<f32>(t_id)).unwrap_or(0.25).clamp(0.0, 1.0);
    let mut local_path = ui
        .ctx()
        .data(|d| d.get_temp::<String>(local_path_id))
        .unwrap_or_default();
    let mut toast_out: Option<String> = None;

    type PendingLocalSlot =
        std::sync::Arc<std::sync::Mutex<Option<(String, Option<egui::ColorImage>)>>>;
    let pending_slot: PendingLocalSlot = ui
        .ctx()
        .data(|d| d.get_temp::<PendingLocalSlot>(local_res_id))
        .unwrap_or_else(|| {
            let arc = std::sync::Arc::new(std::sync::Mutex::new(None));
            ui.ctx().data_mut(|d| d.insert_temp(local_res_id, arc.clone()));
            arc
        });
    if let Ok(mut guard) = pending_slot.try_lock() {
        if let Some((picked_path, maybe_img)) = guard.take() {
            local_path = picked_path.clone();
            ui.ctx()
                .data_mut(|d| d.insert_temp(local_path_id, picked_path));
            if let Some(img) = maybe_img {
                let handle = ui.ctx().load_texture(
                    "ed_proj_src_frame_local_preview",
                    img,
                    egui::TextureOptions::LINEAR,
                );
                ui.ctx().data_mut(|d| d.insert_temp(local_tex_id, handle));
            }
        }
    }

    let total_dur = state.timeline_duration_secs().max(0.05);
    let timeline_sample_secs = (f64::from(t) * total_dur).clamp(0.0, (total_dur - 0.005).max(0.0));
    let target_clip = state
        .timeline_clips
        .iter()
        .filter(|c| {
            !c.disabled
                && matches!(
                    state.effective_clip_kind(c),
                    Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                )
        })
        .filter(|c| c.start_secs <= timeline_sample_secs && timeline_sample_secs <= c.end_secs())
        .max_by_key(|c| c.track_index)
        .or_else(|| {
            state
                .timeline_clips
                .iter()
                .filter(|c| {
                    !c.disabled
                        && matches!(
                            state.effective_clip_kind(c),
                            Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                        )
                })
                .min_by(|a, b| {
                    a.start_secs
                        .partial_cmp(&b.start_secs)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        })
        .cloned();
    let target_asset = target_clip
        .as_ref()
        .and_then(|c| state.media_by_id(c.media_id))
        .cloned();

    if let (Some(clip), Some(asset)) = (target_clip.as_ref(), target_asset.as_ref()) {
        if asset.kind == MediaAssetKind::Video {
            ui_state.scrub_cache.ensure_cached(
                asset,
                (asset.width.clamp(240, 720), asset.height.clamp(240, 720)),
                ui.ctx().clone(),
            );
            let sample_secs = (clip.trim_in_secs
                + (timeline_sample_secs - clip.start_secs).clamp(0.0, clip.duration_secs()))
            .clamp(0.0, asset.duration_secs.max(0.05));
            if let Some((cache_gen, frame_idx)) =
                ui_state.scrub_cache.lookup_nearest_key(asset.id, sample_secs, 2.0)
            {
                let prev_key = ui.ctx().data(|d| d.get_temp::<(u64, u64, usize)>(tex_key_id));
                if prev_key != Some((asset.id, cache_gen, frame_idx)) {
                    if let Some(img) = ui_state.scrub_cache.frame_image(asset.id, cache_gen, frame_idx) {
                        let existing: Option<egui::TextureHandle> =
                            ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(tex_id));
                        let handle = match existing {
                            Some(mut h) => {
                                h.set(img, egui::TextureOptions::LINEAR);
                                h
                            }
                            None => ui.ctx().load_texture(
                                "ed_proj_src_frame_preview",
                                img,
                                egui::TextureOptions::LINEAR,
                            ),
                        };
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(tex_id, handle);
                            d.insert_temp(tex_key_id, (asset.id, cache_gen, frame_idx));
                        });
                    }
                }
            }
        } else if asset.kind == MediaAssetKind::Photo {
            let prev_key = ui.ctx().data(|d| d.get_temp::<(u64, u64, usize)>(tex_key_id));
            if prev_key != Some((asset.id, 0, 0)) {
                if let Some(handle) = ui_state.media_textures.get(&asset.id).cloned().or_else(|| {
                    ui_state.media_photo_images.get(&asset.id).map(|img| {
                        ui.ctx().load_texture(
                            "ed_proj_src_frame_preview",
                            (**img).clone(),
                            egui::TextureOptions::LINEAR,
                        )
                    })
                }) {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(tex_id, handle);
                        d.insert_temp(tex_key_id, (asset.id, 0, 0));
                    });
                }
            }
        }
    }

    let modal_w = (full.width() * 0.72).clamp(480.0, 720.0).round();
    let modal_h = (full.height() * 0.80).clamp(420.0, 580.0).round();
    let modal_rect = Rect::from_center_size(full.center().round(), Vec2::new(modal_w, modal_h));
    let modal_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
    let border_c = Color32::from_rgb(0x38, 0x38, 0x3D);
    let div_c = Color32::from_rgb(0x34, 0x34, 0x38);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let ok_enabled = active_tab == 0 || !local_path.is_empty();
    let mut confirm_ok = ok_enabled && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut close_modal = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_select_source_frame_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(full.min)
        .movable(false)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            ui.set_min_size(full.size());
            ui.set_max_size(full.size());

            // 1. Dark backdrop scrim (blocks clicks to panels underneath).
            let scrim_resp = ui.interact(
                full,
                egui::Id::NULL.with("ed_src_frame_scrim"),
                Sense::click(),
            );
            ui.painter().rect_filled(
                full,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
            if scrim_resp.clicked() && !modal_rect.contains(scrim_resp.interact_pointer_pos().unwrap_or_default()) {
                close_modal = true;
            }

            // Consume pointer clicks inside the modal container.
            let _ = ui.interact(
                modal_rect,
                egui::Id::NULL.with("ed_src_frame_card"),
                Sense::click(),
            );
            ui.painter().rect(
                modal_rect,
                CornerRadius::same(10),
                modal_bg,
                Stroke::new(1.0, border_c),
                StrokeKind::Inside,
            );

            // 2. Title header (`Select source frame`).
            let header_h = 44.0;
            let header_rect = Rect::from_min_size(modal_rect.min, Vec2::new(modal_w, header_h));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((header_rect.min.x + 18.0).round(), header_rect.center().y.round()),
                COLOR_MATCH_DIALOG_TITLE,
                13.5,
                CtWeight::Medium,
                Color32::from_rgb(0xEC, 0xEC, 0xF0),
                modal_bg,
            );
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(modal_rect.min.x, header_rect.max.y.round()),
                    Vec2::new(modal_w, 1.0),
                ),
                CornerRadius::ZERO,
                div_c,
            );

            // 3. Bottom footer (`OK` cyan button + `Cancel` dark gray button).
            let footer_h = 52.0;
            let footer_rect = Rect::from_min_size(
                Pos2::new(modal_rect.min.x, (modal_rect.max.y - footer_h).round()),
                Vec2::new(modal_w, footer_h),
            );
            ui.painter().rect_filled(
                Rect::from_min_size(footer_rect.min, Vec2::new(modal_w, 1.0)),
                CornerRadius::ZERO,
                div_c,
            );

            let btn_w = 68.0;
            let btn_h = 26.0;
            let btn_y = (footer_rect.center().y - btn_h * 0.5).round();
            let cancel_r = Rect::from_min_size(
                Pos2::new((footer_rect.max.x - 18.0 - btn_w).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let ok_r = Rect::from_min_size(
                Pos2::new((cancel_r.min.x - 8.0 - btn_w).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let cancel_resp = ui.interact(
                cancel_r,
                egui::Id::NULL.with("ed_src_frame_cancel"),
                Sense::click(),
            );
            let cancel_bg = if cancel_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x4A, 0x4A, 0x50)
            } else {
                Color32::from_rgb(0x3C, 0x3C, 0x41)
            };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(4), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                cancel_r.center().round(),
                "Cancel",
                11.5,
                CtWeight::Regular,
                Color32::from_rgb(0xDC, 0xDC, 0xE2),
                cancel_bg,
            );
            if cancel_resp.clicked() {
                close_modal = true;
            }

            let ok_resp = ui.interact(
                ok_r,
                egui::Id::NULL.with("ed_src_frame_ok"),
                if ok_enabled { Sense::click() } else { Sense::hover() },
            );
            let ok_bg = if !ok_enabled {
                Color32::from_rgb(0x1B, 0x59, 0x5F)
            } else if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x18, 0xD2, 0xDE)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            let ok_fg = if ok_enabled {
                Color32::WHITE
            } else {
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 128)
            };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                ok_r.center().round(),
                "OK",
                11.5,
                CtWeight::SemiBold,
                ok_fg,
                ok_bg,
            );
            if ok_enabled && ok_resp.clicked() {
                confirm_ok = true;
            }

            // 4. Body region between header and footer.
            let body_top = header_rect.max.y + 14.0;
            let body_bot = footer_rect.min.y - 12.0;
            let inner_l = (modal_rect.min.x + 22.0).round();
            let inner_r = (modal_rect.max.x - 22.0).round();
            let inner_w = (inner_r - inner_l).max(160.0);

            let strip_h = 44.0;
            let caption_h = 20.0;
            let pill_h = 26.0;
            let bottom_stack_h = pill_h + 14.0 + strip_h + 8.0 + caption_h;
            let preview_area_h = (body_bot - body_top - bottom_stack_h - 14.0).clamp(140.0, 340.0);
            let preview_box = Rect::from_min_size(
                Pos2::new(inner_l, body_top),
                Vec2::new(inner_w, preview_area_h),
            );

            // Segmented pill: `Select from video | Local`.
            let tab_y = (preview_box.max.y + 14.0).round();
            let w0 = cleartype_text.measure_width(
                ui,
                "Select from video",
                11.0,
                CtWeight::Medium,
                Color32::WHITE,
                modal_bg,
            ) + 20.0;
            let w1 = cleartype_text.measure_width(
                ui,
                "Local",
                11.0,
                CtWeight::Medium,
                Color32::WHITE,
                modal_bg,
            ) + 20.0;
            let pill_total_w = (w0 + w1 + 4.0).round();
            let pill_x = (modal_rect.center().x - pill_total_w * 0.5).round();
            let pill_rect = Rect::from_min_size(Pos2::new(pill_x, tab_y), Vec2::new(pill_total_w, pill_h));
            let pill_bg = Color32::from_rgb(0x1E, 0x1E, 0x21);
            ui.painter().rect_filled(pill_rect, CornerRadius::same(5), pill_bg);
            for (ti, &(lbl, tw)) in [("Select from video", w0), ("Local", w1)].iter().enumerate() {
                let tx = if ti == 0 { pill_rect.min.x + 2.0 } else { pill_rect.min.x + 2.0 + w0 };
                let tr = Rect::from_min_size(Pos2::new(tx.round(), pill_rect.min.y + 2.0), Vec2::new(tw, pill_h - 4.0));
                let tr_resp = ui.interact(tr, egui::Id::NULL.with(("ed_src_frame_tab", ti)), Sense::click());
                if tr_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if tr_resp.clicked() {
                    active_tab = ti;
                    ui.ctx().data_mut(|d| d.insert_temp(tab_id, active_tab));
                }
                let is_on = active_tab == ti;
                let bg = if is_on {
                    let f = Color32::from_rgb(0x46, 0x46, 0x4B);
                    ui.painter().rect_filled(tr, CornerRadius::same(4), f);
                    f
                } else {
                    pill_bg
                };
                let fg = if is_on || tr_resp.hovered() {
                    Color32::from_rgb(0xF0, 0xF0, 0xF4)
                } else {
                    Color32::from_rgb(0xB4, 0xB4, 0xBC)
                };
                cleartype_text.paint_center_w(
                    ui,
                    tr.center().round(),
                    lbl,
                    11.0,
                    if is_on { CtWeight::Medium } else { CtWeight::Regular },
                    fg,
                    bg,
                );
            }

            if active_tab == 0 {
                // Frame preview inside `preview_box` preserving clip aspect ratio.
                let preview_tex: Option<egui::TextureHandle> = ui
                    .ctx()
                    .data(|d| d.get_temp::<egui::TextureHandle>(tex_id))
                    .or_else(|| {
                        target_clip
                            .as_ref()
                            .and_then(|c| ui_state.timeline_clip_textures.get(&c.id).map(|(_, h)| h.clone()))
                    })
                    .or_else(|| {
                        target_asset
                            .as_ref()
                            .and_then(|a| ui_state.media_textures.get(&a.id).cloned())
                    })
                    .or_else(|| ui_state.player_live_texture.as_ref().map(|(_, h)| h.clone()));

                let (src_w, src_h) = target_asset
                    .as_ref()
                    .map(|a| (a.width.max(1) as f32, a.height.max(1) as f32))
                    .unwrap_or((16.0, 9.0));
                let aspect = (src_w / src_h).clamp(0.3, 3.0);
                let box_aspect = preview_box.width() / preview_box.height().max(1.0);
                let frame_sz = if aspect < box_aspect {
                    Vec2::new((preview_box.height() * aspect).round(), preview_box.height())
                } else {
                    Vec2::new(preview_box.width(), (preview_box.width() / aspect).round())
                };
                let frame_rect = Rect::from_center_size(preview_box.center().round(), frame_sz);
                ui.painter().rect_filled(frame_rect, CornerRadius::ZERO, Color32::from_rgb(0x10, 0x10, 0x12));
                if let Some(ref tex) = preview_tex {
                    ui.painter().image(tex.id(), frame_rect, uv, Color32::WHITE);
                } else if let Some(strip) = target_asset.as_ref().and_then(|a| ui_state.media_filmstrips.get(&a.id)) {
                    let count = ::media::VIDEO_FILMSTRIP_TILE_COUNT.max(1);
                    let idx = ((t * (count - 1) as f32).round() as usize).min(count - 1);
                    let u0 = idx as f32 / count as f32;
                    let u1 = (idx + 1) as f32 / count as f32;
                    ui.painter().image(
                        strip.id(),
                        frame_rect,
                        Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u1, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    cleartype_text.paint_center_w(
                        ui,
                        frame_rect.center().round(),
                        "No video frame available",
                        12.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0x88, 0x88, 0x90),
                        Color32::from_rgb(0x10, 0x10, 0x12),
                    );
                }

                // Filmstrip scrubber bar.
                let strip_y = (pill_rect.max.y + 14.0).round();
                let strip_rect = Rect::from_min_size(Pos2::new(inner_l, strip_y), Vec2::new(inner_w, strip_h));
                let strip_hit = strip_rect.expand2(Vec2::new(0.0, 8.0));
                let strip_resp = ui.interact(
                    strip_hit,
                    egui::Id::NULL.with("ed_src_frame_strip"),
                    Sense::click_and_drag(),
                );
                if strip_resp.hovered() || strip_resp.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if let Some(pos) = strip_resp
                    .interact_pointer_pos()
                    .filter(|_| strip_resp.clicked() || strip_resp.dragged())
                {
                    t = ((pos.x - strip_rect.min.x) / strip_rect.width().max(1.0)).clamp(0.0, 1.0);
                    ui.ctx().data_mut(|d| d.insert_temp(t_id, t));
                }

                ui.painter().rect_filled(strip_rect, CornerRadius::same(4), Color32::from_rgb(0x18, 0x18, 0x1A));
                let tile_count = 16usize;
                let tile_w = strip_rect.width() / tile_count as f32;
                let sheet = target_asset
                    .as_ref()
                    .and_then(|a| ui_state.media_filmstrips.get(&a.id));
                let clipped = ui.painter().with_clip_rect(strip_rect);
                for ti in 0..tile_count {
                    let tr = Rect::from_min_size(
                        Pos2::new(strip_rect.min.x + ti as f32 * tile_w, strip_rect.min.y),
                        Vec2::new(tile_w + 0.5, strip_rect.height()),
                    );
                    if let Some(strip_tex) = sheet {
                        let n = ::media::VIDEO_FILMSTRIP_TILE_COUNT.max(1);
                        let si = (ti * n / tile_count).min(n - 1);
                        let u0 = si as f32 / n as f32;
                        let u1 = (si + 1) as f32 / n as f32;
                        clipped.image(
                            strip_tex.id(),
                            tr,
                            Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u1, 1.0)),
                            Color32::WHITE,
                        );
                    } else if let Some(ref tex) = preview_tex {
                        clipped.image(tex.id(), tr, uv, Color32::from_rgb(0xCC, 0xCC, 0xD2));
                    } else {
                        let shade = if ti % 2 == 0 { 0x20 } else { 0x24 };
                        clipped.rect_filled(tr, CornerRadius::ZERO, Color32::from_rgb(shade, shade, shade + 3));
                    }
                }

                // White vertical scrubber needle + top hollow pill handle.
                let hx = (strip_rect.min.x + t * strip_rect.width()).round();
                ui.painter().line_segment(
                    [Pos2::new(hx, strip_rect.min.y), Pos2::new(hx, strip_rect.max.y + 1.0)],
                    Stroke::new(2.0, Color32::WHITE),
                );
                let handle_r = Rect::from_center_size(
                    Pos2::new(hx, strip_rect.min.y - 4.5),
                    Vec2::new(7.0, 9.5),
                );
                ui.painter().rect(
                    handle_r,
                    CornerRadius::same(3),
                    modal_bg,
                    Stroke::new(1.5, Color32::WHITE),
                    StrokeKind::Inside,
                );

                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(strip_rect.min.x, (strip_rect.max.y + 14.0).round()),
                    COLOR_MATCH_DIALOG_VIDEO_HINT,
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x78, 0x78, 0x80),
                    modal_bg,
                );
            } else {
                // `Local` image reference tab (`media_1797338714135_397b92c2.png`):
                // centered dashed dropzone + cyan `+` circle + bottom `Location` path input + folder button.
                let drop_w = (inner_w * 0.48).clamp(250.0, 310.0).round();
                let drop_h = (preview_box.height() * 0.72).clamp(170.0, 224.0).round();
                let drop_r = Rect::from_center_size(
                    preview_box.center().round(),
                    Vec2::new(drop_w, drop_h),
                );
                let drop_resp = ui.interact(drop_r, egui::Id::NULL.with("ed_src_frame_local"), Sense::click());
                let drop_bg = if drop_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x33, 0x33, 0x38)
                } else {
                    Color32::from_rgb(0x2D, 0x2D, 0x31)
                };
                ui.painter().rect_filled(drop_r, CornerRadius::same(10), drop_bg);
                paint_dashed_rounded_rect(
                    ui.painter(),
                    drop_r,
                    10.0,
                    Color32::from_rgb(0x46, 0x46, 0x4D),
                );

                let local_tex = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(local_tex_id));
                if let Some(ref tex) = local_tex {
                    let [tw, th] = tex.resolution();
                    let ar = (tw.max(1) as f32) / (th.max(1) as f32);
                    let box_ar = drop_r.width() / drop_r.height().max(1.0);
                    let fit = if ar < box_ar {
                        Vec2::new(((drop_r.height() - 12.0) * ar).round(), drop_r.height() - 12.0)
                    } else {
                        Vec2::new(drop_r.width() - 12.0, ((drop_r.width() - 12.0) / ar).round())
                    };
                    let img_r = Rect::from_center_size(drop_r.center().round(), fit);
                    ui.painter().image(tex.id(), img_r, uv, Color32::WHITE);
                } else {
                    let pc = Pos2::new(drop_r.center().x, (drop_r.center().y - 30.0).round());
                    ui.painter().circle_filled(pc, 13.5, rgb(EditorPalette::BRAND_CYAN));
                    let p_st = Stroke::new(2.0, Color32::WHITE);
                    ui.painter().line_segment([Pos2::new(pc.x - 5.5, pc.y), Pos2::new(pc.x + 5.5, pc.y)], p_st);
                    ui.painter().line_segment([Pos2::new(pc.x, pc.y - 5.5), Pos2::new(pc.x, pc.y + 5.5)], p_st);
                    cleartype_text.paint_center_w(
                        ui,
                        Pos2::new(drop_r.center().x, (drop_r.center().y + 12.0).round()),
                        "Click or drag image to this area",
                        13.0,
                        CtWeight::Medium,
                        Color32::from_rgb(0x9C, 0x9C, 0xA4),
                        drop_bg,
                    );
                    cleartype_text.paint_center_w(
                        ui,
                        Pos2::new(drop_r.center().x, (drop_r.center().y + 34.0).round()),
                        COLOR_MATCH_DIALOG_LOCAL_HINT,
                        11.0,
                        CtWeight::Regular,
                        Color32::from_rgb(0x6E, 0x6E, 0x76),
                        drop_bg,
                    );
                }

                // Dropped file support onto the Local dropzone.
                if let Some(dropped_path) = ui.input(|i| {
                    i.raw
                        .dropped_files
                        .iter()
                        .next()
                        .map(|f| f.path().to_string_lossy().into_owned())
                }) {
                    let slot = pending_slot.clone();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let img = crate::cover_selector::decode_single_frame_png(
                            std::path::Path::new(&dropped_path),
                            0.0,
                            MediaAssetKind::Photo,
                            640,
                        );
                        if let Ok(mut g) = slot.lock() {
                            *g = Some((dropped_path, img));
                        }
                        ctx.request_repaint();
                    });
                }

                // Bottom `Location` row aligned across full inner width.
                let loc_y = (pill_rect.max.y + 22.0).round();
                let loc_h = 24.0;
                let loc_cy = (loc_y + loc_h * 0.5).round();
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(inner_l, loc_cy),
                    "Location",
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xA4, 0xA4, 0xAC),
                    modal_bg,
                );
                let btn_w = 28.0;
                let folder_r = Rect::from_min_size(
                    Pos2::new((inner_r - btn_w).round(), loc_y),
                    Vec2::new(btn_w, loc_h),
                );
                let folder_resp = ui.interact(
                    folder_r,
                    egui::Id::NULL.with("ed_src_frame_folder"),
                    Sense::click(),
                );
                let folder_bg = if folder_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x46, 0x46, 0x4C)
                } else {
                    Color32::from_rgb(0x38, 0x38, 0x3C)
                };
                ui.painter().rect_filled(folder_r, CornerRadius::same(4), folder_bg);
                let fc = folder_r.center();
                let fst = Stroke::new(1.2, Color32::from_rgb(0xDC, 0xDC, 0xE2));
                ui.painter().add(egui::Shape::closed_line(
                    vec![
                        Pos2::new(fc.x - 6.0, fc.y - 4.0),
                        Pos2::new(fc.x - 1.5, fc.y - 4.0),
                        Pos2::new(fc.x, fc.y - 2.3),
                        Pos2::new(fc.x + 6.0, fc.y - 2.3),
                        Pos2::new(fc.x + 6.0, fc.y + 4.5),
                        Pos2::new(fc.x - 6.0, fc.y + 4.5),
                    ],
                    fst,
                ));

                let field_x = (inner_l + 60.0).round();
                let field_r = Rect::from_min_max(
                    Pos2::new(field_x, loc_y),
                    Pos2::new((folder_r.min.x - 8.0).max(field_x + 80.0), loc_y + loc_h),
                );
                let field_bg = Color32::from_rgb(0x33, 0x33, 0x37);
                ui.painter().rect_filled(field_r, CornerRadius::same(4), field_bg);
                let disp_loc = if local_path.is_empty() {
                    "...".to_owned()
                } else {
                    local_path.clone()
                };
                let loc_fg = if local_path.is_empty() {
                    Color32::from_rgb(0x98, 0x98, 0xA0)
                } else {
                    Color32::from_rgb(0xE0, 0xE0, 0xE6)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((field_r.min.x + 10.0).round(), loc_cy),
                    &disp_loc,
                    11.0,
                    CtWeight::Regular,
                    loc_fg,
                    field_bg,
                );

                if drop_resp.clicked() || folder_resp.clicked() {
                    let slot = pending_slot.clone();
                    let ctx = ui.ctx().clone();
                    let init_dir = if !local_path.is_empty() {
                        std::path::Path::new(&local_path)
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    #[cfg(target_os = "windows")]
                    let hwnd = crate::cover_selector::current_active_hwnd_win32();
                    std::thread::spawn(move || {
                        #[cfg(target_os = "windows")]
                        let picked =
                            crate::cover_selector::pick_cover_image_vista_win32(hwnd, &init_dir);
                        #[cfg(not(target_os = "windows"))]
                        let picked: Option<String> = {
                            let _ = init_dir;
                            None
                        };
                        if let Some(p) = picked {
                            let img = crate::cover_selector::decode_single_frame_png(
                                std::path::Path::new(&p),
                                0.0,
                                MediaAssetKind::Photo,
                                640,
                            );
                            if let Ok(mut g) = slot.lock() {
                                *g = Some((p, img));
                            }
                            ctx.request_repaint();
                        }
                    });
                }
            }
        });

    if confirm_ok {
        if let Some(saved_path) = save_color_match_reference_png(
            state,
            ui_state,
            active_tab,
            timeline_sample_secs,
            target_clip.as_ref(),
            target_asset.as_ref(),
            &local_path,
        ) {
            ui_state.color_match_ref_feature = None;
            ui_state.color_match_luts.clear();
            ui_state.color_match_textures.clear();
            if clip_mode {
                state.color_match_reference_path = Some(saved_path);
                let _ = state.set_color_match_enabled(true);
            } else {
                let _ = state.apply_global_color_match(Some(saved_path));
            }
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(open_id, false);
            d.insert_temp(clip_mode_id, false);
        });
        ui.ctx().request_repaint();
        toast_out = None;
    } else if close_modal {
        ui.ctx().data_mut(|d| {
            d.insert_temp(open_id, false);
            d.insert_temp(clip_mode_id, false);
        });
        ui.ctx().request_repaint();
    }

    toast_out
}

/// Draws a crisp `1px` dashed rounded rectangle border matching CapCut's `Local` dropzone.
fn paint_dashed_rounded_rect(painter: &egui::Painter, rect: Rect, r: f32, color: Color32) {
    let st = Stroke::new(1.0, color);
    let dash = 4.0_f32;
    let gap = 4.0_f32;
    let draw_dashed = |p0: Pos2, p1: Pos2| {
        let dx = p1.x - p0.x;
        let dy = p1.y - p0.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0 {
            return;
        }
        let ux = dx / len;
        let uy = dy / len;
        let mut s = 0.0_f32;
        while s < len {
            let e = (s + dash).min(len);
            painter.line_segment(
                [
                    Pos2::new(p0.x + ux * s, p0.y + uy * s),
                    Pos2::new(p0.x + ux * e, p0.y + uy * e),
                ],
                st,
            );
            s += dash + gap;
        }
    };
    draw_dashed(Pos2::new(rect.min.x + r, rect.min.y), Pos2::new(rect.max.x - r, rect.min.y));
    draw_dashed(Pos2::new(rect.min.x + r, rect.max.y), Pos2::new(rect.max.x - r, rect.max.y));
    draw_dashed(Pos2::new(rect.min.x, rect.min.y + r), Pos2::new(rect.min.x, rect.max.y - r));
    draw_dashed(Pos2::new(rect.max.x, rect.min.y + r), Pos2::new(rect.max.x, rect.max.y - r));
    for (cx, cy, a0, a1) in [
        (rect.min.x + r, rect.min.y + r, std::f32::consts::PI, std::f32::consts::PI * 1.5),
        (rect.max.x - r, rect.min.y + r, std::f32::consts::PI * 1.5, std::f32::consts::TAU),
        (rect.max.x - r, rect.max.y - r, 0.0, std::f32::consts::FRAC_PI_2),
        (rect.min.x + r, rect.max.y - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
    ] {
        let mid = (a0 + a1) * 0.5;
        painter.line_segment(
            [
                Pos2::new(cx + r * a0.cos(), cy + r * a0.sin()),
                Pos2::new(cx + r * mid.cos(), cy + r * mid.sin()),
            ],
            st,
        );
    }
}

/// Exact CapCut `10.2.0.4372` `Global edits` row order and right-side affordance (`false` = checkbox, `true` = `>` chevron).
const GLOBAL_EDIT_ROWS: [(&str, bool); 6] = [
    (GLOBAL_AUTO_ADJUST_TITLE, false),
    (GLOBAL_COLOR_MATCH_TITLE, false),
    (GLOBAL_VOLUME_TITLE, false),
    (GLOBAL_VOICE_TITLE, false),
    (GLOBAL_QUALITY_TITLE, false),
    ("Retouch face", true),
];

/// Paints CapCut's soft radial `#00BFFF` ambient glow (`background.svg`) starting cleanly at the top
/// edge of `body_rect` (below the flat dark `Project | Details` header bar).
fn paint_smart_suggestions_glow(painter: &egui::Painter, body_rect: Rect) {
    let glow_h = 260.0_f32.min(body_rect.height());
    let glow_rect = Rect::from_min_size(body_rect.min, Vec2::new(body_rect.width(), glow_h));
    let mut mesh = egui::Mesh::default();
    let cx = body_rect.min.x + body_rect.width() * 0.28;
    let cy = body_rect.min.y;
    let c_peak = Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 44);
    let c_left = Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 32);
    let c_right = Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 10);
    let c_mid = Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 18);
    let c_zero = Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 0);

    let y0 = glow_rect.min.y;
    let ym = glow_rect.min.y + glow_h * 0.48;
    let y2 = glow_rect.max.y;

    let verts = [
        // Row 0 (top edge of body, flush below header hairline): 0, 1, 2
        (Pos2::new(glow_rect.min.x, y0), c_left),
        (Pos2::new(cx, cy), c_peak),
        (Pos2::new(glow_rect.max.x, y0), c_right),
        // Row 1 (mid fade behind upper Global edits cards): 3, 4, 5
        (Pos2::new(glow_rect.min.x, ym), Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 10)),
        (Pos2::new(cx, ym), c_mid),
        (Pos2::new(glow_rect.max.x, ym), Color32::from_rgba_unmultiplied(0x00, 0xBF, 0xFF, 4)),
        // Row 2 (bottom fade to 0): 6, 7, 8
        (Pos2::new(glow_rect.min.x, y2), c_zero),
        (Pos2::new(cx, y2), c_zero),
        (Pos2::new(glow_rect.max.x, y2), c_zero),
    ];
    for (p, c) in verts {
        mesh.colored_vertex(p, c);
    }
    for (a, b, c, d) in [
        (0, 1, 4, 3),
        (1, 2, 5, 4),
        (3, 4, 7, 6),
        (4, 5, 8, 7),
    ] {
        mesh.add_triangle(a, b, c);
        mesh.add_triangle(a, c, d);
    }
    painter.with_clip_rect(body_rect).add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::GLOBAL_EDIT_ROWS;

    #[test]
    fn global_edits_order_and_retouch_chevron_match_capcut() {
        assert_eq!(
            GLOBAL_EDIT_ROWS,
            [
                ("Make colors better", false),
                ("Make colors consistent", false),
                ("Make volume consistent", false),
                ("Make voice clearer", false),
                ("Make video clearer", false),
                ("Retouch face", true),
            ]
        );
    }
}
