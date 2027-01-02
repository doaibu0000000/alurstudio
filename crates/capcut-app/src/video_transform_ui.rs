//! CapCut 10.0 `Video > Basic > Transform` inspector section (`SegmentTransformView.qml` +
//! `ParamSettingSliderView.qml` + `VESpinBoxSlider.qml` + `VESpinBox.qml` + `VERotatingDial.qml` +
//! `VEKeyFrame` + `VECreator.dll` `SegmentTransformViewModel` & `0x1835ddd30` alignment math).

use capcut_core::editor::{
    EditorPalette, SegmentAlignment, TransformKeyframeGroup, TRANSFORM_MAX_SCALE_TOAST,
    TRANSFORM_POS_MAX, TRANSFORM_POS_MIN, TRANSFORM_ROTATE_DIAL_MAX, TRANSFORM_ROTATE_DIAL_MIN,
    TRANSFORM_ROTATE_MAX, TRANSFORM_ROTATE_MIN, TRANSFORM_SCALE_EDIT_MAX,
    TRANSFORM_SCALE_EDIT_MIN, TRANSFORM_SCALE_SLIDER_MAX, TRANSFORM_SCALE_SLIDER_MIN,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    EditorWorkspaceState, KeyframeNavState, TimelineClip, TransformInspectorSummary,
    TransformScaleAxis, UniformScaleCheckState,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

/// Action requests emitted by `Video > Basic` controls to the editor shell (`editor/mod.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoBasicAction {
    /// Content-addressed FFmpeg background processing (`Enhance quality`, `Reduce image noise`,
    /// `Optical flow`, `Remove flickers`, `Motion blur`).
    RefreshFxCache,
    /// `Stabilize` checkbox toggled ON/OFF (`VideoAntiShakingView.qml`: triggers real `.trf`
    /// motion analysis with 1-decimal progress or cancels/clears stabilization).
    ToggleStabilize(bool),
    /// `Stabilize > Level` switched (`Recommended` / `Minimum cut` / `Most stable`): instant
    /// trajectory re-selection + CapCut white `VEToast` `"The stabilized effect switched"`.
    StabilizeLevelSwitched,
    /// `Enhance quality` checkbox toggled ON/OFF (`VideoQualityEnhanceView.qml`: runs calibrated
    /// FFmpeg quality enhancement with `Waiting...` -> 1-decimal `Enhancing image quality... %.1f%`
    /// progress, per-level disk cache, and cooperative cancellation).
    ToggleEnhanceQuality(bool),
    /// `Enhance quality > Level` switched (`HD` / `UHD` / `AI HD`): cancels any active pass and
    /// applies/caches the newly selected enhancement level with `"Enhance quality applied"` toast.
    EnhanceQualityLevelSwitched,
    /// `Video > Remove BG > Auto removal` checkbox toggled ON/OFF (`capcut_remove_bg_1.qml`):
    /// runs real neural Robust Video Matting (`Processing XX%`), cancels cleanly, or restores original.
    ToggleAutoRemoval(bool),
    /// `Video > Remove BG > Stroke` checkbox / preset / slider changed while `Auto removal` is ON.
    RefreshAutoRemovalStroke,
    /// `Video > Remove BG > Custom removal` checkbox toggled ON/OFF (`VideoMattingSettingSubView.qml`).
    ToggleCustomRemoval(bool),
    /// `Video > Remove BG > Custom removal > Apply` clicked (launches zero-reencode mask propagation).
    ApplyCustomRemoval,
    /// `Video > Remove BG > Custom removal` Reset (`↺`) clicked (clears strokes/mask & cancels job).
    ResetCustomRemoval,
    /// `AI remove` -> `✦ Remove` clicked (local delogo/inpainting on brushed strokes).
    RunAiRemove,
    /// `AI expand` -> `✦ Generate` clicked (local aspect canvas expansion).
    RunAiExpand,
    /// `AI remix` -> `✦ Generate` clicked (local style prompt or honest cloud-limit toast).
    RunAiRemix,
    /// `Lip sync` -> `✦ Generate` clicked (local SAPI voice synthesis + honest video note).
    RunLipSync,
    /// `Relight` -> `Save as preset` clicked (`relight_presets.json`).
    SaveRelightPreset,
    /// `Auto reframe` -> `Apply` clicked (background saliency tracking + smooth reframing).
    RunAutoReframe,
    /// `Camera tracking` -> `Start` clicked (background template matching + lock-on keyframes).
    RunCameraTracking,
    /// `Canvas > Brand backgrounds` -> `Import image` clicked (Win32 image file picker).
    PickCanvasBrandImage,
}

/// Side-effect signals emitted by the Video Inspector back to the editor shell (`appContext`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct VideoInspectorFeedback {
    /// CapCut `SegmentTransformView.qml` `appContext.playerPause()`: pause playback on Transform edits.
    pub pause_playback: bool,
    /// Playhead moved via keyframe `<` / `>` jump — invalidate paused Player still cache.
    pub seeked_playhead: bool,
    /// Optional status toast (e.g. `"Maximum scale reached"` from `maxScaleToast`).
    pub toast: Option<&'static str>,
    /// Optional background processing or persistence action requested by `Video > Basic`.
    pub action: Option<VideoBasicAction>,
    /// Optional signals emitted by the nested `Video > Audio` tab (`Audio translator` / credits).
    pub audio: crate::inspector_audio::AudioInspectorFeedback,
}

/// CapCut 10.0 `VESlider` linear mapping for Scale (`1%..=500%` track; values `> 500%` pin at `1.0`).
#[must_use]
pub fn scale_pct_to_slider_t(scale_pct: f32) -> f32 {
    ((scale_pct - TRANSFORM_SCALE_SLIDER_MIN)
        / (TRANSFORM_SCALE_SLIDER_MAX - TRANSFORM_SCALE_SLIDER_MIN))
        .clamp(0.0, 1.0)
}

/// Inverse of [`scale_pct_to_slider_t`]: slider fraction `0..=1` -> integer scale `1%..=500%`.
#[must_use]
pub fn slider_t_to_scale_pct(t: f32) -> f32 {
    (TRANSFORM_SCALE_SLIDER_MIN
        + t.clamp(0.0, 1.0) * (TRANSFORM_SCALE_SLIDER_MAX - TRANSFORM_SCALE_SLIDER_MIN))
        .round()
}

/// Estimates vertical height of the `Transform` section for scroll clamping.
#[must_use]
pub fn estimate_transform_section_height(
    expanded: bool,
    uniform_state: UniformScaleCheckState,
) -> f32 {
    if !expanded {
        return 36.0;
    }
    let extra_height_slider = if uniform_state == UniformScaleCheckState::Checked {
        0.0
    } else {
        44.0
    };
    248.0 + extra_height_slider
}

