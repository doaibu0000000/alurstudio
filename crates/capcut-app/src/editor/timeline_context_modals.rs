//! CapCut 10.0 interactive modals & floating panels launched from the Timeline Clip Right-Click
//! Context Menu:
//! - `Paste attributes` (`PasteSegmentAttribute.qml`)
//! - `EditPilot` assistant drawer (`CommonAgent` local command runner)
//! - `AI edit` visual enhancement & prompt-driven edit panel
//! - `AI extend` FFmpeg clip extension modal
//! - `Edit > Crop` aspect ratio & custom crop rect modal
//! - `Generate audio` FFmpeg/SAPI `.wav` generator modal
//! - `Save preset` JSON preset creator & manager (`clip_presets.json`)
//! - `Trim clip` source-window trimmer modal (`MaterialReplacementEditorView.qml`)

use ::timeline::{
    KeyframeTimingMode, PasteAttributesSelection, SavedClipPreset,
};

pub use super::crop_modal::CropClipModalState;

use super::timeline_context_workers::{
    ensure_clip_presets_loaded, ensure_tl_ctx_async_sender, launch_transcript_for_selected_clips,
    persist_clip_presets, spawn_ai_extend_worker, spawn_clip_split_scenes_worker,
    spawn_generate_audio_worker, AiExtendMethod, GenerateAudioKind,
};
use super::*;

/// Modal state for `Paste attributes` (`PasteSegmentAttribute.qml`).
#[derive(Debug, Clone, Default)]
pub struct PasteAttributesModalState {
    pub open: bool,
    pub selection: PasteAttributesSelection,
}

/// Floating panel state for `EditPilot` local assistant (`CommonAgent`).
#[derive(Debug, Clone, Default)]
pub struct EditPilotPanelState {
    pub open: bool,
    pub clip_id: Option<u64>,
    pub prompt: String,
    pub log: Vec<String>,
}

/// Floating panel state for `AI edit` local visual edit assistant.
#[derive(Debug, Clone, Default)]
pub struct AiEditPanelState {
    pub open: bool,
    pub clip_id: Option<u64>,
    pub prompt: String,
    pub last_applied: Option<String>,
}

/// Modal state for `AI extend` (FFmpeg video extension).
#[derive(Debug, Clone)]
pub struct AiExtendModalState {
    pub open: bool,
    pub clip_id: u64,
    pub extend_secs: f32,
    pub at_start: bool,
    pub method: AiExtendMethod,
}

impl Default for AiExtendModalState {
    fn default() -> Self {
        Self {
            open: false,
            clip_id: 0,
            extend_secs: 2.0,
            at_start: false,
            method: AiExtendMethod::SmoothSlowMotion,
        }
    }
}

/// Modal state for `Generate audio` (real FFmpeg/SAPI `.wav` synthesizer).
#[derive(Debug, Clone)]
pub struct GenerateAudioModalState {
    pub open: bool,
    pub anchor_start_secs: f64,
    pub kind: GenerateAudioKind,
    pub duration_secs: f32,
    pub tts_text: String,
}

impl Default for GenerateAudioModalState {
    fn default() -> Self {
        Self {
            open: false,
            anchor_start_secs: 0.0,
            kind: GenerateAudioKind::WhooshSfx,
            duration_secs: 2.5,
            tts_text: "Welcome to AlurStudio".to_owned(),
        }
    }
}

/// Modal state for `Save preset` (`clip_presets.json`).
#[derive(Debug, Clone)]
pub struct SavePresetModalState {
    pub open: bool,
    pub clip_id: u64,
    pub name: String,
    pub include_transform: bool,
    pub include_blend: bool,
    pub include_effects: bool,
    pub include_audio: bool,
}

impl Default for SavePresetModalState {
    fn default() -> Self {
        Self {
            open: false,
            clip_id: 0,
            name: String::new(),
            include_transform: true,
            include_blend: true,
            include_effects: true,
            include_audio: true,
        }
    }
}

/// Modal state for `Trim clip` (`MaterialReplacementEditorView.qml`).
#[derive(Debug, Clone, Default)]
pub struct TrimClipModalState {
    pub open: bool,
    pub clip_id: u64,
    pub trim_in: f64,
    pub trim_out: f64,
    pub source_max_secs: f64,
}

fn paint_modal_frame(painter: &egui::Painter, rect: Rect) {
    let shadow = egui::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
    };
    painter.add(shadow.as_shape(rect, CornerRadius::same(8)));
    painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(0x26, 0x26, 0x26));
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)),
        StrokeKind::Inside,
    );
}

fn paint_modal_titlebar(
    ui: &mut egui::Ui,
    rect: Rect,
    title: &str,
    id_salt: &str,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let bg = Color32::from_rgb(0x26, 0x26, 0x26);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rect.min.x + 16.0).round(), (rect.min.y + 19.0).round()),
        title,
        13.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xF0, 0xF0, 0xF4),
        bg,
    );
    let close_r = Rect::from_center_size(
        Pos2::new((rect.max.x - 18.0).round(), (rect.min.y + 19.0).round()),
        Vec2::splat(20.0),
    );
    let resp = ui.interact(close_r, egui::Id::NULL.with(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(close_r, CornerRadius::same(4), Color32::from_rgb(0x38, 0x38, 0x3C));
    }
    let c = close_r.center();
    let st = Stroke::new(1.4, Color32::from_rgb(0xC0, 0xC0, 0xC6));
    ui.painter().line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], st);
    ui.painter().line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], st);
    ui.painter().hline(
        (rect.min.x + 1.0)..=(rect.max.x - 1.0),
        (rect.min.y + 38.0).round(),
        Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x38)),
    );
    resp.clicked()
}

fn paint_modal_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    label: &str,
    primary: bool,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let resp = ui.interact(
        rect,
        id,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let (bg, fg) = if !enabled {
        (Color32::from_rgb(0x32, 0x32, 0x36), Color32::from_rgb(0x6E, 0x6E, 0x74))
    } else if primary {
        if resp.is_pointer_button_down_on() {
            (Color32::from_rgb(0x00, 0x6A, 0x72), Color32::WHITE)
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            (rgb(EditorPalette::BRAND_CYAN_HOVER), Color32::WHITE)
        } else {
            (rgb(EditorPalette::BRAND_CYAN), Color32::WHITE)
        }
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(0x36, 0x36, 0x3A), Color32::WHITE)
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        (Color32::from_rgb(0x52, 0x52, 0x58), Color32::WHITE)
    } else {
        (Color32::from_rgb(0x42, 0x42, 0x48), Color32::from_rgb(0xEA, 0xEA, 0xEE))
    };
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(rect.center().x.round(), (rect.center().y - 0.5).round()),
        label,
        11.5,
        CtWeight::SemiBold,
        fg,
        bg,
    );
    enabled && resp.clicked()
}

