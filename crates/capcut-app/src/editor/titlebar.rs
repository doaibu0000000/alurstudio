use super::*;
use capcut_core::editor::ProjectDetails;

/// Scans active Timeline clips for CapCut Pro features (`CCProRightListView` in `VECreator.dll`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TimelineProFeatureUsage {
    pub clip_id: u64,
    pub feature_name: &'static str,
    pub start_secs: f64,
    pub is_audio: bool,
}

#[must_use]
pub(crate) fn scan_timeline_pro_features(state: &EditorWorkspaceState) -> Vec<TimelineProFeatureUsage> {
    let mut out = Vec::new();
    for clip in &state.timeline_clips {
        if clip.disabled {
            continue;
        }
        let qt = &clip.quick_tools;
        let checks: [(&'static str, bool, bool); 8] = [
            ("Auto removal", qt.auto_removal, false),
            ("Enhance quality", qt.enhance_quality, false),
            ("Stabilize", qt.stabilize, false),
            ("Auto adjust", qt.auto_adjust, false),
            ("Vocal isolation", qt.vocal_isolation, true),
            ("Enhance voice", qt.enhance_voice, true),
            ("Reduce noise", qt.reduce_noise, true),
            ("Normalize loudness", qt.normalize_loudness, true),
        ];
        for (name, active, is_audio) in checks {
            if active {
                out.push(TimelineProFeatureUsage {
                    clip_id: clip.id,
                    feature_name: name,
                    start_secs: clip.start_secs,
                    is_audio,
                });
            }
        }
    }
    out.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
    out
}

/// Opens the CapCut 10.0 `Export` modal, or opens CapCut's exact centered `280×220`
/// `LVModalDialog` warning alert (`pc_Can't_export_timeline_is_empty` / `NativePopupViewModel`)
/// when the Timeline has no clips (even if media files have already been imported to the Media bin).
pub(super) fn trigger_open_export_dialog(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    _now: f64,
) {
    ui_state.menu_open = false;
    ui_state.layout_menu_open = false;
    ui_state.credits_popup_open = false;
    ui_state.credits_popup_close_at = None;
    ui_state.pro_popup_open = false;
    ui_state.share_dialog_open = false;
    ui_state.credits_usage_dialog_open = false;
    if ui_state.export_dialog.is_compiling_in_background() {
        ui_state.empty_export_alert_open = false;
        ui_state.export_dialog.open = true;
        return;
    }
    if state.timeline_clips.is_empty() {
        ui_state.empty_export_alert_open = true;
        return;
    }
    if state.is_playing {
        state.is_playing = false;
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
    }
    ui_state.empty_export_alert_open = false;
    ui_state.export_dialog.open_for_project(state);
}

/// Opens the CapCut 10.0 `Share for review` modal (`CCReviewPreExport` / `CCReviewShare`),
/// or CapCut's centered `LVModalDialog` empty-timeline warning alert when no clips are on the Timeline.
pub(super) fn trigger_open_share_dialog(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    _now: f64,
) {
    ui_state.menu_open = false;
    ui_state.layout_menu_open = false;
    ui_state.credits_popup_open = false;
    ui_state.credits_popup_close_at = None;
    ui_state.pro_popup_open = false;
    ui_state.credits_usage_dialog_open = false;
    if state.timeline_clips.is_empty() {
        ui_state.empty_export_alert_open = true;
        return;
    }
    if state.is_playing {
        state.is_playing = false;
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
    }
    ui_state.empty_export_alert_open = false;

    ui_state.share_name_draft = state.details.name.clone();
    if ui_state.share_spaces.is_empty() {
        ui_state.share_spaces = vec!["My space".to_owned()];
        ui_state.share_selected_space_idx = 0;
    }
    ui_state.share_resolution_idx = match crate::export_dialog::ExportResolution::from_project_label(&state.details.resolution) {
        crate::export_dialog::ExportResolution::P480 => 0,
        crate::export_dialog::ExportResolution::P720 => 1,
        _ => 2,
    };
    ui_state.share_format_idx = 0;
    ui_state.share_fps_idx = match crate::export_dialog::ExportFrameRate::from_project_label(&state.details.frame_rate) {
        crate::export_dialog::ExportFrameRate::Fps24 => 0,
        crate::export_dialog::ExportFrameRate::Fps25 => 1,
        crate::export_dialog::ExportFrameRate::Fps2997 | crate::export_dialog::ExportFrameRate::Fps30 => 2,
        crate::export_dialog::ExportFrameRate::Fps50
        | crate::export_dialog::ExportFrameRate::Fps5994
        | crate::export_dialog::ExportFrameRate::Fps60 => 3,
    };
    ui_state.share_stage = ShareDialogStage::Prepare;
    ui_state.share_space_menu_open = false;
    ui_state.share_creating_space = false;
    ui_state.share_new_space_draft.clear();
    ui_state.share_open_combo = None;
    ui_state.share_dialog_open = true;
}

/// CapCut 10.0 `LVModalDialog` / `NativePopupViewModel` (`qml_8752eb3.qml`, `280×220`)
/// shown when clicking `Export` (or `Share`) while the Timeline has zero clips:
/// - `titleIcon` (`64×64`, `qrc:/GeneralBiz/customise_popup/resource/warning_icon.png`)
/// - `titleText` (`pc_Can't_export_timeline_is_empty`: `"Couldn't export. Timeline is empty."`)
/// - `subTitleText` (`pc_you_will_not_be_able_to_export`: `"Couldn't export, as there are no clips on the timeline. Add some clips and try again."`)
/// - Full-width primary cyan `OK` button (`248×24`, `r=4`, idle `#00C1CD`, hover `#19CED9`, pressed `#004B51`).
pub(super) fn show_empty_export_alert_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let mut open = ui_state.empty_export_alert_open;
    show_warning_ok_alert_dialog(
        ui,
        parent_rect,
        "ed_empty_export_alert",
        &mut open,
        280.0,
        220.0,
        &["Couldn't export. Timeline is", "empty."],
        &[
            "Couldn't export, as there are no clips on the",
            "timeline. Add some clips and try again.",
        ],
        editor_icons,
        cleartype_text,
    );
    ui_state.empty_export_alert_open = open;
}

/// CapCut 10.0 `Media > Brand assets` settings gear (`⚙`) `"No access"` popup dialog.
pub(super) fn show_brand_no_access_alert_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let open_id = egui::Id::NULL.with("ed_brand_no_access_open");
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        return;
    }
    show_warning_ok_alert_dialog(
        ui,
        parent_rect,
        "ed_brand_no_access",
        &mut open,
        280.0,
        192.0,
        &["No access"],
        &["Manage brand assets in \"Brand kit\"."],
        editor_icons,
        cleartype_text,
    );
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
}

#[allow(clippy::too_many_arguments)]
fn show_warning_ok_alert_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    id_prefix: &str,
    open: &mut bool,
    modal_w: f32,
    modal_h: f32,
    title_lines: &[&str],
    subtitle_lines: &[&str],
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !*open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
        *open = false;
        return;
    }

    // Dimmed modal backdrop (`Order::Middle`) blocking interaction with the workspace beneath.
    egui::Area::new(egui::Id::NULL.with((id_prefix, "backdrop")))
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

    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let modal_border = Color32::from_rgb(0x35, 0x35, 0x35);
    let sub_color = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut dismiss = false;

    egui::Area::new(egui::Id::NULL.with((id_prefix, "dialog")))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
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

            // `titleIcon`: `64×64` centered at `anchors.margins: 16`.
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

            let mut text_y = (icon_rect.max.y + 20.0).round();
            for (li, &line) in title_lines.iter().enumerate() {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(cx, (text_y + li as f32 * 19.0).round()),
                    line,
                    15.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    modal_bg,
                );
            }
            text_y += (title_lines.len() as f32) * 19.0 + 4.0;
            for (li, &line) in subtitle_lines.iter().enumerate() {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(cx, (text_y + li as f32 * 14.0).round()),
                    line,
                    11.0,
                    CtWeight::Regular,
                    sub_color,
                    modal_bg,
                );
            }

            // Full-width bottom primary `OK` button (`margins: 16`, `r=4`).
            let btn_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), (rect.max.y - 16.0 - 24.0).round()),
                Vec2::new(modal_w - 32.0, 24.0),
            );
            let btn_resp = ui.interact(
                btn_rect,
                egui::Id::NULL.with((id_prefix, "ok")),
                Sense::click(),
            );
            let btn_bg = if btn_resp.is_pointer_button_down_on() {
                // Exact CapCut 10.0 pressed primary button fill (`#004B51`).
                Color32::from_rgb(0x00, 0x4B, 0x51)
            } else if btn_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(btn_rect, CornerRadius::same(4), btn_bg);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(btn_rect.center().x.round(), (btn_rect.center().y - 0.5).round()),
                "OK",
                11.5,
                CtWeight::SemiBold,
                Color32::from_rgb(0xFA, 0xFA, 0xFA),
                btn_bg,
            );
            if btn_resp.clicked() {
                dismiss = true;
            }
        });

    if dismiss {
        *open = false;
    }
}

/// Estimates Share review file size in bytes from Share modal settings (`480p`/`720p`/`1080p`, `24..60fps`).
#[must_use]
pub(crate) fn estimate_share_size_bytes(res_idx: usize, fps_idx: usize, duration_secs: f64) -> u64 {
    let base_kbps: f64 = match res_idx {
        0 => 2_500.0,
        1 => 5_500.0,
        _ => 10_000.0,
    };
    let fps_mul = if fps_idx >= 3 { 1.3 } else { 1.0 };
    ((base_kbps * fps_mul + 160.0) * 1000.0 / 8.0 * duration_secs.max(0.5))
        .max(65_536.0)
        .round() as u64
}

fn fit_preview_aspect(bounds: Rect, aspect: f32) -> Rect {
    let ar = if aspect.is_finite() && aspect > 0.05 { aspect } else { 16.0 / 9.0 };
    let bw = bounds.width().max(1.0);
    let bh = bounds.height().max(1.0);
    let (w, h) = if bw / bh > ar { (bh * ar, bh) } else { (bw, bw / ar) };
    Rect::from_center_size(bounds.center(), Vec2::new(w, h))
}