#[derive(Clone)]
struct ActiveSpinBoxEdit {
    field_id: egui::Id,
    buffer: String,
    just_focused: bool,
}

#[derive(Clone, Copy)]
struct ActiveDialDrag {
    last_vec: Vec2,
    unwrapped_deg: f32,
}

pub(crate) fn begin_drag_undo_snapshot(ui: &egui::Ui, state: &EditorWorkspaceState) {
    let key = egui::Id::NULL.with("ed_tf_drag_undo_snap");
    ui.ctx()
        .data_mut(|d| d.insert_temp(key, Some(state.timeline_clips.clone())));
}

pub(crate) fn commit_drag_undo_snapshot(ui: &egui::Ui, state: &mut EditorWorkspaceState) {
    let key = egui::Id::NULL.with("ed_tf_drag_undo_snap");
    let snap: Option<Vec<TimelineClip>> = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<Vec<TimelineClip>>>(key).flatten());
    ui.ctx()
        .data_mut(|d| d.insert_temp::<Option<Vec<TimelineClip>>>(key, None));
    if let Some(prev) = snap {
        state.record_timeline_undo_snapshot(prev);
    }
}

/// Renders CapCut 10.0 `Video > Basic > Transform` (`SegmentTransformView.qml`) inside the active
/// inspector scroll container and advances `y`.
#[allow(clippy::too_many_arguments)]
pub fn render_transform_section(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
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
    render_transform_section_with_top_slot(
        ui,
        state,
        summary,
        left_x,
        right_x,
        content_w,
        y,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
        feedback,
        None,
        None,
    );
}