fn paint_modal_checkbox_row(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    label: &str,
    checked: &mut bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *checked = !*checked;
    }
    let box_r = Rect::from_center_size(
        Pos2::new((rect.min.x + 8.0).round(), rect.center().y.round()),
        Vec2::splat(13.0),
    );
    timeline_toolbar::paint_popup_checkbox(ui.painter(), box_r, *checked, editor_icons);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((rect.min.x + 22.0).round(), rect.center().y.round()),
        label,
        11.5,
        CtWeight::Regular,
        Color32::from_rgb(0xE8, 0xE8, 0xEC),
        Color32::from_rgb(0x26, 0x26, 0x26),
    );
}

/// Executes a natural-language or quick-chip local EditPilot command on the active Timeline state.
/// Returns a concise human-readable outcome message.
pub(super) fn execute_editpilot_local_command(
    raw_cmd: &str,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: egui::Context,
    now: f64,
) -> String {
    let cmd = raw_cmd.trim().to_ascii_lowercase();
    if cmd.is_empty() {
        return "Enter a command or click a quick action.".to_owned();
    }
    if cmd.contains("caption") || cmd.contains("transcript") || cmd.contains("subtitle") {
        let targets = state.selected_timeline_clip_ids_effective();
        if launch_transcript_for_selected_clips(state, ui_state, &targets, ctx, now) {
            return "Started local Whisper caption transcription.".to_owned();
        }
        return "No audible clip available for captions.".to_owned();
    }
    if cmd.contains("filler") {
        state.caption_inspector_tab = 0;
        state.caption_filter_words_mode = true;
        return "Opened Remove filler words view in Captions inspector.".to_owned();
    }
    if cmd.contains("scene") {
        if let Some(clip) = state.selected_timeline_clip().cloned()
            && let Some(asset) = state.media_by_id(clip.media_id).cloned()
            && asset.kind == MediaAssetKind::Video
            && std::path::Path::new(&asset.path).is_file()
        {
            let tx = ensure_tl_ctx_async_sender(ui_state);
            spawn_clip_split_scenes_worker(
                clip.id,
                asset.path,
                clip.trim_in_secs,
                clip.duration_secs(),
                tx,
                ctx,
            );
            return "Running FFmpeg scene-change detection...".to_owned();
        }
        return "Select an online video clip to split scenes.".to_owned();
    }
    if cmd.contains("extract audio") || cmd.contains("restore audio") {
        return match state.extract_or_restore_audio_selected_clip() {
            Some(true) => {
                ui_state.reset_player_cache();
                "Extracted audio to dedicated Audio track.".to_owned()
            }
            Some(false) => {
                ui_state.reset_player_cache();
                "Restored embedded audio to video clip.".to_owned()
            }
            None => "Select an unlocked video clip to extract audio.".to_owned(),
        };
    }
    if cmd.contains("loudness") || cmd.contains("normalize") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.normalize_loudness = true) {
            return "Enabled Normalize loudness on selected clip.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("color") || cmd.contains("auto adjust") || cmd.contains("bright") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.auto_adjust = true) {
            ui_state.reset_player_cache();
            return "Applied Auto adjust color enhancement.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("remove background") || cmd.contains("cutout") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.auto_removal = true) {
            ui_state.reset_player_cache();
            return "Enabled Auto background removal.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("stabiliz") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.stabilize = true) {
            ui_state.reset_player_cache();
            return "Enabled video Stabilization.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("enhance") || cmd.contains("quality") || cmd.contains("sharp") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.enhance_quality = true) {
            ui_state.reset_player_cache();
            return "Enabled Enhance quality on selected clip.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("noise") || cmd.contains("denoise") {
        if state.mutate_selected_clip_quick_tools(true, |q| q.reduce_noise = true) {
            return "Enabled Audio noise reduction.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("mirror") || cmd.contains("flip") {
        if state.mirror_selected_timeline_clip() {
            ui_state.reset_player_cache();
            return "Toggled horizontal Mirror on selected clip.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("rotate") {
        if state.rotate_selected_timeline_clip_90() {
            ui_state.reset_player_cache();
            return "Rotated selected clip by +90°.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("reverse") {
        if state.toggle_reverse_selected_timeline_clip() {
            ui_state.reset_player_cache();
            return "Toggled Reverse playback on selected clip.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("freeze") {
        if state.freeze_selected_timeline_clip_at_playhead() {
            ui_state.reset_player_cache();
            return "Inserted 3.0s Freeze frame at playhead.".to_owned();
        }
        return "No unlocked visual clip selected.".to_owned();
    }
    if cmd.contains("split") {
        if state.split_timeline_at_playhead() {
            ui_state.reset_player_cache();
            return "Split clip at playhead.".to_owned();
        }
        return "Move playhead inside the clip to split.".to_owned();
    }
    if cmd.contains("mute") {
        if state.adjust_selected_clips_volume_db(-80.0) {
            return "Muted selected clip audio.".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("deactivate") || cmd.contains("disable") || cmd.contains("activate") {
        if state.toggle_activate_selected_clips() {
            ui_state.reset_player_cache();
            return "Toggled Activate/Deactivate on selected clip(s).".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    if cmd.contains("undo") {
        if state.undo_timeline() {
            ui_state.reset_player_cache();
            return "Undid last timeline edit.".to_owned();
        }
        return "Nothing to undo.".to_owned();
    }
    if cmd.contains("delete") {
        if state.delete_selected_timeline_clip() {
            ui_state.reset_player_cache();
            return "Deleted selected clip(s).".to_owned();
        }
        return "No unlocked clip selected.".to_owned();
    }
    "Local EditPilot supports: captions, split scenes, auto adjust color, enhance quality, stabilize, remove background, normalize loudness, reduce noise, extract audio, mirror, rotate, reverse, freeze, split, mute, deactivate, undo, delete.".to_owned()
}

/// Applies an `AI edit` local preset or prompt to the targeted clip with atomic Undo.
pub(super) fn apply_ai_edit_preset_or_prompt(
    prompt: &str,
    target_clip_id: Option<u64>,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> Option<String> {
    let p = prompt.trim().to_ascii_lowercase();
    if p.is_empty() {
        return None;
    }
    let sel_id = target_clip_id.or(state.selected_timeline_clip_id)?;
    let idx = state.timeline_clips.iter().position(|c| c.id == sel_id)?;
    if state.is_track_locked(state.timeline_clips[idx].track_index) {
        return None;
    }
    state.timeline_undo_stack.push(state.timeline_clips.clone());
    state.timeline_redo_stack.clear();
    let clip = &mut state.timeline_clips[idx];

    let applied_label = if p.contains("cinematic") || p.contains("color") || p.contains("grade") {
        clip.quick_tools.auto_adjust = true;
        clip.quick_tools.auto_adjust_intensity = 72;
        clip.quick_tools.enhance_quality = true;
        "AI edit: Cinematic color & clarity".to_owned()
    } else if p.contains("relight") || p.contains("bright") || p.contains("light") {
        clip.quick_tools.auto_adjust = true;
        clip.quick_tools.auto_adjust_intensity = 65;
        clip.meta.basic_fx.relight_enabled = true;
        state.relight_enabled = true;
        state.relight_expanded = true;
        "AI edit: Studio relight".to_owned()
    } else if p.contains("background") || p.contains("remove") || p.contains("cutout") {
        clip.quick_tools.auto_removal = true;
        "AI edit: Background removal".to_owned()
    } else if p.contains("stabil") || p.contains("smooth") || p.contains("motion") {
        clip.quick_tools.stabilize = true;
        clip.quick_tools.optical_flow = true;
        clip.meta.basic_fx.motion_blur_enabled = true;
        state.motion_blur_enabled = true;
        "AI edit: Stabilize & smooth motion".to_owned()
    } else if p.contains("denoise") || p.contains("clean") || p.contains("sharp") || p.contains("upscale") {
        clip.quick_tools.enhance_quality = true;
        clip.quick_tools.reduce_image_noise = true;
        "AI edit: Denoise & sharpen".to_owned()
    } else {
        clip.quick_tools.auto_adjust = true;
        clip.quick_tools.enhance_quality = true;
        format!("AI edit: {}", prompt.trim())
    };
    if !clip.meta.active_effects.contains(&applied_label) {
        clip.meta.active_effects.push(applied_label.clone());
    }
    ui_state.reset_player_cache();
    Some(applied_label)
}

/// Renders ALL active Timeline clip context menu modals & floating drawers.
pub(super) fn show_timeline_context_modals(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    show_paste_attributes_modal(ui, parent_rect, state, ui_state, editor_icons, cleartype_text);
    show_editpilot_panel(ui, parent_rect, state, ui_state, cleartype_text);
    show_ai_edit_panel(ui, parent_rect, state, ui_state, cleartype_text);
    show_ai_extend_modal(ui, parent_rect, state, ui_state, cleartype_text);
    super::crop_modal::show_crop_clip_modal(ui, parent_rect, state, ui_state, cleartype_text);
    show_generate_audio_modal(ui, parent_rect, ui_state, cleartype_text);
    show_save_preset_modal(ui, parent_rect, state, ui_state, editor_icons, cleartype_text);
    show_trim_clip_modal(ui, parent_rect, state, ui_state, cleartype_text);
}

/// 1. CapCut 10.0 `Paste attributes` modal (`PasteSegmentAttribute.qml`).
fn show_paste_attributes_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.paste_attrs_modal.open {
        return;
    }
    let Some(copied) = ui_state.copied_clip_attributes.clone() else {
        ui_state.paste_attrs_modal.open = false;
        return;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.paste_attrs_modal.open = false;
        return;
    }

    const W: f32 = 340.0;
    const H: f32 = 334.0;
    let modal_pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let mut do_paste = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_paste_attrs_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "Paste attributes", "ed_pa_close", cleartype_text) {
                do_cancel = true;
            }

            let sel = &mut ui_state.paste_attrs_modal.selection;
            let mut y = rect.min.y + 48.0;
            let row_w = W - 32.0;
            let rows: [(&str, &mut bool); 7] = [
                ("Video: Transform & Keyframes", &mut sel.transform),
                ("Video: Blend & Opacity", &mut sel.blend),
                ("Video: Crop", &mut sel.crop),
                ("Video: Effects & Enhancements", &mut sel.visual_effects),
                ("Color: Restore LUT", &mut sel.restore_lut),
                ("Audio: Volume & Voice DSP", &mut sel.audio),
                ("Speed: Rate, Reverse & Curve", &mut sel.speed),
            ];
            for (i, (label, flag)) in rows.into_iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, y), Vec2::new(row_w, 24.0));
                paint_modal_checkbox_row(
                    ui,
                    rr,
                    egui::Id::NULL.with(("ed_pa_chk", i)),
                    label,
                    flag,
                    editor_icons,
                    cleartype_text,
                );
                y += 26.0;
            }

            // Keyframe timing row (`PasteSegmentAttribute.qml:373-415`: Maintain / Stretch to fit)
            ui.painter().hline(
                (rect.min.x + 16.0)..=(rect.max.x - 16.0),
                y + 4.0,
                Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3A)),
            );
            let kf_y = y + 20.0;
            let has_kf = copied.has_keyframes();
            let kf_fg = if has_kf {
                Color32::from_rgb(0xD8, 0xD8, 0xDC)
            } else {
                Color32::from_rgb(0x6C, 0x6C, 0x72)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, kf_y),
                "Keyframe timing:",
                11.0,
                CtWeight::Regular,
                kf_fg,
                Color32::from_rgb(0x26, 0x26, 0x26),
            );
            let m_rect = Rect::from_min_size(Pos2::new(rect.min.x + 124.0, kf_y - 11.0), Vec2::new(82.0, 22.0));
            let s_rect = Rect::from_min_size(Pos2::new(rect.min.x + 212.0, kf_y - 11.0), Vec2::new(112.0, 22.0));
            if paint_modal_button(
                ui,
                m_rect,
                egui::Id::NULL.with("ed_pa_kf_maintain"),
                "Maintain",
                sel.keyframe_timing == KeyframeTimingMode::Maintain,
                has_kf,
                cleartype_text,
            ) {
                sel.keyframe_timing = KeyframeTimingMode::Maintain;
            }
            if paint_modal_button(
                ui,
                s_rect,
                egui::Id::NULL.with("ed_pa_kf_stretch"),
                "Stretch to fit",
                sel.keyframe_timing == KeyframeTimingMode::StretchToFit,
                has_kf,
                cleartype_text,
            ) {
                sel.keyframe_timing = KeyframeTimingMode::StretchToFit;
            }

            let btn_y = rect.max.y - 38.0;
            let paste_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let cancel_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            if paint_modal_button(
                ui,
                paste_r,
                egui::Id::NULL.with("ed_pa_confirm"),
                "Paste",
                true,
                sel.any_selected(),
                cleartype_text,
            ) {
                do_paste = true;
            }
            if paint_modal_button(
                ui,
                cancel_r,
                egui::Id::NULL.with("ed_pa_cancel"),
                "Cancel",
                false,
                true,
                cleartype_text,
            ) {
                do_cancel = true;
            }
        });

    if do_paste {
        let count = state.paste_attributes_to_selected_clips(
            &copied,
            ui_state.paste_attrs_modal.selection,
        );
        ui_state.paste_attrs_modal.open = false;
        if count > 0 {
            ui_state.reset_player_cache();
            let now = ui.input(|i| i.time);
            ui_state.show_timeline_toast(
                if count == 1 {
                    "Attributes pasted"
                } else {
                    "Attributes pasted to selected clips"
                },
                now,
            );
        }
    } else if do_cancel {
        ui_state.paste_attrs_modal.open = false;
    }
}

