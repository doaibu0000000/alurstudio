//! CapCut Desktop 10.0 Timeline Clip Right-Click Context Menu (`TimeLineMenu.qml` +
//! `TimeLineMenuViewModel` `VECreator.dll` `0x182b6e000..0x182b8e000` + `VEShortcutMenuItem.qml`):
//! - Exact `306×955` dark `#303030` `LVMenu` surface (`r=8`, `#242424` outer / `#3A3A3D` inner
//!   border, `4px` top/bottom padding, `28px` rows, `5px` `#404040` divider bands, auto-scroll
//!   clamp when viewport height is smaller than `955px`).
//! - All 33 top-level items across 6 divider-separated groups + all 6 hover submenus:
//!   `Edit >`, `More AI tools >`, `Isolate voice >`, `Restore LUT >`, `Range >`, `Render >`.
//! - Exact `[New]`, `[Free]` gradient, and `◆` Pro diamond badges + CapCut modifier keycap pills
//!   (`Ctrl`, `Shift`, `Alt`) and vertically right-aligned key letters (`C`, `X`, `D`, `S`, `G`, `V`).
//! - Dynamic labels (`Deactivate/Activate clip`, `Extract/Restore audio`,
//!   `Create/Undo compound clip (subproject)`, `Show/Hide variable speed animation`,
//!   `Create/Flatten multi-camera clip`) and exact CapCut 10.0 enabled/disabled rules.

use std::path::Path;

use capcut_core::editor::VideoBasicSubTab;
use ::timeline::{CopiedClipAttributes, PasteAttributesSelection};

use super::media_context_menu::{
    ensure_media_ctx_async_sender, open_file_location_in_os, paint_free_badge_pill,
    paint_lv_menu_shell, pick_lut_file_async, pick_relink_media_file_async,
    MEDIA_CTX_MENU_BG, MEDIA_CTX_MENU_HOVER_BG, MEDIA_CTX_MENU_PAD_X, MEDIA_CTX_MENU_PAD_Y,
    MEDIA_CTX_MENU_ROW_H, MEDIA_CTX_MENU_TEXT, MEDIA_CTX_MENU_TEXT_DISABLED,
};
use super::timeline_context_modals::{
    AiExtendModalState, CropClipModalState, EditPilotPanelState, GenerateAudioModalState,
    PasteAttributesModalState, SavePresetModalState, TrimClipModalState,
};
use super::timeline_context_workers::{
    clear_prerender_cache_dir, ensure_clip_presets_loaded, ensure_tl_ctx_async_sender,
    launch_transcript_for_selected_clips, spawn_audio_video_sync_worker,
    spawn_prerender_range_worker, spawn_replace_clip_picker_worker, AiExtendMethod,
    GenerateAudioKind,
};
use super::*;

/// Exact pixel metrics measured from CapCut 10.0 `TimeLineMenu.qml` (`306×955`, 33 rows + 5 dividers).
pub(super) const TL_CTX_MENU_WIDTH: f32 = 306.0;
pub(super) const TL_CTX_MENU_DIVIDER_H: f32 = 5.0;
pub(super) const TL_CTX_MENU_DIVIDER_COLOR: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
pub(super) const TL_CTX_MENU_ITEM_COUNT: usize = 32;
pub(super) const TL_CTX_MENU_DIVIDER_COUNT: usize = 5;
pub(super) const TL_CTX_MENU_FULL_HEIGHT: f32 = MEDIA_CTX_MENU_PAD_Y * 2.0
    + (TL_CTX_MENU_ITEM_COUNT as f32) * MEDIA_CTX_MENU_ROW_H
    + (TL_CTX_MENU_DIVIDER_COUNT as f32) * TL_CTX_MENU_DIVIDER_H;

/// All 6 hover submenus inside CapCut 10.0's Timeline Clip right-click context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineClipSubmenu {
    Edit,
    MoreAiTools,
    IsolateVoice,
    RestoreLut,
    Range,
    Render,
}

/// All 33 top-level items of CapCut 10.0's Timeline Clip right-click context menu in exact order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineClipMenuItem {
    // Group 1 (1)
    EditPilot,
    // Group 2 (5)
    Copy,
    Cut,
    CopyAttributes,
    PasteAttributes,
    Delete,
    // Group 3 (10)
    Edit,
    GenerateVideoUsingSelectedMedia,
    AiExtend,
    MoreAiTools,
    SplitScenes,
    Transcript,
    GenerateAudio,
    IsolateVoice,
    ExtractAudio,
    SyncVideoAndAudio,
    // Group 4 (5)
    CreateCompoundClip,
    CreateMultiCameraClip,
    SavePreset,
    Group,
    Ungroup,
    // Group 5 (7)
    ExportSelectedClips,
    DeactivateClip,
    TrimClip,
    ReplaceClip,
    RestoreLut,
    LinkToMedia,
    OpenFileLocation,
    // Group 6 (4)
    EditEffects,
    ShowVariableSpeedAnimation,
    Range,
    Render,
}

/// Badge style painted inline right after an item's label (`VEShortcutMenuItem.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimelineMenuBadge {
    None,
    New,
    Free,
    ProDiamond,
}

impl TimelineClipMenuItem {
    pub const ALL: [Self; TL_CTX_MENU_ITEM_COUNT] = [
        // Group 1
        Self::EditPilot,
        // Group 2
        Self::Copy,
        Self::Cut,
        Self::CopyAttributes,
        Self::PasteAttributes,
        Self::Delete,
        // Group 3
        Self::Edit,
        Self::GenerateVideoUsingSelectedMedia,
        Self::AiExtend,
        Self::MoreAiTools,
        Self::SplitScenes,
        Self::Transcript,
        Self::GenerateAudio,
        Self::IsolateVoice,
        Self::ExtractAudio,
        Self::SyncVideoAndAudio,
        // Group 4
        Self::CreateCompoundClip,
        Self::CreateMultiCameraClip,
        Self::SavePreset,
        Self::Group,
        Self::Ungroup,
        // Group 5
        Self::ExportSelectedClips,
        Self::DeactivateClip,
        Self::TrimClip,
        Self::ReplaceClip,
        Self::RestoreLut,
        Self::LinkToMedia,
        Self::OpenFileLocation,
        // Group 6
        Self::EditEffects,
        Self::ShowVariableSpeedAnimation,
        Self::Range,
        Self::Render,
    ];

    /// Returns `true` when a horizontal `#404040` divider precedes this item (5 dividers total).
    #[must_use]
    pub const fn divider_before(self) -> bool {
        matches!(
            self,
            Self::Copy
                | Self::Edit
                | Self::CreateCompoundClip
                | Self::ExportSelectedClips
                | Self::EditEffects
        )
    }

    #[must_use]
    pub const fn submenu(self) -> Option<TimelineClipSubmenu> {
        match self {
            Self::Edit => Some(TimelineClipSubmenu::Edit),
            Self::MoreAiTools => Some(TimelineClipSubmenu::MoreAiTools),
            Self::IsolateVoice => Some(TimelineClipSubmenu::IsolateVoice),
            Self::RestoreLut => Some(TimelineClipSubmenu::RestoreLut),
            Self::Range => Some(TimelineClipSubmenu::Range),
            Self::Render => Some(TimelineClipSubmenu::Render),
            _ => None,
        }
    }

    #[must_use]
    pub const fn badge(self) -> TimelineMenuBadge {
        match self {
            Self::GenerateVideoUsingSelectedMedia => TimelineMenuBadge::New,
            Self::SplitScenes | Self::IsolateVoice | Self::CreateMultiCameraClip => {
                TimelineMenuBadge::Free
            }
            Self::AiExtend | Self::Transcript | Self::ExtractAudio => {
                TimelineMenuBadge::ProDiamond
            }
            _ => TimelineMenuBadge::None,
        }
    }

    /// Resolves the dynamic English label matching CapCut 10.0's `TimeLineMenuViewModel`.
    #[must_use]
    pub const fn label(self, dyn_labels: TimelineClipMenuDynamicLabels) -> &'static str {
        match self {
            Self::EditPilot => "EditPilot",
            Self::Copy => "Copy",
            Self::Cut => "Cut",
            Self::CopyAttributes => "Copy attributes",
            Self::PasteAttributes => "Paste attributes",
            Self::Delete => "Delete",
            Self::Edit => "Edit",
            Self::GenerateVideoUsingSelectedMedia => "Generate video using selected media",
            Self::AiExtend => "AI extend",
            Self::MoreAiTools => "More AI tools",
            Self::SplitScenes => "Split scenes",
            Self::Transcript => "Transcript",
            Self::GenerateAudio => "Generate audio",
            Self::IsolateVoice => "Isolate voice",
            Self::ExtractAudio => {
                if dyn_labels.restore_audio {
                    "Restore audio"
                } else {
                    "Extract audio"
                }
            }
            Self::SyncVideoAndAudio => "Sync video and audio",
            Self::CreateCompoundClip => {
                if dyn_labels.undo_compound {
                    "Undo compound clip (subproject)"
                } else {
                    "Create compound clip (subproject)"
                }
            }
            Self::CreateMultiCameraClip => {
                if dyn_labels.flatten_multicam {
                    "Flatten multi-camera clip"
                } else {
                    "Create multi-camera clip"
                }
            }
            Self::SavePreset => "Save preset",
            Self::Group => "Group",
            Self::Ungroup => "Ungroup",
            Self::ExportSelectedClips => "Export selected clips",
            Self::DeactivateClip => {
                if dyn_labels.activate_clip {
                    "Activate clip"
                } else {
                    "Deactivate clip"
                }
            }
            Self::TrimClip => "Trim clip",
            Self::ReplaceClip => "Replace clip",
            Self::RestoreLut => "Restore LUT",
            Self::LinkToMedia => "Link to media",
            Self::OpenFileLocation => "Open file location",
            Self::EditEffects => "Edit effects",
            Self::ShowVariableSpeedAnimation => {
                if dyn_labels.hide_speed_curve {
                    "Hide variable speed animation"
                } else {
                    "Show variable speed animation"
                }
            }
            Self::Range => "Range",
            Self::Render => "Render",
        }
    }

    /// Maps each item with a CapCut shortcut to its canonical `SHORTCUT_CATALOG` ID.
    #[must_use]
    pub const fn shortcut_id(self, dyn_labels: TimelineClipMenuDynamicLabels) -> Option<&'static str> {
        match self {
            Self::Copy => Some("ba_copy"),
            Self::Cut => Some("ba_cut"),
            Self::CopyAttributes => Some("ba_copy_attr"),
            Self::PasteAttributes => Some("ba_paste_attr"),
            Self::Delete => Some("ba_delete"),
            Self::ExtractAudio => Some("tl_extract_audio"),
            Self::CreateCompoundClip => {
                if dyn_labels.undo_compound {
                    Some("tl_undo_compound")
                } else {
                    Some("tl_create_compound")
                }
            }
            Self::Group => Some("tl_group"),
            Self::Ungroup => Some("tl_ungroup"),
            Self::DeactivateClip => Some("tl_activate_clip"),
            _ => None,
        }
    }
}

