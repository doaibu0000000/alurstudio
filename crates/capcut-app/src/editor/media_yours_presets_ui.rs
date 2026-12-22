//! CapCut Desktop 10.0 `Media > Yours > My presets` (`MediaPresetView.qml`,
//! `MediaPresetItemView.qml`, `MediaPresetMenuView.qml`, `CombinationPresetGuideDialog.qml`,
//! and `GuideDialog.qml`).
//!
//! Syncs live with `ui_state.saved_clip_presets` (`clip_presets.json` created via Timeline clip
//! right-click -> `"Save preset"`), providing:
//! - Empty state matching `NewLoadTipPanel.qml` (`presets_empty_icon` + `"Save your frequently
//!   used clips as presets for quick use."` + clickable cyan `"Learn how"`)
//! - Exact CapCut `"How to use presets?"` modal dialog (`CombinationPresetGuideDialog.qml` /
//!   `GuideDialog.qml`: `737×486` dark rounded modal, all 5 `en.po` bullet points, workflow preview,
//!   and cyan `72×24` `"OK"` button)
//! - Populated workspace with live search bar, Sort dropdown (`Time created` / `Name` + direction),
//!   `All` / folder Breadcrumb + `?` help trigger, `120×83` rounded cards with hover cyan `[+]`,
//!   right-click context menus (`Apply to selected clip`, `Rename`, `Delete`, `New folder`,
//!   `New folder with selected item`), and rename modal.

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use ::timeline::{EditorWorkspaceState, SavedClipPreset};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

use super::media_panel::MEDIA_POPUP_HOVER_BG;
use super::text_yours_ui::{fit_label_ellipsis, fit_label_middle_ellipsis};
use super::timeline_context_workers::{ensure_clip_presets_loaded, persist_clip_presets};
use super::{paint_lv_menu_surface, EditorUiState};

/// Logical folder grouping clip presets inside `Media > Yours > My presets`.
#[derive(Clone, Debug)]
pub(super) struct MediaPresetFolder {
    pub id: u64,
    pub name: String,
    pub preset_names: Vec<String>,
}

/// Active right-click context menu inside `Media > Yours > My presets`.
#[derive(Clone, Debug)]
pub(super) enum MediaPresetContextMenu {
    PresetCard { preset_name: String, pos: Pos2 },
    FolderCard { folder_id: u64, pos: Pos2 },
    BlankArea { pos: Pos2 },
}

/// Persistent ephemeral UI state for `Media > Yours > My presets`.
#[derive(Clone, Default)]
pub(super) struct MediaPresetsUiState {
    pub query: String,
    /// `0 = Time created`, `1 = Name`.
    pub sort_field: usize,
    /// `true = Latest to earliest / A-Z`, `false = Earliest to latest / Z-A`.
    pub sort_top_order: bool,
    pub sort_menu_open: bool,
    pub scroll_y: f32,
    pub selected_preset_name: Option<String>,
    pub folders: Vec<MediaPresetFolder>,
    pub next_folder_id: u64,
    pub active_folder_id: Option<u64>,
    pub guide_dialog_open: bool,
    pub ctx_menu: Option<MediaPresetContextMenu>,
    pub rename_target: Option<RenamePresetTarget>,
    pub rename_draft: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RenamePresetTarget {
    Preset(String),
    Folder(u64),
}

impl MediaPresetsUiState {
    fn initialized() -> Self {
        Self {
            sort_top_order: true,
            next_folder_id: 1,
            ..Self::default()
        }
    }
}

/// Temp egui storage ID for `MediaPresetsUiState` (also usable by deterministic UI tests).
pub(super) fn media_presets_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_media_yours_presets_ui_state")
}

/// Exact CapCut 10.0 `CombinationPresetGuideDialog.qml` + `en.po` (`pc_preset_learning_*`) bullets.
pub(super) const PRESET_GUIDE_TITLE: &str = "How to use presets?";
pub(super) const PRESET_GUIDE_BULLETS: [&str; 5] = [
    "• Save preset: Select one or more of your frequently used clips, right-click, and select “Save preset” to save it for quick use.",
    "• Add preset: Go to \"My presets\", then drag it to the timeline.",
    "• Edit preset: Double-click the preset on the timeline to edit, or right-click and select “Undo compound clip” to break it into individual clips.",
    "• Edits to presets on the timeline won’t affect the original in “My presets”.",
    "• Deleting a preset from “My presets” removes it from all projects.",
];

/// Renders CapCut 10.0 `Media > Yours > My presets` (`MediaPresetView.qml`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_media_yours_presets_panel(
    ui: &mut egui::Ui,
    inner: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    ensure_clip_presets_loaded(ui_state);

    let st_id = media_presets_ui_state_id();
    let mut pst = ui
        .ctx()
        .data(|d| d.get_temp::<MediaPresetsUiState>(st_id))
        .unwrap_or_else(MediaPresetsUiState::initialized);

    // Prune stale folder memberships if a preset was deleted from SavePresetModal.
    for folder in &mut pst.folders {
        folder
            .preset_names
            .retain(|n| ui_state.saved_clip_presets.iter().any(|p| &p.name == n));
    }
    if let Some(fid) = pst.active_folder_id
        && !pst.folders.iter().any(|f| f.id == fid)
    {
        pst.active_folder_id = None;
    }

    let has_resources = !ui_state.saved_clip_presets.is_empty() || !pst.folders.is_empty();

    if !has_resources {
        show_empty_presets_view(
            ui,
            inner,
            &mut pst,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
        );
    } else {
        show_populated_presets_view(
            ui,
            inner,
            &mut pst,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    }

    // Floating right-click context menus (`MediaPresetMenuView.qml` + `myPresetRightButtonMenu`).
    if let Some(menu) = pst.ctx_menu.clone() {
        show_preset_context_menu(
            ui,
            menu,
            &mut pst,
            state,
            ui_state,
            cleartype_text,
            now,
        );
    }

    // Rename dialog modal (`NameDialogViewModel`).
    if pst.rename_target.is_some() {
        show_preset_rename_modal(ui, &mut pst, ui_state, cleartype_text, now);
    }

    // `"How to use presets?"` modal dialog (`CombinationPresetGuideDialog.qml` + `GuideDialog.qml`).
    if pst.guide_dialog_open {
        show_preset_guide_dialog(ui, &mut pst, ui_state, cleartype_text);
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, pst));
}

