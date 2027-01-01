use std::path::{Path, PathBuf};
use std::sync::mpsc;

use ::timeline::{sanitize_media_rename_input, split_media_file_stem_and_ext};

use super::*;

/// CapCut 10.0 `MediaInfoView.qml` (`hit_991882e.qml`) + `FusionUI.dll` `LVMenu.qml` exact
/// dimensions & surface colors for the Media card right-click context menu (`frame_002.png`,
/// `frame_038.png`).
pub(super) const MEDIA_CTX_MENU_WIDTH: f32 = 222.0;
pub(super) const MEDIA_CTX_MENU_PAD_X: f32 = 6.0;
pub(super) const MEDIA_CTX_MENU_PAD_Y: f32 = 4.0;
pub(super) const MEDIA_CTX_MENU_ROW_H: f32 = 28.0;
pub(super) const MEDIA_CTX_MENU_ITEM_COUNT: usize = 10;
pub(super) const MEDIA_CTX_MENU_HEIGHT: f32 =
    MEDIA_CTX_MENU_PAD_Y * 2.0 + (MEDIA_CTX_MENU_ITEM_COUNT as f32) * MEDIA_CTX_MENU_ROW_H;
pub(super) const MEDIA_CTX_SUBMENU_MIN_W: f32 = 98.0;
pub(super) const MEDIA_CTX_MENU_BG: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
pub(super) const MEDIA_CTX_MENU_HOVER_BG: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
pub(super) const MEDIA_CTX_MENU_TEXT: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xEC);
pub(super) const MEDIA_CTX_MENU_TEXT_DISABLED: Color32 = Color32::from_rgb(0x62, 0x62, 0x66);
pub(super) const MEDIA_CTX_MENU_OUTER_BORDER: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
pub(super) const MEDIA_CTX_MENU_INNER_BORDER: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3D);

/// CapCut 10.0 `NameDialogViewModel` (`media_rename_8c1ccc9.qml`, `frame_004.png`..`frame_006.png`)
/// exact Rename modal geometry & copy.
pub(super) const MEDIA_RENAME_MODAL_W: f32 = 212.0;
pub(super) const MEDIA_RENAME_MODAL_H: f32 = 148.0;
pub(super) const MEDIA_RENAME_FORBIDDEN_HINT: &str = r"\ / : * ?  < > | are not allowed.";

/// Exact 10 items in CapCut 10.0's Media card right-click context menu (`frame_002.png` &
/// `MediaInfoView.qml` `rightMenu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MediaContextMenuItem {
    OpenFileLocation,
    Rename,
    Delete,
    CreateMultiCameraClip,
    RestoreLut,
    NewFolderWithSelectedItem,
    NewTimelineWithSelectedItem,
    LinkToMedia,
    SplitScenes,
    ExportSelectedClips,
}

impl MediaContextMenuItem {
    pub(super) const ALL: [Self; MEDIA_CTX_MENU_ITEM_COUNT] = [
        Self::OpenFileLocation,
        Self::Rename,
        Self::Delete,
        Self::CreateMultiCameraClip,
        Self::RestoreLut,
        Self::NewFolderWithSelectedItem,
        Self::NewTimelineWithSelectedItem,
        Self::LinkToMedia,
        Self::SplitScenes,
        Self::ExportSelectedClips,
    ];

    #[must_use]
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::OpenFileLocation => "Open file location",
            Self::Rename => "Rename",
            Self::Delete => "Delete",
            Self::CreateMultiCameraClip => "Create multi-camera clip",
            Self::RestoreLut => "Restore LUT",
            Self::NewFolderWithSelectedItem => "New folder with selected item",
            Self::NewTimelineWithSelectedItem => "New timeline with selected item",
            Self::LinkToMedia => "Link to media",
            Self::SplitScenes => "Split scenes",
            Self::ExportSelectedClips => "Export selected clips",
        }
    }

    #[must_use]
    pub(super) const fn has_free_badge(self) -> bool {
        matches!(self, Self::CreateMultiCameraClip | Self::SplitScenes)
    }

    #[must_use]
    pub(super) const fn has_submenu(self) -> bool {
        matches!(self, Self::RestoreLut)
    }
}

/// Logical folder inside the Media bin created via `"New folder with selected item"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFolder {
    pub id: u64,
    pub name: String,
    pub media_ids: Vec<u64>,
}

/// Active state for CapCut 10.0's Media card right-click `LVMenu` (`MediaInfoView.qml`).
#[derive(Debug, Clone, Default)]
pub struct MediaContextMenuState {
    pub open: bool,
    pub anchor: Pos2,
    pub target_media_ids: Vec<u64>,
    pub restore_lut_open: bool,
    pub last_menu_rect: Option<Rect>,
    pub last_submenu_rect: Option<Rect>,
}

impl MediaContextMenuState {
    pub fn close(&mut self) {
        self.open = false;
        self.restore_lut_open = false;
        self.last_menu_rect = None;
        self.last_submenu_rect = None;
    }
}

/// Active state for CapCut 10.0's `Rename` modal (`NameDialogViewModel`, `212×148`).
#[derive(Debug, Clone, Default)]
pub struct MediaRenameDialogState {
    pub open: bool,
    pub media_id: u64,
    pub draft: String,
    pub original_ext: String,
    pub needs_focus: bool,
    pub duplicate_warning: bool,
}

impl MediaRenameDialogState {
    pub fn open_for_asset(&mut self, asset: &ImportedMediaAsset) {
        let (stem, ext) = split_media_file_stem_and_ext(&asset.file_name);
        self.open = true;
        self.media_id = asset.id;
        self.draft = stem.to_owned();
        self.original_ext = ext.to_owned();
        self.needs_focus = true;
        self.duplicate_warning = false;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.needs_focus = false;
        self.duplicate_warning = false;
    }
}

/// Confirmation dialog state when deleting media that is currently used on the Timeline
/// (`pc_delete_the_selected_material`). Unused media deletes immediately without confirmation.
#[derive(Debug, Clone, Default)]
pub struct MediaDeleteConfirmState {
    pub open: bool,
    pub media_ids: Vec<u64>,
}

/// Background worker results from Media context menu async actions (`Restore LUT -> Import`,
/// `Link to media`, and `Split scenes`).
pub enum MediaContextAsyncResult {
    LutPicked {
        media_ids: Vec<u64>,
        path: PathBuf,
    },
    RelinkPicked {
        media_id: u64,
        path: PathBuf,
    },
}

