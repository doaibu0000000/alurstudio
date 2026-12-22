//! CapCut 10.0 `Adjustment` tab left tree & workspace panels (`adjustment_panel_ui.rs`).
//!
//! Renders the 2-item left navigation tree (`Add adjustment`, `LUT` — `Yours` removed per user
//! preference), the `Custom adjustment` preset card (`88×88` rounded square card), and the
//! `LUT` import dropzone.

use capcut_core::editor::EditorPalette;
use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use timeline::EditorWorkspaceState;

use super::EditorUiState;
use super::captions_panel_ui::render_import_dropzone;
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

const ADJUST_NAV_ITEMS: [&str; 2] = ["Add adjustment", "LUT"];
const ADJUST_CARD_SIZE: f32 = 88.0;

/// Renders the left navigation tree when `MediaMainTab::Adjustment` is active.
pub(super) fn render_adjustment_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let nav_id = egui::Id::NULL.with("ed_adj_nav_idx");
    let scroll_id = egui::Id::NULL.with("ed_adj_tree_scroll");

    let mut active_nav = ui
        .ctx()
        .data(|d| d.get_temp::<usize>(nav_id))
        .unwrap_or(0)
        .min(ADJUST_NAV_ITEMS.len() - 1);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let total_h = 15.0 + (ADJUST_NAV_ITEMS.len() as f32) * 32.0;
    let max_scroll = (total_h - tree_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(nav_id, active_nav);
        d.insert_temp(scroll_id, scroll_y);
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + 15.0 - scroll_y).round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for (idx, &label) in ADJUST_NAV_ITEMS.iter().enumerate() {
            let row_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
            let hit = row_rect.intersect(tree_rect);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_adj_nav", idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_adj_nav", idx)), Sense::hover())
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                active_nav = idx;
                ui.ctx().data_mut(|d| d.insert_temp(nav_id, active_nav));
            }

            let is_active = active_nav == idx;
            let bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter().rect_filled(row_rect, CornerRadius::same(4), bg);
            let fg = if is_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(row_rect.min.x + 8.0, row_rect.center().y.round()),
                label,
                11.0,
                if is_active { CtWeight::Medium } else { CtWeight::Regular },
                fg,
                bg,
            );
            y += 32.0;
        }
    });
}

/// Renders the right-hand `Adjustment` panel content inside `content_rect`.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_adjustment_panel_content(
    ui: &mut egui::Ui,
    content_rect: Rect,
    _state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    _panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let nav_id = egui::Id::NULL.with("ed_adj_nav_idx");
    let active_nav = ui
        .ctx()
        .data(|d| d.get_temp::<usize>(nav_id))
        .unwrap_or(0)
        .min(ADJUST_NAV_ITEMS.len() - 1);

    if active_nav == 0 {
        let card_rect = Rect::from_min_size(
            Pos2::new((content_rect.min.x + 14.0).round(), (content_rect.min.y + 15.0).round()),
            Vec2::splat(ADJUST_CARD_SIZE),
        );
        let resp = ui.interact(card_rect, egui::Id::NULL.with("ed_adj_custom_card"), Sense::click());
        let bg = if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x48, 0x48, 0x4C)
        } else {
            rgb(EditorPalette::IMPORT_BOX_BG)
        };
        ui.painter().rect_filled(card_rect, CornerRadius::same(8), bg);
        if resp.hovered() {
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
        }
        let fg = Color32::from_rgb(0xDC, 0xDC, 0xE2);
        let cx = card_rect.center().x.round();
        let cy = card_rect.center().y.round();
        cleartype_text.paint_center_w(ui, Pos2::new(cx, cy - 8.0), "Custom", 12.0, CtWeight::Regular, fg, bg);
        cleartype_text.paint_center_w(ui, Pos2::new(cx, cy + 8.0), "adjustment", 12.0, CtWeight::Regular, fg, bg);
        if resp.clicked() {
            ui_state.show_toast("Added Custom adjustment to timeline", now);
        }
        return;
    }

    // `LUT` section: full-width dashed dropzone (`Import` / `CUBE and 3DL files`).
    let left_x = (content_rect.min.x + 14.0).round();
    let inner_w = (content_rect.width() - 28.0).max(160.0);
    let drop_rect = Rect::from_min_size(Pos2::new(left_x, (content_rect.min.y + 15.0).round()), Vec2::new(inner_w, 138.0));
    if render_import_dropzone(
        ui,
        drop_rect,
        "ed_adj_import_lut",
        "Import",
        "CUBE and 3DL files",
        editor_icons,
        cleartype_text,
        uv,
    ) {
        if let Some(path) = super::media_context_menu::pick_single_file_win32(
            "Import LUT file",
            "LUT Files (*.cube;*.3dl)\0*.cube;*.3dl\0All Files (*.*)\0*.*\0\0",
        ) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("LUT");
            ui_state.show_toast(format!("Imported LUT: {name}"), now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjustment_tab_nav_and_card_metrics_match_capcut_10() {
        assert_eq!(ADJUST_NAV_ITEMS, ["Add adjustment", "LUT"]);
        assert_eq!(ADJUST_CARD_SIZE, 88.0);
    }
}