/// CapCut 10.0 `WebReviewExport` modal (`CCReviewPreExport`, `CCReviewSharing`, `CCReviewShare`,
/// `640px` wide) opened from the Editor titlebar `Share` button.
pub(super) fn show_share_project_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.share_dialog_open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if ui_state.share_open_combo.is_some() {
            ui_state.share_open_combo = None;
        } else if ui_state.share_space_menu_open {
            ui_state.share_space_menu_open = false;
        } else {
            ui_state.share_dialog_open = false;
            return;
        }
    }

    if ui_state.share_spaces.is_empty() {
        ui_state.share_spaces.push("My space".to_owned());
        ui_state.share_selected_space_idx = 0;
    }
    if ui_state.share_selected_space_idx >= ui_state.share_spaces.len() {
        ui_state.share_selected_space_idx = 0;
    }

    const RES_LABELS: [&str; 3] = ["480p", "720p", "1080p"];
    const FMT_LABELS: [&str; 2] = ["MP4", "MOV"];
    const FPS_LABELS: [&str; 4] = ["24fps", "25fps", "30fps", "60fps"];

    let now = ui.input(|i| i.time);
    let mut advance_to_ready = false;
    if let ShareDialogStage::Sharing { started_at } = ui_state.share_stage {
        if (now - started_at) >= 0.85 {
            advance_to_ready = true;
        } else {
            ui.ctx().request_repaint();
        }
    }
    if advance_to_ready {
        let slug: String = ui_state
            .share_name_draft
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let slug = if slug.is_empty() { "project".to_owned() } else { slug.to_ascii_lowercase() };
        ui_state.share_stage = ShareDialogStage::Ready {
            share_link: format!("https://alurstudio.app/review/{slug}"),
            access_public: true,
        };
    }

    egui::Area::new(egui::Id::NULL.with("ed_share_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            );
        });

    let modal_w = 640.0_f32.min((parent_rect.width() - 32.0).max(480.0));
    let modal_h = 412.0_f32.min((parent_rect.height() - 36.0).max(340.0));
    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let divider_c = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    let label_c = Color32::from_rgb(0xB8, 0xB8, 0xBE);
    let field_bg = Color32::from_rgb(0x33, 0x33, 0x36);

    let mut combo_anchor: Option<(u8, Rect)> = None;
    let mut close_dialog = false;

    egui::Area::new(egui::Id::NULL.with("ed_share_project_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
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
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)),
                StrokeKind::Inside,
            );

            // Titlebar (`36px`)
            let title_h = 36.0;
            let title_rect = Rect::from_min_size(rect.min, Vec2::new(modal_w, title_h));
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, title_rect.center().y.round()),
                "Share for review",
                12.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                modal_bg,
            );
            let x_rect = Rect::from_center_size(
                Pos2::new(rect.max.x - 18.0, title_rect.center().y.round()),
                Vec2::splat(22.0),
            );
            let x_resp = ui.interact(x_rect, egui::Id::NULL.with("ed_share_close_x"), Sense::click());
            if x_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(x_rect, CornerRadius::same(4), Color32::from_rgb(0x3B, 0x3B, 0x3F));
            }
            let xc = x_rect.center();
            let xcol = if x_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xA6, 0xA6, 0xAC) };
            ui.painter().line_segment([Pos2::new(xc.x - 4.0, xc.y - 4.0), Pos2::new(xc.x + 4.0, xc.y + 4.0)], Stroke::new(1.3, xcol));
            ui.painter().line_segment([Pos2::new(xc.x + 4.0, xc.y - 4.0), Pos2::new(xc.x - 4.0, xc.y + 4.0)], Stroke::new(1.3, xcol));
            if x_resp.clicked() {
                close_dialog = true;
            }
            ui.painter().hline(rect.min.x..=rect.max.x, title_rect.max.y, Stroke::new(1.0, divider_c));

            // Left aspect-fit cover preview (`WebReviewCom.PreviewImage`)
            let footer_h = 52.0;
            let footer_top = rect.max.y - footer_h;
            let thumb_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 16.0, title_rect.max.y + 16.0),
                Vec2::new(224.0, (footer_top - title_rect.max.y - 32.0).max(160.0)),
            );
            ui.painter().rect_filled(thumb_rect, CornerRadius::same(8), Color32::from_rgb(0x14, 0x14, 0x16));
            let cover_tex = ui_state
                .player_live_texture
                .as_ref()
                .map(|(_, t)| t)
                .or_else(|| {
                    state
                        .timeline_clips
                        .iter()
                        .find_map(|c| ui_state.media_textures.get(&c.media_id))
                });
            if let Some(tex) = cover_tex {
                let sz = tex.resolution_vec2();
                let ar = if sz.y > 0.0 { sz.x / sz.y } else { 16.0 / 9.0 };
                let fit = fit_preview_aspect(thumb_rect.shrink(4.0), ar);
                ui.painter().image(
                    tex.id(),
                    fit,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            let right_l = thumb_rect.max.x + 24.0;
            let right_r = rect.max.x - 16.0;
            let right_w = (right_r - right_l).max(180.0);
            let label_w = 84.0;
            let field_x = right_l + label_w;
            let field_w = (right_r - field_x).max(100.0);
            let dur_secs = state.timeline_duration_secs();
            let est_bytes = estimate_share_size_bytes(ui_state.share_resolution_idx, ui_state.share_fps_idx, dur_secs);

            match ui_state.share_stage.clone() {
                ShareDialogStage::Prepare => {
                    let mut y = title_rect.max.y + 18.0;

                    // 1. Name
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 12.0), "Name", 11.5, CtWeight::Regular, label_c, modal_bg);
                    let name_rect = Rect::from_min_size(Pos2::new(field_x, y), Vec2::new(field_w, 24.0));
                    ui.painter().rect_filled(name_rect, CornerRadius::same(4), field_bg);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(name_rect.shrink2(Vec2::new(8.0, 3.0))), |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut ui_state.share_name_draft)
                                .id(egui::Id::NULL.with("ed_share_name_input"))
                                .frame(egui::Frame::NONE)
                                .text_color(Color32::WHITE)
                                .font(FontId::new(11.5, FontFamily::Proportional)),
                        );
                    });
                    y += 38.0;

                    // 2. Space selector (`pc_shareview_location`)
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 12.0), "Space", 11.5, CtWeight::Regular, label_c, modal_bg);
                    let space_rect = Rect::from_min_size(Pos2::new(field_x, y), Vec2::new(field_w, 24.0));
                    let space_resp = ui.interact(space_rect, egui::Id::NULL.with("ed_share_space_btn"), Sense::click());
                    let space_bg = if space_resp.hovered() || ui_state.share_space_menu_open {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x3D, 0x3D, 0x41)
                    } else {
                        field_bg
                    };
                    ui.painter().rect_filled(space_rect, CornerRadius::same(4), space_bg);
                    let active_space = ui_state.share_spaces[ui_state.share_selected_space_idx].clone();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(space_rect.min.x + 8.0, space_rect.center().y.round()),
                        &active_space,
                        11.5,
                        CtWeight::Regular,
                        Color32::WHITE,
                        space_bg,
                    );
                    paint_small_chevron(
                        ui.painter(),
                        Pos2::new(space_rect.max.x - 10.0, space_rect.center().y.round()),
                        ui_state.share_space_menu_open,
                        Color32::from_rgb(0xA4, 0xA4, 0xAA),
                    );
                    if space_resp.clicked() {
                        ui_state.share_space_menu_open = !ui_state.share_space_menu_open;
                        ui_state.share_open_combo = None;
                    }
                    y += 38.0;

                    if ui_state.share_space_menu_open {
                        let rows_h = (ui_state.share_spaces.len() as f32) * 32.0 + 44.0 + if ui_state.share_creating_space { 34.0 } else { 0.0 };
                        let menu_rect = Rect::from_min_size(Pos2::new(field_x, space_rect.max.y + 4.0), Vec2::new(field_w.max(204.0), rows_h));
                        let close_outside = ui.input(|i| {
                            i.pointer.primary_pressed()
                                && i.pointer
                                    .interact_pos()
                                    .is_some_and(|p| !menu_rect.contains(p) && !space_rect.contains(p))
                        });
                        egui::Area::new(egui::Id::NULL.with("ed_share_space_popup"))
                            .order(egui::Order::Debug)
                            .fixed_pos(menu_rect.min)
                            .constrain(true)
                            .interactable(true)
                            .show(ui.ctx(), |ui| {
                                let (mrect, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
                                let mbg = Color32::from_rgb(0x2D, 0x2D, 0x30);
                                ui.painter().rect_filled(mrect, CornerRadius::same(8), mbg);
                                ui.painter().rect_stroke(mrect, CornerRadius::same(8), Stroke::new(1.0, Color32::from_rgb(0x3F, 0x3F, 0x44)), StrokeKind::Inside);
                                let mut my = mrect.min.y + 6.0;
                                let spaces_len = ui_state.share_spaces.len();
                                for idx in 0..spaces_len {
                                    let sname = ui_state.share_spaces[idx].clone();
                                    let r = Rect::from_min_size(Pos2::new(mrect.min.x + 6.0, my), Vec2::new(mrect.width() - 12.0, 30.0));
                                    let resp = ui.interact(r, egui::Id::NULL.with(("ed_share_sp_item", idx)), Sense::click());
                                    let rbg = if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        let h = Color32::from_rgb(0x3D, 0x3D, 0x41);
                                        ui.painter().rect_filled(r, CornerRadius::same(5), h);
                                        h
                                    } else {
                                        mbg
                                    };
                                    if idx == ui_state.share_selected_space_idx {
                                        let ck = Pos2::new(r.min.x + 14.0, r.center().y.round());
                                        ui.painter().line_segment([Pos2::new(ck.x - 3.5, ck.y), Pos2::new(ck.x - 1.0, ck.y + 2.5)], Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)));
                                        ui.painter().line_segment([Pos2::new(ck.x - 1.0, ck.y + 2.5), Pos2::new(ck.x + 4.0, ck.y - 3.0)], Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)));
                                    }
                                    cleartype_text.paint_left_center_w(ui, Pos2::new(r.min.x + 30.0, r.center().y), &sname, 11.5, CtWeight::Regular, Color32::WHITE, rbg);
                                    if resp.clicked() {
                                        ui_state.share_selected_space_idx = idx;
                                        ui_state.share_space_menu_open = false;
                                        ui_state.share_creating_space = false;
                                    }
                                    my += 32.0;
                                }
                                let create_row = Rect::from_min_size(Pos2::new(mrect.min.x + 6.0, my + 2.0), Vec2::new(mrect.width() - 12.0, 30.0));
                                let cresp = ui.interact(create_row, egui::Id::NULL.with("ed_share_sp_create"), Sense::click());
                                let cbg = if cresp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    let h = Color32::from_rgb(0x3D, 0x3D, 0x41);
                                    ui.painter().rect_filled(create_row, CornerRadius::same(5), h);
                                    h
                                } else {
                                    mbg
                                };
                                let pc = Pos2::new(create_row.min.x + 14.0, create_row.center().y);
                                ui.painter().circle_filled(pc, 7.0, Color32::from_rgb(0x4C, 0x4C, 0x52));
                                ui.painter().line_segment([Pos2::new(pc.x - 3.2, pc.y), Pos2::new(pc.x + 3.2, pc.y)], Stroke::new(1.3, Color32::WHITE));
                                ui.painter().line_segment([Pos2::new(pc.x, pc.y - 3.2), Pos2::new(pc.x, pc.y + 3.2)], Stroke::new(1.3, Color32::WHITE));
                                cleartype_text.paint_left_center_w(ui, Pos2::new(create_row.min.x + 30.0, create_row.center().y), "Create space", 11.5, CtWeight::Regular, Color32::WHITE, cbg);
                                if cresp.clicked() {
                                    ui_state.share_creating_space = !ui_state.share_creating_space;
                                }
                                if ui_state.share_creating_space {
                                    let inp_r = Rect::from_min_size(Pos2::new(mrect.min.x + 8.0, create_row.max.y + 4.0), Vec2::new(mrect.width() - 56.0, 24.0));
                                    ui.painter().rect_filled(inp_r, CornerRadius::same(4), Color32::from_rgb(0x1E, 0x1E, 0x20));
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(inp_r.shrink2(Vec2::new(6.0, 2.0))), |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut ui_state.share_new_space_draft)
                                                .hint_text("Space name")
                                                .frame(egui::Frame::NONE)
                                                .text_color(Color32::WHITE)
                                                .font(FontId::new(11.0, FontFamily::Proportional)),
                                        );
                                    });
                                    let add_r = Rect::from_min_size(Pos2::new(inp_r.max.x + 4.0, inp_r.min.y), Vec2::new(36.0, 24.0));
                                    let aresp = ui.interact(add_r, egui::Id::NULL.with("ed_share_sp_add"), Sense::click());
                                    let abg = if aresp.hovered() { rgb(EditorPalette::BRAND_CYAN_HOVER) } else { rgb(EditorPalette::BRAND_CYAN) };
                                    ui.painter().rect_filled(add_r, CornerRadius::same(4), abg);
                                    cleartype_text.paint_center_w(ui, add_r.center(), "Add", 10.5, CtWeight::SemiBold, Color32::WHITE, abg);
                                    if aresp.clicked() {
                                        let trimmed = ui_state.share_new_space_draft.trim().to_owned();
                                        if !trimmed.is_empty() {
                                            ui_state.share_spaces.push(trimmed);
                                            ui_state.share_selected_space_idx = ui_state.share_spaces.len() - 1;
                                            ui_state.share_new_space_draft.clear();
                                            ui_state.share_creating_space = false;
                                            ui_state.share_space_menu_open = false;
                                        }
                                    }
                                }
                            });
                        if close_outside {
                            ui_state.share_space_menu_open = false;
                        }
                    }

                    // 3. Divider + Video information (`v2_root_a2375c0.qml:93-154`)
                    ui.painter().hline(right_l..=right_r, y, Stroke::new(1.0, divider_c));
                    y += 16.0;
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 6.0), "Video information", 11.5, CtWeight::SemiBold, Color32::WHITE, modal_bg);
                    y += 24.0;

                    let combos: [(u8, &str, &str, &str); 3] = [
                        (0, "Resolution:", RES_LABELS[ui_state.share_resolution_idx.min(2)], "ed_share_res_cb"),
                        (1, "Format:", FMT_LABELS[ui_state.share_format_idx.min(1)], "ed_share_fmt_cb"),
                        (2, "Frame rate:", FPS_LABELS[ui_state.share_fps_idx.min(3)], "ed_share_fps_cb"),
                    ];
                    for (cid, lbl, val, seed) in combos {
                        cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 11.0), lbl, 11.0, CtWeight::Regular, label_c, modal_bg);
                        let cbox = Rect::from_min_size(Pos2::new(field_x, y), Vec2::new(field_w, 22.0));
                        let cresp = ui.interact(cbox, egui::Id::NULL.with(seed), Sense::click());
                        let is_open = ui_state.share_open_combo == Some(cid);
                        let cbg = if cresp.hovered() || is_open {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            Color32::from_rgb(0x3D, 0x3D, 0x41)
                        } else {
                            field_bg
                        };
                        ui.painter().rect_filled(cbox, CornerRadius::same(4), cbg);
                        cleartype_text.paint_left_center_w(ui, Pos2::new(cbox.min.x + 8.0, cbox.center().y), val, 11.0, CtWeight::SemiBold, Color32::WHITE, cbg);
                        paint_small_chevron(ui.painter(), Pos2::new(cbox.max.x - 10.0, cbox.center().y), is_open, Color32::from_rgb(0xA4, 0xA4, 0xAA));
                        if cresp.clicked() {
                            ui_state.share_open_combo = if is_open { None } else { Some(cid) };
                            ui_state.share_space_menu_open = false;
                        }
                        if ui_state.share_open_combo == Some(cid) {
                            combo_anchor = Some((cid, cbox));
                        }
                        y += 34.0;
                    }
                }
                ShareDialogStage::Sharing { started_at } => {
                    let card = Rect::from_min_size(Pos2::new(right_l, title_rect.max.y + 16.0), Vec2::new(right_w, 240.0));
                    let cbg = Color32::from_rgb(0x1E, 0x1E, 0x20);
                    ui.painter().rect_filled(card, CornerRadius::same(8), cbg);
                    let pct = (((now - started_at) / 0.85).clamp(0.0, 1.0) * 100.0).round();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(card.min.x + 16.0, card.min.y + 22.0),
                        &format!("Preparing share link... {pct:.0}%"),
                        14.0,
                        CtWeight::SemiBold,
                        Color32::WHITE,
                        cbg,
                    );
                    let rows = [
                        ("Video Name:", ui_state.share_name_draft.as_str()),
                        ("Duration:", &crate::export_dialog::format_duration_short(dur_secs)),
                        ("Size:", &crate::export_dialog::format_file_size(est_bytes)),
                        ("Resolution:", RES_LABELS[ui_state.share_resolution_idx.min(2)]),
                        ("Formats:", FMT_LABELS[ui_state.share_format_idx.min(1)]),
                        ("Frame rate:", FPS_LABELS[ui_state.share_fps_idx.min(3)]),
                    ];
                    let mut ry = card.min.y + 54.0;
                    for (k, v) in rows {
                        cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 16.0, ry), k, 11.0, CtWeight::Regular, Color32::from_rgb(0x88, 0x88, 0x90), cbg);
                        cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 110.0, ry), v, 11.0, CtWeight::Regular, Color32::from_rgb(0xDC, 0xDC, 0xE2), cbg);
                        ry += 24.0;
                    }
                }
                ShareDialogStage::Ready { share_link, access_public } => {
                    let mut y = title_rect.max.y + 20.0;
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 8.0), "Share", 16.0, CtWeight::SemiBold, Color32::WHITE, modal_bg);
                    y += 28.0;
                    let perm_desc = if access_public {
                        "Anyone with the link can view and comment on this review"
                    } else {
                        "Only members of the selected space can open this link"
                    };
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 6.0), perm_desc, 10.5, CtWeight::Regular, Color32::from_rgb(0x98, 0x98, 0xA0), modal_bg);
                    y += 28.0;
                    cleartype_text.paint_left_center_w(ui, Pos2::new(right_l, y + 8.0), "Share by link", 11.5, CtWeight::SemiBold, Color32::WHITE, modal_bg);
                    y += 26.0;

                    // Access dropdown (`root_a2387a3.qml:140-172`)
                    let acc_rect = Rect::from_min_size(Pos2::new(right_l, y), Vec2::new(right_w, 24.0));
                    let acc_resp = ui.interact(acc_rect, egui::Id::NULL.with("ed_share_access_cb"), Sense::click());
                    let acc_open = ui_state.share_open_combo == Some(3);
                    let acc_bg = if acc_resp.hovered() || acc_open {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x3D, 0x3D, 0x41)
                    } else {
                        field_bg
                    };
                    ui.painter().rect_filled(acc_rect, CornerRadius::same(4), acc_bg);
                    let acc_text = if access_public {
                        "Everyone: Anyone can open the link"
                    } else {
                        "Space: Only members of the space can open"
                    };
                    cleartype_text.paint_left_center_w(ui, Pos2::new(acc_rect.min.x + 8.0, acc_rect.center().y), acc_text, 11.0, CtWeight::Regular, Color32::WHITE, acc_bg);
                    paint_small_chevron(ui.painter(), Pos2::new(acc_rect.max.x - 10.0, acc_rect.center().y), acc_open, Color32::from_rgb(0xA4, 0xA4, 0xAA));
                    if acc_resp.clicked() {
                        ui_state.share_open_combo = if acc_open { None } else { Some(3) };
                    }
                    if ui_state.share_open_combo == Some(3) {
                        combo_anchor = Some((3, acc_rect));
                    }
                    y += 34.0;

                    // Link preview box
                    let link_box = Rect::from_min_size(Pos2::new(right_l, y), Vec2::new(right_w, 26.0));
                    ui.painter().rect_filled(link_box, CornerRadius::same(4), Color32::from_rgb(0x1E, 0x1E, 0x20));
                    cleartype_text.paint_left_center_w(ui, Pos2::new(link_box.min.x + 8.0, link_box.center().y), &share_link, 11.0, CtWeight::Regular, Color32::from_rgb(0x98, 0xE5, 0xEA), Color32::from_rgb(0x1E, 0x1E, 0x20));
                    y += 34.0;

                    // Copy link CTA (`root_a2387a3.qml:174-183`)
                    let copy_rect = Rect::from_min_size(Pos2::new(right_l, y), Vec2::new(right_w, 28.0));
                    let copy_resp = ui.interact(copy_rect, egui::Id::NULL.with("ed_share_copy_link"), Sense::click());
                    let copy_bg = if copy_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().rect_filled(copy_rect, CornerRadius::same(4), copy_bg);
                    cleartype_text.paint_center_w(ui, copy_rect.center(), "Copy link", 11.5, CtWeight::SemiBold, Color32::WHITE, copy_bg);
                    if copy_resp.clicked() {
                        ui.ctx().copy_text(share_link);
                        ui_state.show_toast("Link copied", now);
                    }
                }
            }

            // Footer (`52px`)
            ui.painter().hline(rect.min.x..=rect.max.x, footer_top, Stroke::new(1.0, divider_c));
            let foot_cy = (footer_top + footer_h * 0.5).round();

            match ui_state.share_stage {
                ShareDialogStage::Prepare => {
                    let meta_text = format!(
                        "Duration: {}  |  Size: about {}",
                        crate::export_dialog::format_duration_short(dur_secs),
                        crate::export_dialog::format_file_size(est_bytes),
                    );
                    cleartype_text.paint_left_center_w(ui, Pos2::new(rect.min.x + 16.0, foot_cy), &meta_text, 11.0, CtWeight::Regular, Color32::from_rgb(0x9E, 0x9E, 0xA4), modal_bg);

                    let cancel_rect = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - 13.0).round()), Vec2::new(72.0, 26.0));
                    let create_rect = Rect::from_min_size(Pos2::new(cancel_rect.min.x - 8.0 - 84.0, (foot_cy - 13.0).round()), Vec2::new(84.0, 26.0));

                    let create_resp = ui.interact(create_rect, egui::Id::NULL.with("ed_share_create"), Sense::click());
                    let create_bg = if create_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().rect_filled(create_rect, CornerRadius::same(4), create_bg);
                    cleartype_text.paint_center_w(ui, create_rect.center(), "Create link", 11.5, CtWeight::SemiBold, Color32::WHITE, create_bg);
                    if create_resp.clicked() {
                        ui_state.share_open_combo = None;
                        ui_state.share_space_menu_open = false;
                        ui_state.share_stage = ShareDialogStage::Sharing { started_at: now };
                    }

                    let cancel_resp = ui.interact(cancel_rect, egui::Id::NULL.with("ed_share_cancel"), Sense::click());
                    let cancel_bg = if cancel_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x5C, 0x5C, 0x60)
                    } else {
                        Color32::from_rgb(0x4F, 0x4F, 0x4F)
                    };
                    ui.painter().rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
                    cleartype_text.paint_center_w(ui, cancel_rect.center(), "Cancel", 11.5, CtWeight::SemiBold, Color32::WHITE, cancel_bg);
                    if cancel_resp.clicked() {
                        close_dialog = true;
                    }
                }
                ShareDialogStage::Sharing { started_at } => {
                    let frac = ((now - started_at) / 0.85).clamp(0.0, 1.0) as f32;
                    let cancel_rect = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - 13.0).round()), Vec2::new(72.0, 26.0));
                    let bar_l = rect.min.x + 16.0;
                    let bar_w = (cancel_rect.min.x - 16.0 - bar_l).max(80.0);
                    ui.painter().rect_filled(Rect::from_min_size(Pos2::new(bar_l, foot_cy - 1.5), Vec2::new(bar_w, 3.0)), CornerRadius::same(1), Color32::from_rgb(0x3A, 0x3A, 0x3E));
                    ui.painter().rect_filled(Rect::from_min_size(Pos2::new(bar_l, foot_cy - 1.5), Vec2::new(bar_w * frac, 3.0)), CornerRadius::same(1), rgb(EditorPalette::BRAND_CYAN));

                    let cancel_resp = ui.interact(cancel_rect, egui::Id::NULL.with("ed_share_cancel_run"), Sense::click());
                    let cbg = if cancel_resp.hovered() { Color32::from_rgb(0x5C, 0x5C, 0x60) } else { Color32::from_rgb(0x4F, 0x4F, 0x4F) };
                    ui.painter().rect_filled(cancel_rect, CornerRadius::same(4), cbg);
                    cleartype_text.paint_center_w(ui, cancel_rect.center(), "Cancel", 11.5, CtWeight::SemiBold, Color32::WHITE, cbg);
                    if cancel_resp.clicked() {
                        ui_state.share_stage = ShareDialogStage::Prepare;
                    }
                }
                ShareDialogStage::Ready { .. } => {
                    let done_rect = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - 13.0).round()), Vec2::new(72.0, 26.0));
                    let dresp = ui.interact(done_rect, egui::Id::NULL.with("ed_share_close_ready"), Sense::click());
                    let dbg = if dresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x5C, 0x5C, 0x60)
                    } else {
                        Color32::from_rgb(0x4F, 0x4F, 0x4F)
                    };
                    ui.painter().rect_filled(done_rect, CornerRadius::same(4), dbg);
                    cleartype_text.paint_center_w(ui, done_rect.center(), "Cancel", 11.5, CtWeight::SemiBold, Color32::WHITE, dbg);
                    if dresp.clicked() {
                        close_dialog = true;
                    }
                }
            }
        });

    if let Some((cid, anchor)) = combo_anchor {
        let items: &[&str] = match cid {
            0 => &RES_LABELS,
            1 => &FMT_LABELS,
            2 => &FPS_LABELS,
            _ => &[
                "Everyone: Anyone can open the link",
                "Space: Only members of the space can open",
            ],
        };
        let cur_idx = match cid {
            0 => ui_state.share_resolution_idx,
            1 => ui_state.share_format_idx,
            2 => ui_state.share_fps_idx,
            _ => match ui_state.share_stage {
                ShareDialogStage::Ready { access_public, .. } => usize::from(!access_public),
                _ => 0,
            },
        };
        let menu_w = anchor.width().max(160.0);
        let menu_h = (items.len() as f32) * 26.0 + 8.0;
        let menu_pos = Pos2::new(anchor.min.x, anchor.max.y + 3.0);
        let menu_rect = Rect::from_min_size(menu_pos, Vec2::new(menu_w, menu_h));
        let close_out = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !menu_rect.contains(p) && !anchor.contains(p))
        });
        let mut chosen = None;
        egui::Area::new(egui::Id::NULL.with(("ed_share_cb_menu", cid)))
            .order(egui::Order::Debug)
            .fixed_pos(menu_pos)
            .constrain(true)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (mrect, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
                let mbg = Color32::from_rgb(0x30, 0x30, 0x33);
                ui.painter().rect_filled(mrect, CornerRadius::same(6), mbg);
                ui.painter().rect_stroke(mrect, CornerRadius::same(6), Stroke::new(0.8, Color32::from_rgb(0x45, 0x45, 0x4A)), StrokeKind::Inside);
                let mut ry = mrect.min.y + 4.0;
                for (i, &lbl) in items.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(mrect.min.x + 4.0, ry), Vec2::new(menu_w - 8.0, 26.0));
                    let resp = ui.interact(r, egui::Id::NULL.with(("ed_share_cb_opt", cid, i)), Sense::click());
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let h = Color32::from_rgb(0x44, 0x44, 0x48);
                        ui.painter().rect_filled(r, CornerRadius::same(4), h);
                        h
                    } else {
                        mbg
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(r.min.x + 10.0, r.center().y),
                        lbl,
                        11.0,
                        if i == cur_idx { CtWeight::SemiBold } else { CtWeight::Regular },
                        if i == cur_idx { rgb(EditorPalette::BRAND_CYAN) } else { Color32::WHITE },
                        rbg,
                    );
                    if resp.clicked() {
                        chosen = Some(i);
                    }
                    ry += 26.0;
                }
            });
        if let Some(idx) = chosen {
            match cid {
                0 => ui_state.share_resolution_idx = idx,
                1 => ui_state.share_format_idx = idx,
                2 => ui_state.share_fps_idx = idx,
                _ => {
                    if let ShareDialogStage::Ready { ref mut access_public, .. } = ui_state.share_stage {
                        *access_public = idx == 0;
                    }
                }
            }
            ui_state.share_open_combo = None;
        } else if close_out {
            ui_state.share_open_combo = None;
        }
    }

    if close_dialog {
        ui_state.share_dialog_open = false;
        ui_state.share_space_menu_open = false;
        ui_state.share_open_combo = None;
    }
}