/// Computed enabled/disabled flags for all 10 Media context menu items matching
/// `MediaInfoView.qml` (`hit_991882e.qml` L1116-1301).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MediaContextEnableFlags {
    pub open_file_location: bool,
    pub rename: bool,
    pub delete: bool,
    pub create_multi_camera: bool,
    pub restore_lut: bool,
    pub new_folder: bool,
    pub new_timeline: bool,
    pub link_to_media: bool,
    pub split_scenes: bool,
    pub export_selected: bool,
}

impl MediaContextEnableFlags {
    #[must_use]
    pub(super) fn is_enabled(self, item: MediaContextMenuItem) -> bool {
        match item {
            MediaContextMenuItem::OpenFileLocation => self.open_file_location,
            MediaContextMenuItem::Rename => self.rename,
            MediaContextMenuItem::Delete => self.delete,
            MediaContextMenuItem::CreateMultiCameraClip => self.create_multi_camera,
            MediaContextMenuItem::RestoreLut => self.restore_lut,
            MediaContextMenuItem::NewFolderWithSelectedItem => self.new_folder,
            MediaContextMenuItem::NewTimelineWithSelectedItem => self.new_timeline,
            MediaContextMenuItem::LinkToMedia => self.link_to_media,
            MediaContextMenuItem::SplitScenes => self.split_scenes,
            MediaContextMenuItem::ExportSelectedClips => self.export_selected,
        }
    }
}

/// Computes exact CapCut 10.0 item enablement for the given selection (`hit_991882e.qml`).
/// Pass `file_exists_fn` so unit tests can verify online vs offline (`Link to media`) cleanly.
#[must_use]
pub(super) fn compute_media_context_enable_flags<F>(
    state: &EditorWorkspaceState,
    target_ids: &[u64],
    file_exists_fn: F,
) -> MediaContextEnableFlags
where
    F: Fn(&str) -> bool,
{
    let assets: Vec<&ImportedMediaAsset> = target_ids
        .iter()
        .filter_map(|id| state.media_by_id(*id))
        .collect();
    if assets.is_empty() {
        return MediaContextEnableFlags {
            open_file_location: false,
            rename: false,
            delete: false,
            create_multi_camera: false,
            restore_lut: false,
            new_folder: false,
            new_timeline: false,
            link_to_media: false,
            split_scenes: false,
            export_selected: false,
        };
    }
    let is_multi = assets.len() > 1;
    let lead = assets[0];
    let lead_exists = file_exists_fn(&lead.path);
    let any_missing = assets.iter().any(|a| !file_exists_fn(&a.path));
    let any_exists = assets.iter().any(|a| file_exists_fn(&a.path));
    let any_visual = assets
        .iter()
        .any(|a| matches!(a.kind, MediaAssetKind::Video | MediaAssetKind::Photo));
    let av_count = assets
        .iter()
        .filter(|a| matches!(a.kind, MediaAssetKind::Video | MediaAssetKind::Audio))
        .count();

    MediaContextEnableFlags {
        open_file_location: !is_multi && lead_exists,
        rename: !is_multi,
        delete: true,
        create_multi_camera: av_count >= 2 && !any_missing,
        restore_lut: !any_missing && any_visual,
        new_folder: true,
        new_timeline: !any_missing,
        link_to_media: any_missing,
        split_scenes: !is_multi && lead_exists && lead.kind == MediaAssetKind::Video,
        export_selected: any_exists,
    }
}

/// Computes the clamped screen rect of CapCut 10.0's `222×288` Media card right-click menu.
#[must_use]
pub(super) fn compute_media_context_menu_rect(anchor: Pos2, parent_rect: Rect) -> Rect {
    let x = anchor
        .x
        .min(parent_rect.max.x - MEDIA_CTX_MENU_WIDTH - 8.0)
        .max(parent_rect.min.x + 4.0)
        .round();
    let y = anchor
        .y
        .min(parent_rect.max.y - MEDIA_CTX_MENU_HEIGHT - 8.0)
        .max(parent_rect.min.y + 4.0)
        .round();
    Rect::from_min_size(
        Pos2::new(x, y),
        Vec2::new(MEDIA_CTX_MENU_WIDTH, MEDIA_CTX_MENU_HEIGHT),
    )
}