/// 2. Interactive local `EditPilot` floating assistant drawer.
fn show_editpilot_panel(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.editpilot_panel.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.editpilot_panel.open = false;
        return;
    }
    const W: f32 = 340.0;
    const H: f32 = 360.0;
    let pos = Pos2::new(
        (parent_rect.max.x - W - 20.0).max(parent_rect.min.x + 12.0).round(),
        (parent_rect.min.y + 62.0).round(),
    );
    let clip_name = ui_state
        .editpilot_panel
        .clip_id
        .and_then(|cid| state.timeline_clips.iter().find(|c| c.id == cid))
        .or_else(|| state.selected_timeline_clip())
        .and_then(|c| state.media_by_id(c.media_id))
        .map_or_else(|| "Selected clip".to_owned(), |a| a.file_name.clone());

    let mut run_cmd: Option<String> = None;
    let mut close_req = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_editpilot_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "EditPilot (Local Assistant)", "ed_ep_close", cleartype_text) {
                close_req = true;
            }
            let bg = Color32::from_rgb(0x26, 0x26, 0x26);
            // Attached clip chip
            let chip_r = Rect::from_min_size(Pos2::new(rect.min.x + 14.0, rect.min.y + 46.0), Vec2::new(W - 28.0, 24.0));
            ui.painter()
                .rect_filled(chip_r, CornerRadius::same(4), Color32::from_rgb(0x1C, 0x33, 0x36));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(chip_r.min.x + 8.0, chip_r.center().y),
                &format!("Original clip: {clip_name}"),
                10.5,
                CtWeight::Regular,
                rgb(EditorPalette::BRAND_CYAN),
                Color32::from_rgb(0x1C, 0x33, 0x36),
            );

            // Quick local action chips
            const CHIPS: [&str; 6] = [
                "Auto captions",
                "Split scenes",
                "Auto adjust color",
                "Normalize loudness",
                "Extract audio",
                "Remove filler words",
            ];
            let chip_w = ((W - 36.0) * 0.5).floor();
            for (i, label) in CHIPS.iter().enumerate() {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                let cr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 14.0 + col * (chip_w + 8.0), rect.min.y + 80.0 + row * 28.0),
                    Vec2::new(chip_w, 22.0),
                );
                if paint_modal_button(
                    ui,
                    cr,
                    egui::Id::NULL.with(("ed_ep_chip", i)),
                    label,
                    false,
                    true,
                    cleartype_text,
                ) {
                    run_cmd = Some((*label).to_owned());
                }
            }

            // Task log area
            let log_r = Rect::from_min_max(
                Pos2::new(rect.min.x + 14.0, rect.min.y + 170.0),
                Pos2::new(rect.max.x - 14.0, rect.max.y - 54.0),
            );
            ui.painter()
                .rect_filled(log_r, CornerRadius::same(4), Color32::from_rgb(0x1B, 0x1B, 0x1E));
            if ui_state.editpilot_panel.log.is_empty() {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(log_r.min.x + 8.0, log_r.min.y + 16.0),
                    "Describe what you'd like to edit (runs locally).",
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0x88, 0x88, 0x90),
                    Color32::from_rgb(0x1B, 0x1B, 0x1E),
                );
            } else {
                let visible_lines: Vec<&String> = ui_state
                    .editpilot_panel
                    .log
                    .iter()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                for (li, msg) in visible_lines.iter().enumerate() {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(log_r.min.x + 8.0, log_r.min.y + 14.0 + (li as f32) * 19.0),
                        msg,
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0xDC, 0xDC, 0xE2),
                        Color32::from_rgb(0x1B, 0x1B, 0x1E),
                    );
                }
            }

            // Bottom prompt input + Send button
            let inp_r = Rect::from_min_size(
                Pos2::new(rect.min.x + 14.0, rect.max.y - 42.0),
                Vec2::new(W - 92.0, 26.0),
            );
            ui.painter()
                .rect_filled(inp_r, CornerRadius::same(4), Color32::from_rgb(0x12, 0x12, 0x14));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inp_r.shrink2(Vec2::new(6.0, 4.0))));
            let te_resp = child.add_sized(
                Vec2::new(inp_r.width() - 12.0, 18.0),
                egui::TextEdit::singleline(&mut ui_state.editpilot_panel.prompt)
                    .id(egui::Id::NULL.with("ed_ep_prompt_input"))
                    .frame(egui::Frame::NONE)
                    .hint_text("e.g. split, mirror, normalize loudness...")
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .text_color(Color32::from_rgb(0xEC, 0xEC, 0xF0)),
            );
            if te_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                run_cmd = Some(std::mem::take(&mut ui_state.editpilot_panel.prompt));
            }
            let send_r = Rect::from_min_size(
                Pos2::new(rect.max.x - 70.0, rect.max.y - 42.0),
                Vec2::new(56.0, 26.0),
            );
            if paint_modal_button(
                ui,
                send_r,
                egui::Id::NULL.with("ed_ep_send"),
                "Send",
                true,
                !ui_state.editpilot_panel.prompt.trim().is_empty(),
                cleartype_text,
            ) {
                run_cmd = Some(std::mem::take(&mut ui_state.editpilot_panel.prompt));
            }
            let _ = bg;
        });

    if close_req {
        ui_state.editpilot_panel.open = false;
    } else if let Some(cmd) = run_cmd {
        let now = ui.input(|i| i.time);
        let reply = execute_editpilot_local_command(&cmd, state, ui_state, ui.ctx().clone(), now);
        ui_state.editpilot_panel.log.push(format!("> {cmd}"));
        ui_state.editpilot_panel.log.push(reply);
    }
}