/// Dynamic toggle labels computed from the selected Timeline clip(s).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimelineClipMenuDynamicLabels {
    pub restore_audio: bool,
    pub undo_compound: bool,
    pub flatten_multicam: bool,
    pub activate_clip: bool,
    pub hide_speed_curve: bool,
}

/// Exact CapCut 10.0 enabled/disabled matrix for all 33 top-level Timeline clip context menu items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineClipMenuEnableFlags {
    pub edit_pilot: bool,
    pub copy: bool,
    pub cut: bool,
    pub copy_attributes: bool,
    pub paste_attributes: bool,
    pub delete: bool,
    pub edit: bool,
    pub generate_video: bool,
    pub ai_extend: bool,
    pub more_ai_tools: bool,
    pub split_scenes: bool,
    pub transcript: bool,
    pub generate_audio: bool,
    pub isolate_voice: bool,
    pub extract_audio: bool,
    pub sync_video_and_audio: bool,
    pub create_compound_clip: bool,
    pub create_multi_camera_clip: bool,
    pub save_preset: bool,
    pub group: bool,
    pub ungroup: bool,
    pub export_selected_clips: bool,
    pub deactivate_clip: bool,
    pub trim_clip: bool,
    pub replace_clip: bool,
    pub restore_lut: bool,
    pub link_to_media: bool,
    pub open_file_location: bool,
    pub edit_effects: bool,
    pub show_variable_speed_animation: bool,
    pub range: bool,
    pub render: bool,
    /// Sub-item flags inside `Edit >`.
    pub edit_live_photo: bool,
}

impl TimelineClipMenuEnableFlags {
    #[must_use]
    pub const fn is_enabled(self, item: TimelineClipMenuItem) -> bool {
        match item {
            TimelineClipMenuItem::EditPilot => self.edit_pilot,
            TimelineClipMenuItem::Copy => self.copy,
            TimelineClipMenuItem::Cut => self.cut,
            TimelineClipMenuItem::CopyAttributes => self.copy_attributes,
            TimelineClipMenuItem::PasteAttributes => self.paste_attributes,
            TimelineClipMenuItem::Delete => self.delete,
            TimelineClipMenuItem::Edit => self.edit,
            TimelineClipMenuItem::GenerateVideoUsingSelectedMedia => self.generate_video,
            TimelineClipMenuItem::AiExtend => self.ai_extend,
            TimelineClipMenuItem::MoreAiTools => self.more_ai_tools,
            TimelineClipMenuItem::SplitScenes => self.split_scenes,
            TimelineClipMenuItem::Transcript => self.transcript,
            TimelineClipMenuItem::GenerateAudio => self.generate_audio,
            TimelineClipMenuItem::IsolateVoice => self.isolate_voice,
            TimelineClipMenuItem::ExtractAudio => self.extract_audio,
            TimelineClipMenuItem::SyncVideoAndAudio => self.sync_video_and_audio,
            TimelineClipMenuItem::CreateCompoundClip => self.create_compound_clip,
            TimelineClipMenuItem::CreateMultiCameraClip => self.create_multi_camera_clip,
            TimelineClipMenuItem::SavePreset => self.save_preset,
            TimelineClipMenuItem::Group => self.group,
            TimelineClipMenuItem::Ungroup => self.ungroup,
            TimelineClipMenuItem::ExportSelectedClips => self.export_selected_clips,
            TimelineClipMenuItem::DeactivateClip => self.deactivate_clip,
            TimelineClipMenuItem::TrimClip => self.trim_clip,
            TimelineClipMenuItem::ReplaceClip => self.replace_clip,
            TimelineClipMenuItem::RestoreLut => self.restore_lut,
            TimelineClipMenuItem::LinkToMedia => self.link_to_media,
            TimelineClipMenuItem::OpenFileLocation => self.open_file_location,
            TimelineClipMenuItem::EditEffects => self.edit_effects,
            TimelineClipMenuItem::ShowVariableSpeedAnimation => self.show_variable_speed_animation,
            TimelineClipMenuItem::Range => self.range,
            TimelineClipMenuItem::Render => self.render,
        }
    }
}

/// Active state for CapCut 10.0's Timeline Clip right-click context menu.
#[derive(Debug, Clone, Default)]
pub struct TimelineClipContextMenuState {
    pub open: bool,
    pub anchor: Pos2,
    pub target_clip_ids: Vec<u64>,
    pub open_submenu: Option<TimelineClipSubmenu>,
    pub scroll_y: f32,
    pub scrollbar_drag_offset: Option<f32>,
    pub last_menu_rect: Option<Rect>,
    pub last_submenu_rect: Option<Rect>,
}

impl TimelineClipContextMenuState {
    pub fn close(&mut self) {
        self.open = false;
        self.open_submenu = None;
        self.scroll_y = 0.0;
        self.scrollbar_drag_offset = None;
        self.last_menu_rect = None;
        self.last_submenu_rect = None;
    }
}

/// Width reserved on the right inner edge of the context menu when vertical scrolling is active
/// so the thin `4px` CapCut scrollbar never overlaps shortcut keycaps or submenu chevrons.
pub(super) const TL_CTX_MENU_SCROLLBAR_GUTTER: f32 = 8.0;

/// Computes `(track_rect, thumb_rect)` for the Timeline Clip context menu's floating right-edge
/// vertical scrollbar when `max_scroll > 0.5`.
#[must_use]
pub(super) fn compute_timeline_menu_scrollbar_geometry(
    menu_rect: Rect,
    full_height: f32,
    scroll_y: f32,
) -> Option<(Rect, Rect)> {
    let max_scroll = (full_height - menu_rect.height()).max(0.0);
    if max_scroll <= 0.5 || full_height <= 1.0 {
        return None;
    }
    let track_top = (menu_rect.min.y + MEDIA_CTX_MENU_PAD_Y + 4.0).round();
    let track_bot = (menu_rect.max.y - MEDIA_CTX_MENU_PAD_Y - 4.0).round();
    let track_h = (track_bot - track_top).max(28.0);
    let track_w = 4.0;
    let track_x = (menu_rect.max.x - 6.0).round();
    let track_rect = Rect::from_min_size(Pos2::new(track_x, track_top), Vec2::new(track_w, track_h));
    let ratio = (menu_rect.height() / full_height).clamp(0.12, 0.92);
    let thumb_h = (track_h * ratio).clamp(28.0, track_h).round();
    let travel = (track_h - thumb_h).max(0.0);
    let frac = (scroll_y / max_scroll).clamp(0.0, 1.0);
    let thumb_y = (track_top + frac * travel).round();
    let thumb_rect = Rect::from_min_size(Pos2::new(track_x, thumb_y), Vec2::new(track_w, thumb_h));
    Some((track_rect, thumb_rect))
}