/// Computes the floating `Restore LUT` submenu rect anchored cleanly beside `lut_row_rect`.
#[must_use]
pub(super) fn compute_restore_lut_submenu_rect(
    main_rect: Rect,
    lut_row_rect: Rect,
    parent_rect: Rect,
    sub_width: f32,
    item_count: usize,
) -> Rect {
    let w = sub_width.max(MEDIA_CTX_SUBMENU_MIN_W).round();
    let h = (MEDIA_CTX_MENU_PAD_Y * 2.0 + (item_count.max(2) as f32) * MEDIA_CTX_MENU_ROW_H).round();
    let x_right = main_rect.max.x + 2.0;
    let x = if x_right + w <= parent_rect.max.x - 4.0 {
        x_right
    } else {
        (main_rect.min.x - w - 2.0).max(parent_rect.min.x + 4.0)
    }
    .round();
    let y = (lut_row_rect.min.y - MEDIA_CTX_MENU_PAD_Y)
        .min(parent_rect.max.y - h - 8.0)
        .max(parent_rect.min.y + 4.0)
        .round();
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

/// Opens CapCut 10.0's right-click context menu on `asset_id` at `anchor_pos`
/// (`MediaInfoView.qml` `onRightClicked`). Selects `asset_id` if not already part of the active
/// multi-selection and stops hover/card autoplay so Player returns cleanly to `"Player-Timeline 01"`.
pub(super) fn open_media_context_menu(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    asset_id: u64,
    anchor_pos: Pos2,
) {
    if state.media_by_id(asset_id).is_none() {
        return;
    }
    let existing = state.selected_media_ids_effective();
    let targets = if existing.len() > 1 && existing.contains(&asset_id) {
        existing
    } else {
        state.clear_timeline_selection();
        // Keep the card selected in the Media bin (`cyan border + "1 items selected"`) while
        // returning Player header to `"Player-Timeline 01"` (`frame_002.png` / `frame_009.png`).
        state.set_media_box_selection(vec![asset_id]);
        vec![asset_id]
    };

    if state.is_playing {
        state.is_playing = false;
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
    }
    ui_state.reset_player_cache();

    // Dismiss conflicting menus/popups cleanly.
    ui_state.menu_open = false;
    ui_state.layout_menu_open = false;
    ui_state.media_sort_menu_open = false;
    ui_state.media_filter_menu_open = false;
    ui_state.media_drag_candidate = None;

    ui_state.media_ctx_menu = MediaContextMenuState {
        open: true,
        anchor: anchor_pos,
        target_media_ids: targets,
        restore_lut_open: false,
        last_menu_rect: None,
        last_submenu_rect: None,
    };
}

/// Polls async results from `Restore LUT -> Import`, `Link to media`, and `Split scenes`.
pub(super) fn poll_media_context_async(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let mut results = Vec::new();
    if let Some(ref rx) = ui_state.media_ctx_async_rx {
        while let Ok(res) = rx.try_recv() {
            results.push(res);
        }
    }
    if results.is_empty() {
        return;
    }
    let now = ui.input(|i| i.time);
    for res in results {
        match res {
            MediaContextAsyncResult::LutPicked { media_ids, path } => {
                let lut_name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Custom LUT")
                    .to_owned();
                let lut_path = path.to_string_lossy().replace('\\', "/");
                if !ui_state
                    .restore_lut_history
                    .iter()
                    .any(|(n, _)| n.eq_ignore_ascii_case(&lut_name))
                {
                    ui_state.restore_lut_history.push((lut_name.clone(), lut_path));
                }
                for id in media_ids {
                    if state.media_by_id(id).is_some() {
                        ui_state.media_restore_luts.insert(id, lut_name.clone());
                    }
                }
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.show_toast(format!("Restore LUT applied: {lut_name}"), now);
            }
            MediaContextAsyncResult::RelinkPicked { media_id, path } => {
                let new_path = path.to_string_lossy().replace('\\', "/");
                let new_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("media")
                    .to_owned();
                if state.relink_imported_media(
                    media_id,
                    new_path,
                    new_name.clone(),
                    media_import::local_time_hms(),
                ) {
                    ui_state.media_textures.remove(&media_id);
                    ui_state.media_filmstrips.remove(&media_id);
                    ui_state.media_timeline_atlases.remove(&media_id);
                    ui_state.reset_player_cache();
                    if let Some(asset) = state.media_by_id(media_id) {
                        ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                    }
                    ui_state.show_toast(format!("Linked media: {new_name}"), now);
                }
            }
        }
    }
    ui.ctx().request_repaint();
}

/// CapCut 10.0 `ShortcutDeleteManager::execute()` (`VECreator.dll` `0x181903010..0x181903282`)
/// & `MediaInfoView.qml` context menu `"Delete"`:
/// - When **none** of `targets` are placed on the Timeline, deletes all of them immediately
///   without confirmation (matching pressing `D` with `"5 items selected"` in the Media bin).
/// - When **any** of `targets` are currently placed on the Timeline, opens CapCut 10.0's
///   `"Delete selected material?"` modal (`pc_delete_the_selected_material`) so confirming deletes
///   both the Media bin items and their Timeline clips.
pub(super) fn request_delete_media_items(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    targets: Vec<u64>,
) -> bool {
    if targets.is_empty() {
        return false;
    }
    let any_in_timeline = targets
        .iter()
        .any(|&id| state.is_media_added_to_timeline(id));
    if any_in_timeline {
        ui_state.media_delete_confirm = MediaDeleteConfirmState {
            open: true,
            media_ids: targets,
        };
        true
    } else {
        execute_delete_media_now(state, ui_state, &targets, false) > 0
    }
}

/// Immediately deletes `media_ids` from the Media bin (and optionally any Timeline clips using them),
/// purging UI caches, playback, and folder references cleanly (`frame_020..022.png`).
pub(super) fn execute_delete_media_now(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    media_ids: &[u64],
    remove_timeline_clips: bool,
) -> usize {
    let was_playing = state.is_playing;
    let removed = state.remove_imported_media(
        media_ids,
        remove_timeline_clips,
        media_import::local_time_hms(),
    );
    if removed == 0 {
        return 0;
    }
    for id in media_ids {
        ui_state.media_textures.remove(id);
        ui_state.media_filmstrips.remove(id);
        ui_state.media_timeline_atlases.remove(id);
        ui_state.media_trim_ranges.remove(id);
        ui_state.media_waveforms.remove(id);
        ui_state.media_restore_luts.remove(id);
    }
    for folder in &mut ui_state.media_folders {
        folder.media_ids.retain(|id| !media_ids.contains(id));
    }
    ui_state.media_folders.retain(|f| !f.media_ids.is_empty());
    if let Some(fid) = ui_state.active_media_folder_id {
        if !ui_state.media_folders.iter().any(|f| f.id == fid) {
            ui_state.active_media_folder_id = None;
        }
    }
    if was_playing && !state.is_playing {
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
    }
    ui_state.reset_player_cache();
    if ui_state.media_rename_dialog.open && media_ids.contains(&ui_state.media_rename_dialog.media_id) {
        ui_state.media_rename_dialog.close();
    }
    removed
}

/// Paints CapCut 10.0's `25×12` purple-indigo `[Free]` badge pill (`VEShortcutMenuItem.qml:49-59`,
/// `frame_002.png`, `frame_040.png`) at `left_center`, dimmed to `0.22` opacity when disabled.
pub(super) fn paint_free_badge_pill(
    ui: &egui::Ui,
    left_center: Pos2,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const W: f32 = 25.0;
    const H: f32 = 12.0;
    let pill = Rect::from_min_size(
        Pos2::new(left_center.x.round(), (left_center.y - H * 0.5).round()),
        Vec2::new(W, H),
    );
    if enabled {
        // Horizontal gradient `#8781F2 -> #9B78FE` sampled from `frame_040.png`.
        let left_c = Color32::from_rgb(0x87, 0x81, 0xF2);
        let right_c = Color32::from_rgb(0x9B, 0x78, 0xFE);
        ui.painter().rect_filled(pill, CornerRadius::same(3), left_c);
        let mid_rect = Rect::from_min_max(
            Pos2::new((pill.min.x + W * 0.48).round(), pill.min.y),
            pill.max,
        );
        ui.painter().rect_filled(
            mid_rect,
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 3,
                se: 3,
            },
            right_c,
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(pill.center().x, (pill.center().y - 0.5).round()),
            "Free",
            8.5,
            CtWeight::SemiBold,
            Color32::WHITE,
            Color32::from_rgb(0x92, 0x7B, 0xF8),
        );
    } else {
        // `VEShortcutMenuItem.qml:51`: `opacity: 0.2` over `#303030` -> `#434157` pill, `#747284` label.
        let dim_bg = Color32::from_rgb(0x43, 0x41, 0x57);
        ui.painter().rect_filled(pill, CornerRadius::same(3), dim_bg);
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(pill.center().x, (pill.center().y - 0.5).round()),
            "Free",
            8.5,
            CtWeight::SemiBold,
            Color32::from_rgb(0x74, 0x72, 0x84),
            dim_bg,
        );
    }
}