/// CapCut 10.0 `Credits Usage Details` modal opened from the Credits popover's `"Usage details >"`
/// row or by clicking the `[✦ 500]` pill.
pub(super) fn show_credits_usage_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.credits_usage_dialog_open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.credits_usage_dialog_open = false;
        return;
    }

    egui::Area::new(egui::Id::NULL.with("ed_credits_usage_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(brect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 130));
        });

    let modal_w = 420.0;
    let modal_h = 304.0;
    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );
    let bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let divider_c = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_credits_usage_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)), StrokeKind::Inside);

            let title_r = Rect::from_min_size(rect.min, Vec2::new(modal_w, 38.0));
            cleartype_text.paint_left_center_w(ui, Pos2::new(rect.min.x + 16.0, title_r.center().y), "Credits usage details", 13.0, CtWeight::SemiBold, Color32::WHITE, bg);
            let xr = Rect::from_center_size(Pos2::new(rect.max.x - 18.0, title_r.center().y), Vec2::splat(22.0));
            let xresp = ui.interact(xr, egui::Id::NULL.with("ed_cred_usage_x"), Sense::click());
            if xresp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(xr, CornerRadius::same(4), Color32::from_rgb(0x3B, 0x3B, 0x3F));
            }
            let xc = xr.center();
            ui.painter().line_segment([Pos2::new(xc.x - 4.0, xc.y - 4.0), Pos2::new(xc.x + 4.0, xc.y + 4.0)], Stroke::new(1.3, Color32::from_rgb(0xB8, 0xB8, 0xBE)));
            ui.painter().line_segment([Pos2::new(xc.x + 4.0, xc.y - 4.0), Pos2::new(xc.x - 4.0, xc.y + 4.0)], Stroke::new(1.3, Color32::from_rgb(0xB8, 0xB8, 0xBE)));
            if xresp.clicked() {
                close = true;
            }
            ui.painter().hline(rect.min.x..=rect.max.x, title_r.max.y, Stroke::new(1.0, divider_c));

            let card = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, title_r.max.y + 14.0), Vec2::new(modal_w - 32.0, 68.0));
            let cbg = Color32::from_rgb(0x1E, 0x1E, 0x20);
            ui.painter().rect_filled(card, CornerRadius::same(8), cbg);
            cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 14.0, card.min.y + 20.0), "Credits left", 11.0, CtWeight::Regular, Color32::from_rgb(0xA4, 0xA4, 0xAA), cbg);
            ui.painter().image(editor_icons.credits_star.id(), Rect::from_min_size(Pos2::new(card.min.x + 14.0, card.min.y + 39.0), Vec2::splat(13.0)), uv, Color32::WHITE);
            cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 32.0, card.min.y + 45.0), &state.credits_balance.to_string(), 22.0, CtWeight::SemiBold, Color32::WHITE, cbg);

            let mut y = card.max.y + 16.0;
            cleartype_text.paint_left_center_w(ui, Pos2::new(rect.min.x + 16.0, y), "Credits by source", 11.5, CtWeight::SemiBold, Color32::from_rgb(0x9A, 0x9A, 0xA2), bg);
            y += 22.0;
            for (k, v) in [
                ("Subscription credits", state.credits_balance.to_string()),
                ("Monthly allowance", "500 / month".to_owned()),
                ("Used this billing cycle", "0".to_owned()),
            ] {
                cleartype_text.paint_left_center_w(ui, Pos2::new(rect.min.x + 16.0, y), k, 11.5, CtWeight::Regular, Color32::from_rgb(0xDC, 0xDC, 0xE2), bg);
                let vw = cleartype_text.measure_width(ui, &v, 11.5, CtWeight::Medium, Color32::WHITE, bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new((rect.max.x - 16.0 - vw).round(), y), &v, 11.5, CtWeight::Medium, Color32::WHITE, bg);
                y += 24.0;
            }

            let foot_top = rect.max.y - 48.0;
            ui.painter().hline(rect.min.x..=rect.max.x, foot_top, Stroke::new(1.0, divider_c));
            let ok_r = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, foot_top + 11.0), Vec2::new(72.0, 26.0));
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_cred_usage_ok"), Sense::click());
            let obg = if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), obg);
            cleartype_text.paint_center_w(ui, ok_r.center(), "OK", 11.5, CtWeight::SemiBold, Color32::WHITE, obg);
            if ok_resp.clicked() {
                close = true;
            }
        });

    if close {
        ui_state.credits_usage_dialog_open = false;
    }
}