/// Paints a smooth vertical fade scrim (`#303030` -> transparent) at the top or bottom of a
/// scrollable `LVMenu` surface so truncated overflow items fade gracefully behind the scroll cue.
fn paint_menu_vertical_fade(painter: &egui::Painter, rect: Rect, opaque_at_top: bool) {
    if !rect.is_positive() {
        return;
    }
    let solid = Color32::from_rgba_unmultiplied(
        MEDIA_CTX_MENU_BG.r(),
        MEDIA_CTX_MENU_BG.g(),
        MEDIA_CTX_MENU_BG.b(),
        235,
    );
    let clear = Color32::from_rgba_unmultiplied(
        MEDIA_CTX_MENU_BG.r(),
        MEDIA_CTX_MENU_BG.g(),
        MEDIA_CTX_MENU_BG.b(),
        0,
    );
    let (top_col, bot_col) = if opaque_at_top {
        (solid, clear)
    } else {
        (clear, solid)
    };
    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_top(),
        uv: Pos2::ZERO,
        color: top_col,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_top(),
        uv: Pos2::ZERO,
        color: top_col,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv: Pos2::ZERO,
        color: bot_col,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv: Pos2::ZERO,
        color: bot_col,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

/// Computes exact CapCut 10.0 enabled/disabled rules and dynamic labels for `target_clip_ids`.
/// Accepts `file_exists_fn` so unit tests can assert online vs offline (`Link to media`) deterministically.
#[must_use]
pub(super) fn compute_timeline_clip_menu_state<F>(
    state: &EditorWorkspaceState,
    target_clip_ids: &[u64],
    copied_attrs: Option<&CopiedClipAttributes>,
    expanded_speed_clips: &[u64],
    file_exists_fn: F,
) -> (TimelineClipMenuEnableFlags, TimelineClipMenuDynamicLabels)
where
    F: Fn(&str) -> bool,
{
    let clips: Vec<&TimelineClip> = target_clip_ids
        .iter()
        .filter_map(|id| state.timeline_clips.iter().find(|c| c.id == *id))
        .collect();
    if clips.is_empty() {
        return (
            TimelineClipMenuEnableFlags {
                edit_pilot: false,
                copy: false,
                cut: false,
                copy_attributes: false,
                paste_attributes: false,
                delete: false,
                edit: false,
                generate_video: false,
                ai_extend: false,
                more_ai_tools: false,
                split_scenes: false,
                transcript: false,
                generate_audio: false,
                isolate_voice: false,
                extract_audio: false,
                sync_video_and_audio: false,
                create_compound_clip: false,
                create_multi_camera_clip: false,
                save_preset: false,
                group: false,
                ungroup: false,
                export_selected_clips: false,
                deactivate_clip: false,
                trim_clip: false,
                replace_clip: false,
                restore_lut: false,
                link_to_media: false,
                open_file_location: false,
                edit_effects: false,
                show_variable_speed_animation: false,
                range: true,
                render: true,
                edit_live_photo: false,
            },
            TimelineClipMenuDynamicLabels::default(),
        );
    }

    let is_single = clips.len() == 1;
    let lead = clips[0];
    let lead_kind = state.effective_clip_kind(lead);
    let lead_unlocked = !state.is_track_locked(lead.track_index);
    let any_unlocked = clips.iter().any(|c| !state.is_track_locked(c.track_index));
    let lead_asset = state.media_by_id(lead.media_id);
    let lead_online = lead_asset.is_some_and(|a| !a.path.is_empty() && file_exists_fn(&a.path));
    let any_missing = clips.iter().any(|c| {
        state
            .media_by_id(c.media_id)
            .is_some_and(|a| a.path.is_empty() || !file_exists_fn(&a.path))
    });
    let any_online = clips.iter().any(|c| {
        state
            .media_by_id(c.media_id)
            .is_some_and(|a| !a.path.is_empty() && file_exists_fn(&a.path))
    });
    let any_visual = clips.iter().any(|c| {
        !c.is_sticker_clip()
            && matches!(
                state.effective_clip_kind(c),
                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
            )
    });
    let any_non_sticker_online = clips.iter().any(|c| {
        !c.is_sticker_clip()
            && state
                .media_by_id(c.media_id)
                .is_some_and(|a| !a.path.is_empty() && file_exists_fn(&a.path))
    });
    let any_audible_kind = clips.iter().any(|c| {
        matches!(
            state.effective_clip_kind(c),
            Some(MediaAssetKind::Video | MediaAssetKind::Audio)
        )
    });
    let unlocked_av_count = clips
        .iter()
        .filter(|c| {
            !state.is_track_locked(c.track_index)
                && matches!(
                    state.effective_clip_kind(c),
                    Some(MediaAssetKind::Video | MediaAssetKind::Audio)
                )
        })
        .count();

    let dyn_labels = TimelineClipMenuDynamicLabels {
        restore_audio: is_single && lead.quick_tools.audio_extracted,
        undo_compound: is_single && lead.is_compound(),
        flatten_multicam: is_single && lead.is_multicam(),
        activate_clip: clips.iter().all(|c| c.disabled),
        hide_speed_curve: is_single && expanded_speed_clips.contains(&lead.id),
    };

    let lead_is_sticker = lead.is_sticker_clip();
    let lead_is_video = lead_kind == Some(MediaAssetKind::Video) && !lead_is_sticker;
    let lead_is_photo = lead_kind == Some(MediaAssetKind::Photo) && !lead_is_sticker;
    let lead_is_visual = lead_is_video || lead_is_photo;

    let flags = TimelineClipMenuEnableFlags {
        edit_pilot: any_unlocked,
        copy: true,
        cut: any_unlocked,
        copy_attributes: is_single,
        paste_attributes: copied_attrs.is_some() && any_unlocked,
        delete: any_unlocked,
        // CapCut `TimeLineMenuViewModel`: Sticker segments support `Edit > Mirror` & `Rotate`
        // while keeping video/photo-only actions (`Crop`, `LIVE photo`, `Restore LUT`, AI tools,
        // `Open file location`, `Export selected clips`) cleanly disabled.
        edit: is_single && lead_unlocked && (lead_is_visual || lead_is_sticker),
        generate_video: is_single && lead_is_visual && lead_online,
        // CapCut 10.0 `pc_ai_extend_toast_image`: "Select a video over 2s to extend"
        ai_extend: is_single
            && lead_unlocked
            && lead_is_video
            && lead_online
            && lead.duration_secs() >= 2.0,
        more_ai_tools: is_single && lead_unlocked && lead_is_visual,
        split_scenes: is_single && lead_unlocked && lead_is_video && lead_online,
        transcript: any_audible_kind && any_online,
        generate_audio: any_unlocked,
        isolate_voice: any_unlocked && any_audible_kind,
        extract_audio: is_single && lead_unlocked && lead_is_video,
        sync_video_and_audio: unlocked_av_count >= 2 && !any_missing,
        create_compound_clip: any_unlocked,
        create_multi_camera_clip: (dyn_labels.flatten_multicam && lead_unlocked)
            || (unlocked_av_count >= 2 && !any_missing),
        save_preset: is_single,
        group: state.can_group_selected_clips(),
        ungroup: state.can_ungroup_selected_clips(),
        export_selected_clips: any_non_sticker_online,
        deactivate_clip: any_unlocked,
        trim_clip: is_single && state.can_trim_clip_dialog(lead.id),
        replace_clip: is_single && lead_unlocked && !lead_is_sticker,
        restore_lut: any_unlocked && any_visual && !any_missing,
        link_to_media: any_missing,
        open_file_location: is_single && lead_online && !lead_is_sticker,
        edit_effects: is_single && lead.has_active_effects(),
        show_variable_speed_animation: is_single && lead.has_variable_speed(),
        range: true,
        render: true,
        edit_live_photo: is_single && lead_unlocked && lead_is_photo,
    };

    (flags, dyn_labels)
}

/// Computes the clamped floating rect of CapCut 10.0's `306×955` Timeline Clip right-click menu.
#[must_use]
pub(super) fn compute_timeline_clip_menu_rect(anchor: Pos2, parent_rect: Rect) -> (Rect, bool) {
    let max_h = (parent_rect.height() - 16.0).max(220.0);
    let scrollable = TL_CTX_MENU_FULL_HEIGHT > max_h + 0.5;
    let h = TL_CTX_MENU_FULL_HEIGHT.min(max_h).round();
    let x = anchor
        .x
        .min(parent_rect.max.x - TL_CTX_MENU_WIDTH - 8.0)
        .max(parent_rect.min.x + 4.0)
        .round();
    let y = anchor
        .y
        .min(parent_rect.max.y - h - 8.0)
        .max(parent_rect.min.y + 4.0)
        .round();
    (
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(TL_CTX_MENU_WIDTH, h)),
        scrollable,
    )
}

/// Computes a floating submenu rect anchored cleanly beside `parent_row_rect` (flipping left if near right edge).
#[must_use]
pub(super) fn compute_timeline_submenu_rect(
    main_rect: Rect,
    parent_row_rect: Rect,
    parent_rect: Rect,
    width: f32,
    row_count: usize,
    divider_count: usize,
) -> Rect {
    let w = width.max(124.0).round();
    let h = (MEDIA_CTX_MENU_PAD_Y * 2.0
        + (row_count as f32) * MEDIA_CTX_MENU_ROW_H
        + (divider_count as f32) * TL_CTX_MENU_DIVIDER_H)
        .round();
    let x_right = main_rect.max.x + 2.0;
    let x = if x_right + w <= parent_rect.max.x - 4.0 {
        x_right
    } else {
        (main_rect.min.x - w - 2.0).max(parent_rect.min.x + 4.0)
    }
    .round();
    let y = (parent_row_rect.min.y - MEDIA_CTX_MENU_PAD_Y)
        .min(parent_rect.max.y - h - 8.0)
        .max(parent_rect.min.y + 4.0)
        .round();
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

/// Opens CapCut 10.0's Timeline Clip right-click context menu on `clip_id` at `anchor_pos`.
/// - If `clip_id` is already part of an active multi-selection, preserves the multi-selection.
/// - Otherwise selects `clip_id` (and any `Group` siblings via `select_single_timeline_clip`).
pub(super) fn open_timeline_clip_context_menu(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    anchor_pos: Pos2,
) {
    if !state.timeline_clips.iter().any(|c| c.id == clip_id) {
        return;
    }
    let existing = state.selected_timeline_clip_ids_effective();
    let targets = if existing.len() > 1 && existing.contains(&clip_id) {
        state.selected_timeline_clip_id = Some(clip_id);
        existing
    } else {
        state.clear_media_selection();
        state.select_single_timeline_clip(clip_id);
        state.selected_timeline_clip_ids_effective()
    };

    // Dismiss conflicting menus cleanly.
    ui_state.menu_open = false;
    ui_state.layout_menu_open = false;
    ui_state.media_ctx_menu.close();
    ui_state.track_more_menu_open = false;
    ui_state.track_fold_menu_open = false;
    ui_state.select_tool_menu_open = false;
    ui_state.linkage_menu_open = false;
    ui_state.preview_axis_menu_open = false;
    ui_state.left_tb_popup_item = None;

    ui_state.tl_clip_ctx_menu = TimelineClipContextMenuState {
        open: true,
        anchor: anchor_pos,
        target_clip_ids: targets,
        open_submenu: None,
        scroll_y: 0.0,
        scrollbar_drag_offset: None,
        last_menu_rect: None,
        last_submenu_rect: None,
    };
}

/// Paints CapCut 10.0's `[New]` outlined pill badge (`Generate video using selected media [New]`).
fn paint_new_badge_pill(
    ui: &egui::Ui,
    left_center: Pos2,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const W: f32 = 27.0;
    const H: f32 = 14.0;
    let pill = Rect::from_min_size(
        Pos2::new(left_center.x.round(), (left_center.y - H * 0.5).round()),
        Vec2::new(W, H),
    );
    let bg = if enabled {
        Color32::from_rgb(0x20, 0x20, 0x22)
    } else {
        Color32::from_rgb(0x2A, 0x2A, 0x2C)
    };
    let border = if enabled {
        Color32::from_rgb(0x50, 0x50, 0x56)
    } else {
        Color32::from_rgb(0x3E, 0x3E, 0x42)
    };
    let fg = if enabled {
        Color32::from_rgb(0xD8, 0xD8, 0xDE)
    } else {
        Color32::from_rgb(0x64, 0x64, 0x6A)
    };
    ui.painter().rect_filled(pill, CornerRadius::same(3), bg);
    ui.painter()
        .rect_stroke(pill, CornerRadius::same(3), Stroke::new(1.0, border), StrokeKind::Inside);
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(pill.center().x.round(), (pill.center().y - 0.5).round()),
        "New",
        8.5,
        CtWeight::SemiBold,
        fg,
        bg,
    );
}