/// Paints CapCut `10.1.0.4336`'s `25×12` purple-indigo `[Free]` badge pill inside a
/// `PanelSettingsGroup` (`MainTimelineToolbarPopup.qml:1060`), dimmed to exact `opacity: 0.3`
/// over `#303030` (`#4C486E` pill, `#7E7B94` label) when `enabled == false`.
pub(super) fn paint_free_badge_pill_panel(
    ui: &egui::Ui,
    left_center: Pos2,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if enabled {
        paint_free_badge_pill(ui, left_center, true, cleartype_text);
        return;
    }
    const W: f32 = 25.0;
    const H: f32 = 12.0;
    let pill = Rect::from_min_size(
        Pos2::new(left_center.x.round(), (left_center.y - H * 0.5).round()),
        Vec2::new(W, H),
    );
    let dim_bg = Color32::from_rgb(0x4C, 0x48, 0x6E);
    ui.painter().rect_filled(pill, CornerRadius::same(3), dim_bg);
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(pill.center().x, (pill.center().y - 0.5).round()),
        "Free",
        8.5,
        CtWeight::SemiBold,
        Color32::from_rgb(0x7E, 0x7B, 0x94),
        dim_bg,
    );
}

/// Paints a CapCut 10.0 `LVMenu` surface card (`#303030`, `r=8`, outer `#242424`, inner `#3A3A3D`,
/// soft drop shadow).
pub(super) fn paint_lv_menu_shell(painter: &egui::Painter, rect: Rect) {
    let shadow = egui::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
    };
    painter.add(shadow.as_shape(rect, CornerRadius::same(8)));
    painter.rect_filled(rect, CornerRadius::same(8), MEDIA_CTX_MENU_BG);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, MEDIA_CTX_MENU_OUTER_BORDER),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(1.0),
        CornerRadius::same(7),
        Stroke::new(1.0, MEDIA_CTX_MENU_INNER_BORDER),
        StrokeKind::Inside,
    );
}