/// CapCut 10.0 `CCProRightListView` (`VECreator.dll` `0xae5a532`: `352px` wide, max `426px` tall,
/// `#2F2F2F`, `r=8`) opened from the Editor titlebar `[💎 Pro]` pill or Credits `"Upgrade"`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_pro_benefits_popup(
    ui: &egui::Ui,
    titlebar_rect: Rect,
    pro_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const POPUP_W: f32 = 352.0;
    const MAX_H: f32 = 426.0;
    let usages = scan_timeline_pro_features(state);
    let content_h = if usages.is_empty() {
        264.0
    } else {
        (124.0 + (usages.len().min(6) as f32) * 44.0 + 48.0).min(MAX_H)
    };
    let popup_x = (pro_rect.max.x - POPUP_W)
        .max(titlebar_rect.min.x + 8.0)
        .round();
    let popup_y = (pro_rect.max.y + 8.0).round();
    let popup_pos = Pos2::new(popup_x, popup_y);
    let bg = Color32::from_rgb(0x2F, 0x2F, 0x2F);
    let divider_c = Color32::from_rgb(0x3B, 0x3B, 0x3F);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape))
        || ui_state.export_dialog.open
        || ui_state.empty_export_alert_open
        || ui_state.share_dialog_open
        || ui_state.shortcuts_dialog_open;
    let mut jump_to_clip: Option<(u64, f64, bool)> = None;
    let mut open_credits_details = false;

    let area_resp = egui::Area::new(egui::Id::NULL.with("ed_pro_benefits_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .constrain(true)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_W, content_h), Sense::hover());
            ui.painter().add(egui::Shape::rect_filled(
                rect.translate(Vec2::new(0.0, 6.0)),
                CornerRadius::same(8),
                Color32::from_black_alpha(95),
            ));
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x42)),
                StrokeKind::Inside,
            );

            let il = rect.min.x + 16.0;
            let ir = rect.max.x - 16.0;
            let mut y = rect.min.y + 16.0;

            // Title (`benefits_of_cc_pro` -> `"Benefits of AlurStudio Pro"`)
            cleartype_text.paint_left_center_w(ui, Pos2::new(il, y + 9.0), "Benefits of AlurStudio Pro", 15.0, CtWeight::SemiBold, Color32::WHITE, bg);
            y += 26.0;

            // Subtitle: Pro badge + active status (`extra_ae5a532.qml:84-119`)
            ui.painter().image(
                editor_icons.pro_diamond.id(),
                Rect::from_min_size(Pos2::new(il, y + 1.0), Vec2::new(30.0, 12.0)),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(il + 36.0, y + 7.0),
                "Pro active  •  All subscription features unlocked",
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0xA4, 0xA4, 0xAC),
                bg,
            );
            y += 24.0;

            if usages.is_empty() {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(il, y + 8.0),
                    "Since you purchased Pro, you can enjoy all the",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xB4, 0xB4, 0xBC),
                    bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(il, y + 23.0),
                    "subscription features.",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xB4, 0xB4, 0xBC),
                    bg,
                );
                y += 40.0;

                for perk in [
                    "4K / 60fps Video Export & HEVC / AV1 Codecs",
                    "Optical Flow Frame Interpolation",
                    "AI Background Removal, Stabilize & Enhance",
                    "Voice Isolation, Noise Reduction & Loudness",
                ] {
                    let row = Rect::from_min_size(Pos2::new(il, y), Vec2::new(ir - il, 26.0));
                    let rbg = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
                    ui.painter().rect_filled(row, CornerRadius::same(4), rbg);
                    let ck = Pos2::new(row.min.x + 12.0, row.center().y);
                    ui.painter().line_segment([Pos2::new(ck.x - 3.5, ck.y), Pos2::new(ck.x - 1.0, ck.y + 2.5)], Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)));
                    ui.painter().line_segment([Pos2::new(ck.x - 1.0, ck.y + 2.5), Pos2::new(ck.x + 4.0, ck.y - 3.0)], Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)));
                    cleartype_text.paint_left_center_w(ui, Pos2::new(row.min.x + 26.0, row.center().y), perk, 11.0, CtWeight::Regular, Color32::from_rgb(0xE2, 0xE2, 0xE6), Color32::from_rgb(0x36, 0x36, 0x38));
                    y += 30.0;
                }
            } else {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(il, y + 8.0),
                    &format!("Pro features ({})", usages.len()),
                    12.0,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xA4, 0xA4, 0xAC),
                    bg,
                );
                y += 24.0;
                for (idx, item) in usages.iter().take(6).enumerate() {
                    let row = Rect::from_min_size(Pos2::new(il, y), Vec2::new(ir - il, 36.0));
                    let resp = ui.interact(row, egui::Id::NULL.with(("ed_pro_feat_row", idx, item.clip_id)), Sense::click());
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x40, 0x40, 0x44)
                    } else {
                        Color32::from_rgb(0x37, 0x37, 0x3A)
                    };
                    ui.painter().rect_filled(row, CornerRadius::same(4), rbg);
                    cleartype_text.paint_left_center_w(ui, Pos2::new(row.min.x + 12.0, row.center().y), item.feature_name, 11.0, CtWeight::SemiBold, Color32::WHITE, rbg);
                    let tc = crate::export_dialog::format_hms(item.start_secs);
                    cleartype_text.paint_left_center_w(ui, Pos2::new(row.max.x - 138.0, row.center().y), &tc, 11.0, CtWeight::Regular, Color32::from_rgb(0xA4, 0xA4, 0xAC), rbg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(row.max.x - 76.0, row.center().y),
                        "Locate >",
                        10.5,
                        CtWeight::Medium,
                        if resp.hovered() { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0xB8, 0xB8, 0xC0) },
                        rbg,
                    );
                    if resp.clicked() {
                        jump_to_clip = Some((item.clip_id, item.start_secs, item.is_audio));
                        close = true;
                    }
                    y += 42.0;
                }
            }

            // Footer strip linking to Credits details
            let foot_y = rect.max.y - 44.0;
            ui.painter().hline(il..=ir, foot_y, Stroke::new(1.0, divider_c));
            let cred_row = Rect::from_min_size(Pos2::new(rect.min.x, foot_y + 1.0), Vec2::new(POPUP_W, 43.0));
            let cres = ui.interact(cred_row, egui::Id::NULL.with("ed_pro_credits_link"), Sense::click());
            let cbg = if cres.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let h = Color32::from_rgb(0x3B, 0x3B, 0x3F);
                ui.painter().rect_filled(cred_row, CornerRadius::same(8), h);
                h
            } else {
                bg
            };
            ui.painter().image(editor_icons.credits_star.id(), Rect::from_center_size(Pos2::new(il + 6.0, cred_row.center().y), Vec2::splat(11.0)), uv, Color32::WHITE);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(il + 18.0, cred_row.center().y),
                &format!("Credits balance: {}", state.credits_balance),
                12.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE4),
                cbg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(ir - 54.0, cred_row.center().y),
                "Details >",
                11.0,
                CtWeight::Medium,
                rgb(EditorPalette::BRAND_CYAN),
                cbg,
            );
            if cres.clicked() {
                open_credits_details = true;
                close = true;
            }
        });

    let popup_rect = area_resp.response.rect;
    let clicked_outside = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !pro_rect.contains(p))
    });
    if let Some((clip_id, start_secs, is_audio)) = jump_to_clip {
        state.clear_media_selection();
        state.select_single_timeline_clip(clip_id);
        state.timeline_playhead_secs = start_secs.clamp(0.0, state.timeline_duration_secs());
        state.video_inspector_tab = if is_audio { VideoInspectorTab::Audio } else { VideoInspectorTab::Video };
        ui_state.timeline_seek_dirty = true;
    }
    if open_credits_details {
        ui_state.credits_usage_dialog_open = true;
    }
    if close || clicked_outside {
        ui_state.pro_popup_open = false;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show_title_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    brand_mark: Option<&egui::TextureHandle>,
    sidebar_icons: &SidebarIconTextures,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    is_maximized: bool,
    command: &mut Option<EditorCommand>,
) {
    let bg = rgb(EditorPalette::WINDOW_BG);
    let cy = rect.center().y.round();
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);

    // Background drag strip for moving / double-click maximizing the frameless window.
    let drag_resp = ui.interact(
        rect,
        egui::Id::NULL.with("editor_titlebar_drag"),
        Sense::click_and_drag(),
    );
    if drag_resp.double_clicked() {
        ui.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    // --- LEFT CLUSTER: AlurStudio logo + wordmark + `Menu v` button ---
    let left_x = (rect.min.x + 12.0).round();
    let logo_size = Vec2::new(16.0, 15.0);
    let logo_rect = Rect::from_min_size(
        Pos2::new(left_x, (cy - logo_size.y * 0.5).round()),
        logo_size,
    );
    let brand_fg = rgb(EditorPalette::TEXT_PRIMARY);
    if let Some(tex) = brand_mark {
        ui.painter().image(tex.id(), logo_rect, uv, brand_fg);
    } else {
        icons::draw_fallback_brand_mark(ui.painter(), logo_rect, brand_fg);
    }
    let wordmark_x = (logo_rect.max.x + 5.0).round();
    let wordmark_galley = ui.painter().layout_no_wrap(
        APP_NAME.to_owned(),
        FontId::new(12.5, FontFamily::Name(BRAND_FONT_FAMILY.into())),
        brand_fg,
    );
    let wordmark_w = wordmark_galley.size().x;
    ui.painter().text(
        Pos2::new(wordmark_x, cy),
        Align2::LEFT_CENTER,
        APP_NAME,
        FontId::new(12.5, FontFamily::Name(BRAND_FONT_FAMILY.into())),
        brand_fg,
    );

    // `Menu v` button (`MainWindowStyleTitleBar.qml`: height 22, min width 56, radius 4, fill `#333336`).
    let menu_x = (wordmark_x + wordmark_w + 14.0).round();
    let menu_rect = Rect::from_min_size(
        Pos2::new(menu_x, (cy - 11.0).round()),
        Vec2::new(56.0, 22.0),
    );
    let menu_resp = ui.interact(menu_rect, egui::Id::NULL.with("ed_menu_btn"), Sense::click());
    let menu_bg = if ui_state.menu_open || menu_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BUTTON_HOVER)
    } else {
        rgb(EditorPalette::BUTTON_BG)
    };
    ui.painter().rect_filled(menu_rect, CornerRadius::same(4), menu_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((menu_rect.min.x + 8.0).round(), cy),
        "Menu",
        11.0,
        CtWeight::SemiBold,
        rgb(EditorPalette::TEXT_PRIMARY),
        menu_bg,
    );
    let menu_arrow_tex = if ui_state.menu_open {
        &editor_icons.menu_arrow_up
    } else {
        &editor_icons.menu_arrow_down
    };
    ui.painter().image(
        menu_arrow_tex.id(),
        Rect::from_min_size(
            Pos2::new((menu_rect.max.x - 15.0).round(), (cy - 3.5).round()),
            Vec2::new(10.0, 7.0),
        ),
        uv,
        Color32::from_rgb(0xC8, 0xC8, 0xCE),
    );
    if menu_resp.clicked() {
        ui_state.menu_open = !ui_state.menu_open;
        ui_state.main_menu_submenu = None;
        ui_state.layout_menu_open = false;
    }

    let mut left_cluster_end_x = menu_rect.max.x;

    // Exact CapCut `10.1.0.4336` header status (`pc_auto_save_local`):
    // cyan `14×14` checkmark circle + `"Auto saved: HH:MM:SS"` directly right of `Menu v`.
    if let Some(saved_hms) = state.auto_saved_time.as_deref().filter(|s| !s.is_empty()) {
        let icon_r = 6.5_f32;
        let icon_cx = (menu_rect.max.x + 14.0 + icon_r).round();
        let icon_cy = cy.round();
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        ui.painter()
            .circle_filled(Pos2::new(icon_cx, icon_cy), icon_r, cyan);
        let check_stroke = Stroke::new(1.5, bg);
        ui.painter().line_segment(
            [
                Pos2::new(icon_cx - 3.0, icon_cy + 0.2),
                Pos2::new(icon_cx - 0.8, icon_cy + 2.4),
            ],
            check_stroke,
        );
        ui.painter().line_segment(
            [
                Pos2::new(icon_cx - 0.8, icon_cy + 2.4),
                Pos2::new(icon_cx + 3.2, icon_cy - 2.2),
            ],
            check_stroke,
        );

        let label = format!("Auto saved: {saved_hms}");
        let label_fg = Color32::from_rgb(0x94, 0x94, 0x9A);
        let label_x = (icon_cx + icon_r + 6.0).round();
        let label_w = cleartype_text.measure_width(
            ui,
            &label,
            11.5,
            CtWeight::Regular,
            label_fg,
            bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(label_x, cy),
            &label,
            11.5,
            CtWeight::Regular,
            label_fg,
            bg,
        );
        left_cluster_end_x = (label_x + label_w).ceil();
    }

    // --- RIGHT CLUSTER: [Layout v] [Shortcuts] [Pro] [+ 500] [Share] [Export] | [-] [□] [×] ---
    // Rendered before the center title so the title pill & rename box know exact collision-free bounds.
    // `WinTitleBarButtons.qml` + `LVWindow.qml`: `32×32`, `spacing: 0`, `radius: 6`, `rightMargin: 2` (1px inside border).
    let mut cursor_x = (rect.max.x - 2.0).round();

    // 1. Windows controls (`32×32`, `spacing: 0`, exact CapCut `WinTitleBarButtons.qml`).
    let win_btn_sz = 32.0;
    let win_top = (cy - win_btn_sz * 0.5).round();
    for (idx, control) in [
        WindowControlAction::Close,
        WindowControlAction::ToggleMaximize,
        WindowControlAction::Minimize,
    ]
    .into_iter()
    .enumerate()
    {
        let btn_rect = Rect::from_min_size(
            Pos2::new(cursor_x - win_btn_sz, win_top),
            Vec2::splat(win_btn_sz),
        );
        cursor_x = btn_rect.min.x;

        let resp = ui.interact(
            btn_rect,
            egui::Id::NULL.with(("ed_win_ctrl", idx)),
            Sense::click(),
        );
        let is_close = matches!(control, WindowControlAction::Close);
        if resp.is_pointer_button_down_on() {
            let fill = if is_close {
                Color32::from_rgb(0x45, 0x0B, 0x0B)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 230)
            };
            ui.painter().rect_filled(btn_rect, CornerRadius::same(6), fill);
        } else if resp.hovered() {
            let fill = if is_close {
                Color32::from_rgb(0xAE, 0x1C, 0x1C)
            } else {
                // `LVColor.Alpha9W` (`rgba(255,255,255,0.09)`) over `#1C1C1C` => `#303030`.
                Color32::from_rgba_unmultiplied(255, 255, 255, 23)
            };
            ui.painter().rect_filled(btn_rect, CornerRadius::same(6), fill);
        }
        let tex = match control {
            WindowControlAction::Minimize => &sidebar_icons.header_win_minimize,
            WindowControlAction::ToggleMaximize if is_maximized => &sidebar_icons.header_win_restore,
            WindowControlAction::ToggleMaximize => &sidebar_icons.header_win_maximize,
            WindowControlAction::Close => &sidebar_icons.header_win_close,
        };
        ui.painter().image(tex.id(), btn_rect, uv, Color32::WHITE);
        if resp.clicked() {
            match control {
                WindowControlAction::Minimize => ui.send_viewport_cmd(ViewportCommand::Minimized(true)),
                WindowControlAction::ToggleMaximize => {
                    ui.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized))
                }
                WindowControlAction::Close => *command = Some(EditorCommand::Quit),
            }
        }
    }

    // Subtle 1×12 vertical `SplitLine` (`MainWindowStyleTitleBar.qml` L1411, L2029) `16px` left of Minimize (`titleBarRightEdge` + margins).
    cursor_x -= 16.0;
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(cursor_x, (cy - 6.0).round()), Vec2::new(1.0, 12.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x38, 0x38, 0x3C),
    );
    cursor_x -= 8.0;

    // 2. Cyan `Export` button (`VEShellButton_primary`: `66×22`, `radius: 4`, `#00C1CD`, `20×20` icon).
    let export_w = 66.0;
    let export_rect = Rect::from_min_size(
        Pos2::new(cursor_x - export_w, (cy - 11.0).round()),
        Vec2::new(export_w, 22.0),
    );
    cursor_x = export_rect.min.x - 8.0;
    let export_resp = ui.interact(export_rect, egui::Id::NULL.with("ed_export_btn"), Sense::click());
    let export_bg = if export_resp.is_pointer_button_down_on() {
        rgb(EditorPalette::BRAND_CYAN_PRESSED)
    } else if export_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter().rect_filled(export_rect, CornerRadius::same(4), export_bg);
    ui.painter().image(
        editor_icons.export.id(),
        Rect::from_min_size(
            Pos2::new((export_rect.min.x + 4.0).round(), (cy - 10.0).round()),
            Vec2::splat(20.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((export_rect.min.x + 26.0).round(), (cy - 1.0).round()),
        "Export",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        export_bg,
    );
    if export_resp.hovered() && !ui_state.export_dialog.open {
        paint_instant_lv_tooltip(
            ui,
            Pos2::new(export_rect.center().x, export_rect.max.y),
            ui.ctx().content_rect(),
            "Export (Ctrl+E)",
            cleartype_text,
        );
    }
    if export_resp.clicked() {
        trigger_open_export_dialog(state, ui_state, now);
    }

    // 3. `Share` button (`CCReviewShareButton`: `62×22`, `radius: 4`, `Fill_Button_Level3` `#4F4F4F`, `20×20` icon).
    let share_w = 62.0;
    let share_rect = Rect::from_min_size(
        Pos2::new(cursor_x - share_w, (cy - 11.0).round()),
        Vec2::new(share_w, 22.0),
    );
    cursor_x = share_rect.min.x - 8.0;
    let share_resp = ui.interact(share_rect, egui::Id::NULL.with("ed_share_btn"), Sense::click());
    let share_bg = if share_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::TITLEBAR_PILL_HOVER)
    } else {
        rgb(EditorPalette::TITLEBAR_PILL_BG)
    };
    ui.painter().rect_filled(share_rect, CornerRadius::same(4), share_bg);
    ui.painter().image(
        editor_icons.share.id(),
        Rect::from_min_size(
            Pos2::new((share_rect.min.x + 4.0).round(), (cy - 10.0).round()),
            Vec2::splat(20.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((share_rect.min.x + 26.0).round(), (cy - 1.0).round()),
        "Share",
        11.0,
        CtWeight::Medium,
        Color32::WHITE,
        share_bg,
    );
    if share_resp.hovered() && !ui_state.share_dialog_open {
        paint_instant_lv_tooltip(
            ui,
            Pos2::new(share_rect.center().x, share_rect.max.y),
            ui.ctx().content_rect(),
            "Share for review",
            cleartype_text,
        );
    }
    if share_resp.clicked() {
        trigger_open_share_dialog(state, ui_state, now);
    }

    // 4. `+ 500` credits pill (`CreditsIconButton`: `49×22`, `radius: 6`, `Fill_Button_Level3` `#4F4F4F`).
    let credits_text = state.credits_balance.to_string();
    let credits_tw = cleartype_text.measure_width(
        ui,
        &credits_text,
        12.0,
        CtWeight::Medium,
        Color32::WHITE,
        rgb(EditorPalette::TITLEBAR_PILL_BG),
    );
    let credits_w = (12.0 + 12.0 + 3.0 + credits_tw).round().max(49.0);
    let credits_rect = Rect::from_min_size(
        Pos2::new(cursor_x - credits_w, (cy - 11.0).round()),
        Vec2::new(credits_w, 22.0),
    );
    cursor_x = credits_rect.min.x - 8.0;
    let credits_resp = ui.interact(credits_rect, egui::Id::NULL.with("ed_credits_btn"), Sense::click());
    let credits_hovered = credits_resp.hovered();
    let credits_bg = if credits_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::TITLEBAR_PILL_HOVER)
    } else {
        rgb(EditorPalette::TITLEBAR_PILL_BG)
    };
    ui.painter().rect_filled(credits_rect, CornerRadius::same(6), credits_bg);
    ui.painter().image(
        editor_icons.credits_star.id(),
        Rect::from_min_size(
            Pos2::new((credits_rect.min.x + 7.0).round(), (cy - 5.0).round()),
            Vec2::splat(10.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((credits_rect.min.x + 20.0).round(), cy),
        &credits_text,
        12.0,
        CtWeight::Medium,
        Color32::WHITE,
        credits_bg,
    );
    if credits_resp.clicked() {
        ui_state.credits_popup_open = false;
        ui_state.credits_popup_close_at = None;
        ui_state.pro_popup_open = false;
        ui_state.credits_usage_dialog_open = true;
    } else if credits_hovered
        && !ui_state.menu_open
        && !ui_state.layout_menu_open
        && !ui_state.pro_popup_open
        && !ui_state.export_dialog.open
        && !ui_state.share_dialog_open
        && !ui_state.shortcuts_dialog_open
        && !ui_state.credits_usage_dialog_open
    {
        ui_state.credits_popup_open = true;
        ui_state.credits_popup_close_at = None;
    }

    // 5. `Pro` subscribed pill (`MainTitleSubscribeView.qml` + `CCProRightListView`: `50×22`, `r=6`, `#4F4F4F`, `8 + 34 + 8`).
    let pro_w = 50.0;
    let pro_rect = Rect::from_min_size(
        Pos2::new(cursor_x - pro_w, (cy - 11.0).round()),
        Vec2::new(pro_w, 22.0),
    );
    cursor_x = pro_rect.min.x - 8.0;
    let pro_resp = ui.interact(pro_rect, egui::Id::NULL.with("ed_pro_btn"), Sense::click());
    let pro_bg = if pro_resp.hovered() || ui_state.pro_popup_open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::TITLEBAR_PILL_HOVER)
    } else {
        rgb(EditorPalette::TITLEBAR_PILL_BG)
    };
    ui.painter().rect_filled(pro_rect, CornerRadius::same(6), pro_bg);
    ui.painter().image(
        editor_icons.pro_diamond.id(),
        Rect::from_min_size(
            Pos2::new((pro_rect.min.x + 8.0).round(), (cy - 7.0).round()),
            Vec2::new(34.0, 14.0),
        ),
        uv,
        Color32::WHITE,
    );
    if pro_resp.clicked() {
        ui_state.pro_popup_open = !ui_state.pro_popup_open;
        ui_state.menu_open = false;
        ui_state.layout_menu_open = false;
        ui_state.credits_popup_open = false;
        ui_state.credits_popup_close_at = None;
    }

    // 6. Keyboard shortcuts icon (`ShortCutButton` in `MainWindowStyleTitleBar.qml` L2035: `btn_help.svg` `22×22` -> `18×14` visible).
    let sc_rect = Rect::from_min_size(
        Pos2::new(cursor_x - 22.0, (cy - 11.0).round()),
        Vec2::splat(22.0),
    );
    cursor_x = sc_rect.min.x - 8.0;
    let sc_resp = ui.interact(sc_rect, egui::Id::NULL.with("ed_shortcut_btn"), Sense::click());
    let sc_tint = if sc_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            sc_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
        Color32::from_rgb(0xE8, 0xE8, 0xEC)
    } else {
        Color32::WHITE
    };
    ui.painter().image(
        editor_icons.shortcut_keyboard.id(),
        sc_rect,
        uv,
        sc_tint,
    );
    if sc_resp.hovered() && !ui_state.shortcuts_dialog_open {
        paint_instant_lv_tooltip(
            ui,
            Pos2::new(sc_rect.center().x, sc_rect.max.y),
            ui.ctx().content_rect(),
            "Shortcuts",
            cleartype_text,
        );
    }
    if sc_resp.clicked() {
        ui_state.menu_open = false;
        ui_state.layout_menu_open = false;
        ui_state.pro_popup_open = false;
        ui_state.credits_popup_open = false;
        ui_state.shortcuts_draft = None;
        ui_state.shortcuts_dialog_open = true;
    }

    // 7. Layout switcher icon + dropdown chevron (`LayoutItem` in `MainWindowStyleTitleBar.qml` L1732, L1787, L1822):
    //    `Layout.preferredWidth: 30` (8px left of `ShortCutButton`), `layout_entry_btn.svg` `22×22` + `2px` + `arrow_down.svg` `12×7`.
    let layout_origin_x = (cursor_x - 30.0).round();
    let layout_rect = Rect::from_min_size(
        Pos2::new(layout_origin_x, (cy - 11.0).round()),
        Vec2::new(36.0, 22.0),
    );
    let layout_resp = ui.interact(layout_rect, egui::Id::NULL.with("ed_layout_btn"), Sense::click());
    if layout_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if !ui_state.layout_menu_open {
            ui.painter().rect_filled(
                layout_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            );
            paint_instant_lv_tooltip(
                ui,
                Pos2::new(layout_rect.center().x, layout_rect.max.y),
                ui.ctx().content_rect(),
                "Layout",
                cleartype_text,
            );
        }
    }
    // CapCut 9.9 keeps `layout_entry_btn.svg` in neutral `#949494` while the Layout menu is open,
    // brightening only on direct pointer hover; the chevron flips to `arrow_up.svg` (`#979797`).
    let layout_icon_tex = if layout_resp.hovered() && !ui_state.layout_menu_open {
        &editor_icons.layout_btn_active
    } else {
        &editor_icons.layout_btn
    };
    let layout_arrow_tex = if ui_state.layout_menu_open {
        &editor_icons.layout_arrow_up
    } else {
        &editor_icons.layout_arrow_down
    };
    ui.painter().image(
        layout_icon_tex.id(),
        Rect::from_min_size(
            Pos2::new(layout_origin_x, (cy - 11.0).round()),
            Vec2::splat(22.0),
        ),
        uv,
        Color32::WHITE,
    );
    ui.painter().image(
        layout_arrow_tex.id(),
        Rect::from_min_size(
            Pos2::new(layout_origin_x + 24.0, (cy - 3.5).round()),
            Vec2::new(12.0, 7.0),
        ),
        uv,
        Color32::WHITE,
    );
    if layout_resp.clicked() {
        ui_state.layout_menu_open = !ui_state.layout_menu_open;
        ui_state.menu_open = false;
        ui_state.pro_popup_open = false;
        ui_state.credits_popup_open = false;
    }

    // --- CENTER AREA: Editable project title (`1228`) ---
    // Uses exact collision-free bounds between the left cluster and right cluster, auto-growing
    // smoothly as the user types and left-align scrolling cleanly past `max_box_w` so the active
    // caret and newly typed characters are never clipped or hidden.
    let center_x = rect.center().x.round();
    let max_box_w = compute_titlebar_center_max_width(rect, left_cluster_end_x, layout_rect.min.x);
    if ui_state.editing_title {
        let title_font = FontId::new(11.5, FontFamily::Proportional);
        let draft_text_w = ui
            .painter()
            .layout_no_wrap(ui_state.title_draft.clone(), title_font.clone(), Color32::WHITE)
            .size()
            .x;
        let edit_w = compute_titlebar_edit_width(draft_text_w, max_box_w);
        let edit_rect = Rect::from_center_size(Pos2::new(center_x, cy), Vec2::new(edit_w, 24.0));
        ui.painter().rect(
            edit_rect,
            CornerRadius::same(4),
            Color32::from_rgb(0x1F, 0x1F, 0x23),
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let inner_rect = Rect::from_min_max(
            Pos2::new((edit_rect.min.x + 8.0).round(), (edit_rect.min.y + 2.0).round()),
            Pos2::new((edit_rect.max.x - 8.0).round(), (edit_rect.max.y - 2.0).round()),
        );
        let clip_rect = Rect::from_min_max(
            Pos2::new((edit_rect.min.x + 6.0).round(), edit_rect.min.y + 1.0),
            Pos2::new((edit_rect.max.x - 5.0).round(), edit_rect.max.y - 1.0),
        );
        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));
        child_ui.set_clip_rect(clip_rect);
        {
            let visuals = &mut child_ui.style_mut().visuals;
            visuals.extreme_bg_color = Color32::TRANSPARENT;
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 84);
            // `egui` uses `selection.stroke.color` as the foreground text color of selected glyphs.
            visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            visuals.text_cursor.stroke = Stroke::new(1.5, Color32::WHITE);
        }

        let te_id = egui::Id::NULL.with("ed_title_edit_input");
        if ui_state.title_edit_select_all {
            child_ui.memory_mut(|m| m.request_focus(te_id));
            let mut te_state = egui::text_edit::TextEditState::default();
            let char_len = ui_state.title_draft.chars().count();
            te_state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(char_len),
            )));
            te_state.store(child_ui.ctx(), te_id);
            ui_state.title_edit_select_all = false;
        }

        let te = egui::TextEdit::singleline(&mut ui_state.title_draft)
            .id(te_id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(inner_rect.width())
            .align(egui::Align2::LEFT_CENTER)
            .char_limit(120)
            .font(title_font)
            .text_color(Color32::WHITE);
        let resp = child_ui.add(te);
        if !resp.has_focus() {
            resp.request_focus();
        }

        let commit = ui.input(|i| i.key_pressed(egui::Key::Enter))
            || (ui.input(|i| i.pointer.primary_pressed())
                && ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| !edit_rect.contains(p)));
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if commit {
            if !state.rename_project(&ui_state.title_draft) {
                ui_state.show_toast("Project name cannot be empty", now);
            }
            ui_state.editing_title = false;
            ui_state.title_edit_select_all = false;
        } else if cancel {
            ui_state.editing_title = false;
            ui_state.title_edit_select_all = false;
        }
    } else {
        let max_label_w = (max_box_w - 16.0).max(48.0);
        let disp_name = text_yours_ui::fit_label_ellipsis(
            ui,
            cleartype_text,
            &state.details.name,
            11.5,
            CtWeight::SemiBold,
            rgb(EditorPalette::TEXT_PRIMARY),
            bg,
            max_label_w,
        );
        let is_truncated = disp_name != state.details.name;
        let disp_w = cleartype_text
            .measure_width(
                ui,
                &disp_name,
                11.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                bg,
            )
            .min(max_label_w);
        let pill_w = (disp_w + 16.0).clamp(40.0, max_box_w).round();
        let title_rect = Rect::from_center_size(Pos2::new(center_x, cy), Vec2::new(pill_w, 24.0));
        let title_resp =
            ui.interact(title_rect, egui::Id::NULL.with("ed_title_label"), Sense::click());
        let hovered = title_resp.hovered();
        let (title_fg, title_bg) = if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
            let hover_bg = Color32::from_rgb(0x2B, 0x2B, 0x30);
            ui.painter().rect(
                title_rect,
                CornerRadius::same(4),
                hover_bg,
                Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x4A)),
                StrokeKind::Inside,
            );
            (Color32::WHITE, hover_bg)
        } else {
            (rgb(EditorPalette::TEXT_PRIMARY), bg)
        };
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(center_x, cy),
            &disp_name,
            11.5,
            CtWeight::SemiBold,
            title_fg,
            title_bg,
        );
        if hovered
            && !ui_state.menu_open
            && !ui_state.layout_menu_open
            && !ui_state.pro_popup_open
            && !ui_state.credits_popup_open
        {
            let tip = if is_truncated {
                format!("{} (Click to rename)", state.details.name)
            } else {
                "Rename project".to_owned()
            };
            paint_instant_lv_tooltip(
                ui,
                Pos2::new(title_rect.center().x, title_rect.max.y),
                ui.ctx().content_rect(),
                &tip,
                cleartype_text,
            );
        }
        if title_resp.clicked() {
            ui_state.menu_open = false;
            ui_state.layout_menu_open = false;
            ui_state.pro_popup_open = false;
            ui_state.credits_popup_open = false;
            ui_state.editing_title = true;
            ui_state.title_draft = state.details.name.clone();
            ui_state.title_edit_select_all = true;
        }
    }

    // Popups anchored to titlebar buttons.
    if ui_state.menu_open {
        ui_state.credits_popup_open = false;
        ui_state.pro_popup_open = false;
        show_main_menu_popup(ui, menu_rect, state, ui_state, editor_icons, cleartype_text, command);
    }
    if ui_state.layout_menu_open {
        ui_state.credits_popup_open = false;
        ui_state.pro_popup_open = false;
        show_layout_menu_popup(ui, rect, layout_rect, state, ui_state, editor_icons, cleartype_text);
    }
    if ui_state.pro_popup_open {
        ui_state.credits_popup_open = false;
        show_pro_benefits_popup(ui, rect, pro_rect, state, ui_state, editor_icons, cleartype_text);
    }
    if ui_state.credits_popup_open {
        show_credits_popup(
            ui,
            rect,
            credits_rect,
            credits_hovered,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            now,
        );
    }
}