/// 3. Interactive `AI edit` local visual edit panel.
fn show_ai_edit_panel(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.ai_edit_panel.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.ai_edit_panel.open = false;
        return;
    }
    const W: f32 = 340.0;
    const H: f32 = 286.0;
    let pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let clip_name = ui_state
        .ai_edit_panel
        .clip_id
        .and_then(|cid| state.timeline_clips.iter().find(|c| c.id == cid))
        .or_else(|| state.selected_timeline_clip())
        .and_then(|c| state.media_by_id(c.media_id))
        .map_or_else(|| "Selected clip".to_owned(), |a| a.file_name.clone());
    let mut apply_prompt: Option<String> = None;
    let mut close_req = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_ai_edit_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "AI edit", "ed_aie_close", cleartype_text) {
                close_req = true;
            }
            let bg = Color32::from_rgb(0x26, 0x26, 0x26);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 56.0),
                &format!("Clip: {clip_name}"),
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::BRAND_CYAN),
                bg,
            );
            const PRESETS: [&str; 4] = [
                "Cinematic color grade",
                "Studio relight",
                "Remove background",
                "Denoise & sharpen",
            ];
            let pw = ((W - 40.0) * 0.5).floor();
            for (i, label) in PRESETS.iter().enumerate() {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                let br = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0 + col * (pw + 8.0), rect.min.y + 72.0 + row * 30.0),
                    Vec2::new(pw, 24.0),
                );
                if paint_modal_button(
                    ui,
                    br,
                    egui::Id::NULL.with(("ed_aie_preset", i)),
                    label,
                    false,
                    true,
                    cleartype_text,
                ) {
                    apply_prompt = Some((*label).to_owned());
                }
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 148.0),
                "Describe edit (applied locally via real-time filters):",
                10.5,
                CtWeight::Regular,
                Color32::from_rgb(0x9C, 0x9C, 0xA4),
                bg,
            );
            let inp_r = Rect::from_min_size(
                Pos2::new(rect.min.x + 16.0, rect.min.y + 162.0),
                Vec2::new(W - 32.0, 52.0),
            );
            ui.painter()
                .rect_filled(inp_r, CornerRadius::same(4), Color32::from_rgb(0x12, 0x12, 0x14));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inp_r.shrink(6.0)));
            child.add_sized(
                inp_r.shrink(12.0).size(),
                egui::TextEdit::multiline(&mut ui_state.ai_edit_panel.prompt)
                    .id(egui::Id::NULL.with("ed_aie_prompt"))
                    .frame(egui::Frame::NONE)
                    .hint_text("e.g. bright cinematic relight, remove background, stabilize...")
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .text_color(Color32::from_rgb(0xEC, 0xEC, 0xF0)),
            );

            if let Some(ref applied) = ui_state.ai_edit_panel.last_applied {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rect.min.x + 16.0, rect.min.y + 228.0),
                    &format!("Applied: {applied}"),
                    10.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::BRAND_CYAN),
                    bg,
                );
            }

            let btn_y = rect.max.y - 36.0;
            let ok_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let can_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            if paint_modal_button(
                ui,
                ok_r,
                egui::Id::NULL.with("ed_aie_apply"),
                "Apply",
                true,
                !ui_state.ai_edit_panel.prompt.trim().is_empty(),
                cleartype_text,
            ) {
                apply_prompt = Some(ui_state.ai_edit_panel.prompt.clone());
            }
            if paint_modal_button(
                ui,
                can_r,
                egui::Id::NULL.with("ed_aie_cancel"),
                "Close",
                false,
                true,
                cleartype_text,
            ) {
                close_req = true;
            }
        });

    if close_req {
        ui_state.ai_edit_panel.open = false;
    } else if let Some(p) = apply_prompt
        && let Some(applied) =
            apply_ai_edit_preset_or_prompt(&p, ui_state.ai_edit_panel.clip_id, state, ui_state)
    {
        ui_state.ai_edit_panel.last_applied = Some(applied.clone());
        let now = ui.input(|i| i.time);
        ui_state.show_timeline_toast(applied, now);
    }
}