/// Renders CapCut 10.0's Media card right-click context menu (`222×288`) and its floating
/// `Restore LUT` submenu (`None` / `Import` / imported LUT history).
pub(super) fn show_media_context_menu(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.media_ctx_menu.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.media_ctx_menu.close();
        return;
    }

    let targets: Vec<u64> = ui_state
        .media_ctx_menu
        .target_media_ids
        .iter()
        .copied()
        .filter(|id| state.media_by_id(*id).is_some())
        .collect();
    if targets.is_empty() {
        ui_state.media_ctx_menu.close();
        return;
    }
    ui_state.media_ctx_menu.target_media_ids = targets.clone();

    let flags = compute_media_context_enable_flags(state, &targets, |p| {
        !p.is_empty() && Path::new(p).exists()
    });
    let menu_rect = compute_media_context_menu_rect(ui_state.media_ctx_menu.anchor, parent_rect);
    let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let mut triggered_action: Option<MediaContextMenuItem> = None;
    let mut lut_row_rect = Rect::NOTHING;
    let mut hovered_item: Option<MediaContextMenuItem> = None;

    egui::Area::new(egui::Id::NULL.with("ed_media_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu_rect.min)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
            paint_lv_menu_shell(ui.painter(), rect);
            ui_state.media_ctx_menu.last_menu_rect = Some(rect);

            for (idx, item) in MediaContextMenuItem::ALL.into_iter().enumerate() {
                let row_y = (rect.min.y + MEDIA_CTX_MENU_PAD_Y + (idx as f32) * MEDIA_CTX_MENU_ROW_H).round();
                let row_rect = Rect::from_min_size(
                    Pos2::new(rect.min.x + MEDIA_CTX_MENU_PAD_X, row_y),
                    Vec2::new(rect.width() - MEDIA_CTX_MENU_PAD_X * 2.0, MEDIA_CTX_MENU_ROW_H),
                );
                if item == MediaContextMenuItem::RestoreLut {
                    lut_row_rect = row_rect;
                }
                let enabled = flags.is_enabled(item);
                let resp = ui.interact(
                    row_rect,
                    egui::Id::NULL.with(("ed_media_ctx_item", idx)),
                    if enabled { Sense::click() } else { Sense::hover() },
                );
                let is_hovered = resp.hovered()
                    || pointer_pos.is_some_and(|p| row_rect.contains(p));
                if is_hovered {
                    hovered_item = Some(item);
                }
                let sub_active = item == MediaContextMenuItem::RestoreLut
                    && ui_state.media_ctx_menu.restore_lut_open;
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
                let label = item.label();
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(text_x, text_cy),
                    label,
                    11.5,
                    CtWeight::Regular,
                    text_color,
                    row_bg,
                );
                if item.has_free_badge() {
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
                if item.has_submenu() {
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
                }
                if enabled && resp.clicked() && !item.has_submenu() {
                    triggered_action = Some(item);
                }
            }
        });

    // Manage `Restore LUT` submenu open/close on hover (`frame_038.png`).
    let over_existing_sub = ui_state
        .media_ctx_menu
        .last_submenu_rect
        .is_some_and(|sr| pointer_pos.is_some_and(|p| sr.expand(4.0).contains(p)));
    if flags.restore_lut {
        if hovered_item == Some(MediaContextMenuItem::RestoreLut) {
            ui_state.media_ctx_menu.restore_lut_open = true;
        } else if hovered_item.is_some() && !over_existing_sub {
            ui_state.media_ctx_menu.restore_lut_open = false;
        }
    } else {
        ui_state.media_ctx_menu.restore_lut_open = false;
    }

    // Render `Restore LUT` floating submenu (`None` + `Import` + history, `hit_991882e.qml:973-1030`).
    let mut lut_triggered: Option<Option<String>> = None;
    let mut lut_import_clicked = false;
    if ui_state.media_ctx_menu.restore_lut_open && lut_row_rect.is_positive() {
        let active_lut: Option<String> = {
            let first = ui_state.media_restore_luts.get(&targets[0]).cloned();
            if targets
                .iter()
                .all(|id| ui_state.media_restore_luts.get(id) == first.as_ref())
            {
                first
            } else {
                None
            }
        };
        let history_names: Vec<String> = ui_state
            .restore_lut_history
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        let mut max_w = MEDIA_CTX_SUBMENU_MIN_W;
        for name in &history_names {
            let w = cleartype_text.measure_width(
                ui,
                name,
                11.5,
                CtWeight::Regular,
                MEDIA_CTX_MENU_TEXT,
                MEDIA_CTX_MENU_BG,
            ) + 46.0;
            max_w = max_w.max(w.min(220.0));
        }
        let total_sub_items = 2 + history_names.len();
        let sub_rect = compute_restore_lut_submenu_rect(
            menu_rect,
            lut_row_rect,
            parent_rect,
            max_w,
            total_sub_items,
        );

        egui::Area::new(egui::Id::NULL.with("ed_media_ctx_lut_submenu"))
            .order(egui::Order::Foreground)
            .fixed_pos(sub_rect.min)
            .constrain(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (srect, _) = ui.allocate_exact_size(sub_rect.size(), Sense::hover());
                paint_lv_menu_shell(ui.painter(), srect);
                ui_state.media_ctx_menu.last_submenu_rect = Some(srect);

                let paint_sub_row = |ui: &mut egui::Ui,
                                     cleartype_text: &mut ClearTypeTextCache,
                                     row_idx: usize,
                                     label: &str,
                                     checked: bool|
                 -> bool {
                    let ry =
                        (srect.min.y + MEDIA_CTX_MENU_PAD_Y + (row_idx as f32) * MEDIA_CTX_MENU_ROW_H)
                            .round();
                    let rrect = Rect::from_min_size(
                        Pos2::new(srect.min.x + MEDIA_CTX_MENU_PAD_X, ry),
                        Vec2::new(srect.width() - MEDIA_CTX_MENU_PAD_X * 2.0, MEDIA_CTX_MENU_ROW_H),
                    );
                    let resp = ui.interact(
                        rrect,
                        egui::Id::NULL.with(("ed_media_lut_sub_item", row_idx)),
                        Sense::click(),
                    );
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let pill = rrect.shrink2(Vec2::new(0.0, 2.0));
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(4), MEDIA_CTX_MENU_HOVER_BG);
                        MEDIA_CTX_MENU_HOVER_BG
                    } else {
                        MEDIA_CTX_MENU_BG
                    };
                    if checked {
                        let chk_rect = Rect::from_center_size(
                            Pos2::new((rrect.min.x + 12.0).round(), rrect.center().y.round()),
                            Vec2::splat(12.0),
                        );
                        ui.painter().image(
                            editor_icons.combobox_hook_cyan.id(),
                            chk_rect,
                            uv,
                            Color32::WHITE,
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((rrect.min.x + 24.0).round(), rrect.center().y.round()),
                        label,
                        11.5,
                        CtWeight::Regular,
                        MEDIA_CTX_MENU_TEXT,
                        rbg,
                    );
                    resp.clicked()
                };

                if paint_sub_row(ui, cleartype_text, 0, "None", active_lut.is_none()) {
                    lut_triggered = Some(None);
                }
                if paint_sub_row(ui, cleartype_text, 1, "Import", false) {
                    lut_import_clicked = true;
                }
                for (hidx, name) in history_names.iter().enumerate() {
                    let is_chk = active_lut.as_deref() == Some(name.as_str());
                    if paint_sub_row(ui, cleartype_text, 2 + hidx, name, is_chk) {
                        lut_triggered = Some(Some(name.clone()));
                    }
                }
            });
    } else {
        ui_state.media_ctx_menu.last_submenu_rect = None;
    }

    // Dispatch `Restore LUT` submenu click.
    if let Some(lut_opt) = lut_triggered {
        let now = ui.input(|i| i.time);
        match lut_opt {
            None => {
                for id in &targets {
                    ui_state.media_restore_luts.remove(id);
                }
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.show_toast("Restore LUT cleared", now);
            }
            Some(name) => {
                for id in &targets {
                    ui_state.media_restore_luts.insert(*id, name.clone());
                }
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.show_toast(format!("Restore LUT applied: {name}"), now);
            }
        }
        ui_state.media_ctx_menu.close();
        return;
    }
    if lut_import_clicked {
        let tx = ensure_media_ctx_async_sender(ui_state);
        pick_lut_file_async(targets, tx, ui.ctx().clone());
        ui_state.media_ctx_menu.close();
        return;
    }

    // Dispatch primary context menu action.
    if let Some(action) = triggered_action {
        let now = ui.input(|i| i.time);
        let lead_id = targets[0];
        ui_state.media_ctx_menu.close();
        match action {
            MediaContextMenuItem::OpenFileLocation => {
                if let Some(asset) = state.media_by_id(lead_id) {
                    if !open_file_location_in_os(&asset.path) {
                        ui_state.show_toast("Unable to open file location", now);
                    }
                }
            }
            MediaContextMenuItem::Rename => {
                if let Some(asset) = state.media_by_id(lead_id) {
                    ui_state.media_rename_dialog.open_for_asset(asset);
                }
            }
            MediaContextMenuItem::Delete => {
                let _ = request_delete_media_items(state, ui_state, targets);
            }
            MediaContextMenuItem::CreateMultiCameraClip => {
                let placed = state.create_multicam_on_timeline(
                    &targets,
                    media_import::local_time_hms(),
                );
                if placed >= 2 {
                    ui_state.reset_player_cache();
                    for id in &targets {
                        if let Some(asset) = state.media_by_id(*id) {
                            ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                        }
                    }
                    ui_state.show_toast("Multi-camera clip created", now);
                }
            }
            MediaContextMenuItem::RestoreLut => {}
            MediaContextMenuItem::NewFolderWithSelectedItem => {
                let fid = ui_state.next_media_folder_id.max(1);
                ui_state.next_media_folder_id = fid + 1;
                let fname = format!("Folder {fid}");
                // Remove moved media from any previous folder so each asset lives cleanly in one folder.
                for folder in &mut ui_state.media_folders {
                    folder.media_ids.retain(|id| !targets.contains(id));
                }
                ui_state.media_folders.retain(|f| !f.media_ids.is_empty());
                ui_state.media_folders.push(MediaFolder {
                    id: fid,
                    name: fname.clone(),
                    media_ids: targets.clone(),
                });
                state.auto_saved_time = Some(media_import::local_time_hms());
                ui_state.show_toast(format!("Moved to {fname}"), now);
            }
            MediaContextMenuItem::NewTimelineWithSelectedItem => {
                let trim_ranges: Vec<(u64, f32, f32)> = targets
                    .iter()
                    .filter_map(|id| {
                        ui_state
                            .media_trim_ranges
                            .get(id)
                            .map(|&(a, b)| (*id, a, b))
                    })
                    .collect();
                let added = state.create_new_timeline_with_media(
                    &targets,
                    &trim_ranges,
                    media_import::local_time_hms(),
                );
                if added > 0 {
                    ui_state.timeline_scroll_x = 0.0;
                    ui_state.timeline_scroll_y = 0.0;
                    ui_state.reset_player_cache();
                    for id in &targets {
                        if let Some(asset) = state.media_by_id(*id) {
                            ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                        }
                    }
                    ui_state.show_toast(
                        format!("Created new timeline with {added} item(s)"),
                        now,
                    );
                }
            }
            MediaContextMenuItem::LinkToMedia => {
                let missing_id = targets
                    .iter()
                    .copied()
                    .find(|id| {
                        state
                            .media_by_id(*id)
                            .is_some_and(|a| a.path.is_empty() || !Path::new(&a.path).exists())
                    })
                    .unwrap_or(lead_id);
                let tx = ensure_media_ctx_async_sender(ui_state);
                pick_relink_media_file_async(missing_id, tx, ui.ctx().clone());
            }
            MediaContextMenuItem::SplitScenes => {
                let _ = split_scenes::start_media_asset_split_scenes(
                    state,
                    ui_state,
                    lead_id,
                    ui.ctx().clone(),
                    now,
                );
            }
            MediaContextMenuItem::ExportSelectedClips => {
                if state.timeline_clips.is_empty() {
                    let batch: Vec<(u64, f32, f32)> = targets
                        .iter()
                        .map(|&id| {
                            let (a, b) = ui_state
                                .media_trim_ranges
                                .get(&id)
                                .copied()
                                .unwrap_or((0.0, 1.0));
                            (id, a, b)
                        })
                        .collect();
                    let added = state.add_media_batch_to_timeline(
                        &batch,
                        media_import::local_time_hms(),
                    );
                    if !added.is_empty() {
                        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                        ui_state.timeline_scroll_x = 0.0;
                        ui_state.reset_player_cache();
                    }
                }
                if !state.timeline_clips.is_empty() {
                    ui_state.export_dialog.open_for_project(state);
                    if targets.len() == 1 {
                        if let Some(asset) = state.media_by_id(lead_id) {
                            let (stem, _) = split_media_file_stem_and_ext(&asset.file_name);
                            let clean = sanitize_media_rename_input(stem);
                            if !clean.is_empty() {
                                ui_state.export_dialog.settings.title = clean;
                            }
                        }
                    }
                }
            }
        }
        return;
    }

    // Close menu on left or right click outside both main menu and active submenu (`Popup.CloseOnPressOutside`).
    let (prim_press, sec_press, press_pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.secondary_pressed(),
            i.pointer.interact_pos(),
        )
    });
    if (prim_press || sec_press)
        && press_pos.is_some_and(|p| {
            let in_main = ui_state
                .media_ctx_menu
                .last_menu_rect
                .is_some_and(|r| r.contains(p));
            let in_sub = ui_state
                .media_ctx_menu
                .last_submenu_rect
                .is_some_and(|r| r.contains(p));
            !in_main && !in_sub
        })
    {
        ui_state.media_ctx_menu.close();
    }
}