/// Renders CapCut `Transform` with an optional top row slot immediately above `Scale`
/// (used by CapCut `10.2.0.4372` `FundamentalShapeEditSubView.qml` for `Size W / H`)
/// and an optional reset callback fired alongside `reset_transform_all()`.
#[allow(clippy::too_many_arguments)]
pub fn render_transform_section_with_top_slot(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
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
    top_slot: Option<&mut dyn FnMut(&mut egui::Ui, &mut EditorWorkspaceState, &mut f32, &mut ClearTypeTextCache)>,
    on_reset_extra: Option<&mut dyn FnMut(&mut EditorWorkspaceState)>,
) {
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let kf_w = 34.0;

    // --- Section Header: `Transform ▲/▼` + Reset (`↺`) + Keyframe (`< ◇ >`) ---
    let hdr_rect = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(content_w, 22.0));
    let hdr_cy = hdr_rect.center().y.round();
    let fold_hit = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(96.0, 22.0));
    let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_tf_fold"), Sense::click());
    if fold_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let tf_label = "Transform";
    let tf_w = cleartype_text.measure_width(
        ui,
        tf_label,
        12.0,
        CtWeight::SemiBold,
        text_primary,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, hdr_cy),
        tf_label,
        12.0,
        CtWeight::SemiBold,
        text_primary,
        panel_bg,
    );
    paint_small_caret(
        ui.painter(),
        Pos2::new((left_x + tf_w + 8.0).round(), hdr_cy),
        state.transform_expanded,
        Color32::from_rgb(0xA4, 0xA4, 0xAC),
    );
    if fold_resp.clicked() {
        state.transform_expanded = !state.transform_expanded;
    }

    // Right-aligned interactive `< ◇ >` keyframe cluster (`gBasicKeyframeTypeList`) + `↺` Reset button.
    let kf_hdr = Rect::from_min_size(Pos2::new(right_x - kf_w, *y), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_all",
        kf_hdr,
        summary.kf_all,
        TransformKeyframeGroup::All,
        state,
        feedback,
    );

    let reset_rect = Rect::from_min_size(
        Pos2::new((kf_hdr.min.x - 24.0).round(), (hdr_cy - 9.0).round()),
        Vec2::splat(18.0),
    );
    let reset_resp = ui
        .interact(reset_rect, egui::Id::NULL.with("ed_tf_reset"), Sense::click())
        .on_hover_text("Reset");
    let reset_tint = if reset_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xCE)
    };
    ui.painter()
        .image(editor_icons.insp_reset.id(), reset_rect, uv, reset_tint);
    if reset_resp.clicked() {
        if state.reset_transform_all() {
            feedback.pause_playback = true;
        }
        if let Some(cb) = on_reset_extra {
            cb(state);
            feedback.pause_playback = true;
        }
    }

    *y += 34.0;
    if !state.transform_expanded {
        return;
    }

    if let Some(slot_fn) = top_slot {
        slot_fn(ui, state, y, cleartype_text);
    }

    // --- 1. Scale / Scale width + Scale height (`ParamSettingSliderViewEx`) ---
    let is_uniform_checked = summary.uniform_state == UniformScaleCheckState::Checked;
    let first_scale_label = if is_uniform_checked {
        "Scale"
    } else {
        "Scale width"
    };
    let first_kf_group = if is_uniform_checked {
        TransformKeyframeGroup::ScaleUniform
    } else {
        TransformKeyframeGroup::ScaleX
    };
    paint_scale_slider_row(
        ui,
        "ed_tf_scale_x",
        left_x,
        right_x,
        *y,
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
    *y += 44.0;

    if !is_uniform_checked {
        paint_scale_slider_row(
            ui,
            "ed_tf_scale_y",
            left_x,
            right_x,
            *y,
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
        *y += 44.0;
    }

    // --- 2. Uniform scale toggle (`SegmentTransformView.qml:109-142`) ---
    let uni_cy = (*y + 11.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, uni_cy),
        "Uniform scale",
        11.0,
        CtWeight::Regular,
        text_primary,
        panel_bg,
    );
    let sw_rect = Rect::from_min_size(
        Pos2::new((right_x - 32.0).round(), (uni_cy - 8.0).round()),
        Vec2::new(32.0, 16.0),
    );
    if summary.uniform_state == UniformScaleCheckState::PartiallyChecked {
        // `SegmentTransformView.qml:122`: `multiple_values` (`"-"`) 8px left of the switch.
        let dash_w = cleartype_text.measure_width(
            ui,
            "-",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x88, 0x90),
            panel_bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((sw_rect.min.x - 8.0 - dash_w).round(), uni_cy),
            "-",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x88, 0x90),
            panel_bg,
        );
    }
    let sw_resp = ui.interact(sw_rect, egui::Id::NULL.with("ed_tf_uniform"), Sense::click());
    if sw_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sw_checked = summary.uniform_state == UniformScaleCheckState::Checked;
    let sw_fill = if sw_checked {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::from_rgb(0x4A, 0x4A, 0x4F)
    };
    ui.painter()
        .rect_filled(sw_rect, CornerRadius::same(8), sw_fill);
    let thumb_x = if sw_checked {
        sw_rect.max.x - 8.0
    } else {
        sw_rect.min.x + 8.0
    };
    ui.painter()
        .circle_filled(Pos2::new(thumb_x, sw_rect.center().y), 6.0, Color32::WHITE);
    if sw_resp.clicked() {
        let next_checked = !sw_checked;
        if state.set_transform_uniform_scale(next_checked) {
            feedback.pause_playback = true;
        }
    }
    *y += 38.0;

    // --- 3. Position (`X [ 0 ↕ ]  Y [ 0 ↕ ]` + `< ◇ >`, double-click label resets) ---
    let pos_cy = (*y + 11.0).round();
    let pos_lbl_rect = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(56.0, 22.0));
    let pos_lbl_resp = ui.interact(
        pos_lbl_rect,
        egui::Id::NULL.with("ed_tf_pos_lbl"),
        Sense::click(),
    );
    if pos_lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, pos_cy),
        "Position",
        11.0,
        CtWeight::Regular,
        text_primary,
        panel_bg,
    );
    if pos_lbl_resp.double_clicked() {
        if state.reset_transform_position() {
            feedback.pause_playback = true;
        }
    }

    let kf_pos = Rect::from_min_size(Pos2::new(right_x - kf_w, *y), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_pos",
        kf_pos,
        summary.kf_position,
        TransformKeyframeGroup::Position,
        state,
        feedback,
    );

    let boxes_left = (left_x + 86.0)
        .min(kf_pos.min.x - 150.0)
        .max(left_x + 56.0);
    let avail_boxes = (kf_pos.min.x - 6.0 - boxes_left).max(110.0);
    let pos_box_w = ((avail_boxes - 6.0) * 0.5).floor().max(52.0);

    let x_box = Rect::from_min_size(Pos2::new(boxes_left.round(), *y), Vec2::new(pos_box_w, 22.0));
    let x_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_tf_pos_x",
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
    if let Some(new_val) = x_res.new_value {
        state.apply_transform_position(true, new_val.round(), x_res.record_undo);
        feedback.pause_playback = true;
    }
    if x_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }

    let y_box_x = (x_box.max.x + 6.0).round();
    let y_box = Rect::from_min_size(
        Pos2::new(y_box_x, *y),
        Vec2::new((kf_pos.min.x - 6.0 - y_box_x).max(52.0), 22.0),
    );
    let y_res = paint_numeric_spinbox_split_prefix(
        ui,
        "ed_tf_pos_y",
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
    if let Some(new_val) = y_res.new_value {
        state.apply_transform_position(false, new_val.round(), y_res.record_undo);
        feedback.pause_playback = true;
    }
    if y_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }
    *y += 38.0;

    // --- 4. Rotate (`[ 0.00° ↕ ]` + `VERotatingDial` `22×22` + `< ◇ >`, double-click resets) ---
    let rot_cy = (*y + 11.0).round();
    let rot_lbl_rect = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(56.0, 22.0));
    let rot_lbl_resp = ui.interact(
        rot_lbl_rect,
        egui::Id::NULL.with("ed_tf_rot_lbl"),
        Sense::click(),
    );
    if rot_lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, rot_cy),
        "Rotate",
        11.0,
        CtWeight::Regular,
        text_primary,
        panel_bg,
    );
    if rot_lbl_resp.double_clicked() {
        if state.reset_transform_rotate() {
            feedback.pause_playback = true;
        }
    }

    let kf_rot = Rect::from_min_size(Pos2::new(right_x - kf_w, *y), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(
        ui,
        "ed_tf_kf_rot",
        kf_rot,
        summary.kf_rotate,
        TransformKeyframeGroup::Rotate,
        state,
        feedback,
    );

    let rot_box_x = boxes_left.round();
    let max_rot_w = (kf_rot.min.x - 36.0 - rot_box_x).clamp(68.0, 92.0);
    let rot_box = Rect::from_min_size(Pos2::new(rot_box_x, *y), Vec2::new(max_rot_w, 22.0));
    let rot_res = paint_numeric_spinbox_split(
        ui,
        "ed_tf_rot",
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
    if let Some(new_val) = rot_res.new_value {
        let rounded = (new_val * 100.0).round() / 100.0;
        state.apply_transform_rotate(rounded, rot_res.record_undo);
        feedback.pause_playback = true;
    }
    if rot_res.commit_drag_undo {
        commit_drag_undo_snapshot(ui, state);
    }

    // Exact CapCut 10.0 `VERotatingDial` (`22×22`, `leftMargin: 32` clamped to available room).
    let dial_x = (rot_box.max.x + 32.0)
        .min(kf_rot.min.x - 28.0)
        .max(rot_box.max.x + 8.0)
        .round();
    let dial_rect = Rect::from_min_size(Pos2::new(dial_x, *y), Vec2::splat(22.0));
    paint_rotating_dial(ui, dial_rect, summary.rotate_deg.value, state, feedback);
    *y += 38.0;

    // --- 5. Alignment Bar (`segAlignItem`, `SegmentTransformView.qml:313-505`) ---
    let align_bar = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(content_w, 24.0));
    ui.painter().rect_filled(
        align_bar,
        CornerRadius::same(4),
        Color32::from_rgb(0x2C, 0x2C, 0x30),
    );
    let align_icons: [(&egui::TextureHandle, SegmentAlignment); 8] = [
        (&editor_icons.insp_align_left, SegmentAlignment::Left),
        (
            &editor_icons.insp_align_hcenter,
            SegmentAlignment::HorizontalCenter,
        ),
        (&editor_icons.insp_align_right, SegmentAlignment::Right),
        (&editor_icons.insp_align_top, SegmentAlignment::Top),
        (
            &editor_icons.insp_align_vcenter,
            SegmentAlignment::VerticalCenter,
        ),
        (&editor_icons.insp_align_bottom, SegmentAlignment::Bottom),
        (
            &editor_icons.insp_dist_h,
            SegmentAlignment::DistributeHorizontally,
        ),
        (
            &editor_icons.insp_dist_v,
            SegmentAlignment::DistributeVertically,
        ),
    ];
    let is_sticker_sel = {
        let sel_ids = state.selected_timeline_clip_ids_effective();
        !sel_ids.is_empty()
            && sel_ids.iter().all(|cid| {
                state
                    .timeline_clips
                    .iter()
                    .find(|c| c.id == *cid)
                    .is_some_and(|c| c.is_sticker_clip())
            })
    };
    let show_distribute = !is_sticker_sel || summary.can_distribute;
    let divider_gap = 6.0;
    let slot_w = ((align_bar.width() - 12.0 - divider_gap) / 8.0).max(16.0);
    for (idx, (tex, align)) in align_icons.into_iter().enumerate() {
        if idx >= 6 && !show_distribute {
            continue;
        }
        let extra_x = if idx >= 6 { divider_gap } else { 0.0 };
        if idx == 6 {
            let sx = (align_bar.min.x + 6.0 + 6.0 * slot_w + divider_gap * 0.5).round();
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(sx, align_bar.min.y + 3.0), Vec2::new(1.0, 18.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x44, 0x44, 0x48),
            );
        }
        let bx = (align_bar.min.x + 6.0 + (idx as f32) * slot_w + extra_x).round();
        let brect = Rect::from_min_size(
            Pos2::new(bx, align_bar.min.y + 1.0),
            Vec2::new(slot_w.min(28.0), 22.0),
        );
        let enabled = !align.is_distribution() || summary.can_distribute;
        let bresp = ui
            .interact(
                brect,
                egui::Id::NULL.with(("ed_tf_align", align.code())),
                Sense::click(),
            )
            .on_hover_text(align.tooltip());
        if enabled && bresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                brect,
                CornerRadius::same(3),
                Color32::from_rgb(0x3E, 0x3E, 0x42),
            );
        }
        let icon_rect = Rect::from_center_size(brect.center(), Vec2::new(24.0, 20.0));
        let tint = if enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 85)
        };
        ui.painter().image(tex.id(), icon_rect, uv, tint);
        if enabled && bresp.clicked() {
            if state.apply_segment_alignment(align) {
                feedback.pause_playback = true;
            }
        }
    }
    *y += 38.0;
}