/// 4. `AI extend` modal launching real FFmpeg clip extension.
fn show_ai_extend_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.ai_extend_modal.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.ai_extend_modal.open = false;
        return;
    }
    const W: f32 = 320.0;
    const H: f32 = 236.0;
    let pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let mut start_extend = false;
    let mut close_req = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_ai_extend_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "AI extend", "ed_aix_close", cleartype_text) {
                close_req = true;
            }
            let bg = Color32::from_rgb(0x26, 0x26, 0x26);
            // Duration row
            let dur_r = Rect::from_min_size(Pos2::new(rect.min.x + 8.0, rect.min.y + 48.0), Vec2::new(W - 16.0, 26.0));
            let val = (ui_state.ai_extend_modal.extend_secs * 10.0).round() as i32;
            if let Some(nv) = timeline_toolbar::paint_popup_slider_row(
                ui,
                "ed_aix_dur_slider",
                dur_r,
                "Seconds×10",
                val,
                10,
                50,
                cleartype_text,
            ) {
                ui_state.ai_extend_modal.extend_secs = (nv as f32) / 10.0;
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 84.0),
                &format!("Extension length: {:.1}s", ui_state.ai_extend_modal.extend_secs),
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0xC8, 0xC8, 0xCE),
                bg,
            );
            // Direction toggle (End / Start)
            let end_r = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, rect.min.y + 102.0), Vec2::new(140.0, 24.0));
            let start_r = Rect::from_min_size(Pos2::new(rect.min.x + 164.0, rect.min.y + 102.0), Vec2::new(140.0, 24.0));
            if paint_modal_button(
                ui,
                end_r,
                egui::Id::NULL.with("ed_aix_dir_end"),
                "Extend end",
                !ui_state.ai_extend_modal.at_start,
                true,
                cleartype_text,
            ) {
                ui_state.ai_extend_modal.at_start = false;
            }
            if paint_modal_button(
                ui,
                start_r,
                egui::Id::NULL.with("ed_aix_dir_start"),
                "Extend start",
                ui_state.ai_extend_modal.at_start,
                true,
                cleartype_text,
            ) {
                ui_state.ai_extend_modal.at_start = true;
            }
            // Method selector
            let mw = ((W - 44.0) / 3.0).floor();
            for (i, m) in AiExtendMethod::ALL.iter().enumerate() {
                let mr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0 + (i as f32) * (mw + 6.0), rect.min.y + 138.0),
                    Vec2::new(mw, 26.0),
                );
                let short = match m {
                    AiExtendMethod::SmoothSlowMotion => "Smooth",
                    AiExtendMethod::OpticalFlowInterp => "Flow",
                    AiExtendMethod::FreezeTailHold => "Hold",
                };
                if paint_modal_button(
                    ui,
                    mr,
                    egui::Id::NULL.with(("ed_aix_method", i)),
                    short,
                    ui_state.ai_extend_modal.method == *m,
                    true,
                    cleartype_text,
                ) {
                    ui_state.ai_extend_modal.method = *m;
                }
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 178.0),
                ui_state.ai_extend_modal.method.label(),
                10.5,
                CtWeight::Regular,
                Color32::from_rgb(0x98, 0x98, 0xA0),
                bg,
            );

            let btn_y = rect.max.y - 36.0;
            let go_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let can_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            if paint_modal_button(
                ui,
                go_r,
                egui::Id::NULL.with("ed_aix_go"),
                if ui_state.ai_extend_busy { "..." } else { "Extend" },
                true,
                !ui_state.ai_extend_busy,
                cleartype_text,
            ) {
                start_extend = true;
            }
            if paint_modal_button(
                ui,
                can_r,
                egui::Id::NULL.with("ed_aix_cancel"),
                "Cancel",
                false,
                true,
                cleartype_text,
            ) {
                close_req = true;
            }
        });

    if close_req {
        ui_state.ai_extend_modal.open = false;
    } else if start_extend {
        let cid = ui_state.ai_extend_modal.clip_id;
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
            && let Some(asset) = state.media_by_id(clip.media_id).cloned()
        {
            ui_state.ai_extend_busy = true;
            let tx = ensure_tl_ctx_async_sender(ui_state);
            spawn_ai_extend_worker(
                clip.id,
                asset.path,
                clip.trim_in_secs,
                clip.trim_out_secs,
                f64::from(ui_state.ai_extend_modal.extend_secs),
                ui_state.ai_extend_modal.at_start,
                ui_state.ai_extend_modal.method,
                tx,
                ui.ctx().clone(),
            );
            let now = ui.input(|i| i.time);
            ui_state.show_timeline_toast("Extending video...", now);
        }
        ui_state.ai_extend_modal.open = false;
    }
}