/// Renders CapCut 10.0's exact `Rename` modal dialog (`NameDialogViewModel` `media_rename_8c1ccc9.qml`,
/// `212×148`, `frame_004.png`..`frame_006.png`).
pub(super) fn show_media_rename_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.media_rename_dialog.open {
        return;
    }
    if state.media_by_id(ui_state.media_rename_dialog.media_id).is_none() {
        ui_state.media_rename_dialog.close();
        return;
    }

    // Transparent modal click-blocker (CapCut `NameDialog` floats without dimming backdrop — `frame_004.png`).
    egui::Area::new(egui::Id::NULL.with("ed_media_rename_blocker"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(parent_rect.size(), Sense::click());
        });

    let modal_pos = Pos2::new(
        (parent_rect.center().x - MEDIA_RENAME_MODAL_W * 0.5).round(),
        (parent_rect.center().y - MEDIA_RENAME_MODAL_H * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x3A, 0x3A, 0x3A);
    let divider_c = Color32::from_rgb(0x31, 0x31, 0x34);
    let input_bg = Color32::from_rgb(0x08, 0x08, 0x0A);
    let hint_c = Color32::from_rgb(0x6E, 0x6E, 0x73);
    let warn_c = Color32::from_rgb(0xF0, 0x58, 0x58);

    let mut do_save = false;
    let mut do_cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_media_rename_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(MEDIA_RENAME_MODAL_W, MEDIA_RENAME_MODAL_H),
                Sense::hover(),
            );
            let shadow = egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 165),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, modal_border),
                StrokeKind::Inside,
            );

            // Titlebar (`34px`, `"Rename"`, bottom divider `LVColor.White0A`).
            const TITLE_H: f32 = 34.0;
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((rect.min.x + 14.0).round(), (rect.min.y + TITLE_H * 0.5).round()),
                "Rename",
                12.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                modal_bg,
            );
            ui.painter().hline(
                (rect.min.x + 1.0)..=(rect.max.x - 1.0),
                rect.min.y + TITLE_H,
                Stroke::new(1.0, divider_c),
            );

            // Single-line dark input field (`180×24`, `r=4`, `#08080A`, `left/right=16px`, `top=50px`).
            let input_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), (rect.min.y + TITLE_H + 16.0).round()),
                Vec2::new(MEDIA_RENAME_MODAL_W - 32.0, 24.0),
            );
            ui.painter()
                .rect_filled(input_rect, CornerRadius::same(4), input_bg);

            let mut child_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(input_rect.shrink2(Vec2::new(8.0, 3.0))),
            );
            child_ui.visuals_mut().selection.bg_fill =
                Color32::from_rgba_unmultiplied(255, 255, 255, 130);
            child_ui.visuals_mut().selection.stroke =
                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN));
            child_ui.visuals_mut().text_cursor.stroke =
                Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN));
            let te_id = egui::Id::NULL.with("ed_media_rename_input");
            let te = egui::TextEdit::singleline(&mut ui_state.media_rename_dialog.draft)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::from_rgb(0xEB, 0xEB, 0xF0));
            let te_resp = child_ui.add_sized(
                Vec2::new(input_rect.width() - 16.0, 18.0),
                te,
            );
            if ui_state.media_rename_dialog.needs_focus {
                te_resp.request_focus();
                // Place caret at end of stem matching `frame_004.png` (`onAfterShow: cursorPosition = text.length`).
                if let Some(mut ts) = egui::TextEdit::load_state(ui.ctx(), te_id) {
                    let end = egui::text::CCursor::new(
                        ui_state.media_rename_dialog.draft.chars().count(),
                    );
                    ts.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                    ts.store(ui.ctx(), te_id);
                }
                ui_state.media_rename_dialog.needs_focus = false;
            }
            // Live forbidden character sanitizer (`media_rename_8c1ccc9.qml:185`).
            let sanitized = sanitize_media_rename_input(&ui_state.media_rename_dialog.draft);
            if sanitized != ui_state.media_rename_dialog.draft {
                ui_state.media_rename_dialog.draft = sanitized;
            }

            let trimmed = ui_state.media_rename_dialog.draft.trim();
            let candidate_full = if !ui_state.media_rename_dialog.original_ext.is_empty()
                && !trimmed.to_ascii_lowercase().ends_with(
                    &ui_state.media_rename_dialog.original_ext.to_ascii_lowercase(),
                ) {
                format!("{trimmed}{}", ui_state.media_rename_dialog.original_ext)
            } else {
                trimmed.to_owned()
            };
            let duplicate = !trimmed.is_empty()
                && state.imported_media.iter().any(|m| {
                    state.is_media_visible_in_bin(m)
                        && m.id != ui_state.media_rename_dialog.media_id
                        && m.file_name.eq_ignore_ascii_case(&candidate_full)
                });
            ui_state.media_rename_dialog.duplicate_warning = duplicate;
            let can_save = !trimmed.is_empty() && !duplicate;

            if te_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_save {
                do_save = true;
            }

            // Hint text (`\ / : * ?  < > | are not allowed.` or `*Name already exists`).
            let (tip_text, tip_color) = if duplicate {
                ("*Name already exists", warn_c)
            } else {
                (MEDIA_RENAME_FORBIDDEN_HINT, hint_c)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(
                    (rect.min.x + 16.0).round(),
                    (input_rect.max.y + 11.0).round(),
                ),
                tip_text,
                10.0,
                CtWeight::Regular,
                tip_color,
                modal_bg,
            );

            // Bottom equal-width buttons (`86×24`, `8px` spacing, `top = rect.min.y + 104.0`).
            let btn_y = (rect.min.y + 104.0).round();
            let btn_gap = 8.0;
            let btn_w = ((MEDIA_RENAME_MODAL_W - 32.0 - btn_gap) * 0.5).floor();
            let save_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let cancel_rect = Rect::from_min_size(
                Pos2::new((save_rect.max.x + btn_gap).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );

            let save_resp = ui.interact(
                save_rect,
                egui::Id::NULL.with("ed_media_rename_save"),
                if can_save { Sense::click() } else { Sense::hover() },
            );
            let (save_bg, save_fg) = if !can_save {
                (Color32::from_rgb(0x1C, 0x52, 0x56), Color32::from_rgb(0x88, 0xA8, 0xAA))
            } else if save_resp.is_pointer_button_down_on() {
                (Color32::from_rgb(0x00, 0x4B, 0x51), Color32::WHITE)
            } else if save_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                (rgb(EditorPalette::BRAND_CYAN_HOVER), Color32::WHITE)
            } else {
                (rgb(EditorPalette::BRAND_CYAN), Color32::WHITE)
            };
            ui.painter().rect_filled(save_rect, CornerRadius::same(4), save_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(save_rect.center().x.round(), (save_rect.center().y - 0.5).round()),
                "Save",
                11.5,
                CtWeight::SemiBold,
                save_fg,
                save_bg,
            );
            if can_save && save_resp.clicked() {
                do_save = true;
            }

            let cancel_resp = ui.interact(
                cancel_rect,
                egui::Id::NULL.with("ed_media_rename_cancel"),
                Sense::click(),
            );
            let cancel_bg = if cancel_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x3D, 0x3D, 0x3D)
            } else if cancel_resp.hovered() {
                // Exact CapCut 10.0 `Cancel` hover fill measured from `frame_006.png`.
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x62, 0x62, 0x62)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            ui.painter()
                .rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(
                    cancel_rect.center().x.round(),
                    (cancel_rect.center().y - 0.5).round(),
                ),
                "Cancel",
                11.5,
                CtWeight::SemiBold,
                Color32::WHITE,
                cancel_bg,
            );
            if cancel_resp.clicked() {
                do_cancel = true;
            }
        });

    if do_save {
        let mid = ui_state.media_rename_dialog.media_id;
        let draft = ui_state.media_rename_dialog.draft.clone();
        let _ = state.rename_imported_media(mid, &draft, media_import::local_time_hms());
        ui_state.media_rename_dialog.close();
    } else if do_cancel {
        ui_state.media_rename_dialog.close();
    }
}