#[allow(clippy::too_many_arguments)]
fn show_empty_presets_view(
    ui: &mut egui::Ui,
    inner: Rect,
    pst: &mut MediaPresetsUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
) {
    // Exact CapCut 10.0 `MediaPresetView.qml:511-516` + `NewLoadTipPanel.qml:258-349`:
    // centered `presets_empty_icon`, `"Save your frequently used clips as presets for quick use."`,
    // and cyan `"Learn how"` link opening `CombinationPresetGuideDialog.qml`.
    let icon_top = (inner.min.y + 80.0)
        .min((inner.center().y - 38.0).max(inner.min.y + 18.0))
        .round();
    ui.painter().image(
        editor_icons.presets_empty_icon.id(),
        Rect::from_min_size(
            Pos2::new((inner.center().x - 18.0).round(), icon_top),
            Vec2::splat(36.0),
        ),
        uv,
        Color32::WHITE,
    );

    let line1 = "Save your frequently used clips as presets for";
    let line2 = "quick use. ";
    let link = "Learn how";
    let muted_fg = Color32::from_rgb(0x8E, 0x8E, 0x94);
    let cyan_fg = rgb(EditorPalette::BRAND_CYAN);

    let l1_w = cleartype_text.measure_width(ui, line1, 11.0, CtWeight::Regular, muted_fg, panel_bg);
    let l2_w = cleartype_text.measure_width(ui, line2, 11.0, CtWeight::Regular, muted_fg, panel_bg);
    let link_w = cleartype_text.measure_width(ui, link, 11.0, CtWeight::Regular, cyan_fg, panel_bg);

    let y1 = (icon_top + 36.0 + 14.0).round();
    let y2 = (y1 + 16.0).round();

    let single_line = format!("{line1} {line2}");
    let single_w = cleartype_text.measure_width(ui, &single_line, 11.0, CtWeight::Regular, muted_fg, panel_bg);
    if single_w + link_w <= inner.width() - 16.0 {
        let sx = (inner.center().x - (single_w + link_w) * 0.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sx, y1),
            &single_line,
            11.0,
            CtWeight::Regular,
            muted_fg,
            panel_bg,
        );
        let link_x = (sx + single_w).round();
        let link_rect = Rect::from_min_size(Pos2::new(link_x, (y1 - 8.0).round()), Vec2::new(link_w, 16.0));
        let link_resp = ui.interact(link_rect, egui::Id::NULL.with("ed_presets_learn"), Sense::click());
        if link_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(link_x, y1),
            link,
            11.0,
            CtWeight::Regular,
            cyan_fg,
            panel_bg,
        );
        if link_resp.clicked() {
            pst.guide_dialog_open = true;
        }
    } else {
        let sx1 = (inner.center().x - l1_w * 0.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sx1, y1),
            line1,
            11.0,
            CtWeight::Regular,
            muted_fg,
            panel_bg,
        );
        let sx2 = (inner.center().x - (l2_w + link_w) * 0.5).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(sx2, y2),
            line2,
            11.0,
            CtWeight::Regular,
            muted_fg,
            panel_bg,
        );
        let link_x = (sx2 + l2_w).round();
        let link_rect = Rect::from_min_size(Pos2::new(link_x, (y2 - 8.0).round()), Vec2::new(link_w, 16.0));
        let link_resp = ui.interact(link_rect, egui::Id::NULL.with("ed_presets_learn"), Sense::click());
        if link_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(link_x, y2),
            link,
            11.0,
            CtWeight::Regular,
            cyan_fg,
            panel_bg,
        );
        if link_resp.clicked() {
            pst.guide_dialog_open = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_populated_presets_view(
    ui: &mut egui::Ui,
    inner: Rect,
    pst: &mut MediaPresetsUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let top_y = inner.min.y.round();
    let bar_h = 26.0_f32;

    // 1. Top Bar (`MediaPresetView.qml:30-46, 378-400`): Search box + right Sort button (`32×26`).
    let sort_rect = Rect::from_min_size(
        Pos2::new((inner.max.x - 32.0).round(), top_y),
        Vec2::new(32.0, bar_h),
    );
    let search_w = (sort_rect.min.x - 8.0 - inner.min.x).max(80.0).round();
    let search_rect = Rect::from_min_size(Pos2::new(inner.min.x.round(), top_y), Vec2::new(search_w, bar_h));
    paint_preset_search_box(
        ui,
        search_rect,
        &mut pst.query,
        "Search for file names, scenes, or dialogs",
        editor_icons,
        cleartype_text,
        uv,
    );

    // 2. Breadcrumb + `?` help button (`MediaPresetView.qml:432-489`).
    let bc_y = (search_rect.max.y + 16.0).round();
    let mut cur_x = inner.min.x.round();
    let all_fg = if pst.active_folder_id.is_none() {
        rgb(EditorPalette::TEXT_PRIMARY)
    } else {
        Color32::from_rgb(0x98, 0x98, 0xA0)
    };
    let all_w = cleartype_text.measure_width(ui, "All", 11.0, CtWeight::Regular, all_fg, panel_bg);
    let all_r = Rect::from_min_size(Pos2::new(cur_x, (bc_y - 8.0).round()), Vec2::new(all_w + 4.0, 16.0));
    let all_resp = ui.interact(all_r, egui::Id::NULL.with("ed_presets_bc_all"), Sense::click());
    if all_resp.hovered() && pst.active_folder_id.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(cur_x, bc_y),
        "All",
        11.0,
        CtWeight::Regular,
        all_fg,
        panel_bg,
    );
    if all_resp.clicked() {
        pst.active_folder_id = None;
        pst.scroll_y = 0.0;
    }
    cur_x += all_w + 6.0;

    if let Some(fid) = pst.active_folder_id
        && let Some(folder) = pst.folders.iter().find(|f| f.id == fid)
    {
        let sep = ">";
        let sw = cleartype_text.measure_width(ui, sep, 10.5, CtWeight::Regular, Color32::from_rgb(0x78, 0x78, 0x80), panel_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(cur_x, bc_y),
            sep,
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0x78, 0x78, 0x80),
            panel_bg,
        );
        cur_x += sw + 6.0;
        let fname = fit_label_ellipsis(
            ui,
            cleartype_text,
            &folder.name,
            11.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
            (inner.max.x - cur_x - 24.0).max(40.0),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(cur_x, bc_y),
            &fname,
            11.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
    } else {
        // Inline `?` help icon (`VEHelpButton` at `MediaPresetView.qml:470-489`).
        let help_r = Rect::from_center_size(Pos2::new((cur_x + 6.0).round(), bc_y), Vec2::splat(14.0));
        let help_resp = ui.interact(help_r, egui::Id::NULL.with("ed_presets_help_btn"), Sense::click());
        if help_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().image(
            editor_icons.help_tip.id(),
            Rect::from_center_size(help_r.center(), Vec2::splat(11.0)),
            uv,
            Color32::WHITE,
        );
        if help_resp.clicked() {
            pst.guide_dialog_open = true;
        }
    }

    // 3. Collect visible folders (top-level only) + presets for current breadcrumb / search query.
    let q_lower = pst.query.trim().to_ascii_lowercase();
    let in_folder_names: std::collections::HashSet<&str> = pst
        .folders
        .iter()
        .flat_map(|f| f.preset_names.iter().map(String::as_str))
        .collect();

    let visible_folders: Vec<(u64, String, usize)> = if pst.active_folder_id.is_none() && q_lower.is_empty() {
        pst.folders
            .iter()
            .map(|f| (f.id, f.name.clone(), f.preset_names.len()))
            .collect()
    } else {
        Vec::new()
    };

    let mut visible_presets: Vec<(usize, SavedClipPreset)> = ui_state
        .saved_clip_presets
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if !q_lower.is_empty() {
                return p.name.to_ascii_lowercase().contains(&q_lower);
            }
            if let Some(fid) = pst.active_folder_id {
                pst.folders
                    .iter()
                    .find(|f| f.id == fid)
                    .is_some_and(|f| f.preset_names.iter().any(|n| n == &p.name))
            } else {
                !in_folder_names.contains(p.name.as_str())
            }
        })
        .map(|(i, p)| (i, p.clone()))
        .collect();

    // Sort matching CapCut `SortMenu`.
    if pst.sort_field == 1 {
        visible_presets.sort_by(|a, b| {
            let ord = a.1.name.to_ascii_lowercase().cmp(&b.1.name.to_ascii_lowercase());
            if pst.sort_top_order { ord } else { ord.reverse() }
        });
    } else if pst.sort_top_order {
        visible_presets.reverse();
    }

    let grid_rect = Rect::from_min_max(
        Pos2::new(inner.min.x, (bc_y + 14.0).round()),
        inner.max,
    );

    let total_cards = visible_folders.len() + visible_presets.len();
    let mut pending_apply: Option<SavedClipPreset> = None;
    let mut pending_open_folder: Option<u64> = None;
    let mut pending_ctx: Option<MediaPresetContextMenu> = None;

    if total_cards == 0 {
        let msg = if !q_lower.is_empty() {
            "No matching presets"
        } else {
            "This folder is empty"
        };
        cleartype_text.paint_center_w(
            ui,
            grid_rect.center().round(),
            msg,
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x8E, 0x8E, 0x94),
            panel_bg,
        );
    } else {
        let col_gap = 10.0_f32;
        let row_gap = 12.0_f32;
        let caption_h = 18.0_f32;
        let usable_w = (grid_rect.width() - 6.0).max(110.0);
        let cols = if usable_w < 210.0 {
            1
        } else {
            (((usable_w + col_gap) / (120.0 + col_gap)).floor() as usize).clamp(2, 6)
        };
        let card_w = ((usable_w - col_gap * ((cols - 1) as f32)) / (cols as f32))
            .floor()
            .max(92.0);
        let thumb_h = (card_w * (83.0 / 120.0)).round().clamp(68.0, 96.0);
        let cell_h = thumb_h + caption_h;
        let rows = total_cards.div_ceil(cols);
        let content_h = (rows as f32) * cell_h + ((rows.saturating_sub(1)) as f32) * row_gap + 12.0;
        let max_scroll = (content_h - grid_rect.height()).max(0.0);

        if !pst.sort_menu_open
            && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grid_rect.contains(p)))
        {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                pst.scroll_y = (pst.scroll_y - dy).clamp(0.0, max_scroll);
            }
        } else {
            pst.scroll_y = pst.scroll_y.clamp(0.0, max_scroll);
        }

        let mut hit_any_card = false;
        let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));

        ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
            ui.set_clip_rect(grid_rect);

            // Render Folder cards first (`MediaPresetItemView.qml:281-300`).
            for (slot, (fid, fname, count)) in visible_folders.iter().enumerate() {
                let r = slot / cols;
                let c = slot % cols;
                let x = (grid_rect.min.x + (c as f32) * (card_w + col_gap)).round();
                let y = (grid_rect.min.y + (r as f32) * (cell_h + row_gap) - pst.scroll_y).round();
                let thumb_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, thumb_h));
                if thumb_r.max.y + caption_h < grid_rect.min.y || thumb_r.min.y > grid_rect.max.y {
                    continue;
                }
                let vis = thumb_r.intersect(grid_rect);
                let resp = ui.interact(
                    if vis.is_positive() { vis } else { Rect::NOTHING },
                    egui::Id::NULL.with(("ed_preset_folder", *fid)),
                    Sense::click(),
                );
                if resp.hovered() {
                    hit_any_card = true;
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let bg = if resp.hovered() {
                    Color32::from_rgb(0x28, 0x28, 0x2D)
                } else {
                    Color32::from_rgb(0x1E, 0x1E, 0x22)
                };
                ui.painter().rect(
                    thumb_r,
                    CornerRadius::same(8),
                    bg,
                    Stroke::new(0.75, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                    StrokeKind::Inside,
                );
                // Folder glyph (`MediaPresetItemView.qml:294`).
                let fc = thumb_r.center();
                let folder_body = Rect::from_center_size(Pos2::new(fc.x, fc.y + 2.0), Vec2::new(40.0, 28.0));
                let folder_tab = Rect::from_min_size(
                    Pos2::new(folder_body.min.x, folder_body.min.y - 5.0),
                    Vec2::new(16.0, 7.0),
                );
                ui.painter().rect_filled(folder_tab, CornerRadius::same(2), Color32::from_rgb(0x4E, 0x9C, 0xD8));
                ui.painter().rect_filled(folder_body, CornerRadius::same(4), Color32::from_rgb(0x3A, 0x86, 0xC4));
                cleartype_text.paint_center_w(
                    ui,
                    folder_body.center().round(),
                    &count.to_string(),
                    10.5,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    Color32::from_rgb(0x3A, 0x86, 0xC4),
                );

                let disp_name = fit_label_middle_ellipsis(
                    ui,
                    cleartype_text,
                    fname,
                    10.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    panel_bg,
                    card_w - 4.0,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(thumb_r.min.x + 2.0, (thumb_r.max.y + 10.0).round()),
                    &disp_name,
                    10.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    panel_bg,
                );

                if resp.double_clicked() || resp.clicked() {
                    pending_open_folder = Some(*fid);
                } else if resp.secondary_clicked() {
                    let pos = pointer_pos.unwrap_or(thumb_r.center());
                    pending_ctx = Some(MediaPresetContextMenu::FolderCard {
                        folder_id: *fid,
                        pos,
                    });
                }
            }

            // Render Saved Preset cards (`MediaPresetItemView.qml`).
            for (idx, (_, preset)) in visible_presets.iter().enumerate() {
                let slot = visible_folders.len() + idx;
                let r = slot / cols;
                let c = slot % cols;
                let x = (grid_rect.min.x + (c as f32) * (card_w + col_gap)).round();
                let y = (grid_rect.min.y + (r as f32) * (cell_h + row_gap) - pst.scroll_y).round();
                let thumb_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, thumb_h));
                if thumb_r.max.y + caption_h < grid_rect.min.y || thumb_r.min.y > grid_rect.max.y {
                    continue;
                }

                let add_r = Rect::from_min_size(
                    Pos2::new((thumb_r.max.x - 5.0 - 20.0).round(), (thumb_r.max.y - 5.0 - 20.0).round()),
                    Vec2::splat(20.0),
                );
                let vis = thumb_r.intersect(grid_rect);
                let add_vis = add_r.intersect(grid_rect);
                let over_add = pointer_pos.is_some_and(|p| add_vis.is_positive() && add_vis.contains(p));

                let card_resp = ui.interact(
                    if vis.is_positive() { vis } else { Rect::NOTHING },
                    egui::Id::NULL.with(("ed_preset_card", preset.name.as_str(), idx)),
                    if vis.is_positive() && !over_add && !pst.sort_menu_open {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let add_resp = ui.interact(
                    if add_vis.is_positive() && !pst.sort_menu_open { add_vis } else { Rect::NOTHING },
                    egui::Id::NULL.with(("ed_preset_add", preset.name.as_str(), idx)),
                    if add_vis.is_positive() && !pst.sort_menu_open { Sense::click() } else { Sense::hover() },
                );

                let hovered = !pst.sort_menu_open && (card_resp.hovered() || add_resp.hovered());
                if hovered {
                    hit_any_card = true;
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let selected = pst.selected_preset_name.as_deref() == Some(preset.name.as_str());

                // Card surface (`MediaPresetItemView.qml:195-215`: dark cover + subtle 0.5px border, cyan when selected).
                let card_bg = Color32::from_rgb(0x16, 0x16, 0x19);
                ui.painter().rect_filled(thumb_r, CornerRadius::same(8), card_bg);

                // Subtle top-to-bottom teal/slate accent tint + attribute badges inside card.
                let inner_r = thumb_r.shrink(1.0);
                let mut mesh = egui::Mesh::default();
                let top_c = Color32::from_rgb(0x1D, 0x29, 0x2E);
                let bot_c = Color32::from_rgb(0x12, 0x14, 0x18);
                mesh.colored_vertex(inner_r.left_top(), top_c);
                mesh.colored_vertex(inner_r.right_top(), top_c);
                mesh.colored_vertex(inner_r.right_bottom(), bot_c);
                mesh.colored_vertex(inner_r.left_bottom(), bot_c);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(mesh));
                super::media_panel::paint_rounded_corner_spandrel_mask(ui.painter(), thumb_r, 8.0, panel_bg);

                // Preset attribute summary pills inside card (`Transform`, `Blend`, `FX`, `Audio`).
                let mut tags: Vec<&'static str> = Vec::new();
                if preset.include_transform {
                    tags.push("Transform");
                }
                if preset.include_blend {
                    tags.push("Blend");
                }
                if preset.include_effects {
                    tags.push("FX");
                }
                if preset.include_audio {
                    tags.push("Audio");
                }
                let summary_str = if tags.is_empty() {
                    "Clip preset".to_owned()
                } else {
                    tags.join(" · ")
                };
                let summary_disp = fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    &summary_str,
                    9.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xB8, 0xD8, 0xDC),
                    top_c,
                    (thumb_r.width() - 16.0).max(40.0),
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(thumb_r.center().x.round(), (thumb_r.center().y - 6.0).round()),
                    &summary_disp,
                    9.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xB8, 0xD8, 0xDC),
                    top_c,
                );
                let scale_str = format!(
                    "{:.0}% · {:.0}dB",
                    preset.scale_x * 100.0,
                    preset.volume_db
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(thumb_r.center().x.round(), (thumb_r.center().y + 10.0).round()),
                    &scale_str,
                    9.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0x88, 0x92, 0x98),
                    bot_c,
                );

                // Card border: cyan when selected, subtle white-8% otherwise.
                let border_stroke = if selected {
                    Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN))
                } else {
                    Stroke::new(0.75, Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                };
                ui.painter()
                    .rect_stroke(thumb_r, CornerRadius::same(8), border_stroke, StrokeKind::Inside);

                // Hover cyan `[+]` button (`MediaPresetItemView.qml`).
                if hovered {
                    let add_bg = if add_resp.hovered() {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_r.center(), 10.0, add_bg);
                    ui.painter().image(
                        editor_icons.media_card_add.id(),
                        Rect::from_center_size(add_r.center(), Vec2::splat(16.0)),
                        uv,
                        Color32::WHITE,
                    );
                }

                // Caption below card (`elide middle`).
                let disp_name = fit_label_middle_ellipsis(
                    ui,
                    cleartype_text,
                    &preset.name,
                    10.5,
                    CtWeight::Regular,
                    if selected {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        rgb(EditorPalette::TEXT_SECONDARY)
                    },
                    panel_bg,
                    card_w - 4.0,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(thumb_r.min.x + 2.0, (thumb_r.max.y + 10.0).round()),
                    &disp_name,
                    10.5,
                    CtWeight::Regular,
                    if selected {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        rgb(EditorPalette::TEXT_SECONDARY)
                    },
                    panel_bg,
                );

                if add_resp.clicked() || card_resp.double_clicked() {
                    pst.selected_preset_name = Some(preset.name.clone());
                    pending_apply = Some(preset.clone());
                } else if card_resp.clicked() {
                    pst.selected_preset_name = Some(preset.name.clone());
                    pst.ctx_menu = None;
                } else if card_resp.secondary_clicked() {
                    pst.selected_preset_name = Some(preset.name.clone());
                    let pos = pointer_pos.unwrap_or(thumb_r.center());
                    pending_ctx = Some(MediaPresetContextMenu::PresetCard {
                        preset_name: preset.name.clone(),
                        pos,
                    });
                }
            }
        });

        // Right-click on blank preset grid opens `myPresetRightButtonMenu` (`New folder`, `Sort`).
        if !hit_any_card
            && !pst.sort_menu_open
            && ui.input(|i| i.pointer.secondary_clicked())
            && let Some(p) = pointer_pos
            && grid_rect.contains(p)
        {
            pending_ctx = Some(MediaPresetContextMenu::BlankArea { pos: p });
        }
    }

    if let Some(fid) = pending_open_folder {
        pst.active_folder_id = Some(fid);
        pst.scroll_y = 0.0;
    }
    if let Some(preset) = pending_apply {
        let applied = state.apply_saved_preset_to_selected_clips(&preset);
        if applied > 0 {
            ui_state.reset_player_cache();
            ui_state.show_toast(format!("Applied preset: {}", preset.name), now);
        } else {
            ui_state.show_toast("Select a timeline clip to apply preset", now);
        }
    }
    if let Some(menu) = pending_ctx {
        pst.ctx_menu = Some(menu);
    }

    // 4. Sort button + popup painted last so it floats cleanly above cards (`MediaPresetView.qml:378-429`).
    paint_preset_sort_button_and_popup(
        ui,
        sort_rect,
        pst,
        &mut ui_state.media_click_over_popup,
        editor_icons,
        cleartype_text,
        uv,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_preset_search_box(
    ui: &mut egui::Ui,
    search_rect: Rect,
    query: &mut String,
    placeholder: &str,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let bg = Color32::from_rgb(0x1D, 0x1D, 0x1F);
    let border = Color32::from_rgb(0x36, 0x36, 0x3A);
    ui.painter().rect(
        search_rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new((search_rect.min.x + 13.0).round(), search_rect.center().y.round()),
        Vec2::splat(13.0),
    );
    ui.painter().image(
        editor_icons.media_bar_search.id(),
        icon_rect,
        uv,
        Color32::from_rgb(0x78, 0x78, 0x80),
    );
    let is_empty = query.is_empty();
    let clear_r = Rect::from_center_size(
        Pos2::new((search_rect.max.x - 12.0).round(), search_rect.center().y.round()),
        Vec2::splat(16.0),
    );
    let edit_max_x = if is_empty {
        search_rect.max.x - 8.0
    } else {
        clear_r.min.x - 4.0
    };
    if is_empty {
        let hint_col = Color32::from_rgb(0x74, 0x74, 0x7C);
        let disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            placeholder,
            10.5,
            CtWeight::Regular,
            hint_col,
            bg,
            (edit_max_x - (search_rect.min.x + 25.0)).max(24.0),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((search_rect.min.x + 25.0).round(), search_rect.center().y.round()),
            &disp,
            10.5,
            CtWeight::Regular,
            hint_col,
            bg,
        );
    }
    let edit_r = Rect::from_min_max(
        Pos2::new((search_rect.min.x + 22.0).round(), (search_rect.min.y + 4.0).round()),
        Pos2::new(edit_max_x.max(search_rect.min.x + 30.0), (search_rect.max.y - 3.0).round()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
        let mut visuals = ui.style().visuals.clone();
        visuals.extreme_bg_color = Color32::TRANSPARENT;
        visuals.selection.stroke = Stroke::NONE;
        if is_empty {
            visuals.text_cursor.stroke = Stroke::NONE;
        }
        *ui.visuals_mut() = visuals;
        ui.add_sized(
            edit_r.size(),
            egui::TextEdit::singleline(query)
                .id_salt("ed_media_presets_search_input")
                .font(FontId::new(11.0, FontFamily::Proportional))
                .text_color(Color32::WHITE)
                .frame(egui::Frame::NONE),
        );
    });
    if !is_empty {
        let clr_resp = ui.interact(clear_r, egui::Id::NULL.with("ed_media_presets_search_clr"), Sense::click());
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cc = clear_r.center();
        let cst = Stroke::new(1.3, if clr_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0x88, 0x88, 0x92) });
        ui.painter().line_segment([Pos2::new(cc.x - 3.5, cc.y - 3.5), Pos2::new(cc.x + 3.5, cc.y + 3.5)], cst);
        ui.painter().line_segment([Pos2::new(cc.x + 3.5, cc.y - 3.5), Pos2::new(cc.x - 3.5, cc.y + 3.5)], cst);
        if clr_resp.clicked() {
            query.clear();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_preset_sort_button_and_popup(
    ui: &mut egui::Ui,
    sort_rect: Rect,
    pst: &mut MediaPresetsUiState,
    click_over_popup: &mut bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let resp = ui.interact(sort_rect, egui::Id::NULL.with("ed_presets_sort_btn"), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.hovered() || pst.sort_menu_open {
        ui.painter().rect_filled(sort_rect, CornerRadius::same(4), Color32::from_rgb(0x3B, 0x3B, 0x3F));
    }
    ui.painter().image(
        editor_icons.media_bar_sort.id(),
        Rect::from_min_size(
            Pos2::new((sort_rect.min.x + 4.0).round(), (sort_rect.center().y - 8.0).round()),
            Vec2::splat(16.0),
        ),
        uv,
        Color32::WHITE,
    );
    let arrow_tex = if pst.sort_menu_open {
        editor_icons.menu_arrow_up.id()
    } else {
        editor_icons.menu_arrow_down.id()
    };
    ui.painter().image(
        arrow_tex,
        Rect::from_min_size(
            Pos2::new((sort_rect.max.x - 10.0).round(), (sort_rect.center().y - 2.5).round()),
            Vec2::new(7.0, 5.0),
        ),
        uv,
        Color32::from_rgb(0xB8, 0xB8, 0xC0),
    );
    if resp.clicked() {
        pst.sort_menu_open = !pst.sort_menu_open;
    }

    if pst.sort_menu_open {
        let pop_w = 172.0_f32;
        let pop_h = 148.0_f32;
        let pop_pos = Pos2::new((sort_rect.max.x - pop_w).round(), (sort_rect.max.y + 6.0).round());
        let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
        if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
            *click_over_popup = true;
        }
        let mut close_pop = ui.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Area::new(egui::Id::NULL.with("ed_presets_sort_popup"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pop_pos)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
                let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                paint_lv_menu_surface(ui.painter(), rect, 8);

                for (idx, label) in ["Time created", "Name"].into_iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(rect.min.x + 6.0, rect.min.y + 8.0 + (idx as f32) * 30.0),
                        Vec2::new(rect.width() - 12.0, 28.0),
                    );
                    let r = ui.interact(row, egui::Id::NULL.with(("ed_presets_sf", idx)), Sense::click());
                    let rbg = if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                        MEDIA_POPUP_HOVER_BG
                    } else {
                        menu_bg
                    };
                    if pst.sort_field == idx {
                        ui.painter().image(
                            editor_icons.menu_check_cyan.id(),
                            Rect::from_min_size(Pos2::new(row.min.x, (row.center().y - 14.0).round()), Vec2::splat(28.0)),
                            uv,
                            Color32::WHITE,
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((row.min.x + 28.0).round(), row.center().y.round()),
                        label,
                        11.5,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        rbg,
                    );
                    if r.clicked() {
                        pst.sort_field = idx;
                    }
                }

                // Divider between sort field and direction.
                let sep_y = (rect.min.y + 72.0).round();
                ui.painter().hline(
                    (rect.min.x + 10.0)..=(rect.max.x - 10.0),
                    sep_y,
                    Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x46)),
                );

                let (dir_top, dir_bot) = if pst.sort_field == 1 {
                    ("A-Z", "Z-A")
                } else {
                    ("Latest to earliest", "Earliest to latest")
                };
                for (idx, (label, is_top)) in [(dir_top, true), (dir_bot, false)].into_iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(rect.min.x + 6.0, sep_y + 8.0 + (idx as f32) * 30.0),
                        Vec2::new(rect.width() - 12.0, 28.0),
                    );
                    let r = ui.interact(row, egui::Id::NULL.with(("ed_presets_sd", idx)), Sense::click());
                    let rbg = if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                        MEDIA_POPUP_HOVER_BG
                    } else {
                        menu_bg
                    };
                    if pst.sort_top_order == is_top {
                        ui.painter().image(
                            editor_icons.menu_check_cyan.id(),
                            Rect::from_min_size(Pos2::new(row.min.x, (row.center().y - 14.0).round()), Vec2::splat(28.0)),
                            uv,
                            Color32::WHITE,
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((row.min.x + 28.0).round(), row.center().y.round()),
                        label,
                        11.5,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        rbg,
                    );
                    if r.clicked() {
                        pst.sort_top_order = is_top;
                        close_pop = true;
                    }
                }
            });
        let click_away = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_rect.contains(p) && !sort_rect.contains(p))
        });
        if close_pop || click_away {
            pst.sort_menu_open = false;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_preset_context_menu(
    ui: &mut egui::Ui,
    menu: MediaPresetContextMenu,
    pst: &mut MediaPresetsUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let (anchor, items): (Pos2, Vec<(&'static str, u8)>) = match &menu {
        MediaPresetContextMenu::PresetCard { pos, .. } => (
            *pos,
            vec![
                ("Apply to selected clip", 1),
                ("Rename", 2),
                ("New folder with selected item", 3),
                ("Delete", 4),
            ],
        ),
        MediaPresetContextMenu::FolderCard { pos, .. } => {
            (*pos, vec![("Rename", 2), ("Delete", 4)])
        }
        MediaPresetContextMenu::BlankArea { pos } => (*pos, vec![("New folder", 5)]),
    };

    let pop_w = 198.0_f32;
    let pop_h = 12.0 + (items.len() as f32) * 29.0;
    let screen = ui.ctx().content_rect();
    let pop_pos = Pos2::new(
        anchor.x.clamp(screen.min.x + 6.0, (screen.max.x - pop_w - 6.0).max(screen.min.x + 6.0)).round(),
        anchor.y.clamp(screen.min.y + 6.0, (screen.max.y - pop_h - 6.0).max(screen.min.y + 6.0)).round(),
    );
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }

    let mut chosen_action: Option<u8> = None;
    let mut close_menu = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_media_preset_ctx_menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            paint_lv_menu_surface(ui.painter(), rect, 8);
            for (idx, &(label, act)) in items.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (idx as f32) * 29.0),
                    Vec2::new(rect.width() - 12.0, 27.0),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_preset_ctx_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                    MEDIA_POPUP_HOVER_BG
                } else {
                    menu_bg
                };
                let fg = if act == 4 {
                    Color32::from_rgb(0xF0, 0x6A, 0x6A)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row.min.x + 10.0).round(), row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    fg,
                    rbg,
                );
                if resp.clicked() {
                    chosen_action = Some(act);
                    close_menu = true;
                }
            }
        });

    if let Some(act) = chosen_action {
        match (menu, act) {
            (MediaPresetContextMenu::PresetCard { preset_name, .. }, 1) => {
                if let Some(p) = ui_state
                    .saved_clip_presets
                    .iter()
                    .find(|p| p.name == preset_name)
                    .cloned()
                {
                    let applied = state.apply_saved_preset_to_selected_clips(&p);
                    if applied > 0 {
                        ui_state.reset_player_cache();
                        ui_state.show_toast(format!("Applied preset: {}", p.name), now);
                    } else {
                        ui_state.show_toast("Select a timeline clip to apply preset", now);
                    }
                }
            }
            (MediaPresetContextMenu::PresetCard { preset_name, .. }, 2) => {
                pst.rename_draft = preset_name.clone();
                pst.rename_target = Some(RenamePresetTarget::Preset(preset_name));
            }
            (MediaPresetContextMenu::PresetCard { preset_name, .. }, 3) => {
                let fid = pst.next_folder_id.max(1);
                pst.next_folder_id = fid + 1;
                for f in &mut pst.folders {
                    f.preset_names.retain(|n| n != &preset_name);
                }
                pst.folders.push(MediaPresetFolder {
                    id: fid,
                    name: format!("Folder {fid}"),
                    preset_names: vec![preset_name],
                });
                pst.active_folder_id = None;
            }
            (MediaPresetContextMenu::PresetCard { preset_name, .. }, 4) => {
                ui_state.saved_clip_presets.retain(|p| p.name != preset_name);
                for f in &mut pst.folders {
                    f.preset_names.retain(|n| n != &preset_name);
                }
                if pst.selected_preset_name.as_deref() == Some(preset_name.as_str()) {
                    pst.selected_preset_name = None;
                }
                let _ = persist_clip_presets(&ui_state.saved_clip_presets);
                ui_state.show_toast(format!("Deleted preset: {preset_name}"), now);
            }
            (MediaPresetContextMenu::FolderCard { folder_id, .. }, 2) => {
                if let Some(f) = pst.folders.iter().find(|f| f.id == folder_id) {
                    pst.rename_draft = f.name.clone();
                    pst.rename_target = Some(RenamePresetTarget::Folder(folder_id));
                }
            }
            (MediaPresetContextMenu::FolderCard { folder_id, .. }, 4) => {
                pst.folders.retain(|f| f.id != folder_id);
                if pst.active_folder_id == Some(folder_id) {
                    pst.active_folder_id = None;
                }
            }
            (MediaPresetContextMenu::BlankArea { .. }, 5) => {
                let fid = pst.next_folder_id.max(1);
                pst.next_folder_id = fid + 1;
                pst.folders.push(MediaPresetFolder {
                    id: fid,
                    name: format!("Folder {fid}"),
                    preset_names: Vec::new(),
                });
            }
            _ => {}
        }
    }

    let click_away = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer.interact_pos().is_some_and(|p| !pop_rect.contains(p))
    });
    if close_menu || click_away {
        pst.ctx_menu = None;
    }
}