/// 6. `Generate audio` modal synthesizing real `.wav` clips onto the Audio Track.
fn show_generate_audio_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.generate_audio_modal.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.generate_audio_modal.open = false;
        return;
    }
    const W: f32 = 340.0;
    const H: f32 = 278.0;
    let pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let mut generate = false;
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_gen_audio_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "Generate audio", "ed_ga_close", cleartype_text) {
                cancel = true;
            }
            let bw = ((W - 40.0) * 0.5).floor();
            for (i, k) in GenerateAudioKind::ALL.iter().enumerate() {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                let br = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0 + col * (bw + 8.0), rect.min.y + 48.0 + row * 28.0),
                    Vec2::new(bw, 22.0),
                );
                if paint_modal_button(
                    ui,
                    br,
                    egui::Id::NULL.with(("ed_ga_kind", i)),
                    k.label(),
                    ui_state.generate_audio_modal.kind == *k,
                    true,
                    cleartype_text,
                ) {
                    ui_state.generate_audio_modal.kind = *k;
                }
            }

            if ui_state.generate_audio_modal.kind == GenerateAudioKind::VoiceoverTts {
                let inp_r = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0, rect.min.y + 142.0),
                    Vec2::new(W - 32.0, 56.0),
                );
                ui.painter()
                    .rect_filled(inp_r, CornerRadius::same(4), Color32::from_rgb(0x12, 0x12, 0x14));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inp_r.shrink(6.0)));
                child.add_sized(
                    inp_r.shrink(12.0).size(),
                    egui::TextEdit::multiline(&mut ui_state.generate_audio_modal.tts_text)
                        .id(egui::Id::NULL.with("ed_ga_tts"))
                        .frame(egui::Frame::NONE)
                        .hint_text("Enter voiceover script to synthesize via Windows SAPI...")
                        .font(FontId::new(11.0, FontFamily::Proportional))
                        .text_color(Color32::from_rgb(0xEC, 0xEC, 0xF0)),
                );
            } else {
                let sr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 8.0, rect.min.y + 148.0),
                    Vec2::new(W - 16.0, 26.0),
                );
                let val = (ui_state.generate_audio_modal.duration_secs * 10.0).round() as i32;
                if let Some(nv) = timeline_toolbar::paint_popup_slider_row(
                    ui,
                    "ed_ga_dur",
                    sr,
                    "Dur ×0.1s",
                    val,
                    5,
                    150,
                    cleartype_text,
                ) {
                    ui_state.generate_audio_modal.duration_secs = (nv as f32) / 10.0;
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rect.min.x + 16.0, rect.min.y + 184.0),
                    &format!("Length: {:.1}s (48 kHz stereo WAV)", ui_state.generate_audio_modal.duration_secs),
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xA8, 0xA8, 0xB0),
                    Color32::from_rgb(0x26, 0x26, 0x26),
                );
            }

            let btn_y = rect.max.y - 36.0;
            let go_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let can_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            if paint_modal_button(
                ui,
                go_r,
                egui::Id::NULL.with("ed_ga_go"),
                if ui_state.generate_audio_busy { "..." } else { "Generate" },
                true,
                !ui_state.generate_audio_busy,
                cleartype_text,
            ) {
                generate = true;
            }
            if paint_modal_button(ui, can_r, egui::Id::NULL.with("ed_ga_cancel"), "Cancel", false, true, cleartype_text) {
                cancel = true;
            }
        });

    if cancel {
        ui_state.generate_audio_modal.open = false;
    } else if generate {
        ui_state.generate_audio_busy = true;
        let tx = ensure_tl_ctx_async_sender(ui_state);
        spawn_generate_audio_worker(
            ui_state.generate_audio_modal.kind,
            f64::from(ui_state.generate_audio_modal.duration_secs),
            ui_state.generate_audio_modal.tts_text.clone(),
            ui_state.generate_audio_modal.anchor_start_secs,
            tx,
            ui.ctx().clone(),
        );
        ui_state.generate_audio_modal.open = false;
        let now = ui.input(|i| i.time);
        ui_state.show_timeline_toast("Generating audio...", now);
    }
}