/// Renders CapCut 10.0's `LVModalDialog` confirmation (`pc_delete_the_selected_material`)
/// ONLY when deleting media that is currently placed on the Timeline.
pub(super) fn show_media_delete_confirm_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.media_delete_confirm.open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.media_delete_confirm.open = false;
        ui_state.media_delete_confirm.media_ids.clear();
        return;
    }

    egui::Area::new(egui::Id::NULL.with("ed_media_delete_confirm_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    const MODAL_W: f32 = 280.0;
    const MODAL_H: f32 = 220.0;
    let modal_pos = Pos2::new(
        (parent_rect.center().x - MODAL_W * 0.5).round(),
        (parent_rect.center().y - MODAL_H * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x35, 0x35, 0x35);
    let sub_color = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut confirm = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = false;

    egui::Area::new(egui::Id::NULL.with("ed_media_delete_confirm_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(MODAL_W, MODAL_H), Sense::hover());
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
                Pos2::new(cx, (icon_rect.max.y + 24.0).round()),
                "Delete selected material?",
                15.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 49.0).round()),
                "Clips on the timeline using this material",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(cx, (icon_rect.max.y + 63.0).round()),
                "will also be deleted.",
                11.0,
                CtWeight::Regular,
                sub_color,
                modal_bg,
            );

            let btn_y = (rect.max.y - 16.0 - 24.0).round();
            let btn_w = ((MODAL_W - 32.0 - 8.0) * 0.5).floor();
            let del_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let can_rect = Rect::from_min_size(
                Pos2::new((del_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, 24.0),
            );
            let del_resp = ui.interact(
                del_rect,
                egui::Id::NULL.with("ed_media_del_confirm_ok"),
                Sense::click(),
            );
            let del_bg = if del_resp.is_pointer_button_down_on() {
                Color32::from_rgb(0x00, 0x4B, 0x51)
            } else if del_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(del_rect, CornerRadius::same(4), del_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(del_rect.center().x.round(), (del_rect.center().y - 0.5).round()),
                "Delete",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                del_bg,
            );
            if del_resp.clicked() {
                confirm = true;
            }

            let can_resp = ui.interact(
                can_rect,
                egui::Id::NULL.with("ed_media_del_confirm_cancel"),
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
                "Cancel",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                can_bg,
            );
            if can_resp.clicked() {
                cancel = true;
            }
        });

    if confirm {
        let ids = std::mem::take(&mut ui_state.media_delete_confirm.media_ids);
        ui_state.media_delete_confirm.open = false;
        execute_delete_media_now(state, ui_state, &ids, true);
    } else if cancel {
        ui_state.media_delete_confirm.open = false;
        ui_state.media_delete_confirm.media_ids.clear();
    }
}