fn show_preset_rename_modal(
    ui: &mut egui::Ui,
    pst: &mut MediaPresetsUiState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    ui_state.media_click_over_popup = true;
    let screen = ui.ctx().content_rect();
    let dlg_sz = Vec2::new(260.0, 128.0);
    let dlg_rect = Rect::from_center_size(screen.center().round(), dlg_sz);
    let mut commit = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_media_preset_rename_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let _ = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 125));
            let bg = Color32::from_rgb(0x26, 0x26, 0x2A);
            ui.painter().rect(
                dlg_rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(dlg_rect.min.x + 16.0, dlg_rect.min.y + 22.0),
                "Rename",
                13.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                bg,
            );
            let input_r = Rect::from_min_size(
                Pos2::new(dlg_rect.min.x + 16.0, dlg_rect.min.y + 44.0),
                Vec2::new(dlg_rect.width() - 32.0, 28.0),
            );
            ui.painter().rect(
                input_r,
                CornerRadius::same(4),
                Color32::from_rgb(0x18, 0x18, 0x1B),
                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
            let edit_r = input_r.shrink2(Vec2::new(8.0, 5.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
                let mut visuals = ui.style().visuals.clone();
                visuals.extreme_bg_color = Color32::TRANSPARENT;
                *ui.visuals_mut() = visuals;
                ui.add_sized(
                    edit_r.size(),
                    egui::TextEdit::singleline(&mut pst.rename_draft)
                        .id_salt("ed_preset_rename_edit")
                        .font(FontId::new(11.5, FontFamily::Proportional))
                        .text_color(Color32::WHITE)
                        .frame(egui::Frame::NONE),
                );
            });

            let ok_r = Rect::from_min_size(
                Pos2::new(dlg_rect.max.x - 16.0 - 68.0, dlg_rect.max.y - 36.0),
                Vec2::new(68.0, 24.0),
            );
            let can_r = Rect::from_min_size(
                Pos2::new(ok_r.min.x - 8.0 - 68.0, ok_r.min.y),
                Vec2::new(68.0, 24.0),
            );
            let can_resp = ui.interact(can_r, egui::Id::NULL.with("ed_preset_ren_cancel"), Sense::click());
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_preset_ren_ok"), Sense::click());
            if can_resp.hovered() || ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let can_bg = if can_resp.hovered() { Color32::from_rgb(0x4A, 0x4A, 0x50) } else { Color32::from_rgb(0x3B, 0x3B, 0x40) };
            ui.painter().rect_filled(can_r, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(ui, can_r.center().round(), "Cancel", 11.0, CtWeight::Medium, Color32::WHITE, can_bg);
            let ok_bg = if ok_resp.hovered() { rgb(EditorPalette::BRAND_CYAN_HOVER) } else { rgb(EditorPalette::BRAND_CYAN) };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(ui, ok_r.center().round(), "OK", 11.0, CtWeight::SemiBold, Color32::from_rgb(0x10, 0x16, 0x18), ok_bg);
            if can_resp.clicked() {
                cancel = true;
            }
            if ok_resp.clicked() {
                commit = true;
            }
        });

    if commit {
        let new_name = pst.rename_draft.trim().to_owned();
        if !new_name.is_empty()
            && let Some(target) = pst.rename_target.take()
        {
            match target {
                RenamePresetTarget::Preset(old_name) => {
                    if let Some(p) = ui_state.saved_clip_presets.iter_mut().find(|p| p.name == old_name) {
                        p.name = new_name.clone();
                    }
                    for f in &mut pst.folders {
                        for n in &mut f.preset_names {
                            if n == &old_name {
                                *n = new_name.clone();
                            }
                        }
                    }
                    if pst.selected_preset_name.as_deref() == Some(old_name.as_str()) {
                        pst.selected_preset_name = Some(new_name.clone());
                    }
                    let _ = persist_clip_presets(&ui_state.saved_clip_presets);
                    ui_state.show_toast(format!("Renamed preset to \"{new_name}\""), now);
                }
                RenamePresetTarget::Folder(fid) => {
                    if let Some(f) = pst.folders.iter_mut().find(|f| f.id == fid) {
                        f.name = new_name;
                    }
                }
            }
        }
    } else if cancel {
        pst.rename_target = None;
    }
}