/// Renders one Scale slider row (`ParamSettingSliderViewEx`: double-click label resets to `100%`,
/// linear `1..=500%` slider track, `1..=9999%` direct-edit spinbox, interactive `< ◇ >`).
#[allow(clippy::too_many_arguments)]
fn paint_scale_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    left_x: f32,
    right_x: f32,
    y: f32,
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
    let lbl_w = cleartype_text.measure_width(
        ui,
        label,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    let lbl_rect = Rect::from_min_size(Pos2::new(left_x, y - 2.0), Vec2::new(lbl_w + 6.0, 16.0));
    let lbl_resp = ui.interact(lbl_rect, egui::Id::NULL.with((id, "lbl")), Sense::click());
    if lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (y + 6.0).round()),
        label,
        11.0,
        CtWeight::Regular,
        rgb(EditorPalette::TEXT_PRIMARY),
        panel_bg,
    );
    if lbl_resp.double_clicked() {
        if state.reset_transform_scale(axis) {
            feedback.pause_playback = true;
        }
    }

    let row_y = (y + 18.0).round();
    let kf_w = 34.0;
    let kf_rect = Rect::from_min_size(Pos2::new(right_x - kf_w, row_y), Vec2::new(kf_w, 22.0));
    paint_interactive_keyframe_cluster(
        ui,
        &format!("{id}_kf"),
        kf_rect,
        kf_nav,
        kf_group,
        state,
        feedback,
    );

    let box_w = 70.0;
    let box_rect = Rect::from_min_size(
        Pos2::new((kf_rect.min.x - 6.0 - box_w).round(), row_y),
        Vec2::new(box_w, 22.0),
    );
    let spin_res = paint_numeric_spinbox_split(
        ui,
        id,
        box_rect,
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

    let slider_rect = Rect::from_min_size(
        Pos2::new(left_x, row_y),
        Vec2::new((box_rect.min.x - 12.0 - left_x).max(40.0), 22.0),
    );
    let sresp = ui.interact(
        slider_rect,
        egui::Id::NULL.with((id, "slider")),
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
            let t = ((p.x - (slider_rect.min.x + 5.0)) / (slider_rect.width() - 10.0).max(1.0))
                .clamp(0.0, 1.0);
            let nv = slider_t_to_scale_pct(t);
            if is_mix || (nv - value).abs() > 0.01 {
                let record_now = sresp.clicked() && !sresp.dragged();
                state.apply_transform_scale(axis, nv, record_now);
                feedback.pause_playback = true;
            }
        }
    }
    if sresp.drag_stopped() {
        commit_drag_undo_snapshot(ui, state);
    }

    let cy = slider_rect.center().y.round();
    let track = Rect::from_min_size(
        Pos2::new(slider_rect.min.x, cy - 1.0),
        Vec2::new(slider_rect.width(), 2.0),
    );
    ui.painter()
        .rect_filled(track, CornerRadius::same(1), Color32::from_rgb(0x46, 0x46, 0x4A));
    let frac = scale_pct_to_slider_t(if is_mix { 100.0 } else { value });
    let knob_x = (slider_rect.min.x + 5.0 + frac * (slider_rect.width() - 10.0)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y)),
        CornerRadius::same(1),
        Color32::from_rgb(0xD8, 0xD8, 0xDE),
    );
    let knob_rect = Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(7.0, 13.0));
    ui.painter()
        .rect_filled(knob_rect, CornerRadius::same(3), Color32::WHITE);
}

#[derive(Default)]
pub(crate) struct SpinBoxOutcome {
    pub(crate) new_value: Option<f32>,
    pub(crate) record_undo: bool,
    pub(crate) commit_drag_undo: bool,
    pub(crate) overflowed_max: bool,
}