/// 7. `Save preset` modal persisting real presets to `clip_presets.json` + one-click apply/delete.
fn show_save_preset_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.save_preset_modal.open {
        return;
    }
    ensure_clip_presets_loaded(ui_state);
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.save_preset_modal.open = false;
        return;
    }
    const W: f32 = 340.0;
    const H: f32 = 330.0;
    let pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let mut do_save = false;
    let mut do_cancel = false;
    let mut apply_idx: Option<usize> = None;
    let mut delete_idx: Option<usize> = None;

    egui::Area::new(egui::Id::NULL.with("ed_tl_save_preset_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "Save preset", "ed_sp_close", cleartype_text) {
                do_cancel = true;
            }
            let bg = Color32::from_rgb(0x26, 0x26, 0x26);
            let inp_r = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, rect.min.y + 48.0), Vec2::new(W - 32.0, 26.0));
            ui.painter()
                .rect_filled(inp_r, CornerRadius::same(4), Color32::from_rgb(0x10, 0x10, 0x12));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inp_r.shrink2(Vec2::new(6.0, 4.0))));
            child.add_sized(
                Vec2::new(inp_r.width() - 12.0, 18.0),
                egui::TextEdit::singleline(&mut ui_state.save_preset_modal.name)
                    .id(egui::Id::NULL.with("ed_sp_name"))
                    .frame(egui::Frame::NONE)
                    .hint_text("Preset name...")
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .text_color(Color32::from_rgb(0xEC, 0xEC, 0xF0)),
            );

            let m = &mut ui_state.save_preset_modal;
            let checks: [(&str, &mut bool); 4] = [
                ("Transform", &mut m.include_transform),
                ("Blend & Opacity", &mut m.include_blend),
                ("Visual effects & LUT", &mut m.include_effects),
                ("Audio volume & DSP", &mut m.include_audio),
            ];
            let cw = ((W - 40.0) * 0.5).floor();
            for (i, (lbl, flag)) in checks.into_iter().enumerate() {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                let cr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 16.0 + col * (cw + 8.0), rect.min.y + 82.0 + row * 24.0),
                    Vec2::new(cw, 22.0),
                );
                paint_modal_checkbox_row(
                    ui,
                    cr,
                    egui::Id::NULL.with(("ed_sp_chk", i)),
                    lbl,
                    flag,
                    editor_icons,
                    cleartype_text,
                );
            }

            // Saved presets list
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 144.0),
                &format!("Saved presets ({})", ui_state.saved_clip_presets.len()),
                11.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0xC8, 0xC8, 0xD0),
                bg,
            );
            let list_r = Rect::from_min_max(
                Pos2::new(rect.min.x + 16.0, rect.min.y + 158.0),
                Pos2::new(rect.max.x - 16.0, rect.max.y - 46.0),
            );
            ui.painter()
                .rect_filled(list_r, CornerRadius::same(4), Color32::from_rgb(0x1B, 0x1B, 0x1E));
            for (idx, preset) in ui_state.saved_clip_presets.iter().take(4).enumerate() {
                let ry = list_r.min.y + 6.0 + (idx as f32) * 28.0;
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(list_r.min.x + 8.0, ry + 11.0),
                    &preset.name,
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xE8, 0xE8, 0xEC),
                    Color32::from_rgb(0x1B, 0x1B, 0x1E),
                );
                let app_r = Rect::from_min_size(Pos2::new(list_r.max.x - 102.0, ry), Vec2::new(48.0, 22.0));
                let del_r = Rect::from_min_size(Pos2::new(list_r.max.x - 50.0, ry), Vec2::new(44.0, 22.0));
                if paint_modal_button(ui, app_r, egui::Id::NULL.with(("ed_sp_app", idx)), "Apply", true, true, cleartype_text) {
                    apply_idx = Some(idx);
                }
                if paint_modal_button(ui, del_r, egui::Id::NULL.with(("ed_sp_del", idx)), "Del", false, true, cleartype_text) {
                    delete_idx = Some(idx);
                }
            }

            let btn_y = rect.max.y - 36.0;
            let save_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let can_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            let can_save = !ui_state.save_preset_modal.name.trim().is_empty();
            if paint_modal_button(ui, save_r, egui::Id::NULL.with("ed_sp_save"), "Save", true, can_save, cleartype_text) {
                do_save = true;
            }
            if paint_modal_button(ui, can_r, egui::Id::NULL.with("ed_sp_cancel"), "Cancel", false, true, cleartype_text) {
                do_cancel = true;
            }
        });

    let now = ui.input(|i| i.time);
    if let Some(i) = apply_idx
        && let Some(preset) = ui_state.saved_clip_presets.get(i).cloned()
    {
        let n = state.apply_saved_preset_to_selected_clips(&preset);
        if n > 0 {
            ui_state.reset_player_cache();
            ui_state.show_timeline_toast(format!("Applied preset: {}", preset.name), now);
        }
        ui_state.save_preset_modal.open = false;
    } else if let Some(i) = delete_idx
        && i < ui_state.saved_clip_presets.len()
    {
        ui_state.saved_clip_presets.remove(i);
        let _ = persist_clip_presets(&ui_state.saved_clip_presets);
    } else if do_save {
        let cid = ui_state.save_preset_modal.clip_id;
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned() {
            let name = ui_state.save_preset_modal.name.trim().to_owned();
            let preset = SavedClipPreset::from_clip(
                name.clone(),
                &clip,
                ui_state.save_preset_modal.include_transform,
                ui_state.save_preset_modal.include_blend,
                ui_state.save_preset_modal.include_effects,
                ui_state.save_preset_modal.include_audio,
            );
            ui_state.saved_clip_presets.retain(|p| !p.name.eq_ignore_ascii_case(&name));
            ui_state.saved_clip_presets.push(preset);
            let _ = persist_clip_presets(&ui_state.saved_clip_presets);
            ui_state.show_timeline_toast(format!("Preset saved: {name}"), now);
        }
        ui_state.save_preset_modal.open = false;
    } else if do_cancel {
        ui_state.save_preset_modal.open = false;
    }
}