pub(super) fn ensure_media_ctx_async_sender(
    ui_state: &mut EditorUiState,
) -> mpsc::Sender<MediaContextAsyncResult> {
    if let Some(ref tx) = ui_state.media_ctx_async_tx {
        return tx.clone();
    }
    let (tx, rx) = mpsc::channel();
    ui_state.media_ctx_async_tx = Some(tx.clone());
    ui_state.media_ctx_async_rx = Some(rx);
    tx
}

/// Normalizes a media path to native Windows backslashes (stripping `\\?\` extended prefixes) and
/// builds CapCut 10.0's exact `VECreator.dll` (`0x1878e687e..0x1878e690d`) `ShellExecuteW`
/// parameter string `/select,"<win_path>"` so filenames with spaces or parentheses (e.g.
/// `1213 (1).mp4`) open directly in Explorer with the file highlighted & selected.
#[must_use]
pub(super) fn format_windows_explorer_select_args(path: &str) -> (String, String) {
    let replaced = path.replace('/', "\\");
    let win_path = if let Some(unc) = replaced.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(stripped) = replaced.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        replaced
    };
    let params = format!("/select,\"{win_path}\"");
    (win_path, params)
}

/// Reveals `path` selected in Windows File Explorer matching CapCut 10.0 `VECreator.dll`
/// (`0x1878e686f..0x1878e6abb`: `%SystemRoot%\explorer.exe` + `ShellExecuteW(..., L"open", ...,
/// L"/select,\"<win_path>\"", NULL, SW_SHOWDEFAULT)` with `SHOpenFolderAndSelectItems` for
/// comma-containing paths or fallback).
pub(super) fn open_file_location_in_os(path: &str) -> bool {
    let p = Path::new(path);
    if !p.exists() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let canonical = std::fs::canonicalize(p)
            .ok()
            .and_then(|cp| cp.to_str().map(str::to_owned))
            .unwrap_or_else(|| path.to_owned());
        let (win_path, select_params) = format_windows_explorer_select_args(&canonical);
        if win_path.contains(',') {
            if open_via_sh_open_folder_and_select_items(&win_path) {
                return true;
            }
        }
        if open_via_shellexecute_explorer(&select_params) {
            return true;
        }
        open_via_sh_open_folder_and_select_items(&win_path)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = p;
        false
    }
}

#[cfg(target_os = "windows")]
fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn open_via_shellexecute_explorer(select_params: &str) -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    const SW_SHOWDEFAULT: i32 = 10; // Exact `0x0a` constant at `VECreator.dll` `0x1878e6a9f`.
    let explorer_exe = std::env::var("SystemRoot")
        .ok()
        .map(|root| {
            let trimmed = root.trim_end_matches(['\\', '/']);
            format!(r"{trimmed}\explorer.exe")
        })
        .filter(|p| Path::new(p).exists())
        .unwrap_or_else(|| "explorer.exe".to_owned());

    let op_w = to_wide_nul("open");
    let file_w = to_wide_nul(&explorer_exe);
    let params_w = to_wide_nul(select_params);
    // SAFETY: All UTF-16 buffers are NUL-terminated and live across the synchronous `ShellExecuteW` call.
    let rc = unsafe {
        ShellExecuteW(
            0,
            op_w.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ptr(),
            std::ptr::null(),
            SW_SHOWDEFAULT,
        )
    };
    rc > 32
}

#[cfg(target_os = "windows")]
fn open_via_sh_open_folder_and_select_items(win_path: &str) -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut core::ffi::c_void;
        fn SHOpenFolderAndSelectItems(
            pidl_folder: *const core::ffi::c_void,
            cidl: u32,
            apidl: *const *const core::ffi::c_void,
            dw_flags: u32,
        ) -> i32;
        fn ILFree(pidl: *mut core::ffi::c_void);
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut core::ffi::c_void, dw_coinit: u32) -> i32;
        fn CoUninitialize();
    }

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    let wide_path = to_wide_nul(win_path);
    // Run on a dedicated STA thread so COM apartment mode never conflicts with the winit UI thread.
    std::thread::spawn(move || {
        // SAFETY: Standard Win32 Shell PIDL reveal sequence; `pidl` is freed with `ILFree`.
        unsafe {
            let hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
            let pidl = ILCreateFromPathW(wide_path.as_ptr());
            let ok = if !pidl.is_null() {
                let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
                ILFree(pidl);
                hr >= 0
            } else {
                false
            };
            if hr_init >= 0 {
                CoUninitialize();
            }
            ok
        }
    })
    .join()
    .unwrap_or(false)
}

/// Opens a native Windows file picker for `.cube`/`.3dl` LUT files on a background thread.
pub(super) fn pick_lut_file_async(
    media_ids: Vec<u64>,
    tx: mpsc::Sender<MediaContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let picked = pick_single_file_win32(
            "Select LUT file",
            "LUT files (*.cube;*.3dl)\0*.cube;*.3dl\0All files (*.*)\0*.*\0\0",
        );
        if let Some(path) = picked {
            let _ = tx.send(MediaContextAsyncResult::LutPicked { media_ids, path });
            ctx.request_repaint();
        }
    });
}

/// Opens a native Windows file picker for relinking an offline/missing media file.
pub(super) fn pick_relink_media_file_async(
    media_id: u64,
    tx: mpsc::Sender<MediaContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let picked = pick_single_file_win32(
            "Link to media",
            "Media files (*.mpg;*.f4v;*.mov;*.mp4;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a)\0*.mpg;*.f4v;*.mov;*.mp4;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a\0All files (*.*)\0*.*\0\0",
        );
        if let Some(path) = picked {
            let _ = tx.send(MediaContextAsyncResult::RelinkPicked { media_id, path });
            ctx.request_repaint();
        }
    });
}

#[cfg(target_os = "windows")]
pub(super) fn pick_single_file_win32(title_str: &str, filter_str: &str) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct OpenFileNameW {
        struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut core::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let filter: Vec<u16> = filter_str.encode_utf16().collect();
    let title: Vec<u16> = format!("{title_str}\0").encode_utf16().collect();
    let mut file_buf = vec![0u16; 4096];

    let mut ofn = OpenFileNameW {
        struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: 0,
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    // SAFETY: All pointers reference live NUL-terminated UTF-16 buffers for the duration of the call.
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None;
    }
    let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if end == 0 {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(&file_buf[..end])))
}

#[cfg(not(target_os = "windows"))]
pub(super) fn pick_single_file_win32(_title_str: &str, _filter_str: &str) -> Option<PathBuf> {
    None
}