/// CapCut 10.0 `VESpinBox` (`VECreator.dll_spinBox_9319aef.qml`):
/// - Click numeric area -> inline keyboard editing (`Enter`/blur commits, `Esc` cancels, `Up/Down`/wheel steps, `Shift` = 10x).
/// - Horizontal drag on numeric area -> smooth live scrubbing with single Undo step on release.
/// - Right `14px` up/down stepper column -> click steps by `step` (`10×` with `Shift`).
/// - Displays `"-"` (`multiple_values`) when `is_mix == true`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_numeric_spinbox_split(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    value: f32,
    is_mix: bool,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    decimals: usize,
    unit: &str,
    cleartype_text: &mut ClearTypeTextCache,
    state: &EditorWorkspaceState,
) -> SpinBoxOutcome {
    paint_numeric_spinbox_inner(
        ui,
        id,
        rect,
        value,
        is_mix,
        range,
        step,
        decimals,
        unit,
        "",
        true,
        cleartype_text,
        state,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_numeric_spinbox_split_prefix(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    value: f32,
    is_mix: bool,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    decimals: usize,
    unit: &str,
    prefix: &str,
    cleartype_text: &mut ClearTypeTextCache,
    state: &EditorWorkspaceState,
) -> SpinBoxOutcome {
    paint_numeric_spinbox_inner(
        ui,
        id,
        rect,
        value,
        is_mix,
        range,
        step,
        decimals,
        unit,
        prefix,
        true,
        cleartype_text,
        state,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_numeric_spinbox_inner(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    value: f32,
    is_mix: bool,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    decimals: usize,
    unit: &str,
    prefix: &str,
    split_stepper: bool,
    cleartype_text: &mut ClearTypeTextCache,
    state: &EditorWorkspaceState,
) -> SpinBoxOutcome {
    let mut out = SpinBoxOutcome::default();
    let field_id = egui::Id::NULL.with((id, "spinbox"));
    let edit_state_key = egui::Id::NULL.with("ed_tf_active_spinbox_edit");
    let mut active_edit: Option<ActiveSpinBoxEdit> = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<ActiveSpinBoxEdit>>(edit_state_key).flatten());
    let is_editing = active_edit.as_ref().is_some_and(|e| e.field_id == field_id);

    let shift_held = ui.input(|i| i.modifiers.shift);
    let step_mult = if shift_held { 10.0 } else { 1.0 };

    if is_editing {
        let mut edit = active_edit.take().unwrap();
        let bg = Color32::from_rgb(0x26, 0x26, 0x2A);
        ui.painter().rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + 3.0, rect.min.y + 1.0),
            Pos2::new((rect.max.x - 3.0).max(rect.min.x + 12.0), rect.max.y - 1.0),
        );
        let te_id = field_id.with("te");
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
                .text_color(rgb(EditorPalette::TEXT_PRIMARY)),
        );

        let (enter, esc, up, down, wheel_y) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                if rect.contains(i.pointer.hover_pos().unwrap_or(Pos2::new(-1.0, -1.0))) {
                    i.smooth_scroll_delta.y
                } else {
                    0.0
                },
            )
        });

        let parse_buf = |buf: &str| -> Option<f32> {
            let cleaned = buf
                .trim()
                .trim_end_matches('%')
                .trim_end_matches('°')
                .trim();
            cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
        };

        if esc {
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<ActiveSpinBoxEdit>>(edit_state_key, None));
            return out;
        }
        if up || down || wheel_y.abs() > 1.0 {
            let base_v = parse_buf(&edit.buffer).unwrap_or(value);
            let dir = if up || wheel_y > 1.0 { 1.0 } else { -1.0 };
            let raw = base_v + dir * step * step_mult;
            if raw > *range.end() {
                out.overflowed_max = true;
            }
            let nv = raw.clamp(*range.start(), *range.end());
            edit.buffer = format_plain_number(nv, decimals);
            out.new_value = Some(nv);
            out.record_undo = true;
        }
        if enter || te_resp.lost_focus() {
            if let Some(parsed) = parse_buf(&edit.buffer) {
                if parsed > *range.end() {
                    out.overflowed_max = true;
                }
                let nv = parsed.clamp(*range.start(), *range.end());
                if is_mix || (nv - value).abs() > 1e-4 {
                    out.new_value = Some(nv);
                    out.record_undo = true;
                }
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<ActiveSpinBoxEdit>>(edit_state_key, None));
        } else {
            ui.ctx()
                .data_mut(|d| d.insert_temp(edit_state_key, Some(edit)));
        }
        return out;
    }

    let resp = ui.interact(rect, field_id, Sense::click_and_drag());
    let stepper_w = if split_stepper { 16.0 } else { 14.0 };
    let stepper_x = rect.max.x - stepper_w;
    let pointer_on_stepper = resp
        .hover_pos()
        .is_some_and(|p| p.x >= stepper_x);
    let bg = if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(if pointer_on_stepper {
            CursorIcon::PointingHand
        } else if resp.dragged() {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::Text
        });
        Color32::from_rgb(0x34, 0x34, 0x39)
    } else {
        Color32::from_rgb(0x2C, 0x2C, 0x30)
    };

    let display = if is_mix {
        "-".to_owned()
    } else if unit.is_empty() {
        format_plain_number(value, decimals)
    } else {
        format!("{}{}", format_plain_number(value, decimals), unit)
    };

    if split_stepper {
        let gap = 2.0;
        let val_rect = Rect::from_min_max(rect.min, Pos2::new(stepper_x - gap, rect.max.y));
        let step_rect = Rect::from_min_max(Pos2::new(stepper_x, rect.min.y), rect.max);
        let val_bg = if (resp.hovered() && !pointer_on_stepper) || resp.dragged() {
            Color32::from_rgb(0x22, 0x22, 0x25)
        } else {
            Color32::from_rgb(0x1C, 0x1C, 0x1C)
        };
        let step_bg = if pointer_on_stepper {
            Color32::from_rgb(0x48, 0x48, 0x4C)
        } else {
            Color32::from_rgb(0x3B, 0x3B, 0x3B)
        };
        ui.painter().rect_filled(val_rect, CornerRadius::same(4), val_bg);
        ui.painter().rect_filled(step_rect, CornerRadius::same(4), step_bg);

        let fg = Color32::from_rgb(0xFA, 0xFA, 0xFA);
        let tw = cleartype_text.measure_width(ui, &display, 11.0, CtWeight::Regular, fg, val_bg);
        let val_center_x = if prefix.is_empty() {
            val_rect.center().x
        } else {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((val_rect.min.x + 8.0).round(), val_rect.center().y.round()),
                prefix,
                10.5,
                CtWeight::Regular,
                Color32::from_rgb(0x7D, 0x7D, 0x82),
                val_bg,
            );
            (val_rect.min.x + 18.0 + val_rect.max.x) * 0.5
        };
        let tx = (val_center_x - tw * 0.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx, val_rect.center().y.round()),
            &display,
            11.0,
            CtWeight::Regular,
            fg,
            val_bg,
        );

        let cx = step_rect.center().x;
        let cy = step_rect.center().y;
        let chev_fg = if pointer_on_stepper {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xEB, 0xEB, 0xEB)
        };
        let st = Stroke::new(1.45, chev_fg);
        ui.painter().line_segment(
            [Pos2::new(cx - 2.6, cy - 2.2), Pos2::new(cx, cy - 4.8)],
            st,
        );
        ui.painter().line_segment(
            [Pos2::new(cx, cy - 4.8), Pos2::new(cx + 2.6, cy - 2.2)],
            st,
        );
        ui.painter().line_segment(
            [Pos2::new(cx - 2.6, cy + 2.2), Pos2::new(cx, cy + 4.8)],
            st,
        );
        ui.painter().line_segment(
            [Pos2::new(cx, cy + 4.8), Pos2::new(cx + 2.6, cy + 2.2)],
            st,
        );
    } else {
        ui.painter().rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3F)),
            StrokeKind::Inside,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((rect.min.x + 6.0).round(), rect.center().y.round()),
            &display,
            10.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            bg,
        );

        // Right-side up/down stepper carets (`VESpinBox.qml:683-847`).
        let cx = (rect.max.x - 7.0).round();
        let cy = rect.center().y.round();
        let caret_fg = if pointer_on_stepper {
            Color32::from_rgb(0xD4, 0xD4, 0xDC)
        } else {
            Color32::from_rgb(0x88, 0x88, 0x90)
        };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(cx, cy - 4.5),
                Pos2::new(cx - 2.5, cy - 1.5),
                Pos2::new(cx + 2.5, cy - 1.5),
            ],
            caret_fg,
            Stroke::NONE,
        ));
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(cx, cy + 4.5),
                Pos2::new(cx - 2.5, cy + 1.5),
                Pos2::new(cx + 2.5, cy + 1.5),
            ],
            caret_fg,
            Stroke::NONE,
        ));
    }

    if resp.drag_started() {
        begin_drag_undo_snapshot(ui, state);
    }
    if resp.dragged() {
        let dx = resp.drag_delta().x;
        if dx.abs() > 0.1 {
            let drag_scale = if shift_held { 1.25 } else { 0.35 };
            let raw = value + dx * step.max(0.5) * drag_scale;
            if raw > *range.end() {
                out.overflowed_max = true;
            }
            out.new_value = Some(raw.clamp(*range.start(), *range.end()));
            out.record_undo = false;
        }
    } else if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            if p.x >= stepper_x {
                let delta = if p.y < rect.center().y {
                    step * step_mult
                } else {
                    -step * step_mult
                };
                let raw = value + delta;
                if raw > *range.end() {
                    out.overflowed_max = true;
                }
                out.new_value = Some(raw.clamp(*range.start(), *range.end()));
                out.record_undo = true;
            } else {
                // Click on numeric area -> enter direct keyboard editing (`VESpinBox.qml:624-637`).
                let initial = if is_mix {
                    String::new()
                } else {
                    format_plain_number(value, decimals)
                };
                let te_id = field_id.with("te");
                ui.memory_mut(|m| m.request_focus(te_id));
                let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
                let ccr = egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(initial.chars().count()),
                );
                state_te.cursor.set_char_range(Some(ccr));
                state_te.store(ui.ctx(), te_id);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_state_key,
                        Some(ActiveSpinBoxEdit {
                            field_id,
                            buffer: initial,
                            just_focused: false,
                        }),
                    );
                });
                ui.ctx().request_repaint();
            }
        }
    }
    if resp.drag_stopped() {
        out.commit_drag_undo = true;
    }

    out
}