/// Paints CapCut 10.0's right-aligned shortcut keycaps (`[Ctrl]` `[Shift]` `C` / `[Alt]` `G` / `D` / `V`)
/// matching `media_1797409294801_77258d5c.png`: modifier keys render as light `#DEDEE2` rounded pills
/// (`r=2.5`) with dark `#242424` bold text, while the trailing letter key aligns in a fixed right column.
fn paint_menu_shortcut_keycaps(
    ui: &egui::Ui,
    row_rect: Rect,
    keys: &[String],
    enabled: bool,
    row_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if keys.is_empty() || !enabled {
        return;
    }
    let cy = row_rect.center().y.round();
    let letter_cx = (row_rect.max.x - 14.0).round();
    let last = &keys[keys.len() - 1];
    let last_is_mod = matches!(last.as_str(), "Ctrl" | "Shift" | "Alt");
    let mut cursor_right = if last_is_mod {
        row_rect.max.x - 10.0
    } else {
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(letter_cx, cy),
            last,
            11.0,
            CtWeight::SemiBold,
            Color32::from_rgb(0xE8, 0xE8, 0xEC),
            row_bg,
        );
        letter_cx - 12.0
    };

    let mod_slice = if last_is_mod {
        keys
    } else {
        &keys[..keys.len().saturating_sub(1)]
    };
    let pill_bg = Color32::from_rgb(0xDF, 0xDF, 0xE3);
    let pill_fg = Color32::from_rgb(0x22, 0x22, 0x26);
    for token in mod_slice.iter().rev() {
        let pw = match token.as_str() {
            "Shift" => 26.0,
            "Ctrl" => 21.0,
            "Alt" => 18.0,
            _ => (cleartype_text.measure_width(ui, token, 8.5, CtWeight::SemiBold, pill_fg, pill_bg) + 8.0)
                .max(18.0),
        };
        let ph = 13.0;
        let pr = Rect::from_min_size(
            Pos2::new((cursor_right - pw).round(), (cy - ph * 0.5).round()),
            Vec2::new(pw, ph),
        );
        ui.painter().rect_filled(pr, CornerRadius::same(2), pill_bg);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(pr.center().x.round(), (pr.center().y - 0.5).round()),
            token,
            8.5,
            CtWeight::SemiBold,
            pill_fg,
            pill_bg,
        );
        cursor_right = pr.min.x - 4.0;
    }
}

/// Consumes mouse-wheel scroll events at the top of the Editor frame whenever a foreground
/// context menu (`tl_clip_ctx_menu` or `media_ctx_menu`) is open:
/// - Applies vertical wheel scroll to `tl_clip_ctx_menu.scroll_y` when hovering the clip menu.
/// - Clears `smooth_scroll_delta`, `raw_scroll_delta`, and `Event::MouseWheel` so NONE of the
///   docked background panels (`Video Inspector`, `Timeline`, `Media`, `Player`, spinboxes)
///   scroll behind the open popup menu (matching native Windows/Qt `LVMenu` modal wheel capture).
pub(super) fn consume_foreground_context_menu_scroll(
    ctx: &egui::Context,
    parent_rect: Rect,
    ui_state: &mut EditorUiState,
) {
    let cap_open_pop = ctx
        .data(|d| d.get_temp::<usize>(egui::Id::NULL.with("ed_cap_open_pop")))
        .unwrap_or(0);
    let cap_pop_rect = if cap_open_pop != 0 {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_open_pop_rect")))
            .unwrap_or(Rect::NOTHING)
    } else {
        Rect::NOTHING
    };
    let (pointer_pos, dy) = ctx.input(|i| {
        (
            i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()),
            i.smooth_scroll_delta.y,
        )
    });
    let over_cap_lang_popup =
        cap_open_pop != 0 && cap_pop_rect.is_positive() && pointer_pos.is_some_and(|p| cap_pop_rect.contains(p));
    if over_cap_lang_popup {
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with("ed_cap_lang_pending_wheel_dy"), dy);
        });
        ctx.input_mut(|i| {
            i.smooth_scroll_delta = Vec2::ZERO;
            i.events
                .retain(|ev| !matches!(ev, egui::Event::MouseWheel { .. }));
        });
        return;
    }
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_lang_pending_wheel_dy"), 0.0_f32);
    });

    let font_pop_rect = if ui_state.font_picker.open {
        ctx.data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_font_popup_rect")))
            .unwrap_or(Rect::NOTHING)
    } else {
        Rect::NOTHING
    };
    let over_font_popup = ui_state.font_picker.open
        && font_pop_rect.is_positive()
        && pointer_pos.is_some_and(|p| font_pop_rect.contains(p));
    if over_font_popup {
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with("ed_cap_font_pending_wheel_dy"), dy);
        });
        ctx.input_mut(|i| {
            i.smooth_scroll_delta = Vec2::ZERO;
            i.events
                .retain(|ev| !matches!(ev, egui::Event::MouseWheel { .. }));
        });
        return;
    }
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_font_pending_wheel_dy"), 0.0_f32);
    });

    if !ui_state.tl_clip_ctx_menu.open && !ui_state.media_ctx_menu.open {
        return;
    }
    if ui_state.tl_clip_ctx_menu.open {
        let (menu_rect, scrollable) =
            compute_timeline_clip_menu_rect(ui_state.tl_clip_ctx_menu.anchor, parent_rect);
        let max_scroll = (TL_CTX_MENU_FULL_HEIGHT - menu_rect.height()).max(0.0);
        if scrollable && max_scroll > 0.5 && pointer_pos.is_some_and(|p| menu_rect.contains(p)) {
            if dy.abs() > 0.1 {
                ui_state.tl_clip_ctx_menu.scroll_y =
                    (ui_state.tl_clip_ctx_menu.scroll_y - dy).clamp(0.0, max_scroll);
            }
        } else if !scrollable {
            ui_state.tl_clip_ctx_menu.scroll_y = 0.0;
        }
    }
    ctx.input_mut(|i| {
        i.smooth_scroll_delta = Vec2::ZERO;
        i.events
            .retain(|ev| !matches!(ev, egui::Event::MouseWheel { .. }));
    });
}