/// 8. `Trim clip` modal (`MaterialReplacementEditorView.qml`) adjusting source `[trim_in..trim_out]`.
fn show_trim_clip_modal(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.trim_clip_modal.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.trim_clip_modal.open = false;
        return;
    }
    const W: f32 = 380.0;
    const H: f32 = 224.0;
    let pos = Pos2::new(
        (parent_rect.center().x - W * 0.5).round(),
        (parent_rect.center().y - H * 0.5).round(),
    );
    let active_range = state.effective_timeline_range();
    let clip_start = state
        .timeline_clips
        .iter()
        .find(|c| c.id == ui_state.trim_clip_modal.clip_id)
        .map_or(0.0, |c| c.start_secs);
    let mut confirm = false;
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_trim_clip_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
            paint_modal_frame(ui.painter(), rect);
            if paint_modal_titlebar(ui, rect, "Trim clip", "ed_tc_close", cleartype_text) {
                cancel = true;
            }
            let max_s = ui_state.trim_clip_modal.source_max_secs.max(0.2);
            // Visual source bar
            let bar_r = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, rect.min.y + 50.0), Vec2::new(W - 32.0, 26.0));
            ui.painter()
                .rect_filled(bar_r, CornerRadius::same(4), Color32::from_rgb(0x16, 0x16, 0x18));
            let f0 = (ui_state.trim_clip_modal.trim_in / max_s).clamp(0.0, 1.0) as f32;
            let f1 = ((ui_state.trim_clip_modal.trim_out / max_s) as f32).clamp(f0, 1.0);
            let win_r = Rect::from_min_max(
                Pos2::new(bar_r.min.x + bar_r.width() * f0, bar_r.min.y),
                Pos2::new(bar_r.min.x + bar_r.width() * f1, bar_r.max.y),
            );
            ui.painter().rect_filled(
                win_r,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 80),
            );
            ui.painter().rect_stroke(
                win_r,
                CornerRadius::same(3),
                Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );

            let max_ds = (max_s * 10.0).round() as i32;
            let in_ds = (ui_state.trim_clip_modal.trim_in * 10.0).round() as i32;
            let out_ds = (ui_state.trim_clip_modal.trim_out * 10.0).round() as i32;
            let r_in = Rect::from_min_size(Pos2::new(rect.min.x + 8.0, rect.min.y + 88.0), Vec2::new(W - 16.0, 24.0));
            if let Some(nv) = timeline_toolbar::paint_popup_slider_row(
                ui,
                "ed_tc_in",
                r_in,
                "In (0.1s)",
                in_ds,
                0,
                (max_ds - 2).max(1),
                cleartype_text,
            ) {
                ui_state.trim_clip_modal.trim_in = ((nv as f64) / 10.0).min(ui_state.trim_clip_modal.trim_out - 0.1);
            }
            let r_out = Rect::from_min_size(Pos2::new(rect.min.x + 8.0, rect.min.y + 116.0), Vec2::new(W - 16.0, 24.0));
            if let Some(nv) = timeline_toolbar::paint_popup_slider_row(
                ui,
                "ed_tc_out",
                r_out,
                "Out (0.1s)",
                out_ds,
                1,
                max_ds.max(2),
                cleartype_text,
            ) {
                ui_state.trim_clip_modal.trim_out = ((nv as f64) / 10.0).max(ui_state.trim_clip_modal.trim_in + 0.1);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 154.0),
                &format!(
                    "Window: {:.2}s – {:.2}s (duration {:.2}s / {:.2}s)",
                    ui_state.trim_clip_modal.trim_in,
                    ui_state.trim_clip_modal.trim_out,
                    (ui_state.trim_clip_modal.trim_out - ui_state.trim_clip_modal.trim_in).max(0.1),
                    max_s
                ),
                10.5,
                CtWeight::Regular,
                Color32::from_rgb(0xB8, 0xB8, 0xC0),
                Color32::from_rgb(0x26, 0x26, 0x26),
            );

            let btn_y = rect.max.y - 36.0;
            if let Some((ra, rb)) = active_range {
                let rng_r = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, btn_y), Vec2::new(108.0, 24.0));
                if paint_modal_button(
                    ui,
                    rng_r,
                    egui::Id::NULL.with("ed_tc_match_range"),
                    "Trim to Range",
                    false,
                    true,
                    cleartype_text,
                ) {
                    let orig_in = state
                        .timeline_clips
                        .iter()
                        .find(|c| c.id == ui_state.trim_clip_modal.clip_id)
                        .map_or(0.0, |c| c.trim_in_secs);
                    let new_in = (orig_in + (ra - clip_start).max(0.0)).clamp(0.0, max_s - 0.1);
                    let new_out = (orig_in + (rb - clip_start).max(0.1)).clamp(new_in + 0.1, max_s);
                    ui_state.trim_clip_modal.trim_in = new_in;
                    ui_state.trim_clip_modal.trim_out = new_out;
                }
            }
            let ok_r = Rect::from_min_size(Pos2::new(rect.max.x - 168.0, btn_y), Vec2::new(72.0, 24.0));
            let can_r = Rect::from_min_size(Pos2::new(rect.max.x - 88.0, btn_y), Vec2::new(72.0, 24.0));
            if paint_modal_button(ui, ok_r, egui::Id::NULL.with("ed_tc_ok"), "Confirm", true, true, cleartype_text) {
                confirm = true;
            }
            if paint_modal_button(ui, can_r, egui::Id::NULL.with("ed_tc_cancel"), "Cancel", false, true, cleartype_text) {
                cancel = true;
            }
        });

    if confirm {
        let cid = ui_state.trim_clip_modal.clip_id;
        let tin = ui_state.trim_clip_modal.trim_in;
        let tout = ui_state.trim_clip_modal.trim_out;
        ui_state.trim_clip_modal.open = false;
        if state.set_clip_source_trim_window(cid, tin, tout) {
            ui_state.reset_player_cache();
            let now = ui.input(|i| i.time);
            ui_state.show_timeline_toast("Clip trimmed", now);
        }
    } else if cancel {
        ui_state.trim_clip_modal.open = false;
    }
}