/// CapCut 10.0 `MainWindowStyleTitleBar.qml:2323-2621` hover Credits breakdown popover (`306px` wide,
/// `#2F2F2F` `Fill_Background_Level4`, `radius: 8`, `16px` margins/spacing, `200ms` close grace timer).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_credits_popup(
    ui: &egui::Ui,
    titlebar_rect: Rect,
    credits_rect: Rect,
    trigger_hovered: bool,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    const POPUP_W: f32 = 306.0;
    const MARGIN: f32 = 16.0;
    const SPACING: f32 = 16.0;
    const DIVIDER_H: f32 = 1.0;
    const USAGE_H: f32 = 48.0;
    const CLOSE_GRACE_SECS: f64 = 0.20;

    // Height: top margin(16) + "Credits left"(16) + 12px gap + balance row(32) + 16 + divider(1)
    // + 16 + "Credits by source"(15) + 16 + "Subscription credits"(18) + 16 + divider(1) + usage_h(48) = 227px.
    let popup_h = 227.0;
    let popup_x = (credits_rect.max.x - POPUP_W)
        .max(titlebar_rect.min.x + 8.0)
        .round();
    let popup_y = (credits_rect.max.y + 8.0).round();
    let popup_pos = Pos2::new(popup_x, popup_y);
    let bg = Color32::from_rgb(0x2F, 0x2F, 0x2F);
    let divider_col = Color32::from_rgb(0x36, 0x36, 0x36);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let credits_str = state.credits_balance.to_string();

    let mut close_now = ui.input(|i| i.key_pressed(egui::Key::Escape))
        || ui_state.export_dialog.open
        || ui_state.share_dialog_open
        || ui_state.shortcuts_dialog_open
        || ui_state.pro_popup_open
        || ui_state.credits_usage_dialog_open;

    let area_resp = egui::Area::new(egui::Id::NULL.with("ed_credits_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .show(ui.ctx(), |ui| {
            let (rect, _bg_resp) = ui.allocate_exact_size(Vec2::new(POPUP_W, popup_h), Sense::hover());
            ui.painter().add(egui::Shape::rect_filled(
                rect.translate(Vec2::new(0.0, 4.0)),
                CornerRadius::same(8),
                Color32::from_black_alpha(70),
            ));
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x40)),
                StrokeKind::Inside,
            );

            let inner_l = rect.min.x + MARGIN;
            let inner_r = rect.max.x - MARGIN;
            let mut y = rect.min.y + MARGIN;

            // 1. "Credits left" (`LVFont.SubtitleRegular12`, `#D4D4D4`).
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_l, (y + 8.0).round()),
                "Credits left",
                12.0,
                CtWeight::Regular,
                Color32::from_rgb(0xD4, 0xD4, 0xD4),
                bg,
            );
            y += 16.0 + (SPACING - 4.0);

            // 2. Balance row: `12×12` star + `28px` Medium balance + `"Upgrade"` cyan `LVButton` (`28px` h).
            let row_cy = (y + 16.0).round();
            ui.painter().image(
                editor_icons.credits_star.id(),
                Rect::from_min_size(Pos2::new(inner_l, row_cy - 6.0), Vec2::splat(12.0)),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_l + 15.0, row_cy),
                &credits_str,
                28.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                bg,
            );

            let upg_tw = cleartype_text.measure_width(
                ui,
                "Upgrade",
                12.0,
                CtWeight::Medium,
                Color32::WHITE,
                rgb(EditorPalette::BRAND_CYAN),
            );
            let upg_w = (upg_tw + 24.0).round().max(64.0);
            let upg_rect = Rect::from_min_size(
                Pos2::new((inner_r - upg_w).round(), (row_cy - 14.0).round()),
                Vec2::new(upg_w, 28.0),
            );
            let upg_resp = ui.interact(upg_rect, egui::Id::NULL.with("ed_credits_upgrade_btn"), Sense::click());
            let upg_bg = if upg_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(upg_rect, CornerRadius::same(6), upg_bg);
            cleartype_text.paint_center_w(
                ui,
                upg_rect.center(),
                "Upgrade",
                12.0,
                CtWeight::Medium,
                Color32::WHITE,
                upg_bg,
            );
            if upg_resp.clicked() {
                close_now = true;
                ui_state.pro_popup_open = true;
            }

            y += 32.0 + SPACING;

            // 3. Divider 1 (`1px #363636`).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(inner_l, y), Vec2::new(inner_r - inner_l, DIVIDER_H)),
                CornerRadius::ZERO,
                divider_col,
            );
            y += DIVIDER_H + SPACING;

            // 4. "Credits by source" (`#909090`).
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_l, (y + 7.5).round()),
                "Credits by source",
                12.0,
                CtWeight::Regular,
                Color32::from_rgb(0x90, 0x90, 0x90),
                bg,
            );
            y += 15.0 + SPACING;

            // 5. "Subscription credits" (`LVFont.SubtitleMedium14`, `#E0E0E0`) + balance on right.
            let sub_cy = (y + 9.0).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_l, sub_cy),
                "Subscription credits",
                14.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                bg,
            );
            let sub_amt_w = cleartype_text.measure_width(
                ui,
                &credits_str,
                14.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((inner_r - sub_amt_w).round(), sub_cy),
                &credits_str,
                14.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                bg,
            );
            y += 18.0 + SPACING;

            // 6. Divider 2 (`1px #363636`).
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(inner_l, y), Vec2::new(inner_r - inner_l, DIVIDER_H)),
                CornerRadius::ZERO,
                divider_col,
            );
            y += DIVIDER_H;

            // 7. Full-bleed "Usage details" row (`height: 48`, hover `#3B3B3B`, `radius: 8`).
            let usage_rect = Rect::from_min_size(Pos2::new(rect.min.x, y), Vec2::new(POPUP_W, USAGE_H));
            let usage_resp = ui.interact(usage_rect, egui::Id::NULL.with("ed_credits_usage_btn"), Sense::click());
            let usage_bg = if usage_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let hbg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
                ui.painter().rect_filled(usage_rect, CornerRadius::same(8), hbg);
                hbg
            } else {
                bg
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_l, usage_rect.center().y.round()),
                "Usage details",
                14.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                usage_bg,
            );
            ui.painter().image(
                editor_icons.menu_sub_arrow.id(),
                Rect::from_center_size(
                    Pos2::new((rect.max.x - 20.0 - 4.0).round(), usage_rect.center().y.round()),
                    Vec2::new(7.0, 11.0),
                ),
                uv,
                Color32::from_rgb(0xD4, 0xD4, 0xD4),
            );
            if usage_resp.clicked() {
                close_now = true;
                ui_state.credits_usage_dialog_open = true;
            }
        });

    let popup_rect = area_resp.response.rect;
    let pointer_in_popup = ui
        .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
        .is_some_and(|p| popup_rect.contains(p));

    if close_now {
        ui_state.credits_popup_open = false;
        ui_state.credits_popup_close_at = None;
    } else if trigger_hovered || pointer_in_popup {
        ui_state.credits_popup_close_at = None;
    } else {
        let close_at = *ui_state
            .credits_popup_close_at
            .get_or_insert(now + CLOSE_GRACE_SECS);
        if now >= close_at {
            ui_state.credits_popup_open = false;
            ui_state.credits_popup_close_at = None;
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64((close_at - now).max(0.01)));
        }
    }
}