/// Renders CapCut 10.0's Timeline Clip right-click context menu (`306×955`, 33 items, 6 submenus)
/// and dispatches every triggered action cleanly.
pub(super) fn show_timeline_clip_context_menu(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.tl_clip_ctx_menu.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.tl_clip_ctx_menu.close();
        return;
    }

    let targets: Vec<u64> = ui_state
        .tl_clip_ctx_menu
        .target_clip_ids
        .iter()
        .copied()
        .filter(|id| state.timeline_clips.iter().any(|c| c.id == *id))
        .collect();
    if targets.is_empty() {
        ui_state.tl_clip_ctx_menu.close();
        return;
    }
    ui_state.tl_clip_ctx_menu.target_clip_ids = targets.clone();

    let (flags, dyn_labels) = compute_timeline_clip_menu_state(
        state,
        &targets,
        ui_state.copied_clip_attributes.as_ref(),
        &ui_state.expanded_speed_curve_clips,
        |p| !p.is_empty() && Path::new(p).exists(),
    );
    let (menu_rect, scrollable) =
        compute_timeline_clip_menu_rect(ui_state.tl_clip_ctx_menu.anchor, parent_rect);
    let max_scroll = (TL_CTX_MENU_FULL_HEIGHT - menu_rect.height()).max(0.0);
    let (pointer_pos, primary_down, primary_pressed) = ui.input(|i| {
        (
            i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()),
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
        )
    });
    if !primary_down {
        ui_state.tl_clip_ctx_menu.scrollbar_drag_offset = None;
    }
    if scrollable && max_scroll > 0.5 {
        ui_state.tl_clip_ctx_menu.scroll_y =
            ui_state.tl_clip_ctx_menu.scroll_y.clamp(0.0, max_scroll);
        if pointer_pos.is_some_and(|p| menu_rect.contains(p)) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                ui_state.tl_clip_ctx_menu.scroll_y =
                    (ui_state.tl_clip_ctx_menu.scroll_y - dy).clamp(0.0, max_scroll);
            }
        }
    } else {
        ui_state.tl_clip_ctx_menu.scroll_y = 0.0;
        ui_state.tl_clip_ctx_menu.scrollbar_drag_offset = None;
    }

    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut triggered: Option<TimelineClipMenuItem> = None;
    let mut hovered_item: Option<TimelineClipMenuItem> = None;
    let mut submenu_anchor_rects: [Option<Rect>; 6] = [None; 6];
    let has_scrollbar = scrollable && max_scroll > 0.5;
    let row_right_extra = if has_scrollbar {
        TL_CTX_MENU_SCROLLBAR_GUTTER
    } else {
        0.0
    };

    egui::Area::new(egui::Id::NULL.with("ed_tl_clip_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu_rect.min)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
            paint_lv_menu_shell(ui.painter(), rect);
            ui_state.tl_clip_ctx_menu.last_menu_rect = Some(rect);

            let clip_inner = rect.shrink2(Vec2::new(1.0, MEDIA_CTX_MENU_PAD_Y));
            let scroll_geom = if has_scrollbar {
                compute_timeline_menu_scrollbar_geometry(
                    rect,
                    TL_CTX_MENU_FULL_HEIGHT,
                    ui_state.tl_clip_ctx_menu.scroll_y,
                )
            } else {
                None
            };
            let sb_hit_rect = scroll_geom.map(|(track, _)| track.expand2(Vec2::new(4.0, 2.0)));
            let show_top_cue = has_scrollbar && ui_state.tl_clip_ctx_menu.scroll_y > 1.0;
            let show_bot_cue =
                has_scrollbar && ui_state.tl_clip_ctx_menu.scroll_y < max_scroll - 1.0;
            let content_right = rect.max.x - row_right_extra;
            let top_cue_rect = show_top_cue.then(|| {
                Rect::from_min_max(
                    Pos2::new(clip_inner.min.x, clip_inner.min.y),
                    Pos2::new(content_right, (clip_inner.min.y + 18.0).min(clip_inner.max.y)),
                )
            });
            let bot_cue_rect = show_bot_cue.then(|| {
                Rect::from_min_max(
                    Pos2::new(clip_inner.min.x, (clip_inner.max.y - 18.0).max(clip_inner.min.y)),
                    Pos2::new(content_right, clip_inner.max.y),
                )
            });

            // Process draggable right-edge scrollbar BEFORE rows so dragging never fires an item.
            if let (Some((track_rect, thumb_rect)), Some(hit_r)) = (scroll_geom, sb_hit_rect) {
                let travel = (track_rect.height() - thumb_rect.height()).max(1.0);
                if primary_pressed
                    && let Some(ptr) = pointer_pos
                    && hit_r.contains(ptr)
                {
                    if ptr.y >= thumb_rect.min.y && ptr.y <= thumb_rect.max.y {
                        ui_state.tl_clip_ctx_menu.scrollbar_drag_offset = Some(ptr.y - thumb_rect.min.y);
                    } else {
                        let new_thumb_y = (ptr.y - thumb_rect.height() * 0.5)
                            .clamp(track_rect.min.y, track_rect.min.y + travel);
                        ui_state.tl_clip_ctx_menu.scroll_y =
                            ((new_thumb_y - track_rect.min.y) / travel) * max_scroll;
                        ui_state.tl_clip_ctx_menu.scrollbar_drag_offset =
                            Some(thumb_rect.height() * 0.5);
                    }
                }
                if primary_down
                    && let Some(grab_off) = ui_state.tl_clip_ctx_menu.scrollbar_drag_offset
                    && let Some(ptr) = pointer_pos
                {
                    let new_thumb_y = (ptr.y - grab_off)
                        .clamp(track_rect.min.y, track_rect.min.y + travel);
                    ui_state.tl_clip_ctx_menu.scroll_y =
                        ((new_thumb_y - track_rect.min.y) / travel) * max_scroll;
                }
            }

            let over_scroll_ui = ui_state.tl_clip_ctx_menu.scrollbar_drag_offset.is_some()
                || pointer_pos.is_some_and(|p| {
                    sb_hit_rect.is_some_and(|r| r.contains(p))
                        || top_cue_rect.is_some_and(|r| r.contains(p))
                        || bot_cue_rect.is_some_and(|r| r.contains(p))
                });

            ui.scope_builder(egui::UiBuilder::new().max_rect(clip_inner), |ui| {
                ui.set_clip_rect(clip_inner);
                let mut y = rect.min.y + MEDIA_CTX_MENU_PAD_Y - ui_state.tl_clip_ctx_menu.scroll_y;
                for (idx, item) in TimelineClipMenuItem::ALL.into_iter().enumerate() {
                    if item.divider_before() {
                        let div_y = (y + TL_CTX_MENU_DIVIDER_H * 0.5).round();
                        if div_y >= clip_inner.min.y && div_y <= clip_inner.max.y {
                            ui.painter().hline(
                                (rect.min.x + 10.0)..=(content_right - 10.0),
                                div_y,
                                Stroke::new(1.0, TL_CTX_MENU_DIVIDER_COLOR),
                            );
                        }
                        y += TL_CTX_MENU_DIVIDER_H;
                    }
                    let row_rect = Rect::from_min_size(
                        Pos2::new(rect.min.x + MEDIA_CTX_MENU_PAD_X, y.round()),
                        Vec2::new(
                            (content_right - rect.min.x - MEDIA_CTX_MENU_PAD_X * 2.0).max(80.0),
                            MEDIA_CTX_MENU_ROW_H,
                        ),
                    );
                    y += MEDIA_CTX_MENU_ROW_H;

                    if let Some(sub) = item.submenu() {
                        let slot = submenu_slot(sub);
                        submenu_anchor_rects[slot] = Some(row_rect);
                    }
                    let vis_row = row_rect.intersect(clip_inner);
                    if !vis_row.is_positive() {
                        continue;
                    }
                    let enabled = flags.is_enabled(item);
                    let resp = ui.interact(
                        vis_row,
                        egui::Id::NULL.with(("ed_tl_ctx_item", idx)),
                        if enabled && !over_scroll_ui {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let is_hovered = !over_scroll_ui
                        && (resp.hovered() || pointer_pos.is_some_and(|p| vis_row.contains(p)));
                    if is_hovered {
                        hovered_item = Some(item);
                    }
                    let sub_active = item
                        .submenu()
                        .is_some_and(|s| ui_state.tl_clip_ctx_menu.open_submenu == Some(s));
                    let row_bg = if enabled && (is_hovered || sub_active) {
                        if is_hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let pill = row_rect.shrink2(Vec2::new(0.0, 2.0));
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(4), MEDIA_CTX_MENU_HOVER_BG);
                        MEDIA_CTX_MENU_HOVER_BG
                    } else {
                        MEDIA_CTX_MENU_BG
                    };
                    let text_color = if enabled {
                        MEDIA_CTX_MENU_TEXT
                    } else {
                        MEDIA_CTX_MENU_TEXT_DISABLED
                    };
                    let text_x = (row_rect.min.x + 10.0).round();
                    let text_cy = row_rect.center().y.round();
                    let label = item.label(dyn_labels);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(text_x, text_cy),
                        label,
                        11.5,
                        CtWeight::Regular,
                        text_color,
                        row_bg,
                    );

                    // Inline badge (`[New]`, `[Free]`, or `◆` Pro diamond)
                    match item.badge() {
                        TimelineMenuBadge::None => {}
                        TimelineMenuBadge::New => {
                            let tw = cleartype_text.measure_width(
                                ui,
                                label,
                                11.5,
                                CtWeight::Regular,
                                text_color,
                                row_bg,
                            );
                            paint_new_badge_pill(
                                ui,
                                Pos2::new(text_x + tw + 6.0, text_cy),
                                enabled,
                                cleartype_text,
                            );
                        }
                        TimelineMenuBadge::Free => {
                            let tw = cleartype_text.measure_width(
                                ui,
                                label,
                                11.5,
                                CtWeight::Regular,
                                text_color,
                                row_bg,
                            );
                            paint_free_badge_pill(
                                ui,
                                Pos2::new(text_x + tw + 5.0, text_cy),
                                enabled,
                                cleartype_text,
                            );
                        }
                        TimelineMenuBadge::ProDiamond => {
                            let tw = cleartype_text.measure_width(
                                ui,
                                label,
                                11.5,
                                CtWeight::Regular,
                                text_color,
                                row_bg,
                            );
                            let dr = Rect::from_center_size(
                                Pos2::new((text_x + tw + 11.0).round(), text_cy),
                                Vec2::new(12.0, 10.0),
                            );
                            let tint = if enabled {
                                Color32::WHITE
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 70)
                            };
                            ui.painter()
                                .image(editor_icons.proj_vip_diamond.id(), dr, uv, tint);
                        }
                    }

                    // Right-aligned keycaps or submenu chevron
                    if item.submenu().is_some() {
                        let arrow_rect = Rect::from_center_size(
                            Pos2::new((row_rect.max.x - 10.0).round(), text_cy),
                            Vec2::new(6.0, 10.0),
                        );
                        let arrow_tint = if enabled {
                            Color32::from_rgb(0xCF, 0xCF, 0xD4)
                        } else {
                            Color32::from_rgb(0x58, 0x58, 0x5C)
                        };
                        ui.painter()
                            .image(editor_icons.menu_sub_arrow.id(), arrow_rect, uv, arrow_tint);
                    } else if let Some(sc_id) = item.shortcut_id(dyn_labels) {
                        let keys = ui_state.shortcuts_state.binding_for(sc_id);
                        paint_menu_shortcut_keycaps(
                            ui,
                            row_rect,
                            keys,
                            enabled,
                            row_bg,
                            cleartype_text,
                        );
                    }

                    if enabled && !over_scroll_ui && resp.clicked() && item.submenu().is_none() {
                        triggered = Some(item);
                    }
                }
            });

            // Paint CapCut-style top/bottom overflow fade + clickable chevron cues (`⌃` / `⌄`)
            // and draggable right-edge vertical scrollbar when the menu exceeds viewport height.
            if let Some(top_r) = top_cue_rect {
                let fade_r = Rect::from_min_max(
                    top_r.min,
                    Pos2::new(top_r.max.x, (top_r.min.y + 22.0).min(clip_inner.max.y)),
                );
                paint_menu_vertical_fade(ui.painter(), fade_r, true);
                let top_resp = ui.interact(
                    top_r,
                    egui::Id::NULL.with("ed_tl_ctx_scroll_up_cue"),
                    Sense::click(),
                );
                let hov = top_resp.hovered();
                if hov {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let cx = top_r.center().x.round();
                let cy = (top_r.min.y + 8.0).round();
                let col = if hov {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xB8, 0xB8, 0xC0)
                };
                let st = Stroke::new(1.4, col);
                ui.painter().line_segment([Pos2::new(cx - 4.0, cy + 2.0), Pos2::new(cx, cy - 2.0)], st);
                ui.painter().line_segment([Pos2::new(cx, cy - 2.0), Pos2::new(cx + 4.0, cy + 2.0)], st);
                if top_resp.clicked() {
                    ui_state.tl_clip_ctx_menu.scroll_y =
                        (ui_state.tl_clip_ctx_menu.scroll_y - MEDIA_CTX_MENU_ROW_H * 4.0)
                            .clamp(0.0, max_scroll);
                }
            }

            if let Some(bot_r) = bot_cue_rect {
                let fade_r = Rect::from_min_max(
                    Pos2::new(bot_r.min.x, (bot_r.max.y - 22.0).max(clip_inner.min.y)),
                    bot_r.max,
                );
                paint_menu_vertical_fade(ui.painter(), fade_r, false);
                let bot_resp = ui.interact(
                    bot_r,
                    egui::Id::NULL.with("ed_tl_ctx_scroll_down_cue"),
                    Sense::click(),
                );
                let hov = bot_resp.hovered();
                if hov {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let cx = bot_r.center().x.round();
                let cy = (bot_r.max.y - 8.0).round();
                let col = if hov {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xB8, 0xB8, 0xC0)
                };
                let st = Stroke::new(1.4, col);
                ui.painter().line_segment([Pos2::new(cx - 4.0, cy - 2.0), Pos2::new(cx, cy + 2.0)], st);
                ui.painter().line_segment([Pos2::new(cx, cy + 2.0), Pos2::new(cx + 4.0, cy - 2.0)], st);
                if bot_resp.clicked() {
                    ui_state.tl_clip_ctx_menu.scroll_y =
                        (ui_state.tl_clip_ctx_menu.scroll_y + MEDIA_CTX_MENU_ROW_H * 4.0)
                            .clamp(0.0, max_scroll);
                }
            }

            if let Some((track_rect, thumb_rect)) = compute_timeline_menu_scrollbar_geometry(
                rect,
                TL_CTX_MENU_FULL_HEIGHT,
                ui_state.tl_clip_ctx_menu.scroll_y,
            ) {
                let sb_hov = sb_hit_rect.is_some_and(|r| pointer_pos.is_some_and(|p| r.contains(p)));
                let sb_dragging = ui_state.tl_clip_ctx_menu.scrollbar_drag_offset.is_some();
                if sb_hov || sb_dragging {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    track_rect,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                );
                let thumb_col = if sb_dragging {
                    Color32::from_rgb(0xBC, 0xBC, 0xC6)
                } else if sb_hov {
                    Color32::from_rgb(0x9A, 0x9A, 0xA4)
                } else {
                    Color32::from_rgb(0x74, 0x74, 0x7C)
                };
                ui.painter()
                    .rect_filled(thumb_rect, CornerRadius::same(2), thumb_col);
            }
        });

    // Submenu open/close management with generous diagonal bridge so moving diagonally into a submenu stays stable.
    let over_existing_sub = ui_state
        .tl_clip_ctx_menu
        .last_submenu_rect
        .is_some_and(|sr| pointer_pos.is_some_and(|p| sr.expand(8.0).contains(p)));
    if let Some(hov) = hovered_item {
        if let Some(sub) = hov.submenu()
            && flags.is_enabled(hov)
        {
            ui_state.tl_clip_ctx_menu.open_submenu = Some(sub);
        } else if !over_existing_sub {
            ui_state.tl_clip_ctx_menu.open_submenu = None;
        }
    }

    // Render active floating submenu (if any) and capture submenu clicks.
    if let Some(sub) = ui_state.tl_clip_ctx_menu.open_submenu
        && let Some(anchor_row) = submenu_anchor_rects[submenu_slot(sub)]
    {
        if show_active_timeline_submenu(
            ui,
            sub,
            menu_rect,
            anchor_row,
            parent_rect,
            &targets,
            flags,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
        ) {
            ui_state.tl_clip_ctx_menu.close();
            return;
        }
    } else {
        ui_state.tl_clip_ctx_menu.last_submenu_rect = None;
    }

    // Dispatch top-level leaf item clicks.
    if let Some(action) = triggered {
        let now = ui.input(|i| i.time);
        ui_state.tl_clip_ctx_menu.close();
        dispatch_top_level_action(action, &targets, dyn_labels, state, ui_state, ui.ctx(), now);
        return;
    }

    // Dismiss on click outside both main menu and active submenu.
    let (prim_press, sec_press, press_pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.secondary_pressed(),
            i.pointer.interact_pos(),
        )
    });
    if (prim_press || sec_press)
        && ui_state.tl_clip_ctx_menu.scrollbar_drag_offset.is_none()
        && press_pos.is_some_and(|p| {
            let in_main = ui_state
                .tl_clip_ctx_menu
                .last_menu_rect
                .is_some_and(|r| r.contains(p));
            let in_sub = ui_state
                .tl_clip_ctx_menu
                .last_submenu_rect
                .is_some_and(|r| r.contains(p));
            !in_main && !in_sub
        })
    {
        ui_state.tl_clip_ctx_menu.close();
    }
}