fn format_plain_number(val: f32, decimals: usize) -> String {
    if decimals == 0 {
        let r = val.round();
        let clean = if r.abs() < 0.5 { 0 } else { r as i32 };
        format!("{clean}")
    } else {
        let clean = if val.abs() < 0.005 { 0.0 } else { val };
        format!("{clean:.decimals$}")
    }
}

/// Exact CapCut 10.0 `VERotatingDial` (`VECreator.dll_root_9344dad.qml`):
/// `22×22` circular dial with `#2B2B2F` inner fill, `1px #444347` ring (`radius = 9.0`),
/// `±10°` `#00C1CD` cyan indicator arc centered on `radian_sweep`, and `#E0E0E0` pointer spoke
/// starting at `pointer_margin = 3.0`.
pub(crate) fn paint_rotating_dial(
    ui: &mut egui::Ui,
    dial_rect: Rect,
    rotate_deg: f32,
    state: &mut EditorWorkspaceState,
    feedback: &mut VideoInspectorFeedback,
) {
    let dial_id = egui::Id::NULL.with("ed_tf_rot_dial");
    let drag_key = egui::Id::NULL.with("ed_tf_rot_dial_drag");
    let dial_resp = ui.interact(dial_rect, dial_id, Sense::click_and_drag());
    if dial_resp.hovered() || dial_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let dc = dial_rect.center();
    if dial_resp.drag_started() {
        begin_drag_undo_snapshot(ui, state);
        if let Some(p) = dial_resp.interact_pointer_pos() {
            let v = p - dc;
            if v.length_sq() > 2.0 {
                let target_deg = v.y.atan2(v.x).to_degrees().round();
                let clamped = target_deg.clamp(TRANSFORM_ROTATE_DIAL_MIN, TRANSFORM_ROTATE_DIAL_MAX);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        drag_key,
                        Some(ActiveDialDrag {
                            last_vec: v,
                            unwrapped_deg: clamped,
                        }),
                    );
                });
                state.apply_transform_rotate(clamped, false);
                feedback.pause_playback = true;
            }
        }
    } else if dial_resp.dragged() {
        if let Some(p) = dial_resp.interact_pointer_pos() {
            let cur = p - dc;
            if cur.length_sq() > 2.0 {
                let mut drag = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<Option<ActiveDialDrag>>(drag_key).flatten())
                    .unwrap_or(ActiveDialDrag {
                        last_vec: cur,
                        unwrapped_deg: rotate_deg,
                    });
                let cross = drag.last_vec.x * cur.y - drag.last_vec.y * cur.x;
                let dot = drag.last_vec.x * cur.x + drag.last_vec.y * cur.y;
                let step_deg = cross.atan2(dot).to_degrees();
                if step_deg.abs() > 1e-3 {
                    drag.unwrapped_deg = (drag.unwrapped_deg + step_deg)
                        .clamp(TRANSFORM_ROTATE_DIAL_MIN, TRANSFORM_ROTATE_DIAL_MAX);
                    drag.last_vec = cur;
                    let rounded = (drag.unwrapped_deg * 100.0).round() / 100.0;
                    state.apply_transform_rotate(rounded, false);
                    feedback.pause_playback = true;
                }
                ui.ctx().data_mut(|d| d.insert_temp(drag_key, Some(drag)));
            }
        }
    } else if dial_resp.clicked() {
        if let Some(p) = dial_resp.interact_pointer_pos() {
            let v = p - dc;
            if v.length_sq() > 2.0 {
                let deg = v
                    .y
                    .atan2(v.x)
                    .to_degrees()
                    .round()
                    .clamp(TRANSFORM_ROTATE_DIAL_MIN, TRANSFORM_ROTATE_DIAL_MAX);
                state.apply_transform_rotate(deg, true);
                feedback.pause_playback = true;
            }
        }
    }
    if dial_resp.drag_stopped() {
        ui.ctx()
            .data_mut(|d| d.insert_temp::<Option<ActiveDialDrag>>(drag_key, None));
        commit_drag_undo_snapshot(ui, state);
    }

    // Paint exact CapCut `VERotatingDial.qml:96-147` Canvas layers.
    let radius = 9.0_f32;
    let rad = rotate_deg.to_radians();
    // 1. Inner fill + outer ring (`drawBkCircle`: `LVColor.Fill_Background_Level2` = `#1C1C1C`, ring `#444347`).
    ui.painter().circle(
        dc,
        radius,
        Color32::from_rgb(0x1C, 0x1C, 0x1C),
        Stroke::new(1.0, Color32::from_rgb(0x44, 0x43, 0x47)),
    );
    // 2. Cyan ±10° arc indicator (`drawArcSlider`: `radian_size = 10°`, `Brand_Primary_Default`).
    let half_arc = 10.0_f32.to_radians();
    const ARC_STEPS: usize = 8;
    let mut arc_pts = Vec::with_capacity(ARC_STEPS + 1);
    for i in 0..=ARC_STEPS {
        let a = (rad - half_arc) + (2.0 * half_arc) * (i as f32 / ARC_STEPS as f32);
        arc_pts.push(Pos2::new(dc.x + a.cos() * radius, dc.y + a.sin() * radius));
    }
    ui.painter().add(egui::Shape::line(
        arc_pts,
        Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)),
    ));
    // 3. White pointer spoke (`drawPointer`: `pointer_margin: 3`, `pointer_size: 2`).
    let start_r = 3.0_f32;
    let end_r = radius - 2.0;
    let p0 = Pos2::new(dc.x + rad.cos() * start_r, dc.y + rad.sin() * start_r);
    let p1 = Pos2::new(dc.x + rad.cos() * end_r, dc.y + rad.sin() * end_r);
    ui.painter()
        .line_segment([p0, p1], Stroke::new(1.8, rgb(EditorPalette::TEXT_PRIMARY)));
}