pub(super) fn show_main_menu_popup(
    ui: &egui::Ui,
    anchor: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    command: &mut Option<EditorCommand>,
) {
    const MENU_W: f32 = 150.0;
    const ROW_H: f32 = 27.0;
    const ITEMS: &[(&str, bool)] = &[
        ("File", true),
        ("Edit", true),
        ("Layout", true),
        ("More", true),
        ("Help", true),
        ("Account", true),
        ("Settings", false),
        ("Back to home page", false),
        ("Quit", false),
    ];
    let menu_h = 8.0 + (ITEMS.len() as f32) * ROW_H;
    let popup_pos = Pos2::new(anchor.min.x.round(), (anchor.max.y + 4.0).round());
    let popup_rect = Rect::from_min_size(popup_pos, Vec2::new(MENU_W, menu_h));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close = false;
    let mut submenu_rect: Option<Rect> = None;

    egui::Area::new(egui::Id::NULL.with("ed_main_menu_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            paint_lv_menu_surface(ui.painter(), rect, 8);

            let mut y = rect.min.y + 4.0;
            for (idx, &(label, has_sub)) in ITEMS.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, y),
                    Vec2::new(rect.width() - 8.0, ROW_H),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_mm_row", idx)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    if ui_state.main_menu_submenu != Some(idx) {
                        ui_state.main_menu_import_open = false;
                    }
                    ui_state.main_menu_submenu = has_sub.then_some(idx);
                }
                let active_sub = has_sub && ui_state.main_menu_submenu == Some(idx);
                let rbg = if resp.hovered() || active_sub {
                    let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                    ui.painter().rect_filled(row, CornerRadius::same(4), h);
                    h
                } else {
                    menu_bg
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row.min.x + 8.0, row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    rbg,
                );
                if has_sub {
                    ui.painter().image(
                        editor_icons.menu_sub_arrow.id(),
                        Rect::from_min_size(
                            Pos2::new((row.max.x - 14.0).round(), (row.center().y - 6.0).round()),
                            Vec2::new(8.0, 12.0),
                        ),
                        uv,
                        Color32::from_rgb(0xCC, 0xCC, 0xCC),
                    );
                }
                if resp.clicked() && !has_sub {
                    match label {
                        "Settings" => ui_state.modify_dialog_open = true,
                        "Back to home page" => *command = Some(EditorCommand::BackToHome),
                        "Quit" => *command = Some(EditorCommand::Quit),
                        _ => {}
                    }
                    close = true;
                }
                y += ROW_H;
            }
        });

    let mut import_rect: Option<Rect> = None;
    if let Some(sub_idx) = ui_state.main_menu_submenu {
        // `(label, shortcut, has_nested_submenu)`
        let sub_items: &[(&str, &str, bool)] = match sub_idx {
            0 => &[
                ("New project", "", false),
                ("New timeline", "", false),
                ("Import", "", true),
                ("Export", "", false),
            ],
            1 => &[
                ("Undo", "", false),
                ("Recovery", "", false),
                ("Copy", "", false),
                ("Cut", "", false),
                ("Paste", "", false),
                ("Delete", "", false),
            ],
            2 => &[
                ("Default", "", false),
                ("Media", "", false),
                ("Generative", "", false),
                ("Attributes", "", false),
                ("Vertical", "", false),
                ("Reset current layout", "", false),
            ],
            3 => &[
                ("Terms of Service", "", false),
                ("Privacy Policy", "", false),
                ("Third-party copyright", "", false),
                ("Environment Testing", "", false),
                ("Version:9.9.0", "", false),
            ],
            4 => &[
                ("Feedback", "", false),
                ("Shortcuts", "", false),
                ("Walkthrough", "", false),
                ("About", "", false),
            ],
            5 => &[("Delete account", "", false)],
            _ => &[],
        };
        if !sub_items.is_empty() {
            let sub_w = match sub_idx {
                0 => 128.0,
                1 => 100.0,
                2 => 168.0,
                3 => 155.0,
                4 => 111.0,
                5 => 122.0,
                _ => 164.0,
            };
            let sub_h = if sub_idx == 2 {
                179.0
            } else {
                8.0 + (sub_items.len() as f32) * ROW_H
            };
            let sub_pos = Pos2::new(
                (popup_rect.max.x + 1.0).round(),
                (popup_rect.min.y + (sub_idx as f32) * ROW_H).round(),
            );
            let srect = Rect::from_min_size(sub_pos, Vec2::new(sub_w, sub_h));
            submenu_rect = Some(srect);
            egui::Area::new(egui::Id::NULL.with("ed_main_menu_submenu"))
                .order(egui::Order::Foreground)
                .fixed_pos(sub_pos)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (rect, _) = ui.allocate_exact_size(srect.size(), Sense::hover());
                    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                    paint_lv_menu_surface(ui.painter(), rect, 8);
                    let mut sy = rect.min.y + if sub_idx == 2 { 2.0 } else { 4.0 };
                    for (s_idx, &(s_label, s_short, s_has_sub)) in sub_items.iter().enumerate() {
                        if sub_idx == 2 && s_idx == 4 {
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(rect.min.x + 8.0, (sy + 3.0).round()),
                                    Vec2::new(rect.width() - 16.0, 1.0),
                                ),
                                CornerRadius::ZERO,
                                Color32::from_rgb(0x3D, 0x3D, 0x42),
                            );
                            sy += 7.0;
                        }
                        let row_h = if sub_idx == 2 { 28.0 } else { ROW_H };
                        let s_enabled = !((sub_idx == 1 && s_idx > 0) || sub_idx == 5);
                        let srow = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, sy),
                            Vec2::new(rect.width() - 8.0, row_h),
                        );
                        let sresp = ui.interact(
                            srow,
                            egui::Id::NULL.with(("ed_mm_sub", sub_idx, s_idx)),
                            if s_enabled { Sense::click() } else { Sense::hover() },
                        );
                        if sresp.hovered() && s_enabled {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            if sub_idx == 0 {
                                ui_state.main_menu_import_open = s_has_sub;
                            }
                        }
                        let import_active = sub_idx == 0 && s_has_sub && ui_state.main_menu_import_open;
                        let rbg = if (sresp.hovered() && s_enabled) || import_active {
                            let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                            ui.painter().rect_filled(srow, CornerRadius::same(4), h);
                            h
                        } else {
                            menu_bg
                        };
                        if sub_idx == 2 {
                            let checked = matches!(
                                (s_idx, state.layout_mode),
                                (0, EditorLayoutMode::Default)
                                    | (1, EditorLayoutMode::Media)
                                    | (2, EditorLayoutMode::Generative)
                                    | (3, EditorLayoutMode::Attributes)
                                    | (4, EditorLayoutMode::Vertical)
                            );
                            if checked {
                                ui.painter().image(
                                    editor_icons.menu_check_cyan.id(),
                                    Rect::from_min_size(
                                        Pos2::new(rect.min.x + 4.0, (srow.center().y - 14.0).round()),
                                        Vec2::splat(28.0),
                                    ),
                                    uv,
                                    Color32::WHITE,
                                );
                            }
                        }
                        let label_fg = if s_enabled {
                            rgb(EditorPalette::TEXT_PRIMARY)
                        } else {
                            Color32::from_rgb(0x68, 0x68, 0x6C)
                        };
                        let text_x = if sub_idx == 2 {
                            rect.min.x + 34.0
                        } else {
                            srow.min.x + 8.0
                        };
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(text_x, srow.center().y.round()),
                            s_label,
                            11.5,
                            CtWeight::Regular,
                            label_fg,
                            rbg,
                        );
                        if s_has_sub {
                            ui.painter().image(
                                editor_icons.menu_sub_arrow.id(),
                                Rect::from_min_size(
                                    Pos2::new((srow.max.x - 14.0).round(), (srow.center().y - 6.0).round()),
                                    Vec2::new(8.0, 12.0),
                                ),
                                uv,
                                Color32::from_rgb(0xCC, 0xCC, 0xCC),
                            );
                        } else if !s_short.is_empty() {
                            let sw = cleartype_text.measure_width(
                                ui,
                                s_short,
                                10.5,
                                CtWeight::Regular,
                                rgb(EditorPalette::TEXT_MUTED),
                                rbg,
                            );
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new((srow.max.x - 10.0 - sw).round(), srow.center().y.round()),
                                s_short,
                                10.5,
                                CtWeight::Regular,
                                rgb(EditorPalette::TEXT_MUTED),
                                rbg,
                            );
                        }
                        if sresp.clicked() && !s_has_sub {
                            let menu_now = ui.input(|i| i.time);
                            match (sub_idx, s_label) {
                                (0, "New project") => *command = Some(EditorCommand::NewProject),
                                (0, "Export") => trigger_open_export_dialog(state, ui_state, menu_now),
                                (2, "Default") => state.layout_mode = EditorLayoutMode::Default,
                                (2, "Media") => state.layout_mode = EditorLayoutMode::Media,
                                (2, "Generative") => state.layout_mode = EditorLayoutMode::Generative,
                                (2, "Attributes") => state.layout_mode = EditorLayoutMode::Attributes,
                                (2, "Vertical") => state.layout_mode = EditorLayoutMode::Vertical,
                                (2, "Reset current layout") => {
                                    state.reset_current_layout();
                                    ui_state.show_toast("Layout reset to default", menu_now);
                                }
                                (3, "Project settings") => ui_state.modify_dialog_open = true,
                                (4, "Shortcuts") => {
                                    ui_state.shortcuts_draft = None;
                                    ui_state.shortcuts_dialog_open = true;
                                }
                                _ => {}
                            }
                            close = true;
                        }
                        sy += row_h;
                    }
                });

            if sub_idx == 0 && ui_state.main_menu_import_open {
                let imp_items: &[&str] = &["Media", "Timeline"];
                let imp_pos = Pos2::new(
                    (srect.max.x + 1.0).round(),
                    (srect.min.y + 2.0 * ROW_H).round(),
                );
                let irect = Rect::from_min_size(
                    imp_pos,
                    Vec2::new(96.0, 8.0 + (imp_items.len() as f32) * ROW_H),
                );
                import_rect = Some(irect);
                egui::Area::new(egui::Id::NULL.with("ed_main_menu_import_sub"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(imp_pos)
                    .interactable(true)
                    .show(ui.ctx(), |ui| {
                        let (rect, _) = ui.allocate_exact_size(irect.size(), Sense::hover());
                        let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                        paint_lv_menu_surface(ui.painter(), rect, 8);
                        let mut iy = rect.min.y + 4.0;
                        for (i_idx, &i_label) in imp_items.iter().enumerate() {
                            let irow = Rect::from_min_size(
                                Pos2::new(rect.min.x + 4.0, iy),
                                Vec2::new(rect.width() - 8.0, ROW_H),
                            );
                            let iresp = ui.interact(
                                irow,
                                egui::Id::NULL.with(("ed_mm_imp", i_idx)),
                                Sense::click(),
                            );
                            let rbg = if iresp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                                ui.painter().rect_filled(irow, CornerRadius::same(4), h);
                                h
                            } else {
                                menu_bg
                            };
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(irow.min.x + 8.0, irow.center().y.round()),
                                i_label,
                                11.5,
                                CtWeight::Regular,
                                rgb(EditorPalette::TEXT_PRIMARY),
                                rbg,
                            );
                            if iresp.clicked() {
                                if i_label == "Media" {
                                    let tx = ui_state.media_import_sender();
                                    let existing_keys = state.imported_media_path_keys();
                                    media_import::open_media_file_dialog_async(
                                        tx,
                                        ui.ctx().clone(),
                                        existing_keys,
                                    );
                                }
                                close = true;
                            }
                            iy += ROW_H;
                        }
                    });
            }
        }
    }

    if ui.input(|i| {
        i.pointer.interact_pos().is_some_and(|p| {
            popup_rect.contains(p)
                || submenu_rect.is_some_and(|sr| sr.contains(p))
                || import_rect.is_some_and(|ir| ir.contains(p))
        })
    }) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer.interact_pos().is_some_and(|p| {
                !popup_rect.contains(p)
                    && !anchor.contains(p)
                    && submenu_rect.is_none_or(|sr| !sr.contains(p))
                    && import_rect.is_none_or(|ir| !ir.contains(p))
            })
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.menu_open = false;
        ui_state.main_menu_submenu = None;
        ui_state.main_menu_import_open = false;
    }
}

/// CapCut 9.9 `Layout` dropdown menu (`LVMenu.qml` + `LVCheckableMenuItem.qml`):
/// `168×179`, `#303030`, `r=8`, `Default / Media / Generative / Attributes | ✓ Vertical / Reset current layout`.
pub(super) fn show_layout_menu_popup(
    ui: &egui::Ui,
    titlebar_rect: Rect,
    anchor: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let popup_size = Vec2::new(168.0, 179.0);
    // Align the 34px text column directly underneath the left edge of the Layout icon (matches CapCut 9.9).
    let popup_x = (anchor.min.x - 34.0)
        .clamp(titlebar_rect.min.x + 6.0, (titlebar_rect.max.x - popup_size.x - 6.0).max(6.0))
        .round();
    let popup_pos = Pos2::new(popup_x, (titlebar_rect.max.y - 1.0).round());
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_layout_menu_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            paint_lv_menu_surface(ui.painter(), rect, 8);

            let mut y = rect.min.y + 2.0;

            let paint_option = |ui: &mut egui::Ui,
                                ct: &mut ClearTypeTextCache,
                                id_salt: &str,
                                y: f32,
                                label: &str,
                                checked: bool| -> bool {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, y),
                    Vec2::new(rect.width() - 8.0, 28.0),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(id_salt), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let h = Color32::from_rgb(0x3E, 0x3E, 0x42);
                    ui.painter().rect_filled(row, CornerRadius::same(4), h);
                    h
                } else {
                    menu_bg
                };
                if checked {
                    ui.painter().image(
                        editor_icons.menu_check_cyan.id(),
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (row.center().y - 14.0).round()),
                            Vec2::splat(28.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                }
                ct.paint_left_center_w(
                    ui,
                    Pos2::new(rect.min.x + 34.0, row.center().y.round()),
                    label,
                    12.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    rbg,
                );
                resp.clicked()
            };

            // Top 4 presets: Default, Media, Generative, Attributes.
            for mode in EditorLayoutMode::TOP_GROUP {
                if paint_option(
                    ui,
                    cleartype_text,
                    mode.label(),
                    y,
                    mode.label(),
                    state.layout_mode == mode,
                ) {
                    state.layout_mode = mode;
                    if mode == EditorLayoutMode::Generative {
                        state.expanded_groups[MediaTreeGroup::Generate as usize] = true;
                    }
                    close = true;
                }
                y += 28.0;
            }

            // 1px horizontal divider (`#404040` at y = top + 117px, inset 6px).
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, (y + 2.0).round()),
                    Vec2::new(rect.width() - 12.0, 1.0),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(0x40, 0x40, 0x40),
            );
            y += 5.0;

            // `Vertical` preset (checked with cyan `#00C1CD` checkmark by default).
            if paint_option(
                ui,
                cleartype_text,
                "Vertical",
                y,
                EditorLayoutMode::Vertical.label(),
                state.layout_mode == EditorLayoutMode::Vertical,
            ) {
                state.layout_mode = EditorLayoutMode::Vertical;
                close = true;
            }
            y += 28.0;

            // `Reset current layout` action.
            if paint_option(ui, cleartype_text, "Reset current layout", y, "Reset current layout", false) {
                state.reset_current_layout();
                ui_state.show_toast("Current layout reset", now);
                close = true;
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.layout_menu_open = false;
    }
}

/// Exact CapCut 10.0 `en.po` toast for `pc_values_need_to_be_multiples_of_two`
/// (`ProjectConfigDialog.qml:40`, `ProjectAttrConfigSubView.qml:727`).
pub(super) const CUSTOM_RATIO_EVEN_TOAST: &str =
    "Value of length and width needs to be multiples of 2";

/// Layout geometry for CapCut 10.0 `ProjectAttrConfigSubView.qml:509-687` (`customRatio` row:
/// `width: 85` left box + centered `"x"` + `width: 85` right box, `height: 22`, `8px` below `Resolution`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ProjectSettingsCustomRowLayout {
    pub(super) width_rect: Rect,
    pub(super) x_center: Pos2,
    pub(super) height_rect: Rect,
}

#[must_use]
pub(super) fn compute_project_settings_custom_row_layout(
    val_x: f32,
    val_w: f32,
    row_y: f32,
) -> ProjectSettingsCustomRowLayout {
    const BOX_W: f32 = 85.0; // `ProjectAttrConfigSubView.qml:526, 615` (`ratioWidth`/`ratioHeight`)
    const BOX_H: f32 = 22.0; // `ProjectAttrConfigSubView.qml:512` (`customRatio.height: 22`)
    let width_rect = Rect::from_min_size(Pos2::new(val_x, row_y), Vec2::new(BOX_W, BOX_H));
    let height_rect = Rect::from_min_size(
        Pos2::new((val_x + val_w - BOX_W).round(), row_y),
        Vec2::new(BOX_W, BOX_H),
    );
    let x_center = Pos2::new((val_x + val_w * 0.5).round(), (row_y + BOX_H * 0.5).round());
    ProjectSettingsCustomRowLayout {
        width_rect,
        x_center,
        height_rect,
    }
}

/// Filters live keystrokes in `ProjectAttrConfigSubView.qml:562-588, 650-676` (`IntValidator`
/// `0..=10000`, clamping live values `> maxRatioValue()` (`4096`) to `"4096"`).
pub(super) fn sanitize_custom_ratio_input_live(text: &mut String) {
    text.retain(|c| c.is_ascii_digit());
    if text.len() > 5 {
        text.truncate(5);
    }
    if let Ok(n) = text.parse::<u32>() {
        if n > ProjectDetails::CUSTOM_RATIO_MAX {
            *text = ProjectDetails::CUSTOM_RATIO_MAX.to_string();
        }
    }
}

/// Exact CapCut 10.0 `ProjectAttrConfigSubView.qml:711-730` (`checkInput(strNum)`):
/// clamps to `64..=4096` and rounds odd integers up to the next multiple of 2 (`n + 2 - (n % 2)`).
/// Returns `(normalized_px, normalized_string, was_odd)`.
#[must_use]
pub(super) fn validate_custom_ratio_dimension(raw: &str) -> (u32, String, bool) {
    let min_v = ProjectDetails::CUSTOM_RATIO_MIN;
    let max_v = ProjectDetails::CUSTOM_RATIO_MAX;
    let n = raw.trim().parse::<u32>().unwrap_or(0);
    if n < min_v {
        return (min_v, min_v.to_string(), false);
    }
    if n > max_v {
        return (max_v, max_v.to_string(), false);
    }
    if n % 2 != 0 {
        let even = (n + 1).min(max_v);
        return (even, even.to_string(), true);
    }
    (n, n.to_string(), false)
}