const fn submenu_slot(sub: TimelineClipSubmenu) -> usize {
    match sub {
        TimelineClipSubmenu::Edit => 0,
        TimelineClipSubmenu::MoreAiTools => 1,
        TimelineClipSubmenu::IsolateVoice => 2,
        TimelineClipSubmenu::RestoreLut => 3,
        TimelineClipSubmenu::Range => 4,
        TimelineClipSubmenu::Render => 5,
    }
}

/// Renders whichever of the 6 hover submenus is open. Returns `true` if a sub-item was clicked.
#[allow(clippy::too_many_arguments)]
fn show_active_timeline_submenu(
    ui: &mut egui::Ui,
    sub: TimelineClipSubmenu,
    main_rect: Rect,
    anchor_row: Rect,
    parent_rect: Rect,
    targets: &[u64],
    flags: TimelineClipMenuEnableFlags,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let now = ui.input(|i| i.time);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let lead_clip = state
        .timeline_clips
        .iter()
        .find(|c| c.id == targets[0])
        .cloned();

    struct SubRow<'a> {
        label: String,
        enabled: bool,
        checked: bool,
        shortcut_id: Option<&'a str>,
        divider_before: bool,
    }

    let (sub_width, rows): (f32, Vec<SubRow<'_>>) = match sub {
        TimelineClipSubmenu::Edit => {
            let can_freeze = state.can_freeze_selected_timeline_clip();
            let can_reverse = state.can_reverse_selected_timeline_clip()
                && ui_state.reverse_clip_job.is_none();
            let can_transform = state.can_mirror_or_rotate_selected_timeline_clip();
            let can_crop = can_transform && !lead_clip.as_ref().is_some_and(|c| c.is_sticker_clip());
            let mut r = vec![
                SubRow { label: "Freeze".to_owned(), enabled: can_freeze, checked: false, shortcut_id: Some("tl_freeze"), divider_before: false },
                SubRow { label: "Reverse".to_owned(), enabled: can_reverse, checked: lead_clip.as_ref().is_some_and(|c| c.quick_tools.reversed), shortcut_id: Some("tl_reverse"), divider_before: false },
                SubRow { label: "Mirror".to_owned(), enabled: can_transform, checked: lead_clip.as_ref().is_some_and(|c| c.quick_tools.mirror_h), shortcut_id: Some("tl_mirror"), divider_before: false },
                SubRow { label: "Rotate".to_owned(), enabled: can_transform, checked: false, shortcut_id: Some("tl_rotate"), divider_before: false },
                SubRow { label: "Crop".to_owned(), enabled: can_crop, checked: lead_clip.as_ref().is_some_and(|c| !c.meta.crop.is_full()), shortcut_id: Some("tl_crop"), divider_before: false },
                SubRow { label: "Apply as a LIVE photo".to_owned(), enabled: flags.edit_live_photo, checked: false, shortcut_id: Some("tl_live_photo"), divider_before: false },
            ];
            if let Some(ref mc) = lead_clip
                && mc.is_multicam()
            {
                for aidx in 0..mc.meta.multicam_angles.len() {
                    r.push(SubRow {
                        label: format!("Camera angle {}", aidx + 1),
                        enabled: true,
                        checked: mc.meta.active_multicam_idx == aidx,
                        shortcut_id: None,
                        divider_before: aidx == 0,
                    });
                }
            }
            (188.0, r)
        }
        TimelineClipSubmenu::MoreAiTools => (
            168.0,
            vec![
                SubRow { label: "Enhance quality".to_owned(), enabled: true, checked: lead_clip.as_ref().is_some_and(|c| c.quick_tools.enhance_quality), shortcut_id: None, divider_before: false },
                SubRow { label: "AI remove".to_owned(), enabled: true, checked: state.ai_remove_enabled, shortcut_id: None, divider_before: false },
                SubRow { label: "AI expand".to_owned(), enabled: true, checked: state.ai_expand_enabled, shortcut_id: None, divider_before: false },
            ],
        ),
        TimelineClipSubmenu::IsolateVoice => {
            let vi = lead_clip.as_ref().is_some_and(|c| c.quick_tools.vocal_isolation);
            let keep = lead_clip.as_ref().is_some_and(|c| c.quick_tools.vocal_isolation_keep);
            (
                172.0,
                vec![
                    SubRow { label: "Don't isolate voice".to_owned(), enabled: true, checked: !vi, shortcut_id: Some("tl_dont_isolate"), divider_before: false },
                    SubRow { label: "Remove vocal".to_owned(), enabled: true, checked: vi && !keep, shortcut_id: Some("tl_remove_vocal"), divider_before: false },
                    SubRow { label: "Keep vocal".to_owned(), enabled: true, checked: vi && keep, shortcut_id: Some("tl_keep_vocal"), divider_before: false },
                ],
            )
        }
        TimelineClipSubmenu::RestoreLut => {
            let active_lut = lead_clip
                .as_ref()
                .and_then(|c| c.meta.restore_lut.clone().or_else(|| ui_state.media_restore_luts.get(&c.media_id).cloned()));
            let mut r = vec![
                SubRow { label: "None".to_owned(), enabled: true, checked: active_lut.is_none(), shortcut_id: None, divider_before: false },
                SubRow { label: "Import".to_owned(), enabled: true, checked: false, shortcut_id: None, divider_before: false },
            ];
            for (name, _) in &ui_state.restore_lut_history {
                r.push(SubRow {
                    label: name.clone(),
                    enabled: true,
                    checked: active_lut.as_deref() == Some(name.as_str()),
                    shortcut_id: None,
                    divider_before: false,
                });
            }
            (156.0, r)
        }
        TimelineClipSubmenu::Range => {
            let has_range = state.effective_timeline_range().is_some();
            (
                204.0,
                vec![
                    SubRow { label: "In point".to_owned(), enabled: true, checked: false, shortcut_id: Some("tl_in_point"), divider_before: false },
                    SubRow { label: "Out point".to_owned(), enabled: true, checked: false, shortcut_id: Some("tl_out_point"), divider_before: false },
                    SubRow { label: "Select by clip".to_owned(), enabled: !targets.is_empty(), checked: false, shortcut_id: Some("tl_select_by_clip"), divider_before: false },
                    SubRow { label: "Deselect".to_owned(), enabled: has_range, checked: false, shortcut_id: Some("tl_deselect"), divider_before: false },
                ],
            )
        }
        TimelineClipSubmenu::Render => {
            let has_range = state.effective_timeline_range().is_some();
            let busy = ui_state.prerender_busy;
            (
                188.0,
                vec![
                    SubRow { label: "Whole timeline".to_owned(), enabled: !busy && !state.timeline_clips.is_empty(), checked: false, shortcut_id: None, divider_before: false },
                    SubRow { label: "In".to_owned(), enabled: !busy && has_range, checked: false, shortcut_id: None, divider_before: false },
                    SubRow { label: "Out".to_owned(), enabled: !busy && !targets.is_empty(), checked: false, shortcut_id: None, divider_before: false },
                    SubRow { label: "Delete rendering cache".to_owned(), enabled: !busy, checked: false, shortcut_id: None, divider_before: true },
                ],
            )
        }
    };

    let div_cnt = rows.iter().filter(|r| r.divider_before).count();
    let sub_rect = compute_timeline_submenu_rect(
        main_rect,
        anchor_row,
        parent_rect,
        sub_width,
        rows.len(),
        div_cnt,
    );
    let any_checked_col = matches!(
        sub,
        TimelineClipSubmenu::Edit
            | TimelineClipSubmenu::MoreAiTools
            | TimelineClipSubmenu::IsolateVoice
            | TimelineClipSubmenu::RestoreLut
    );
    let mut clicked_idx: Option<usize> = None;

    egui::Area::new(egui::Id::NULL.with(("ed_tl_clip_submenu", submenu_slot(sub))))
        .order(egui::Order::Foreground)
        .fixed_pos(sub_rect.min)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (srect, _) = ui.allocate_exact_size(sub_rect.size(), Sense::hover());
            paint_lv_menu_shell(ui.painter(), srect);
            ui_state.tl_clip_ctx_menu.last_submenu_rect = Some(srect);

            let mut y = srect.min.y + MEDIA_CTX_MENU_PAD_Y;
            for (idx, row) in rows.iter().enumerate() {
                if row.divider_before {
                    let dy = (y + TL_CTX_MENU_DIVIDER_H * 0.5).round();
                    ui.painter().hline(
                        (srect.min.x + 10.0)..=(srect.max.x - 10.0),
                        dy,
                        Stroke::new(1.0, TL_CTX_MENU_DIVIDER_COLOR),
                    );
                    y += TL_CTX_MENU_DIVIDER_H;
                }
                let rrect = Rect::from_min_size(
                    Pos2::new(srect.min.x + MEDIA_CTX_MENU_PAD_X, y.round()),
                    Vec2::new(srect.width() - MEDIA_CTX_MENU_PAD_X * 2.0, MEDIA_CTX_MENU_ROW_H),
                );
                y += MEDIA_CTX_MENU_ROW_H;

                let resp = ui.interact(
                    rrect,
                    egui::Id::NULL.with(("ed_tl_sub_row", submenu_slot(sub), idx)),
                    if row.enabled { Sense::click() } else { Sense::hover() },
                );
                let rbg = if row.enabled && resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let pill = rrect.shrink2(Vec2::new(0.0, 2.0));
                    ui.painter()
                        .rect_filled(pill, CornerRadius::same(4), MEDIA_CTX_MENU_HOVER_BG);
                    MEDIA_CTX_MENU_HOVER_BG
                } else {
                    MEDIA_CTX_MENU_BG
                };
                if row.checked {
                    let chk_r = Rect::from_center_size(
                        Pos2::new((rrect.min.x + 11.0).round(), rrect.center().y.round()),
                        Vec2::splat(12.0),
                    );
                    ui.painter()
                        .image(editor_icons.combobox_hook_cyan.id(), chk_r, uv, Color32::WHITE);
                }
                let tx = if any_checked_col {
                    (rrect.min.x + 24.0).round()
                } else {
                    (rrect.min.x + 10.0).round()
                };
                let fg = if row.enabled {
                    MEDIA_CTX_MENU_TEXT
                } else {
                    MEDIA_CTX_MENU_TEXT_DISABLED
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(tx, rrect.center().y.round()),
                    &row.label,
                    11.5,
                    CtWeight::Regular,
                    fg,
                    rbg,
                );
                if let Some(sc_id) = row.shortcut_id {
                    let keys = ui_state.shortcuts_state.binding_for(sc_id);
                    paint_menu_shortcut_keycaps(ui, rrect, keys, row.enabled, rbg, cleartype_text);
                }
                if row.enabled && resp.clicked() {
                    clicked_idx = Some(idx);
                }
            }
        });

    let Some(idx) = clicked_idx else {
        return false;
    };

    match sub {
        TimelineClipSubmenu::Edit => match idx {
            0 => {
                let _ = super::reverse_worker::trigger_freeze_action(state, ui_state, now);
            }
            1 => {
                let _ = super::reverse_worker::trigger_reverse_action(
                    state,
                    ui_state,
                    ui.ctx().clone(),
                    now,
                );
            }
            2 => {
                if state.mirror_selected_timeline_clip() {
                    ui_state.reset_player_cache();
                }
            }
            3 => {
                if state.rotate_selected_timeline_clip_90() {
                    ui_state.reset_player_cache();
                }
            }
            4 => {
                if let Some(c) = lead_clip {
                    ui_state.crop_clip_modal =
                        CropClipModalState::open_for_clip(&c, state.timeline_playhead_secs);
                }
            }
            5 if state.apply_live_photo_motion_selected_clip() => {
                ui_state.reset_player_cache();
                ui_state.show_timeline_toast("Applied LIVE photo motion", now);
            }
            n if n >= 6 => {
                if let Some(c) = lead_clip
                    && state.switch_multicam_angle(c.id, n - 6)
                {
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast(format!("Switched to Camera angle {}", n - 5), now);
                }
            }
            _ => {}
        },
        TimelineClipSubmenu::MoreAiTools => {
            state.video_inspector_tab = VideoInspectorTab::Video;
            state.video_sub_tab = VideoBasicSubTab::Basic;
            match idx {
                0 => {
                    let _ = state.mutate_selected_clip_quick_tools(true, |q| q.enhance_quality = true);
                    state.enhance_quality_expanded = true;
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast("Enhance quality enabled", now);
                }
                1 => {
                    let _ = state.mutate_selected_basic_fx(true, |fx| fx.ai_remove_enabled = true);
                    state.ai_remove_enabled = true;
                    state.ai_remove_expanded = true;
                    ui_state.show_timeline_toast("AI remove opened in Inspector", now);
                }
                2 => {
                    let _ = state.mutate_selected_basic_fx(true, |fx| fx.ai_expand_enabled = true);
                    state.ai_expand_enabled = true;
                    state.ai_expand_expanded = true;
                    ui_state.show_timeline_toast("AI expand opened in Inspector", now);
                }
                _ => {}
            }
        }
        TimelineClipSubmenu::IsolateVoice => {
            let (mode, msg) = match idx {
                0 => (None, "Voice isolation turned off"),
                1 => (Some(false), "Isolate voice: Remove vocal"),
                _ => (Some(true), "Isolate voice: Keep vocal"),
            };
            if state.set_selected_clips_vocal_isolation_mode(mode) > 0 {
                sync_track_live_audio(state, ui_state);
                if state.is_playing {
                    start_timeline_playback_engine(state, ui_state, ui.ctx());
                }
                ui_state.show_timeline_toast(msg, now);
            }
        }
        TimelineClipSubmenu::RestoreLut => {
            let media_ids: Vec<u64> = targets
                .iter()
                .filter_map(|cid| state.timeline_clips.iter().find(|c| c.id == *cid).map(|c| c.media_id))
                .collect();
            match idx {
                0 => {
                    let _ = state.apply_selected_clips_restore_lut(None);
                    for mid in &media_ids {
                        ui_state.media_restore_luts.remove(mid);
                    }
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast("Restore LUT cleared", now);
                }
                1 => {
                    let tx = ensure_media_ctx_async_sender(ui_state);
                    pick_lut_file_async(media_ids, tx, ui.ctx().clone());
                }
                n => {
                    if let Some((name, _)) = ui_state.restore_lut_history.get(n - 2).cloned() {
                        let _ = state.apply_selected_clips_restore_lut(Some(name.clone()));
                        for mid in &media_ids {
                            ui_state.media_restore_luts.insert(*mid, name.clone());
                        }
                        ui_state.reset_player_cache();
                        ui_state.show_timeline_toast(format!("Restore LUT applied: {name}"), now);
                    }
                }
            }
        }
        TimelineClipSubmenu::Range => match idx {
            0 => {
                state.set_timeline_range_in(state.timeline_playhead_secs);
                ui_state.show_timeline_toast("In point set", now);
            }
            1 => {
                state.set_timeline_range_out(state.timeline_playhead_secs);
                ui_state.show_timeline_toast("Out point set", now);
            }
            2 => {
                if state.select_timeline_range_by_selected_clips() {
                    ui_state.show_timeline_toast("Range selected by clip", now);
                }
            }
            3 if state.clear_timeline_range() => {
                ui_state.show_timeline_toast("Range deselected", now);
            }
            _ => {}
        },
        TimelineClipSubmenu::Render => match idx {
            0 => {
                let dur = state.timeline_duration_secs();
                if dur > 0.1 {
                    ui_state.prerender_busy = true;
                    let tx = ensure_tl_ctx_async_sender(ui_state);
                    spawn_prerender_range_worker(state, 0.0, dur, tx, ui.ctx().clone());
                    ui_state.show_timeline_toast("Rendering whole timeline...", now);
                }
            }
            1 => {
                if let Some((a, b)) = state.effective_timeline_range() {
                    ui_state.prerender_busy = true;
                    let tx = ensure_tl_ctx_async_sender(ui_state);
                    spawn_prerender_range_worker(state, a, b, tx, ui.ctx().clone());
                    ui_state.show_timeline_toast("Rendering In-to-Out range...", now);
                }
            }
            2 => {
                if let Some(c) = lead_clip {
                    ui_state.prerender_busy = true;
                    let tx = ensure_tl_ctx_async_sender(ui_state);
                    spawn_prerender_range_worker(state, c.start_secs, c.end_secs(), tx, ui.ctx().clone());
                    ui_state.show_timeline_toast("Rendering selected clip...", now);
                }
            }
            3 => {
                let (files, bytes) = clear_prerender_cache_dir();
                state.prerendered_ranges.clear();
                let mb = (bytes as f64) / (1024.0 * 1024.0);
                ui_state.show_timeline_toast(
                    if files > 0 {
                        format!("Deleted {files} render cache file(s) ({mb:.1} MB)")
                    } else {
                        "Rendering cache cleared".to_owned()
                    },
                    now,
                );
            }
            _ => {}
        },
    }
    true
}