/// Renders CapCut 10.0's `"How to use presets?"` modal (`CombinationPresetGuideDialog.qml` +
/// `GuideDialog.qml`: `fixedWidth: 737`, `fixedHeight: 486`, `margin: 16`, `radius: 8`,
/// 5 exact `en.po` bullet items, visual preview card, and bottom-right `72×24` cyan `"OK"` button).
fn show_preset_guide_dialog(
    ui: &mut egui::Ui,
    pst: &mut MediaPresetsUiState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    ui_state.media_click_over_popup = true;
    let screen = ui.ctx().content_rect();
    let dlg_w = 737.0_f32.min((screen.width() - 32.0).max(360.0)).round();
    let dlg_h = 468.0_f32.min((screen.height() - 32.0).max(320.0)).round();
    let dlg_rect = Rect::from_center_size(screen.center().round(), Vec2::new(dlg_w, dlg_h));

    // Store rect for deterministic E2E UI verification.
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_media_presets_guide_rect"), dlg_rect));

    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::NULL.with("ed_media_presets_guide_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let bg_resp = ui.allocate_exact_size(screen.size(), Sense::click()).1;
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );

            let dlg_bg = Color32::from_rgb(0x1C, 0x1C, 0x1E);
            ui.painter().rect(
                dlg_rect,
                CornerRadius::same(8),
                dlg_bg,
                Stroke::new(1.0, Color32::from_rgb(0x32, 0x32, 0x36)),
                StrokeKind::Inside,
            );

            let m = 16.0_f32;
            let content_w = (dlg_rect.width() - m * 2.0).max(200.0);

            // Title (`LVFont.H5Headline16`, `LVColor.White0`).
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(dlg_rect.min.x + m, dlg_rect.min.y + m + 11.0),
                PRESET_GUIDE_TITLE,
                16.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                dlg_bg,
            );

            // 5 exact `en.po` bullet items (`LVFont.ButtonRegular11`, `LVColor.Grey2_Text_Placeholder`).
            let bullet_fg = Color32::from_rgb(0x9A, 0x9A, 0xA2);
            let mut y = dlg_rect.min.y + m + 34.0;
            for bullet in PRESET_GUIDE_BULLETS {
                let lines = wrap_bullet_lines(ui, cleartype_text, bullet, 11.0, content_w, bullet_fg, dlg_bg);
                for line in lines {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(dlg_rect.min.x + m, y + 6.0),
                        &line,
                        11.0,
                        CtWeight::Regular,
                        bullet_fg,
                        dlg_bg,
                    );
                    y += 16.0;
                }
                y += 2.0;
            }

            // Illustrated workflow preview pane (`GuideDialog.qml:83-109` preview box).
            let ok_r = Rect::from_min_size(
                Pos2::new(dlg_rect.max.x - m - 72.0, dlg_rect.max.y - m - 24.0),
                Vec2::new(72.0, 24.0),
            );
            let preview_r = Rect::from_min_max(
                Pos2::new(dlg_rect.min.x + m, (y + 8.0).round()),
                Pos2::new(dlg_rect.max.x - m, (ok_r.min.y - m).max(y + 72.0).round()),
            );
            let prev_bg = Color32::from_rgb(0x13, 0x13, 0x16);
            ui.painter().rect(
                preview_r,
                CornerRadius::same(6),
                prev_bg,
                Stroke::new(1.0, Color32::from_rgb(0x28, 0x28, 0x2E)),
                StrokeKind::Inside,
            );

            // 3 clean visual workflow step cards inside preview box.
            let steps = [
                ("1. Save preset", "Right-click clip on Timeline", "Save preset"),
                ("2. My presets", "Media > Yours > My presets", "Saved & reusable"),
                ("3. Apply / Edit", "Click [+] or double-click", "Non-destructive"),
            ];
            let step_gap = 14.0_f32;
            let step_w = ((preview_r.width() - 40.0 - step_gap * 2.0) / 3.0).max(80.0);
            let step_h = (preview_r.height() - 36.0).clamp(70.0, 128.0);
            let sy = (preview_r.center().y - step_h * 0.5).round();
            for (i, (title, sub, badge)) in steps.into_iter().enumerate() {
                let sx = (preview_r.min.x + 20.0 + (i as f32) * (step_w + step_gap)).round();
                let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(step_w, step_h));
                let card_bg = Color32::from_rgb(0x1E, 0x1E, 0x23);
                ui.painter().rect(
                    sr,
                    CornerRadius::same(6),
                    card_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x2F, 0x2F, 0x36)),
                    StrokeKind::Inside,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(sr.center().x.round(), (sr.min.y + 22.0).round()),
                    title,
                    12.0,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::BRAND_CYAN),
                    card_bg,
                );
                let sub_disp = fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    sub,
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xD4, 0xD4, 0xDC),
                    card_bg,
                    step_w - 14.0,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(sr.center().x.round(), sr.center().y.round()),
                    &sub_disp,
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xD4, 0xD4, 0xDC),
                    card_bg,
                );
                let pill_r = Rect::from_center_size(
                    Pos2::new(sr.center().x.round(), (sr.max.y - 22.0).round()),
                    Vec2::new((step_w - 28.0).clamp(64.0, 120.0), 20.0),
                );
                let pill_bg = Color32::from_rgb(0x12, 0x3B, 0x40);
                ui.painter().rect_filled(pill_r, CornerRadius::same(4), pill_bg);
                cleartype_text.paint_center_w(
                    ui,
                    pill_r.center().round(),
                    badge,
                    10.0,
                    CtWeight::Medium,
                    rgb(EditorPalette::BRAND_CYAN),
                    pill_bg,
                );
            }

            // Bottom-right `72×24` cyan `"OK"` button (`GuideDialog.qml:163-179`).
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_presets_guide_ok"), Sense::click());
            if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let ok_bg = if ok_resp.hovered() {
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                ok_r.center().round(),
                "OK",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0x0E, 0x16, 0x18),
                ok_bg,
            );
            if ok_resp.clicked() {
                close = true;
            }
            if bg_resp.clicked()
                && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| !dlg_rect.contains(p)))
            {
                close = true;
            }
        });

    if close {
        pst.guide_dialog_open = false;
    }
}

fn wrap_bullet_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let cand = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if !current.is_empty()
            && cleartype_text.measure_width(ui, &cand, size, CtWeight::Regular, fg, bg) > max_w
        {
            lines.push(current);
            current = format!("  {word}");
        } else {
            current = cand;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