/// Interactive `Project settings` modal dialog (`ProjectConfigDialog.qml`).
pub(super) fn show_modify_dialog(
    ui: &egui::Ui,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let draft = ui_state
        .modify_draft
        .get_or_insert_with(|| ModifyDialogDraft::from_workspace_state(state));

    // Modal scrim backdrop (blocks hover/clicks on underlying editor panels).
    egui::Area::new(egui::Id::NULL.with("ed_modify_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(window_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (scrim_rect, _) = ui.allocate_exact_size(window_rect.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                scrim_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 125),
            );
        });
    let show_custom_ratio = draft.tab == 0 && draft.resolution == "Custom";
    let dlg_h = if draft.tab == 0 {
        if show_custom_ratio { 648.0 } else { 616.0 }
    } else {
        252.0
    };
    let dlg_size = Vec2::new(512.0, dlg_h);
    let dlg_pos = Pos2::new(
        (window_rect.center().x - dlg_size.x * 0.5).round(),
        (window_rect.center().y - dlg_size.y * 0.5).round(),
    );
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let mut save = draft.open_combo.is_none() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut custom_odd_toast = false;
    let mut pending_tab: Option<usize> = None;
    let mut toggle_proxy = false;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut hovered_tip: Option<(Pos2, &'static str)> = None;
    let mut active_combo_popup: Option<(&'static str, Rect, &[&'static str])> = None;

    egui::Area::new(egui::Id::NULL.with("ed_modify_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(dlg_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (dlg_rect, _) = ui.allocate_exact_size(dlg_size, Sense::click_and_drag());
            let bg = Color32::from_rgb(0x22, 0x22, 0x24);
            let card_bg = Color32::from_rgb(0x19, 0x19, 0x1B);
            let field_bg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
            let muted_fg = Color32::from_rgb(0x98, 0x98, 0x9E);
            let header_fg = Color32::from_rgb(0x7E, 0x7E, 0x84);
            let text_fg = rgb(EditorPalette::TEXT_PRIMARY);
            let cyan = rgb(EditorPalette::BRAND_CYAN);

            let shadow = egui::Shadow {
                offset: [0, 8],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 115),
            };
            ui.painter().add(shadow.as_shape(dlg_rect, CornerRadius::same(10)));
            ui.painter().rect(
                dlg_rect,
                CornerRadius::same(10),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x38)),
                StrokeKind::Inside,
            );

            // Title bar ("Project settings" + subtle divider).
            let title_y = (dlg_rect.min.y + 20.0).round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((dlg_rect.min.x + 18.0).round(), title_y),
                "Project settings",
                12.5,
                CtWeight::SemiBold,
                text_fg,
                bg,
            );
            ui.painter().hline(
                dlg_rect.min.x..=dlg_rect.max.x,
                (dlg_rect.min.y + 38.0).round(),
                Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x30)),
            );

            // Segmented tab strip (`Details` | `Performance`).
            let tab_outer = Rect::from_min_size(
                Pos2::new(dlg_rect.min.x + 16.0, dlg_rect.min.y + 48.0),
                Vec2::new(dlg_rect.width() - 32.0, 26.0),
            );
            let tab_track_bg = Color32::from_rgb(0x18, 0x18, 0x1A);
            ui.painter().rect_filled(tab_outer, CornerRadius::same(6), tab_track_bg);
            let half_w = (tab_outer.width() - 4.0) * 0.5;
            for (t_idx, t_label) in ["Details", "Performance"].into_iter().enumerate() {
                let trect = Rect::from_min_size(
                    Pos2::new(tab_outer.min.x + 2.0 + (t_idx as f32) * half_w, tab_outer.min.y + 2.0),
                    Vec2::new(half_w, tab_outer.height() - 4.0),
                );
                let tresp = ui.interact(trect, egui::Id::NULL.with(("ed_ps_tab", t_idx)), Sense::click());
                if tresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if tresp.clicked() {
                    pending_tab = Some(t_idx);
                    draft.open_combo = None;
                }
                let active = draft.tab == t_idx;
                let tbg = if active {
                    let pill = Color32::from_rgb(0x38, 0x38, 0x3C);
                    ui.painter().rect_filled(trect, CornerRadius::same(4), pill);
                    pill
                } else {
                    tab_track_bg
                };
                let tfg = if active { text_fg } else { Color32::from_rgb(0xB4, 0xB4, 0xBC) };
                cleartype_text.paint_center_w(
                    ui,
                    trect.center().round(),
                    t_label,
                    11.5,
                    if active { CtWeight::Medium } else { CtWeight::Regular },
                    tfg,
                    tbg,
                );
            }

            // Inner `#19191B` content card (`radius: 8`).
            let card_rect = Rect::from_min_max(
                Pos2::new(dlg_rect.min.x + 16.0, tab_outer.max.y + 14.0),
                Pos2::new(dlg_rect.max.x - 16.0, dlg_rect.max.y - 58.0),
            );
            ui.painter().rect_filled(card_rect, CornerRadius::same(8), card_bg);

            let label_x = (card_rect.min.x + 22.0).round();
            let val_x = (card_rect.min.x + 180.0).round();
            let val_w = (card_rect.max.x - 22.0 - val_x).max(160.0);

            let paint_combo = |ui: &egui::Ui,
                               ct: &mut ClearTypeTextCache,
                               id_key: &'static str,
                               y: f32,
                               val: &str,
                               is_open: bool|
             -> (Rect, bool) {
                let r = Rect::from_min_size(Pos2::new(val_x, y), Vec2::new(val_w, 24.0));
                let resp = ui.interact(r, egui::Id::NULL.with(("ed_ps_cmb", id_key)), Sense::click());
                let bg_c = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x33, 0x33, 0x37)
                } else {
                    field_bg
                };
                ui.painter().rect_filled(r, CornerRadius::same(4), bg_c);
                ct.paint_left_center_w(
                    ui,
                    Pos2::new(r.min.x + 10.0, r.center().y.round()),
                    val,
                    11.5,
                    CtWeight::Regular,
                    text_fg,
                    bg_c,
                );
                let arrow_tex = if is_open {
                    editor_icons.menu_arrow_up.id()
                } else {
                    editor_icons.menu_arrow_down.id()
                };
                ui.painter().image(
                    arrow_tex,
                    Rect::from_min_size(Pos2::new(r.max.x - 18.0, (r.center().y - 3.5).round()), Vec2::new(10.0, 7.0)),
                    uv,
                    Color32::from_rgb(0xC8, 0xC8, 0xCE),
                );
                (r, resp.clicked())
            };

            let paint_switch = |ui: &egui::Ui, id_key: &str, pos: Pos2, on: bool| -> bool {
                let r = Rect::from_min_size(pos, Vec2::new(36.0, 16.0));
                let resp = ui.interact(r, egui::Id::NULL.with(id_key), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let track = if on {
                    cyan
                } else {
                    Color32::from_rgb(0x42, 0x42, 0x46)
                };
                ui.painter().rect_filled(r, CornerRadius::same(8), track);
                let knob_x = if on { r.max.x - 8.0 } else { r.min.x + 8.0 };
                ui.painter().circle_filled(Pos2::new(knob_x, r.center().y), 5.5, Color32::WHITE);
                resp.clicked()
            };

            // Precompute `Save` button rect so `width`/`height` focus loss on direct `Save` click
            // defers validation to `Save` (`ProjectAttrConfigSubView.qml:567`: prevents `lost_focus`
            // from normalizing on pointer-down and letting `Save` close on pointer-up).
            let btn_y = dlg_rect.max.y - 44.0;
            let btn_w = ((dlg_rect.width() - 32.0 - 8.0) * 0.5).floor();
            let save_rect = Rect::from_min_size(
                Pos2::new(dlg_rect.min.x + 16.0, btn_y),
                Vec2::new(btn_w, 28.0),
            );
            let cancel_rect = Rect::from_min_size(
                Pos2::new(save_rect.max.x + 8.0, btn_y),
                Vec2::new(btn_w, 28.0),
            );
            let pointer_on_save = ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|p| save_rect.contains(p))
            });

            if draft.tab == 0 {
                let mut y = card_rect.min.y + 20.0;
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Details", 11.5, CtWeight::Regular, header_fg, card_bg);
                y += 30.0;

                // Name
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Name", 11.5, CtWeight::Regular, text_fg, card_bg);
                let name_box = Rect::from_min_size(Pos2::new(val_x, y), Vec2::new(val_w, 24.0));
                ui.painter().rect_filled(name_box, CornerRadius::same(4), field_bg);
                let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(name_box.shrink2(Vec2::new(8.0, 3.0))));
                child_ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .frame(egui::Frame::NONE)
                        .font(FontId::new(11.5, FontFamily::Proportional))
                        .text_color(text_fg),
                );
                y += 38.0;

                // Save to
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 7.0), "Save to", 11.5, CtWeight::Regular, text_fg, card_bg);
                let full_path = state.details.full_path();
                let path_lines = wrap_text_lines(ui, cleartype_text, &full_path, 11.0, val_w, muted_fg, card_bg);
                for (li, line) in path_lines.iter().take(2).enumerate() {
                    cleartype_text.paint_left_center_w(ui, Pos2::new(val_x, y + 7.0 + (li as f32) * 15.0), line, 11.0, CtWeight::Regular, muted_fg, card_bg);
                }
                y += (path_lines.len().clamp(1, 2) as f32) * 15.0 + 18.0;

                // Imported media
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Imported media", 11.5, CtWeight::Regular, text_fg, card_bg);
                for (r_idx, (r_label, is_copy)) in [("Copy media to project", true), ("Stay in original location", false)].into_iter().enumerate() {
                    let ry = y + (r_idx as f32) * 24.0;
                    let rhit = Rect::from_min_size(Pos2::new(val_x, ry), Vec2::new(val_w, 18.0));
                    let rresp = ui.interact(rhit, egui::Id::NULL.with(("ed_ps_imp", r_idx)), Sense::click());
                    if rresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if rresp.clicked() {
                        draft.copy_media = is_copy;
                    }
                    let sel = draft.copy_media == is_copy;
                    let rc = Pos2::new(val_x + 7.0, rhit.center().y);
                    ui.painter().circle_stroke(rc, 6.0, Stroke::new(1.2, if sel { cyan } else { Color32::from_rgb(0x6C, 0x6C, 0x72) }));
                    if sel {
                        ui.painter().circle_filled(rc, 3.0, cyan);
                    }
                    cleartype_text.paint_left_center_w(ui, Pos2::new(val_x + 20.0, rhit.center().y.round()), r_label, 11.5, CtWeight::Medium, text_fg, card_bg);
                }
                y += 58.0;

                // Color space
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Color space", 11.5, CtWeight::Regular, text_fg, card_bg);
                let (cs_rect, cs_click) = paint_combo(ui, cleartype_text, "color_space", y, &draft.color_space, draft.open_combo == Some("color_space"));
                if cs_click {
                    draft.open_combo = if draft.open_combo == Some("color_space") { None } else { Some("color_space") };
                }
                if draft.open_combo == Some("color_space") {
                    active_combo_popup = Some(("color_space", cs_rect, &["Rec. 709 SDR", "Rec. 2020 SDR", "Rec. 2100 HLG", "Rec. 2100 PQ"]));
                }
                y += 38.0;

                // Arrange layers (?)
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Arrange layers", 11.5, CtWeight::Regular, text_fg, card_bg);
                let al_kw = cleartype_text.measure_width(ui, "Arrange layers", 11.5, CtWeight::Regular, text_fg, card_bg);
                let al_tip_rect = Rect::from_min_size(Pos2::new((label_x + al_kw + 5.0).round(), y + 3.0), Vec2::splat(10.0));
                ui.painter().image(editor_icons.help_tip.id(), al_tip_rect, uv, Color32::WHITE);
                if ui.interact(al_tip_rect, egui::Id::NULL.with("ed_ps_al_tip"), Sense::hover()).hovered() {
                    hovered_tip = Some((Pos2::new(al_tip_rect.center().x, al_tip_rect.max.y), "Layers can be reordered in every new project by default."));
                }
                if paint_switch(ui, "ed_ps_al_sw", Pos2::new(val_x, y), draft.arrange_layers) {
                    draft.arrange_layers = !draft.arrange_layers;
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(val_x, y + 26.0),
                    "*Cannot be turned off after turned on",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xC9, 0xA8, 0x00),
                    card_bg,
                );
                y += 50.0;

                // Divider
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(label_x, y), Vec2::new(card_rect.width() - 44.0, 1.0)),
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x2A, 0x2A, 0x2E),
                );
                y += 18.0;

                // Timeline settings
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Timeline settings", 11.5, CtWeight::Regular, header_fg, card_bg);
                y += 30.0;

                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Apply to", 11.5, CtWeight::Regular, text_fg, card_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(val_x, y + 8.0), "Timeline 01", 11.5, CtWeight::Regular, muted_fg, card_bg);
                y += 32.0;

                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Aspect ratio", 11.5, CtWeight::Regular, text_fg, card_bg);
                let (ar_rect, ar_click) = paint_combo(ui, cleartype_text, "aspect_ratio", y, &draft.aspect_ratio, draft.open_combo == Some("aspect_ratio"));
                if ar_click {
                    draft.open_combo = if draft.open_combo == Some("aspect_ratio") { None } else { Some("aspect_ratio") };
                }
                if draft.open_combo == Some("aspect_ratio") {
                    active_combo_popup = Some((
                        "aspect_ratio",
                        ar_rect,
                        &[
                            "Original",
                            "---",
                            "16:9",
                            "4:3",
                            "2.35:1",
                            "2:1",
                            "1.85:1",
                            "---",
                            "9:16",
                            "3:4",
                            "5.8-inch",
                            "1:1",
                        ],
                    ));
                }
                y += 36.0;

                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Resolution", 11.5, CtWeight::Regular, text_fg, card_bg);
                let (res_rect, res_click) = paint_combo(ui, cleartype_text, "resolution", y, &draft.resolution, draft.open_combo == Some("resolution"));
                if res_click {
                    draft.open_combo = if draft.open_combo == Some("resolution") { None } else { Some("resolution") };
                }
                if draft.open_combo == Some("resolution") {
                    active_combo_popup = Some(("resolution", res_rect, &["Adapted", "Custom"]));
                }
                if show_custom_ratio {
                    // Exact CapCut 10.0 `ProjectAttrConfigSubView.qml:509-687`:
                    // `spacing: 8`, `height: 22`, `[ 1920 ] (85px)   x   [ 1080 ] (85px)`.
                    let custom_row_y = y + 24.0 + 8.0;
                    let custom_layout =
                        compute_project_settings_custom_row_layout(val_x, val_w, custom_row_y);

                    ui.painter().rect_filled(
                        custom_layout.width_rect,
                        CornerRadius::same(4),
                        field_bg,
                    );
                    let mut w_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(custom_layout.width_rect.shrink2(Vec2::new(6.0, 2.0))),
                    );
                    let w_resp = w_ui.add(
                        egui::TextEdit::singleline(&mut draft.custom_width_text)
                            .id(egui::Id::NULL.with("ed_ps_custom_w"))
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::new(11.5, FontFamily::Proportional))
                            .text_color(text_fg),
                    );
                    if draft.focus_custom_width {
                        w_resp.request_focus();
                        draft.focus_custom_width = false;
                    }
                    if w_resp.changed() {
                        sanitize_custom_ratio_input_live(&mut draft.custom_width_text);
                    }
                    if w_resp.lost_focus() && !close && !save && !pointer_on_save {
                        let (_, norm, odd) =
                            validate_custom_ratio_dimension(&draft.custom_width_text);
                        draft.custom_width_text = norm;
                        if odd {
                            custom_odd_toast = true;
                        }
                    }

                    cleartype_text.paint_center_w(
                        ui,
                        custom_layout.x_center,
                        "x",
                        11.5,
                        CtWeight::Medium,
                        text_fg,
                        card_bg,
                    );

                    ui.painter().rect_filled(
                        custom_layout.height_rect,
                        CornerRadius::same(4),
                        field_bg,
                    );
                    let mut h_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(custom_layout.height_rect.shrink2(Vec2::new(6.0, 2.0))),
                    );
                    let h_resp = h_ui.add(
                        egui::TextEdit::singleline(&mut draft.custom_height_text)
                            .id(egui::Id::NULL.with("ed_ps_custom_h"))
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::new(11.5, FontFamily::Proportional))
                            .text_color(text_fg),
                    );
                    if h_resp.changed() {
                        sanitize_custom_ratio_input_live(&mut draft.custom_height_text);
                    }
                    if h_resp.lost_focus() && !close && !save && !pointer_on_save {
                        let (_, norm, odd) =
                            validate_custom_ratio_dimension(&draft.custom_height_text);
                        draft.custom_height_text = norm;
                        if odd {
                            custom_odd_toast = true;
                        }
                    }

                    y = custom_row_y + 22.0 + 14.0;
                } else {
                    y += 36.0;
                }

                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Frame rate", 11.5, CtWeight::Regular, text_fg, card_bg);
                let fr_kw = cleartype_text.measure_width(ui, "Frame rate", 11.5, CtWeight::Regular, text_fg, card_bg);
                let fr_tip_rect = Rect::from_min_size(Pos2::new((label_x + fr_kw + 5.0).round(), y + 7.0), Vec2::splat(10.0));
                ui.painter().image(editor_icons.help_tip.id(), fr_tip_rect, uv, Color32::WHITE);
                if ui.interact(fr_tip_rect, egui::Id::NULL.with("ed_ps_fr_tip"), Sense::hover()).hovered() {
                    hovered_tip = Some((Pos2::new(fr_tip_rect.center().x, fr_tip_rect.max.y), "Set the frame rate for the current timeline."));
                }
                let (fr_rect, fr_click) = paint_combo(ui, cleartype_text, "frame_rate", y, &draft.frame_rate, draft.open_combo == Some("frame_rate"));
                if fr_click {
                    draft.open_combo = if draft.open_combo == Some("frame_rate") { None } else { Some("frame_rate") };
                }
                if draft.open_combo == Some("frame_rate") {
                    active_combo_popup = Some((
                        "frame_rate",
                        fr_rect,
                        &["24.00 fps", "25.00 fps", "29.97 fps", "30.00 fps", "50.00 fps", "59.94 fps", "60.00 fps"],
                    ));
                }
            } else {
                let mut y = card_rect.min.y + 24.0;
                cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 8.0), "Proxy", 11.5, CtWeight::Regular, text_fg, card_bg);
                if paint_switch(ui, "ed_ps_px_sw", Pos2::new(val_x, y), draft.proxy_enabled) {
                    toggle_proxy = true;
                }
                if !draft.proxy_enabled {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(val_x, y + 32.0),
                        "Turn it on to edit smoothly and faster without losing",
                        11.0,
                        CtWeight::Regular,
                        muted_fg,
                        card_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(val_x, y + 47.0),
                        "video quality.",
                        11.0,
                        CtWeight::Regular,
                        muted_fg,
                        card_bg,
                    );
                } else {
                    y += 38.0;
                    cleartype_text.paint_left_center_w(ui, Pos2::new(label_x, y + 12.0), "Resolution", 11.5, CtWeight::Regular, text_fg, card_bg);
                    let (pr_rect, pr_click) = paint_combo(ui, cleartype_text, "proxy_resolution", y, &draft.proxy_resolution, draft.open_combo == Some("proxy_resolution"));
                    if pr_click {
                        draft.open_combo = if draft.open_combo == Some("proxy_resolution") { None } else { Some("proxy_resolution") };
                    }
                    if draft.open_combo == Some("proxy_resolution") {
                        active_combo_popup = Some(("proxy_resolution", pr_rect, &["720P", "540P"]));
                    }
                }
            }

            // Bottom Save & Cancel full-width 50/50 buttons (`height: 28`, `spacing: 8`).
            let save_resp = ui.interact(save_rect, egui::Id::NULL.with("ed_ps_save"), Sense::click());
            let sbg = if save_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x0C, 0xCB, 0xD7)
            } else {
                cyan
            };
            ui.painter().rect_filled(save_rect, CornerRadius::same(4), sbg);
            cleartype_text.paint_center_w(ui, save_rect.center().round(), "Save", 12.0, CtWeight::SemiBold, Color32::WHITE, sbg);
            if save_resp.clicked() {
                save = true;
            }

            let cancel_resp = ui.interact(cancel_rect, egui::Id::NULL.with("ed_ps_cancel"), Sense::click());
            let cbg = if cancel_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x58, 0x58, 0x5C)
            } else {
                Color32::from_rgb(0x48, 0x48, 0x4C)
            };
            ui.painter().rect_filled(cancel_rect, CornerRadius::same(4), cbg);
            cleartype_text.paint_center_w(ui, cancel_rect.center().round(), "Cancel", 12.0, CtWeight::SemiBold, text_fg, cbg);
            if cancel_resp.clicked() {
                close = true;
            }
        });

    if let Some((key, anchor, opts)) = active_combo_popup {
        let current_val = match key {
            "color_space" => draft.color_space.clone(),
            "aspect_ratio" => draft.aspect_ratio.clone(),
            "resolution" => draft.resolution.clone(),
            "frame_rate" => draft.frame_rate.clone(),
            "proxy_resolution" => draft.proxy_resolution.clone(),
            _ => String::new(),
        };
        let row_h = 28.0;
        let div_h = 9.0;
        let total_rows_h: f32 = opts.iter().map(|&o| if o == "---" { div_h } else { row_h }).sum();
        let pop_w = if key == "aspect_ratio" { 216.0 } else { anchor.width() };
        let pop_h = 12.0 + total_rows_h;
        let pop_y = if key == "frame_rate" {
            (anchor.min.y - pop_h - 3.0).max(window_rect.min.y + 8.0)
        } else if key == "aspect_ratio" || anchor.max.y + 3.0 + pop_h > window_rect.max.y - 16.0 {
            (anchor.center().y - pop_h * 0.5).clamp(window_rect.min.y + 8.0, (window_rect.max.y - pop_h - 12.0).max(window_rect.min.y + 8.0))
        } else {
            anchor.max.y + 3.0
        };
        let pop_pos = Pos2::new(anchor.min.x.round(), pop_y.round());
        let pop_size = Vec2::new(pop_w, pop_h);
        let pop_rect = Rect::from_min_size(pop_pos, pop_size);
        egui::Area::new(egui::Id::NULL.with(("ed_ps_cmb_pop", key)))
            .order(egui::Order::Tooltip)
            .fixed_pos(pop_pos)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(pop_size, Sense::hover());
                let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                paint_lv_menu_surface(ui.painter(), rect, 6);
                let mut cy = rect.min.y + 6.0;
                for (idx, &opt) in opts.iter().enumerate() {
                    if opt == "---" {
                        let line_y = (cy + div_h * 0.5).round();
                        ui.painter().hline(
                            (rect.min.x + 4.0)..=(rect.max.x - 4.0),
                            line_y,
                            Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x42)),
                        );
                        cy += div_h;
                        continue;
                    }
                    let row = Rect::from_min_size(
                        Pos2::new(rect.min.x + 4.0, cy),
                        Vec2::new(rect.width() - 8.0, row_h),
                    );
                    cy += row_h;
                    let resp = ui.interact(row, egui::Id::NULL.with(("ed_ps_opt", key, idx)), Sense::click());
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                        ui.painter().rect_filled(row, CornerRadius::same(4), h);
                        h
                    } else {
                        menu_bg
                    };
                    if opt == current_val {
                        let chk_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (row.center().y - 14.0).round()),
                            Vec2::splat(28.0),
                        );
                        ui.painter().image(editor_icons.menu_check_cyan.id(), chk_rect, uv, Color32::WHITE);
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(row.min.x + 30.0, row.center().y.round()),
                        opt,
                        11.5,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        rbg,
                    );
                    if key == "aspect_ratio" {
                        let icon_sz = match opt {
                            "16:9" => Some(Vec2::new(16.0, 9.0)),
                            "4:3" => Some(Vec2::new(16.0, 12.0)),
                            "2.35:1" => Some(Vec2::new(16.0, 7.0)),
                            "2:1" => Some(Vec2::new(16.0, 8.0)),
                            "1.85:1" => Some(Vec2::new(16.0, 9.0)),
                            "9:16" => Some(Vec2::new(9.0, 16.0)),
                            "3:4" => Some(Vec2::new(12.0, 16.0)),
                            "5.8-inch" => Some(Vec2::new(8.0, 16.0)),
                            "1:1" => Some(Vec2::new(16.0, 16.0)),
                            _ => None,
                        };
                        if let Some(sz) = icon_sz {
                            let ir = Rect::from_center_size(
                                Pos2::new((row.max.x - 20.0).round(), row.center().y.round()),
                                sz,
                            );
                            ui.painter().rect(
                                ir,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x20),
                                Stroke::new(1.0, Color32::from_rgb(0xCC, 0xCC, 0xCC)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    if resp.clicked() {
                        match key {
                            "color_space" => draft.color_space = opt.to_owned(),
                            "aspect_ratio" => {
                                // `ProjectAttrConfigSubView.qml:448-452`: picking any non-Custom
                                // aspect ratio automatically resets `Resolution` to `Adapted`.
                                draft.aspect_ratio = opt.to_owned();
                                draft.resolution = "Adapted".to_owned();
                            }
                            "resolution" => {
                                draft.resolution = opt.to_owned();
                                if opt == "Custom" {
                                    // `ProjectAttrConfigSubView.qml:514-518`
                                    draft.aspect_ratio = "Custom".to_owned();
                                } else if draft.aspect_ratio == "Custom" {
                                    draft.aspect_ratio = "Original".to_owned();
                                }
                            }
                            "frame_rate" => draft.frame_rate = opt.to_owned(),
                            "proxy_resolution" => draft.proxy_resolution = opt.to_owned(),
                            _ => {}
                        }
                        draft.open_combo = None;
                    }
                }
            });
        let click_away = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer.interact_pos().is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
        });
        if click_away {
            draft.open_combo = None;
        }
    }

    if let Some(next_tab) = pending_tab {
        draft.tab = next_tab;
        ui.ctx().request_repaint();
    }
    if toggle_proxy {
        draft.proxy_enabled = !draft.proxy_enabled;
        ui.ctx().request_repaint();
    }

    if let Some((tip_pos, tip_text)) = hovered_tip {
        paint_instant_lv_tooltip(ui, tip_pos, window_rect, tip_text, cleartype_text);
    }

    // Exact CapCut 10.0 `ProjectConfigDialog.qml:161-168`: on Save, validate Custom width & height
    // first (`64..=4096`, multiples of 2). If either input needed correction, normalize in-place
    // (showing the multiples-of-2 toast if odd) and keep the dialog open so the user sees it.
    let mut validated_custom_dims: Option<(u32, u32)> = None;
    if save && draft.resolution == "Custom" {
        let (nw, nw_text, w_odd) = validate_custom_ratio_dimension(&draft.custom_width_text);
        let (nh, nh_text, h_odd) = validate_custom_ratio_dimension(&draft.custom_height_text);
        let changed = draft.custom_width_text != nw_text || draft.custom_height_text != nh_text;
        draft.custom_width_text = nw_text;
        draft.custom_height_text = nh_text;
        if w_odd || h_odd {
            custom_odd_toast = true;
        }
        if changed {
            save = false;
        } else {
            validated_custom_dims = Some((nw, nh));
        }
    }

    if custom_odd_toast {
        let now = ui.input(|i| i.time);
        ui_state.status_toast = Some((CUSTOM_RATIO_EVEN_TOAST.to_owned(), now));
    }

    if save {
        if let Some(d) = ui_state.modify_draft.take() {
            let _ = state.rename_project(&d.name);
            state.details.imported_media = if d.copy_media {
                "Copy media to project".to_owned()
            } else {
                "Stay in original location".to_owned()
            };
            state.details.color_space = d.color_space.replace("Rec. ", "Rec.");
            state.details.arrange_layers = d.arrange_layers;
            if let Some((cw, ch)) = validated_custom_dims {
                state.details.custom_width = cw;
                state.details.custom_height = ch;
                state.details.resolution = "Custom".to_owned();
                state.details.aspect_ratio = "Custom".to_owned();
            } else {
                state.details.resolution = "Adapted".to_owned();
                state.details.aspect_ratio = if d.aspect_ratio == "Custom" {
                    "Original".to_owned()
                } else {
                    d.aspect_ratio
                };
            }
            state.details.frame_rate = d.frame_rate.replace(" fps", "fps");
            state.details.proxy_enabled = d.proxy_enabled;
            ui_state.timeline_still_key = None;
            if let Some((cw, ch)) = state.timeline_canvas_dimensions() {
                if !is_draft_ratio_valid_for_safe_area(cw as f64, ch as f64) {
                    ui_state.player_safe_area = PlayerSocialSafeArea::None;
                }
            }
        }
        ui_state.modify_dialog_open = false;
    } else if close {
        ui_state.modify_draft = None;
        ui_state.modify_dialog_open = false;
    }
}