/// Dispatches a clicked top-level Timeline clip context menu item cleanly.
#[allow(clippy::too_many_lines)]
fn dispatch_top_level_action(
    action: TimelineClipMenuItem,
    targets: &[u64],
    dyn_labels: TimelineClipMenuDynamicLabels,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    let lead_id = targets[0];
    let lead_clip = state
        .timeline_clips
        .iter()
        .find(|c| c.id == lead_id)
        .cloned();

    match action {
        TimelineClipMenuItem::EditPilot => {
            ui_state.editpilot_panel = EditPilotPanelState {
                open: true,
                clip_id: Some(lead_id),
                prompt: String::new(),
                log: ui_state.editpilot_panel.log.clone(),
            };
        }
        TimelineClipMenuItem::Copy => {
            let copied: Vec<TimelineClip> = state
                .timeline_clips
                .iter()
                .filter(|c| targets.contains(&c.id))
                .cloned()
                .collect();
            if !copied.is_empty() {
                let n = copied.len();
                ui_state.clipboard_clips = copied;
                ui_state.show_timeline_toast(
                    if n == 1 { "Clip copied" } else { "Clips copied" },
                    now,
                );
            }
        }
        TimelineClipMenuItem::Cut => {
            let unlocked: Vec<TimelineClip> = state
                .timeline_clips
                .iter()
                .filter(|c| targets.contains(&c.id) && !state.is_track_locked(c.track_index))
                .cloned()
                .collect();
            if !unlocked.is_empty() {
                ui_state.clipboard_clips = unlocked;
                if state.delete_selected_timeline_clip() {
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast("Clip cut", now);
                }
            }
        }
        TimelineClipMenuItem::CopyAttributes => {
            if let Some(attrs) = state.copy_selected_clip_attributes() {
                ui_state.copied_clip_attributes = Some(attrs);
                ui_state.show_timeline_toast("Attributes copied", now);
            }
        }
        TimelineClipMenuItem::PasteAttributes => {
            if ui_state.copied_clip_attributes.is_some() {
                ui_state.paste_attrs_modal = PasteAttributesModalState {
                    open: true,
                    selection: PasteAttributesSelection::default(),
                };
            }
        }
        TimelineClipMenuItem::Delete => {
            if state.delete_selected_timeline_clip() {
                ui_state.reset_player_cache();
            }
        }
        TimelineClipMenuItem::GenerateVideoUsingSelectedMedia => {
            if let Some(c) = lead_clip
                && let Some(asset) = state.media_by_id(c.media_id).cloned()
            {
                state.active_media_tab = MediaMainTab::Media;
                state.expanded_groups[2] = true; // Expand `Generate` group
                state.selected_tree_child = MediaTreeChild::AiVideo;
                // Pre-load selected clip's thumbnail texture & prompt hint into AI Video panel.
                ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::NULL.with("ed_gen_ai_vid_mode"), 1usize);
                    d.insert_temp(
                        egui::Id::NULL.with("ed_gen_ai_vid_prompt"),
                        format!("Continue cinematic motion from {}", asset.file_name),
                    );
                    if let Some(tex) = ui_state.media_textures.get(&asset.id).cloned() {
                        d.insert_temp(egui::Id::NULL.with("ed_gen_ai_vid_ref_tex"), tex);
                    }
                });
                ui_state.show_timeline_toast(
                    format!("Loaded {} into AI Video generator", asset.file_name),
                    now,
                );
            }
        }
        TimelineClipMenuItem::AiExtend => {
            ui_state.ai_extend_modal = AiExtendModalState {
                open: true,
                clip_id: lead_id,
                extend_secs: 2.0,
                at_start: false,
                method: AiExtendMethod::SmoothSlowMotion,
            };
        }
        TimelineClipMenuItem::SplitScenes => {
            if let Some(c) = lead_clip {
                let _ = split_scenes::start_timeline_clip_split_scenes(
                    state,
                    ui_state,
                    c.id,
                    ctx.clone(),
                    now,
                );
            }
        }
        TimelineClipMenuItem::Transcript => {
            let _ = launch_transcript_for_selected_clips(state, ui_state, targets, ctx.clone(), now);
        }
        TimelineClipMenuItem::GenerateAudio => {
            let anchor = lead_clip.as_ref().map_or(state.timeline_playhead_secs, |c| c.start_secs);
            ui_state.generate_audio_modal = GenerateAudioModalState {
                open: true,
                anchor_start_secs: anchor,
                kind: GenerateAudioKind::WhooshSfx,
                duration_secs: 2.5,
                tts_text: "Welcome to AlurStudio".to_owned(),
            };
        }
        TimelineClipMenuItem::ExtractAudio => {
            if let Some(extracted) = state.extract_or_restore_audio_selected_clip() {
                sync_track_live_audio(state, ui_state);
                ui_state.reset_player_cache();
                ui_state.show_timeline_toast(
                    if extracted {
                        "Audio extracted"
                    } else {
                        "Audio restored"
                    },
                    now,
                );
            }
        }
        TimelineClipMenuItem::SyncVideoAndAudio => {
            // Reference = first selected Video clip (or first clip); Target = first secondary Audio/Video clip.
            let selected_clips: Vec<TimelineClip> = targets
                .iter()
                .filter_map(|id| state.timeline_clips.iter().find(|c| c.id == *id).cloned())
                .filter(|c| !state.is_track_locked(c.track_index))
                .collect();
            let ref_clip = selected_clips
                .iter()
                .find(|c| state.effective_clip_kind(c) == Some(MediaAssetKind::Video))
                .or_else(|| selected_clips.first())
                .cloned();
            let tgt_clip = ref_clip.as_ref().and_then(|rc| {
                selected_clips
                    .iter()
                    .find(|c| c.id != rc.id)
                    .cloned()
            });
            if let (Some(rc), Some(tc)) = (ref_clip, tgt_clip)
                && let (Some(ra), Some(ta)) = (state.media_by_id(rc.media_id), state.media_by_id(tc.media_id))
            {
                let tx = ensure_tl_ctx_async_sender(ui_state);
                spawn_audio_video_sync_worker(
                    rc.start_secs,
                    ra.path.clone(),
                    rc.trim_in_secs,
                    rc.duration_secs(),
                    tc.id,
                    ta.path.clone(),
                    tc.trim_in_secs,
                    tc.duration_secs(),
                    tx,
                    ctx.clone(),
                );
                ui_state.show_timeline_toast("Syncing...", now);
            }
        }
        TimelineClipMenuItem::CreateCompoundClip => {
            if dyn_labels.undo_compound {
                let restored = state.undo_compound_clip_selected();
                if !restored.is_empty() {
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast("Compound clip dissolved", now);
                }
            } else if state.create_compound_clip_from_selection().is_some() {
                ui_state.reset_player_cache();
                ui_state.show_timeline_toast("Compound clip created", now);
            }
        }
        TimelineClipMenuItem::CreateMultiCameraClip => {
            if dyn_labels.flatten_multicam {
                if state.flatten_multicam_clip(lead_id) {
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast("Multi-camera clip flattened", now);
                }
            } else if state.create_multicam_clip_from_selection().is_some() {
                ui_state.reset_player_cache();
                ui_state.show_timeline_toast("Multi-camera clip created", now);
            }
        }
        TimelineClipMenuItem::SavePreset => {
            ensure_clip_presets_loaded(ui_state);
            let default_name = format!("Preset {}", ui_state.saved_clip_presets.len() + 1);
            ui_state.save_preset_modal = SavePresetModalState {
                open: true,
                clip_id: lead_id,
                name: default_name,
                include_transform: true,
                include_blend: true,
                include_effects: true,
                include_audio: true,
            };
        }
        TimelineClipMenuItem::Group => {
            if state.group_selected_timeline_clips().is_some() {
                ui_state.show_timeline_toast("Clips grouped", now);
            }
        }
        TimelineClipMenuItem::Ungroup => {
            if state.ungroup_selected_timeline_clips() {
                ui_state.show_timeline_toast("Clips ungrouped", now);
            }
        }
        TimelineClipMenuItem::ExportSelectedClips => {
            ui_state.export_dialog.open_for_selected_clips(state, targets);
        }
        TimelineClipMenuItem::DeactivateClip => {
            if state.toggle_activate_selected_clips() {
                sync_track_live_audio(state, ui_state);
                ui_state.reset_player_cache();
                ui_state.show_timeline_toast(
                    if dyn_labels.activate_clip {
                        "Clip activated"
                    } else {
                        "Clip deactivated"
                    },
                    now,
                );
            }
        }
        TimelineClipMenuItem::TrimClip => {
            if let Some(c) = lead_clip {
                let max_src = state
                    .media_by_id(c.media_id)
                    .map_or(c.trim_out_secs.max(0.2), |a| a.duration_secs.max(0.2));
                ui_state.trim_clip_modal = TrimClipModalState {
                    open: true,
                    clip_id: c.id,
                    trim_in: c.trim_in_secs,
                    trim_out: c.trim_out_secs,
                    source_max_secs: max_src,
                };
            }
        }
        TimelineClipMenuItem::ReplaceClip => {
            let tx = ensure_tl_ctx_async_sender(ui_state);
            spawn_replace_clip_picker_worker(lead_id, tx, ctx.clone());
        }
        TimelineClipMenuItem::LinkToMedia => {
            let missing_mid = targets
                .iter()
                .filter_map(|cid| state.timeline_clips.iter().find(|c| c.id == *cid))
                .find_map(|c| {
                    let a = state.media_by_id(c.media_id)?;
                    (a.path.is_empty() || !Path::new(&a.path).exists()).then_some(a.id)
                });
            if let Some(mid) = missing_mid {
                let tx = ensure_media_ctx_async_sender(ui_state);
                pick_relink_media_file_async(mid, tx, ctx.clone());
            }
        }
        TimelineClipMenuItem::OpenFileLocation => {
            if let Some(c) = lead_clip
                && let Some(asset) = state.media_by_id(c.media_id)
                && !open_file_location_in_os(&asset.path)
            {
                ui_state.show_toast("Unable to open file location", now);
            }
        }
        TimelineClipMenuItem::EditEffects => {
            if let Some(c) = lead_clip {
                if c.meta.restore_lut.is_some() || c.quick_tools.auto_adjust {
                    state.video_inspector_tab = VideoInspectorTab::Adjust;
                } else {
                    state.video_inspector_tab = VideoInspectorTab::Video;
                    state.video_sub_tab = VideoBasicSubTab::Basic;
                    if c.quick_tools.stabilize {
                        state.stabilize_expanded = true;
                    }
                    if c.quick_tools.enhance_quality {
                        state.enhance_quality_expanded = true;
                    }
                    if c.quick_tools.reduce_image_noise {
                        state.reduce_image_noise_expanded = true;
                    }
                    if c.quick_tools.optical_flow {
                        state.optical_flow_expanded = true;
                    }
                }
                ui_state.show_timeline_toast("Opened active effects in Inspector", now);
            }
        }
        TimelineClipMenuItem::ShowVariableSpeedAnimation => {
            if let Some(pos) = ui_state
                .expanded_speed_curve_clips
                .iter()
                .position(|&id| id == lead_id)
            {
                ui_state.expanded_speed_curve_clips.remove(pos);
            } else {
                ui_state.expanded_speed_curve_clips.push(lead_id);
            }
        }
        // Submenu parents never execute as leaf clicks
        TimelineClipMenuItem::Edit
        | TimelineClipMenuItem::MoreAiTools
        | TimelineClipMenuItem::IsolateVoice
        | TimelineClipMenuItem::RestoreLut
        | TimelineClipMenuItem::Range
        | TimelineClipMenuItem::Render => {}
    }
}