/// Interactive CapCut 10.0 `< ◇ >` keyframe cluster (`VEKeyFrame`):
/// - Left `<`: jumps playhead to previous keyframe (`"Last keyframe"`).
/// - Center `◇`: adds/deletes keyframe at playhead (`"Add keyframe"` / `"Delete keyframe"`),
///   filled `#00C1CD` cyan when on a keyframe.
/// - Right `>`: jumps playhead to next keyframe (`"Next keyframe"`).
pub(crate) fn paint_interactive_keyframe_cluster(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    nav: KeyframeNavState,
    group: TransformKeyframeGroup,
    state: &mut EditorWorkspaceState,
    feedback: &mut VideoInspectorFeedback,
) {
    let cy = rect.center().y.round();
    let cx = rect.center().x.round();

    let prev_rect = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 10.0, rect.max.y));
    let mid_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + 10.0, rect.min.y),
        Pos2::new(rect.max.x - 10.0, rect.max.y),
    );
    let next_rect = Rect::from_min_max(Pos2::new(rect.max.x - 10.0, rect.min.y), rect.max);

    let prev_resp = ui.interact(prev_rect, egui::Id::NULL.with((id, "prev")), Sense::click());
    let prev_resp = if nav.has_prev {
        prev_resp.on_hover_text("Last keyframe")
    } else {
        prev_resp
    };
    let mid_resp = ui.interact(mid_rect, egui::Id::NULL.with((id, "toggle")), Sense::click());
    let mid_resp = if nav.enabled {
        mid_resp.on_hover_text(if nav.at_keyframe {
            "Delete keyframe"
        } else {
            "Add keyframe"
        })
    } else {
        mid_resp
    };
    let next_resp = ui.interact(next_rect, egui::Id::NULL.with((id, "next")), Sense::click());
    let next_resp = if nav.has_next {
        next_resp.on_hover_text("Next keyframe")
    } else {
        next_resp
    };

    if (nav.has_prev && prev_resp.hovered())
        || (nav.enabled && mid_resp.hovered())
        || (nav.has_next && next_resp.hovered())
    {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // Left `<`
    let prev_col = if !nav.has_prev {
        Color32::from_rgb(0x60, 0x60, 0x66)
    } else if prev_resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xD0)
    };
    let prev_stroke = Stroke::new(1.25, prev_col);
    ui.painter()
        .line_segment([Pos2::new(cx - 9.2, cy - 3.6), Pos2::new(cx - 12.6, cy)], prev_stroke);
    ui.painter()
        .line_segment([Pos2::new(cx - 12.6, cy), Pos2::new(cx - 9.2, cy + 3.6)], prev_stroke);

    // Right `>`
    let next_col = if !nav.has_next {
        Color32::from_rgb(0x60, 0x60, 0x66)
    } else if next_resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xD0)
    };
    let next_stroke = Stroke::new(1.25, next_col);
    ui.painter()
        .line_segment([Pos2::new(cx + 9.2, cy - 3.6), Pos2::new(cx + 12.6, cy)], next_stroke);
    ui.painter()
        .line_segment([Pos2::new(cx + 12.6, cy), Pos2::new(cx + 9.2, cy + 3.6)], next_stroke);

    // Center diamond `◇` / `◆`
    let d = 4.7;
    let pts = vec![
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    if nav.at_keyframe {
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, cyan, Stroke::new(1.2, cyan)));
    } else {
        let d_col = if !nav.enabled {
            Color32::from_rgb(0x60, 0x60, 0x66)
        } else if mid_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xA4, 0xA4, 0xAC)
        };
        ui.painter()
            .add(egui::Shape::closed_line(pts, Stroke::new(1.55, d_col)));
    }

    if nav.has_prev && prev_resp.clicked() {
        if state.jump_to_transform_keyframe(group, false).is_some() {
            feedback.pause_playback = true;
            feedback.seeked_playhead = true;
        }
    }
    if nav.enabled && mid_resp.clicked() {
        if state.toggle_transform_keyframe(group).is_some() {
            feedback.pause_playback = true;
        }
    }
    if nav.has_next && next_resp.clicked() {
        if state.jump_to_transform_keyframe(group, true).is_some() {
            feedback.pause_playback = true;
            feedback.seeked_playhead = true;
        }
    }
}