/// Computes the maximum symmetric width around `titlebar_rect.center().x` that never collides
/// with the left cluster (`Menu v`) or the right cluster (`Layout v`..`Close`).
pub(super) fn compute_titlebar_center_max_width(
    titlebar_rect: Rect,
    left_cluster_end_x: f32,
    right_cluster_start_x: f32,
) -> f32 {
    const SAFE_GAP: f32 = 16.0;
    const MIN_W: f32 = 120.0;
    const MAX_W: f32 = 380.0;
    let center_x = titlebar_rect.center().x.round();
    let left_avail = (center_x - (left_cluster_end_x + SAFE_GAP)).max(0.0);
    let right_avail = ((right_cluster_start_x - SAFE_GAP) - center_x).max(0.0);
    let symmetric_w = (left_avail.min(right_avail) * 2.0).floor();
    symmetric_w.clamp(MIN_W, MAX_W)
}

/// Computes the live auto-growing rename input width (`160..=max_box_w`) so typed characters
/// remain fully visible as the project title grows, then smoothly scrolls once at `max_box_w`.
pub(super) fn compute_titlebar_edit_width(draft_text_w: f32, max_box_w: f32) -> f32 {
    let min_w = 160.0_f32.min(max_box_w);
    (draft_text_w + 26.0).clamp(min_w, max_box_w).round()
}

#[cfg(test)]
mod titlebar_rename_tests {
    use super::*;

    #[test]
    fn titlebar_center_width_stays_collision_free_and_auto_grows() {
        let min_bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 42.0));
        // Left cluster ends at 315px (with Auto saved), right cluster starts at 821px.
        let max_min = compute_titlebar_center_max_width(min_bar, 315.0, 821.0);
        assert!(
            max_min >= 300.0 && max_min <= 380.0,
            "expected generous collision-free width at 1268px, got {max_min}"
        );
        // Verify symmetric bounds never touch either cluster.
        let cx = min_bar.center().x.round();
        assert!(cx - max_min * 0.5 >= 315.0 + 16.0);
        assert!(cx + max_min * 0.5 <= 821.0 - 16.0);

        // Short name uses comfortable 160px minimum; longer names grow smoothly up to max_min.
        assert_eq!(compute_titlebar_edit_width(28.0, max_min), 160.0);
        assert_eq!(compute_titlebar_edit_width(180.0, max_min), 206.0);
        assert_eq!(compute_titlebar_edit_width(500.0, max_min), max_min.round());
    }

    #[test]
    fn titlebar_rename_selects_all_scrolls_long_typing_and_commits_or_cancels() {
        let ctx = egui::Context::default();
        let mut state = EditorWorkspaceState::new_project("1228", "C:/Drafts");
        let mut ui_state = EditorUiState::default();
        let sidebar_icons = SidebarIconTextures::load(&ctx);
        let editor_icons = EditorIconTextures::load(&ctx);
        let mut cleartype_text = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
        let bar_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 42.0));

        let mut step = |state: &mut EditorWorkspaceState,
                        ui_state: &mut EditorUiState,
                        events: Vec<egui::Event>| {
            let mut cmd = None;
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    show_title_bar(
                        ui,
                        bar_rect,
                        state,
                        ui_state,
                        None,
                        &sidebar_icons,
                        &editor_icons,
                        &mut cleartype_text,
                        false,
                        &mut cmd,
                    );
                });
            });
            out.textures_delta.clear();
        };

        // 1. Enter edit mode (simulating click on title pill).
        ui_state.editing_title = true;
        ui_state.title_draft = state.details.name.clone();
        ui_state.title_edit_select_all = true;
        step(&mut state, &mut ui_state, vec![]);
        assert!(ui_state.editing_title);
        assert!(!ui_state.title_edit_select_all);

        // 2. Verify full initial text was selected so typing replaces it cleanly.
        let te_id = egui::Id::NULL.with("ed_title_edit_input");
        let te_state = egui::TextEdit::load_state(&ctx, te_id).expect("title TextEdit state");
        let sel = te_state
            .cursor
            .char_range()
            .expect("initial select-all cursor range");
        assert_eq!(sel.sorted_cursors()[0].index, egui::text::CharIndex(0));
        assert_eq!(sel.sorted_cursors()[1].index, egui::text::CharIndex(4));

        // 3. Type a long 45-character project name and verify all characters arrive & stay intact.
        let long_name = "Video_Tutorial_Editing_AlurStudio_Final_Cut_99";
        step(
            &mut state,
            &mut ui_state,
            vec![egui::Event::Text(long_name.to_owned())],
        );
        assert_eq!(ui_state.title_draft, long_name);

        // 4. Commit with Enter and verify state.details.name updates and edit mode closes.
        step(
            &mut state,
            &mut ui_state,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!ui_state.editing_title);
        assert_eq!(state.details.name, long_name);

        // 5. Re-enter edit mode, type gibberish, press Escape -> must cancel cleanly.
        ui_state.editing_title = true;
        ui_state.title_draft = state.details.name.clone();
        ui_state.title_edit_select_all = true;
        step(&mut state, &mut ui_state, vec![]);
        step(
            &mut state,
            &mut ui_state,
            vec![egui::Event::Text("ShouldCancel".to_owned())],
        );
        step(
            &mut state,
            &mut ui_state,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!ui_state.editing_title);
        assert_eq!(state.details.name, long_name);
    }
}