pub(crate) fn paint_small_caret(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let pts = if up {
        vec![
            Pos2::new(center.x, center.y - 2.5),
            Pos2::new(center.x - 3.5, center.y + 2.0),
            Pos2::new(center.x + 3.5, center.y + 2.0),
        ]
    } else {
        vec![
            Pos2::new(center.x, center.y + 2.5),
            Pos2::new(center.x - 3.5, center.y - 2.0),
            Pos2::new(center.x + 3.5, center.y - 2.0),
        ]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_slider_linear_mapping_matches_capcut_1_to_500_bounds() {
        assert!((scale_pct_to_slider_t(1.0) - 0.0).abs() < 1e-6);
        assert!((scale_pct_to_slider_t(100.0) - (99.0 / 499.0)).abs() < 1e-5);
        assert!((scale_pct_to_slider_t(500.0) - 1.0).abs() < 1e-6);
        // Edit box accepts up to 9999% while slider pins cleanly to right edge (`1.0`).
        assert!((scale_pct_to_slider_t(2500.0) - 1.0).abs() < 1e-6);
        assert!((slider_t_to_scale_pct(0.0) - 1.0).abs() < 1e-6);
        assert!((slider_t_to_scale_pct(1.0) - 500.0).abs() < 1e-6);
        assert!((slider_t_to_scale_pct(scale_pct_to_slider_t(100.0)) - 100.0).abs() < 1e-6);
    }

    #[test]
    fn transform_section_height_expands_for_non_uniform_and_partially_checked() {
        assert_eq!(
            estimate_transform_section_height(false, UniformScaleCheckState::Checked),
            36.0
        );
        let h_uni = estimate_transform_section_height(true, UniformScaleCheckState::Checked);
        let h_split = estimate_transform_section_height(true, UniformScaleCheckState::Unchecked);
        let h_mix =
            estimate_transform_section_height(true, UniformScaleCheckState::PartiallyChecked);
        assert_eq!(h_split - h_uni, 44.0);
        assert_eq!(h_mix, h_split);
    }

    #[test]
    fn capcut_10_transform_inspector_ui_interactions_e2e_rea() {
        use capcut_core::editor::MediaAssetKind;

        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("TfUiRea", "C:/Projects");
        let m1 = st.add_imported_media(
            "C:/Videos/sample.mp4".to_owned(),
            "sample.mp4".to_owned(),
            MediaAssetKind::Video,
            10.0,
            1920,
            1080,
            30.0,
            "08:10:00".to_owned(),
        );
        let c1 = st
            .add_media_to_timeline_on_track(m1, 0.0, 1.0, 0, 0.0, false, "08:10:01".to_owned())
            .expect("c1");
        st.select_single_timeline_clip(c1);
        st.timeline_playhead_secs = 2.0;

        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(340.0, 500.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let panel_bg = rgb(EditorPalette::PANEL_BG);

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>|
         -> VideoInspectorFeedback {
            let mut fb = VideoInspectorFeedback::default();
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let summary = st.transform_inspector_summary().expect("summary");
                let mut y = 14.0;
                render_transform_section(
                    ui,
                    st,
                    summary,
                    12.0,
                    328.0,
                    316.0,
                    &mut y,
                    panel_bg,
                    &icons,
                    ct,
                    uv,
                    &mut fb,
                );
            });
            out.textures_delta.clear();
            fb
        };

        let click_at = |ctx: &egui::Context,
                        st: &mut EditorWorkspaceState,
                        ct: &mut ClearTypeTextCache,
                        t: &mut f64,
                        pos: Pos2|
         -> VideoInspectorFeedback {
            *t += 0.05;
            let _ = run_frame(
                ctx,
                st,
                ct,
                *t,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            *t += 0.05;
            run_frame(
                ctx,
                st,
                ct,
                *t,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            )
        };

        let mut t = 1.0;
        let _ = run_frame(&ctx, &mut st, &mut ct, t, vec![]);

        // 1. Click Scale spinbox numeric area (row y = 14+34+18 = 66, x = right_x-34-6-66 = 222..288 -> x=240, y=77)
        //    then type "12000" + Enter -> clamps to 9999% and emits "Maximum scale reached" toast!
        let scale_box_pos = Pos2::new(240.0, 77.0);
        let _ = click_at(&ctx, &mut st, &mut ct, &mut t, scale_box_pos);
        t += 0.05;
        let _ = run_frame(&ctx, &mut st, &mut ct, t, vec![egui::Event::Text("12000".to_owned())]);
        t += 0.05;
        let fb_max = run_frame(
            &ctx,
            &mut st,
            &mut ct,
            t,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(fb_max.toast, Some(TRANSFORM_MAX_SCALE_TOAST));
        assert!(fb_max.pause_playback);
        assert!((st.selected_timeline_clip().unwrap().transform.scale_x - 9999.0).abs() < 1e-2);

        // 2. Click header `< ◇ >` center diamond (`right_x - 34 = 294..328`, center x = 311, y = 25) -> adds keyframes!
        let fb_kf = click_at(&ctx, &mut st, &mut ct, &mut t, Pos2::new(311.0, 25.0));
        assert!(fb_kf.pause_playback);
        assert!(!st.selected_timeline_clip().unwrap().transform_keyframes.is_empty());

        // 3. Click Uniform scale toggle (`y = 14 + 34 + 44 = 92`, switch center x = 328 - 16 = 312, y = 103).
        let fb_uni = click_at(&ctx, &mut st, &mut ct, &mut t, Pos2::new(312.0, 103.0));
        assert!(fb_uni.pause_playback);
        assert!(!st.selected_timeline_clip().unwrap().transform.uniform_scale);

        // 4. Click header `Reset ↺` (`kf_hdr.min.x - 24 = 270..288`, center x = 279, y = 25) -> restores 100% + uniform ON + clears keyframes!
        let fb_reset = click_at(&ctx, &mut st, &mut ct, &mut t, Pos2::new(279.0, 25.0));
        assert!(fb_reset.pause_playback);
        let clip = st.selected_timeline_clip().unwrap();
        assert!((clip.transform.scale_x - 100.0).abs() < 1e-2);
        assert!(clip.transform.uniform_scale);
        assert!(clip.transform_keyframes.is_empty());

        // 5. Collapse Transform section by clicking header fold hit (`x = 40, y = 25`).
        let _ = click_at(&ctx, &mut st, &mut ct, &mut t, Pos2::new(40.0, 25.0));
        assert!(!st.transform_expanded);
    }
}
