use super::*;

/// Resolves whether the Timeline ruler strip should be rendered.
/// CapCut 10.0 (`82aa00d5.png` vs `65c99dba.png`): dragging an `Audio > Import` row outside an
/// empty Timeline keeps the dashed `"Drag material here and start to create"` empty dropzone with
/// NO ruler until the pointer actually enters the Timeline canvas.
#[must_use]
pub(super) fn should_show_timeline_ruler(
    has_clips: bool,
    has_captions: bool,
    dragging_media: bool,
    dragging_audio_row: bool,
    dragging_over_timeline: bool,
    dragging_text: bool,
) -> bool {
    if has_clips || has_captions || dragging_text {
        return true;
    }
    if dragging_audio_row {
        dragging_over_timeline
    } else {
        dragging_media
    }
}

/// Panel 3: Bottom-Left+Center Timeline (`MainTimeLine.qml` + `MainTimeLineToolBar.qml`).
pub(super) fn show_timeline_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let r = EditorLayoutMetrics::PANEL_RADIUS;
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);

    ui.painter().rect_filled(rect, CornerRadius::same(r), panel_bg);

    // --- 3.0 Optional 24px Multi-Timeline Tab Bar (`MainTimelineDocker.qml` `tabCtrl` + `1px` `#070709`) ---
    let tab_bar_h = timeline_tabs::show_timeline_tab_bar(
        ui,
        rect,
        state,
        ui_state,
        editor_icons,
        cleartype_text,
    );

    // --- 3A. Top 32px Timeline Toolbar (`MainTimeLineToolBar.qml`) ---
    let tb_h = EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT;
    let tb_rect = Rect::from_min_size(
        Pos2::new(rect.min.x, (rect.min.y + tab_bar_h).round()),
        Vec2::new(rect.width(), tb_h),
    );
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(tb_rect.min.x, (tb_rect.max.y - 1.0).round()),
            Vec2::new(tb_rect.width(), 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgb(0x1E, 0x1E, 0x1F),
    );

    // Pre-compute exact right-toolbar and CapCut 10.0 selection-aware left-toolbar geometry
    // (`MainTimeLineToolBar.qml`: `toolHeaderButtons` `leftMargin: 4, spacing: 8`,
    // `leftTabBar` `leftMargin: 8` + `spacing: 12`, `leftSwitchBtn` `32×32`,
    // and `toolRightButtons` `spacing: 12, rightMargin: 4`).
    let right_tb = compute_timeline_right_toolbar_layout(tb_rect);
    let left_items = build_timeline_left_items_for_state(state);
    let pre_left_tb = compute_timeline_left_toolbar_layout(
        tb_rect,
        right_tb.magnet.min.x,
        &left_items,
        ui_state.timeline_left_scroll_x,
    );
    if pre_left_tb.max_scroll > 0.5 {
        ui_state.timeline_left_scroll_x =
            pre_left_tb.snap_scroll_x(ui_state.timeline_left_scroll_x);
        let pointer_in_left = ui.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| pre_left_tb.viewport.contains(p))
        });
        let wheel_accum_id = egui::Id::NULL.with("tl_left_wheel_accum");
        if pointer_in_left {
            let wheel_delta = ui.input(|i| {
                if i.smooth_scroll_delta.x.abs() > 0.5 {
                    -i.smooth_scroll_delta.x
                } else if i.smooth_scroll_delta.y.abs() > 0.5 {
                    -i.smooth_scroll_delta.y
                } else {
                    0.0
                }
            });
            if wheel_delta.abs() > 0.5 {
                let mut accum = ui
                    .ctx()
                    .data(|d| d.get_temp::<f32>(wheel_accum_id))
                    .unwrap_or(0.0)
                    + wheel_delta;
                if accum.abs() >= 24.0 {
                    let next_scroll =
                        pre_left_tb.step_scroll_x(ui_state.timeline_left_scroll_x, accum);
                    if (next_scroll - ui_state.timeline_left_scroll_x).abs() > 0.5 {
                        ui_state.timeline_left_scroll_x = next_scroll;
                        ui_state.left_tb_popup_item = None;
                        ui_state.left_tb_popup_anchor = None;
                    }
                    accum = 0.0;
                }
                ui.ctx().data_mut(|d| d.insert_temp(wheel_accum_id, accum));
            }
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(wheel_accum_id, 0.0f32));
        }
    } else {
        ui_state.timeline_left_scroll_x = 0.0;
    }
    let left_tb = compute_timeline_left_toolbar_layout(
        tb_rect,
        right_tb.magnet.min.x,
        &left_items,
        ui_state.timeline_left_scroll_x,
    );
    if let Some(open_item) = ui_state.left_tb_popup_item {
        let open_visible = left_items
            .iter()
            .position(|&it| it == open_item)
            .is_some_and(|idx| left_tb.visible_mask[idx]);
        if !open_visible {
            ui_state.left_tb_popup_item = None;
            ui_state.left_tb_popup_anchor = None;
        }
    }

    // Timeline select-mode shortcuts (`A`, `B`, `[`, `]`) are now dispatched dynamically from
    // `ui_state.shortcuts_state` in `dispatch_editor_shortcuts`.

    let mut tl_hovered_tip: Option<(Pos2, &'static str)> = None;

    // --- Left Header Buttons (`MainTimeLineToolBar.qml` `toolHeaderButtons`: `leftMargin: 4, spacing: 8`) ---
    // 1. Add timeline (`+`, `addTimeline.svg`, native 24×24).
    let add_resp = ui.interact(left_tb.add_btn, egui::Id::NULL.with("tl_add"), Sense::click());
    if add_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            left_tb.add_btn,
            CornerRadius::same(4),
            Color32::from_rgb(0x3B, 0x3B, 0x3B),
        );
    }
    ui.painter().image(editor_icons.tl_add.id(), left_tb.add_btn, uv, Color32::WHITE);
    if add_resp.hovered() {
        tl_hovered_tip = Some((Pos2::new(left_tb.add_btn.center().x, left_tb.add_btn.max.y - 8.0), "New timeline"));
    }
    if add_resp.clicked() {
        timeline_tabs::trigger_add_new_timeline(state, ui_state, ui.ctx(), now);
    }

    // 2. Vertical separator (`1×16`, vertically centered, `#3B3B3B`).
    ui.painter().rect_filled(
        left_tb.sep_1,
        CornerRadius::ZERO,
        Color32::from_rgb(0x3B, 0x3B, 0x3B),
    );

    // 3. `IconComboBox` (`statusSwitchBtn`, `44×24`, active tool `24×24` + `new_color_table_downPull/upPull.svg` `14×8`).
    let sel_rect = left_tb.select_combo;
    let sel_resp = ui.interact(sel_rect, egui::Id::NULL.with("tl_select_mode"), Sense::click());
    if sel_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let active_tool_tex = select_tool_icon(editor_icons, state.timeline.select_tool);
    let combo_icon_rect = Rect::from_min_size(sel_rect.min, Vec2::splat(24.0));
    ui.painter().image(active_tool_tex.id(), combo_icon_rect, uv, Color32::WHITE);
    let (combo_arrow_tex, arrow_y_off) = if ui_state.select_tool_menu_open {
        (&editor_icons.tl_combo_arrow_up, 9.0)
    } else {
        (&editor_icons.tl_combo_arrow_down, 10.0)
    };
    let combo_arrow_rect = Rect::from_min_size(
        Pos2::new((sel_rect.max.x - 2.0 - 14.0).round(), (sel_rect.min.y + arrow_y_off).round()),
        Vec2::new(14.0, 8.0),
    );
    ui.painter().image(combo_arrow_tex.id(), combo_arrow_rect, uv, Color32::WHITE);
    if sel_resp.hovered() && !ui_state.select_tool_menu_open {
        tl_hovered_tip = Some((
            Pos2::new(sel_rect.center().x, sel_rect.max.y - 8.0),
            "Select or split",
        ));
    }
    if sel_resp.clicked() {
        ui_state.select_tool_menu_open = !ui_state.select_tool_menu_open;
        if ui_state.select_tool_menu_open {
            ui_state.select_tool_highlight_idx = TimelineSelectTool::ALL
                .iter()
                .position(|&t| t == state.timeline.select_tool)
                .unwrap_or(0);
        }
        ui_state.linkage_menu_open = false;
        ui_state.preview_axis_menu_open = false;
    }

    // 4. Second vertical separator (`seqLine`, `1×16`, vertically centered, `#3B3B3B`).
    ui.painter().rect_filled(
        left_tb.sep_2,
        CornerRadius::ZERO,
        Color32::from_rgb(0x3B, 0x3B, 0x3B),
    );

    // --- Scrollable `leftTabBar` (`MainTimeLineToolBar.qml` L298-377 + CapCut 10.0 dynamic lists) ---
    let sel_clip_unlocked = state
        .selected_timeline_clip()
        .filter(|c| !state.is_track_locked(c.track_index));
    let has_sel_clip = sel_clip_unlocked.is_some();
    let can_split_scenes = sel_clip_unlocked
        .is_some_and(|c| split_scenes::can_split_scenes_for_timeline_clip(state, c.id));
    let has_sel_caption = !state.caption_track_locked && state.has_selected_caption_clips();
    let sel_qt = sel_clip_unlocked.map(|c| c.quick_tools).unwrap_or_default();
    let can_undo = !state.timeline_undo_stack.is_empty();
    let can_redo = !state.timeline_redo_stack.is_empty();
    let has_any_clips = state.has_any_timeline_content();
    let marker_at_playhead = has_any_clips && state.has_timeline_marker_at_playhead();
    // Exact CapCut 10.0 `VEAnimBaseButton.qml:150-156`: `disabledBgColor: Clear`, `disabledMaskColor: #262626 @ 0.7`
    // -> draw disabled glyph directly at 30% alpha (`77/255`) with ZERO grey background box!
    let disabled_tint = Color32::from_rgba_unmultiplied(255, 255, 255, 77);
    let left_clip_painter = ui.painter().with_clip_rect(left_tb.viewport);
    let mut left_clicked: Option<(TimelineLeftItem, Rect)> = None;
    let mut hovered_rich_btn: Option<(TimelineLeftItem, Rect)> = None;

    for (idx, &item) in left_items.iter().enumerate() {
        if !left_tb.visible_mask[idx] {
            continue;
        }
        let brect = left_tb.item_rects[idx];
        let hit = brect;
        if matches!(item, TimelineLeftItem::Separator) {
            left_clip_painter.rect_filled(brect, CornerRadius::ZERO, Color32::from_rgb(0x3B, 0x3B, 0x3B));
            continue;
        }
        let (tex, is_on, enabled, plain_tip): (&egui::TextureHandle, bool, bool, &'static str) =
            match item {
                TimelineLeftItem::Undo => (&editor_icons.tl_undo, false, can_undo, "Undo(Ctrl+Z)"),
                TimelineLeftItem::Redo => (&editor_icons.tl_redo, false, can_redo, "Redo(Ctrl+Shift+Z)"),
                TimelineLeftItem::Split => (&editor_icons.tl_split, false, has_sel_clip, "Split(C)"),
                TimelineLeftItem::DeleteLeft => {
                    (&editor_icons.tl_delete_left, false, has_sel_clip, "Delete left(Q)")
                }
                TimelineLeftItem::DeleteRight => {
                    (&editor_icons.tl_delete_right, false, has_sel_clip, "Delete right(W)")
                }
                TimelineLeftItem::Delete => (
                    &editor_icons.tl_delete,
                    false,
                    has_sel_clip || has_sel_caption,
                    "Delete(D)",
                ),
                TimelineLeftItem::Marker => {
                    // Live CapCut `10.1` (`b_11_8.png`, `b_12_4.png`): toolbar icon stays the clean
                    // hollow white shield while tooltip switches between `Add marker(M)` & `Delete marker(M)`.
                    let tip = if marker_at_playhead {
                        "Delete marker(M)"
                    } else {
                        "Add marker(M)"
                    };
                    (&editor_icons.tl_marker, false, has_any_clips, tip)
                }
                TimelineLeftItem::Crop => (&editor_icons.tl_crop, false, has_sel_clip, "Crop"),
                TimelineLeftItem::MoreActions => {
                    (&editor_icons.tl_more_actions, false, has_sel_clip, "More actions")
                }
                TimelineLeftItem::Mirror => {
                    (&editor_icons.tl_mirror, false, has_sel_clip, "Mirror")
                }
                TimelineLeftItem::Rotate => {
                    (&editor_icons.tl_rotate, false, has_sel_clip, "Rotate")
                }
                TimelineLeftItem::AiExtend => {
                    (&editor_icons.tl_video_expand, false, true, "AI extend")
                }
                TimelineLeftItem::SplitScenes => {
                    (&editor_icons.tl_split_scenes, false, can_split_scenes, "Split scenes")
                }
                TimelineLeftItem::RemoveBackground => (
                    if sel_qt.auto_removal {
                        &editor_icons.tl_auto_removal_on
                    } else {
                        &editor_icons.tl_auto_removal
                    },
                    sel_qt.auto_removal,
                    has_sel_clip,
                    "Remove background",
                ),
                TimelineLeftItem::AutoAdjust => {
                    let aa_on = state
                        .auto_adjust_inspector_summary()
                        .map_or(sel_qt.auto_adjust, |(s, _, _)| {
                            s == ::timeline::UniformScaleCheckState::Checked
                        });
                    (
                        if aa_on {
                            &editor_icons.tl_auto_adjust_on
                        } else {
                            &editor_icons.tl_auto_adjust
                        },
                        aa_on,
                        has_sel_clip,
                        "Auto adjust",
                    )
                }
                TimelineLeftItem::EnhanceVisuals => {
                    let on = sel_qt.enhance_visuals_active();
                    (
                        if on {
                            &editor_icons.tl_enhance_visuals_on
                        } else {
                            &editor_icons.tl_enhance_visuals
                        },
                        on,
                        has_sel_clip,
                        "Enhance visuals",
                    )
                }
                TimelineLeftItem::ExtractAudio => {
                    let on = sel_qt.extract_audio_group_active();
                    (
                        if on {
                            &editor_icons.tl_extract_audio_on
                        } else {
                            &editor_icons.tl_extract_audio
                        },
                        on,
                        has_sel_clip,
                        "Extract audio",
                    )
                }
                TimelineLeftItem::EnhanceAudio => {
                    let ab = state.selected_clip_audio_basic_snapshot();
                    let on = sel_qt.enhance_audio_active()
                        || ab.reduce_noise
                        || ab.reduce_noise_mixed
                        || ab.enhance_voice
                        || ab.enhance_voice_mixed
                        || ab.normalize_loudness
                        || ab.normalize_loudness_mixed;
                    (
                        if on {
                            &editor_icons.tl_enhance_audio_on
                        } else {
                            &editor_icons.tl_enhance_audio
                        },
                        on,
                        has_sel_clip,
                        "Enhance audio",
                    )
                }
                TimelineLeftItem::EnhanceQuality => (
                    if sel_qt.enhance_quality {
                        &editor_icons.tl_enhance_quality_on
                    } else {
                        &editor_icons.tl_enhance_quality
                    },
                    sel_qt.enhance_quality,
                    has_sel_clip,
                    "Enhance quality",
                ),
                TimelineLeftItem::Transcript => {
                    let on = ui_state.transcript_ui.open || ui_state.transcript_ui.job.is_some();
                    (
                        if on {
                            &editor_icons.tl_transcript_on
                        } else {
                            &editor_icons.tl_transcript
                        },
                        on,
                        has_sel_clip,
                        "Transcript",
                    )
                }
                TimelineLeftItem::AutoMarkBeats => {
                    let on = sel_qt.ai_beat_mode.is_some();
                    (
                        if on {
                            &editor_icons.tl_ai_beat_on
                        } else {
                            &editor_icons.tl_ai_beat
                        },
                        on,
                        has_sel_clip,
                        "Auto mark beats",
                    )
                }
                TimelineLeftItem::NormalizeLoudness => (
                    if sel_qt.normalize_loudness {
                        &editor_icons.tl_normalize_loudness_on
                    } else {
                        &editor_icons.tl_normalize_loudness
                    },
                    sel_qt.normalize_loudness,
                    has_sel_clip,
                    "Normalize loudness",
                ),
                TimelineLeftItem::EnhanceVoice => (
                    if sel_qt.enhance_voice {
                        &editor_icons.tl_enhance_voice_on
                    } else {
                        &editor_icons.tl_enhance_voice
                    },
                    sel_qt.enhance_voice,
                    has_sel_clip,
                    "Enhance voice",
                ),
                TimelineLeftItem::ReduceNoise => (
                    if sel_qt.reduce_noise {
                        &editor_icons.tl_reduce_noise_on
                    } else {
                        &editor_icons.tl_reduce_noise
                    },
                    sel_qt.reduce_noise,
                    has_sel_clip,
                    "Reduce noise",
                ),
                TimelineLeftItem::VocalIsolation => (
                    if sel_qt.vocal_isolation {
                        &editor_icons.tl_vocal_isolation_on
                    } else {
                        &editor_icons.tl_vocal_isolation
                    },
                    sel_qt.vocal_isolation,
                    has_sel_clip,
                    "Isolate voice",
                ),
                TimelineLeftItem::Separator => unreachable!(),
            };

        if enabled {
            let resp = ui.interact(hit, egui::Id::NULL.with(item.widget_id()), Sense::click());
            let popup_active = ui_state.left_tb_popup_item == Some(item);
            if popup_active {
                ui_state.left_tb_popup_anchor = Some(hit);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if (resp.hovered() || popup_active) && !is_on {
                left_clip_painter.rect_filled(
                    brect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                );
            }
            left_clip_painter.image(tex.id(), brect, uv, Color32::WHITE);
            if resp.hovered() {
                if item.has_rich_popup() {
                    hovered_rich_btn = Some((item, hit));
                } else {
                    tl_hovered_tip = Some((Pos2::new(brect.center().x, brect.max.y - 8.0), plain_tip));
                }
            }
            if resp.clicked() {
                left_clicked = Some((item, hit));
            }
        } else {
            left_clip_painter.image(tex.id(), brect, uv, disabled_tint);
            let resp = ui.interact(hit, egui::Id::NULL.with(item.widget_id()), Sense::hover());
            if resp.hovered() {
                tl_hovered_tip = Some((Pos2::new(brect.center().x, brect.max.y - 8.0), plain_tip));
            }
        }
    }

    // Hover delay state machine matching `MainTimelineToolbarPopup.qml` (`200ms` open delay,
    // `0ms` instant switch within `500ms` of last popup).
    if let Some((rich_item, rich_anchor)) = hovered_rich_btn {
        if ui_state.left_tb_popup_item == Some(rich_item) {
            ui_state.left_tb_popup_anchor = Some(rich_anchor);
            ui_state.left_tb_popup_leave_since = None;
        } else if ui_state.left_tb_popup_item.is_some()
            || (ui_state.left_tb_popup_last_open_at > 0.0
                && (now - ui_state.left_tb_popup_last_open_at) <= 0.50)
        {
            if rich_item == TimelineLeftItem::MoreActions
                && ui_state.left_tb_popup_item != Some(TimelineLeftItem::MoreActions)
            {
                ui_state.more_actions_highlight_idx = 0;
            }
            ui_state.left_tb_popup_item = Some(rich_item);
            ui_state.left_tb_popup_anchor = Some(rich_anchor);
            ui_state.left_tb_popup_leave_since = None;
            ui_state.left_tb_popup_hover_item = Some(rich_item);
            ui_state.left_tb_popup_hover_since = now;
        } else {
            if ui_state.left_tb_popup_hover_item != Some(rich_item) {
                ui_state.left_tb_popup_hover_item = Some(rich_item);
                ui_state.left_tb_popup_hover_since = now;
            }
            let elapsed = now - ui_state.left_tb_popup_hover_since;
            if elapsed >= 0.20 {
                if rich_item == TimelineLeftItem::MoreActions
                    && ui_state.left_tb_popup_item != Some(TimelineLeftItem::MoreActions)
                {
                    ui_state.more_actions_highlight_idx = 0;
                }
                ui_state.left_tb_popup_item = Some(rich_item);
                ui_state.left_tb_popup_anchor = Some(rich_anchor);
                ui_state.left_tb_popup_leave_since = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64((0.20 - elapsed).max(0.01)));
            }
        }
    } else {
        ui_state.left_tb_popup_hover_item = None;
    }

    if let Some((item, anchor)) = left_clicked {
        ui_state.marker_ui.close_popups();
        let mut cache_dirty = false;
        match item {
            TimelineLeftItem::Undo => {
                if state.undo_timeline() {
                    cache_dirty = true;
                } else {
                    ui_state.show_toast("Nothing to undo", now);
                }
            }
            TimelineLeftItem::Redo => {
                cache_dirty = state.redo_timeline();
            }
            TimelineLeftItem::Split => {
                cache_dirty = state.split_timeline_at_playhead();
            }
            TimelineLeftItem::DeleteLeft => {
                cache_dirty = state.delete_left_of_playhead();
            }
            TimelineLeftItem::DeleteRight => {
                cache_dirty = state.delete_right_of_playhead();
            }
            TimelineLeftItem::Delete => {
                if state.delete_selected_timeline_clip() {
                    cache_dirty = true;
                    ui_state.player_caption_edit_drag = None;
                    ui_state.editing_caption_clip = None;
                } else {
                    ui_state.show_toast("Select a clip to delete", now);
                }
            }
            TimelineLeftItem::Marker => {
                let _ = state.toggle_timeline_marker_at_playhead();
            }
            TimelineLeftItem::Crop => {
                if let Some(c) = state.selected_timeline_clip().cloned()
                    && matches!(
                        state.effective_clip_kind(&c),
                        Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                    )
                {
                    ui_state.crop_clip_modal =
                        CropClipModalState::open_for_clip(&c, state.timeline_playhead_secs);
                } else {
                    ui_state.show_toast("Select a video or photo clip to crop", now);
                }
            }
            TimelineLeftItem::MoreActions => {
                if ui_state.left_tb_popup_item != Some(TimelineLeftItem::MoreActions) {
                    ui_state.more_actions_highlight_idx = 0;
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::EnhanceAudio => {
                // Exact CapCut `10.1.0.4336` `MainTimeLineToolBarPopupViewModel::clickSoundQuality`
                // (`VECreator.dll @ 0x182b91a50`): clicking `Enhance audio` enables every disabled
                // member among `{Reduce noise, Enhance voice, Normalize loudness}`, or disables all
                // three when all three are already ON, while keeping `soundQualityPopup` open with
                // expanded `Intensity` degree slider and live `TaskProgress` circles.
                let (rn_next, ev_next, nl_next) = state.toggle_enhance_audio_group();
                if nl_next.is_some() {
                    sync_track_live_audio(state, ui_state);
                }
                if (rn_next.is_some() || ev_next.is_some() || nl_next.is_some())
                    && state.is_playing
                    && ui_state.timeline_playback.is_some()
                {
                    super::playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::EnhanceVisuals => {
                // Exact CapCut `10.1.0.4336` `MainTimeLineToolBarPopupViewModel::clickImageQuality`
                // (`VECreator.dll @ 0x182b90d30`): clicking `HD` enables any disabled member of
                // `{Enhance quality, Stabilize}` in parallel, or turns both OFF when both are on,
                // while keeping the `Enhance visuals` popup open with live `TaskProgress` circles.
                let (enh_next, stab_next) = state.toggle_enhance_visuals_group();
                if let Some(enh_on) = enh_next {
                    if enh_on {
                        state.enhance_quality_expanded = true;
                    }
                    handle_video_basic_action(
                        crate::video_transform_ui::VideoBasicAction::ToggleEnhanceQuality(enh_on),
                        state,
                        ui_state,
                        ui.ctx(),
                        now,
                    );
                }
                if let Some(stab_on) = stab_next {
                    if stab_on {
                        state.stabilize_expanded = true;
                    }
                    handle_video_basic_action(
                        crate::video_transform_ui::VideoBasicAction::ToggleStabilize(stab_on),
                        state,
                        ui_state,
                        ui.ctx(),
                        now,
                    );
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::Mirror => {
                let _ = state.mirror_selected_timeline_clip();
            }
            TimelineLeftItem::Rotate => {
                let _ = state.rotate_selected_timeline_clip_90();
            }
            TimelineLeftItem::AiExtend => {
                if let Some(c) = state.selected_timeline_clip().cloned()
                    && state.effective_clip_kind(&c) == Some(MediaAssetKind::Video)
                    && c.duration_secs() >= 2.0
                {
                    ui_state.ai_extend_modal = AiExtendModalState {
                        open: true,
                        clip_id: c.id,
                        extend_secs: 2.0,
                        at_start: false,
                        method: AiExtendMethod::SmoothSlowMotion,
                    };
                } else {
                    ui_state.show_toast("Select a video over 2s to extend", now);
                }
            }
            TimelineLeftItem::SplitScenes => {
                if let Some(c) = state.selected_timeline_clip() {
                    let _ = split_scenes::start_timeline_clip_split_scenes(
                        state,
                        ui_state,
                        c.id,
                        ui.ctx().clone(),
                        now,
                    );
                }
            }
            TimelineLeftItem::RemoveBackground => {
                let next_on = !state
                    .selected_timeline_clip()
                    .is_some_and(|c| c.quick_tools.auto_removal);
                if state.set_auto_removal_enabled(next_on) {
                    handle_video_basic_action(
                        crate::video_transform_ui::VideoBasicAction::ToggleAutoRemoval(next_on),
                        state,
                        ui_state,
                        ui.ctx(),
                        now,
                    );
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::AutoAdjust => {
                // Exact CapCut `10.1.0.4336` `AdjustSettingHandleViewModel` group toggle:
                // enables `Auto adjust` on all selected unlocked clips when any is OFF (including
                // mixed multi-select), or disables all when every selected unlocked clip is ON.
                let _ = state.toggle_auto_adjust_group();
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::ExtractAudio => {
                // Exact CapCut `10.1.0.4336` `MainTimeLineToolBarPopupViewModel::clickExtractAudioComb`
                // (`VECreator.dll @ 0x182b908e0`): invokes `clickSplitAudio()` directly and keeps
                // `extractAudioCombPopup` open so the user sees the updated checked state and
                // dimmed/disabled `Isolate voice` row immediately.
                if state.extract_or_restore_audio_selected_clip().is_some() {
                    cache_dirty = true;
                    sync_track_live_audio(state, ui_state);
                    if state.is_playing && ui_state.timeline_playback.is_some() {
                        super::playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::EnhanceQuality => {
                let next_on = !state
                    .selected_timeline_clip()
                    .is_some_and(|c| c.quick_tools.enhance_quality);
                if state.set_enhance_quality_enabled(next_on) {
                    if next_on {
                        state.enhance_quality_expanded = true;
                    }
                    handle_video_basic_action(
                        crate::video_transform_ui::VideoBasicAction::ToggleEnhanceQuality(next_on),
                        state,
                        ui_state,
                        ui.ctx(),
                        now,
                    );
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::Transcript => {
                let targets = state.selected_timeline_clip_ids_effective();
                // Exact CapCut 10.1 toggle: clicking Transcript again on the already-open clip closes
                // Transcript mode; clicking with a different clip or while closed opens/transcribes it.
                let same_open = ui_state.transcript_ui.open
                    && ui_state.transcript_ui.job.is_none()
                    && state.transcript_doc.as_ref().is_some_and(|d| {
                        !targets.is_empty()
                            && targets.iter().all(|id| d.managed_clip_ids.contains(id))
                    });
                if same_open {
                    ui_state.transcript_ui.open = false;
                    ui_state.transcript_ui.clear_selection_and_popups();
                } else {
                    let _ = super::timeline_context_workers::launch_transcript_for_selected_clips(
                        state,
                        ui_state,
                        &targets,
                        ui.ctx().clone(),
                        now,
                    );
                }
                ui_state.left_tb_popup_item = None;
                ui_state.left_tb_popup_anchor = None;
            }
            TimelineLeftItem::AutoMarkBeats => {
                let _ = state.mutate_selected_clip_quick_tools(true, |q| {
                    q.ai_beat_mode = if q.ai_beat_mode.is_some() { None } else { Some(0) };
                });
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::NormalizeLoudness => {
                let next = !state.selected_clip_audio_basic_snapshot().normalize_loudness;
                if state.set_selected_clip_normalize_loudness(next) {
                    sync_track_live_audio(state, ui_state);
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::EnhanceVoice => {
                let next = !state.selected_clip_audio_basic_snapshot().enhance_voice;
                if state.set_selected_clip_enhance_voice(next) {
                    if state.is_playing && ui_state.timeline_playback.is_some() {
                        super::playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::ReduceNoise => {
                let next = !state.selected_clip_audio_basic_snapshot().reduce_noise;
                if state.set_selected_clip_reduce_noise(next) {
                    if state.is_playing && ui_state.timeline_playback.is_some() {
                        super::playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::VocalIsolation => {
                let next = !state.selected_clip_audio_basic_snapshot().isolate_voice;
                if state.set_selected_clip_isolate_voice(next) {
                    if state.is_playing && ui_state.timeline_playback.is_some() {
                        super::playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
                ui_state.left_tb_popup_item = Some(item);
                ui_state.left_tb_popup_anchor = Some(anchor);
                ui_state.left_tb_popup_leave_since = None;
            }
            TimelineLeftItem::Separator => {}
        }
        if cache_dirty {
            ui_state.reset_player_cache();
        }
    }

    // --- Right Toolbar (`spacing: 12`, `rightMargin: 4`) ---
    // Native 24×24 icon button helper matching `MainTimeLineToolBarBtn.qml` (`radius: 4`, hover `#3B3B3B`,
    // `opacity: 0.4` when disabled).
    let mut draw_right_btn = |ui: &mut egui::Ui,
                              id: &str,
                              brect: Rect,
                              tex: &egui::TextureHandle,
                              checked: bool,
                              enabled: bool,
                              tip: &'static str| -> egui::Response {
        let resp = ui.interact(
            brect,
            egui::Id::NULL.with(id),
            if enabled { Sense::click() } else { Sense::hover() },
        );
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if !checked {
                ui.painter().rect_filled(
                    brect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                );
            }
        }
        let tint = if enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 102)
        };
        ui.painter().image(tex.id(), brect, uv, tint);
        if enabled && resp.hovered() && checked {
            ui.painter().rect_filled(
                brect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            );
        }
        if enabled && resp.hovered() && !tip.is_empty() {
            tl_hovered_tip = Some((Pos2::new(brect.center().x, brect.max.y - 8.0), tip));
        }
        resp
    };

    // 1. Main track magnet (`mainTrackAdsorb`, `24×24`, cyan `#00C1CD` on `#1B1B1C` when ON).
    let mag_tex = if state.timeline.main_track_magnet {
        &editor_icons.tl_magnet_on
    } else {
        &editor_icons.tl_magnet_off
    };
    let mag_tip = if state.timeline.main_track_magnet {
        "Turn off main track magnet(P)"
    } else {
        "Turn on main track magnet(P)"
    };
    if draw_right_btn(
        ui,
        "tl_magnet",
        right_tb.magnet,
        mag_tex,
        state.timeline.main_track_magnet,
        true,
        mag_tip,
    )
    .clicked()
    {
        handle_toggle_main_track_magnet(state, ui_state, now);
    }

    // 4. Auto snapping (`adsorb`, `24×24`, cyan `#00C1CD` on `#1B1B1C` when ON).
    let snap_tex = if state.timeline.auto_snapping {
        &editor_icons.tl_snap_on
    } else {
        &editor_icons.tl_snap_off
    };
    let snap_tip = if state.timeline.auto_snapping {
        "Turn off auto snapping(N)"
    } else {
        "Turn on auto snapping(N)"
    };
    if draw_right_btn(
        ui,
        "tl_snap",
        right_tb.snapping,
        snap_tex,
        state.timeline.auto_snapping,
        true,
        snap_tip,
    )
    .clicked()
    {
        state.timeline.auto_snapping = !state.timeline.auto_snapping;
    }

    // 5. Linkage split button (`VEAnimSwitchMenuButton.qml`: `24×24` + `1px #262626` gap + `13×24` `#141414` chevron cap).
    let link_tip = if state.timeline.linkage {
        "Turn off linkage(~)"
    } else {
        "Turn on linkage(~)"
    };
    let (link_toggle, link_arrow, link_hov) = paint_timeline_split_switch(
        ui,
        "tl_linkage",
        right_tb.linkage_main,
        right_tb.linkage_arrow,
        state.timeline.linkage,
        ui_state.linkage_menu_open,
        &editor_icons.tl_linkage_on,
        &editor_icons.tl_linkage_off,
        &editor_icons.tl_split_arrow_down,
        &editor_icons.tl_split_arrow_up,
    );
    let mut split_hovered_tip: Option<(Pos2, &'static str)> = None;
    if link_hov {
        split_hovered_tip = Some((Pos2::new(right_tb.linkage_main.center().x, right_tb.linkage_main.max.y - 8.0), link_tip));
    }
    if link_toggle {
        state.timeline.linkage = !state.timeline.linkage;
    }
    if link_arrow {
        ui_state.linkage_menu_open = !ui_state.linkage_menu_open;
        ui_state.preview_axis_menu_open = false;
        ui_state.select_tool_menu_open = false;
    }

    // 6. Preview axis split button (`VEAnimSwitchMenuButton.qml`: `24×24` + `1px` gap + `13×24` chevron cap).
    let prev_tip = if state.timeline.preview_axis {
        "Turn off preview axis(S)"
    } else {
        "Turn on preview axis(S)"
    };
    let (prev_toggle, prev_arrow, prev_hov) = paint_timeline_split_switch(
        ui,
        "tl_preview_axis",
        right_tb.preview_main,
        right_tb.preview_arrow,
        state.timeline.preview_axis,
        ui_state.preview_axis_menu_open,
        &editor_icons.tl_preview_on,
        &editor_icons.tl_preview_off,
        &editor_icons.tl_split_arrow_down,
        &editor_icons.tl_split_arrow_up,
    );
    if prev_hov {
        split_hovered_tip = Some((Pos2::new(right_tb.preview_main.center().x, right_tb.preview_main.max.y - 8.0), prev_tip));
    }
    if prev_toggle {
        handle_toggle_preview_axis(state, ui_state, now);
    }
    if prev_arrow {
        ui_state.preview_axis_menu_open = !ui_state.preview_axis_menu_open;
        ui_state.linkage_menu_open = false;
        ui_state.select_tool_menu_open = false;
    }

    // 7. Second top-anchored vertical separator (`MainTimeLineToolBar.qml` L1125-1129: `1×16`, `#3B3B3B`, y = 0).
    ui.painter().rect_filled(
        right_tb.sep_right,
        CornerRadius::ZERO,
        Color32::from_rgb(0x3B, 0x3B, 0x3B),
    );

    // 8. Zoom to fit timeline (`quicklyAdjustZoomFit`, `/TimeLine/resources/ToolBar/timeline.svg`, 24×24).
    // 9. Zoom out (`-`, `zoom_in.svg`, 24×24), 10. Optional `VESlider`, 11. Zoom in (`+`, `zoom_out.svg`).
    // All zoom controls are disabled (`opacity: 0.4`) when the Timeline is empty, matching CapCut 10.0.
    let has_timeline_clips = state.has_any_timeline_content();
    let zoom_before_tb = state.timeline.zoom_level;
    let (prev_vp_w, prev_left_m) = ui_state.last_timeline_viewport_metrics;
    let min_zoom_level = TimelineToolState::min_zoom_for_duration(
        state.timeline_duration_secs(),
        prev_vp_w.max(300.0),
        prev_left_m.max(50.0),
    );
    let mut did_zoom_fit = false;
    if draw_right_btn(
        ui,
        "tl_zoom_fit",
        right_tb.zoom_fit,
        &editor_icons.tl_zoom_fit,
        false,
        has_timeline_clips,
        "Zoom to fit timeline(Shift+Z)",
    )
    .clicked()
    {
        did_zoom_fit = true;
    }

    let can_zoom_out = has_timeline_clips && state.timeline.zoom_level > min_zoom_level + 0.001;
    if draw_right_btn(
        ui,
        "tl_zoom_out",
        right_tb.zoom_out,
        &editor_icons.tl_zoom_out,
        false,
        can_zoom_out,
        "Zoom out(Ctrl+-)",
    )
    .clicked()
    {
        state.timeline.zoom_out_with_floor(min_zoom_level);
    }

    // 10. Optional `VESlider` (`96px` wide, `button.svg` `8×12` thumb, shown when Timeline width >= 944px).
    if let Some(slider_rect) = right_tb.zoom_slider {
        paint_timeline_zoom_slider(
            ui,
            slider_rect,
            &mut state.timeline.zoom_level,
            min_zoom_level,
            has_timeline_clips,
            &editor_icons.player_scale_slider,
        );
    }

    // 11. Zoom in (`+`, `zoom_out.svg`, 24×24).
    let can_zoom_in = has_timeline_clips && state.timeline.zoom_level < 0.999;
    if draw_right_btn(
        ui,
        "tl_zoom_in",
        right_tb.zoom_in,
        &editor_icons.tl_zoom_in,
        false,
        can_zoom_in,
        "Zoom in(Ctrl++)",
    )
    .clicked()
    {
        state.timeline.zoom_in_with_floor(min_zoom_level);
    }

    // Keyboard zoom shortcuts (`tl_zoom_in`, `tl_zoom_out`, `tl_zoom_fit`) read live from `shortcuts_state`.
    if !ui_state.editing_title
        && !ui_state.modify_dialog_open
        && !ui_state.shortcuts_dialog_open
        && !ui_state.linkage_dialog_open
        && !ui_state.voiceover_dialog.open
        && !ui.ctx().egui_wants_keyboard_input()
        && has_timeline_clips
    {
        let (kb_zoom_in, kb_zoom_out, kb_zoom_fit) = ui.input(|i| {
            (
                ui_state.shortcuts_state.matches_pressed(i, "tl_zoom_in"),
                ui_state.shortcuts_state.matches_pressed(i, "tl_zoom_out"),
                ui_state.shortcuts_state.matches_pressed(i, "tl_zoom_fit"),
            )
        });
        if kb_zoom_fit {
            did_zoom_fit = true;
        } else if kb_zoom_in {
            state.timeline.zoom_in_with_floor(min_zoom_level);
        } else if kb_zoom_out {
            state.timeline.zoom_out_with_floor(min_zoom_level);
        }
    }

    // Toolbar dropdown popups.
    if ui_state.select_tool_menu_open {
        show_select_tool_popup(ui, sel_rect, tb_rect.max.y, state, ui_state, editor_icons, cleartype_text);
    }
    if ui_state.linkage_menu_open {
        let anchor = right_tb.linkage_main.union(right_tb.linkage_arrow);
        show_linkage_menu_popup(ui, anchor, state, ui_state, cleartype_text);
    }
    if ui_state.preview_axis_menu_open {
        let anchor = right_tb.preview_main.union(right_tb.preview_arrow);
        show_preview_axis_menu_popup(
            ui,
            anchor,
            state.timeline.preview_axis,
            ui_state,
            editor_icons,
            cleartype_text,
            now,
        );
    }
    if let (Some(pop_item), Some(pop_anchor)) = (ui_state.left_tb_popup_item, ui_state.left_tb_popup_anchor) {
        show_left_toolbar_hover_popup(
            ui,
            pop_item,
            pop_anchor,
            tb_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            now,
        );
    }

    // --- 3B. Track-Header Divider, Empty Dropzone, Playhead Cursor & Bottom Scrollbar (`MainTimeLine.qml`) ---
    let dragging_media = ui_state.dragging_media_id;
    let dragging_text_label: Option<String> = if ui_state.dragging_default_text {
        Some("Default text".to_owned())
    } else if let Some(ref p) = ui_state.dragging_text_item {
        Some(p.label().to_owned())
    } else if let Some(ref p) = ui_state.dragging_sticker_item {
        Some(p.label().to_owned())
    } else if let Some(ref p) = ui_state.dragging_effect_item {
        Some(p.label().to_owned())
    } else if let Some(ref p) = ui_state.dragging_transition_item {
        Some(p.label().to_owned())
    } else {
        ui_state
            .dragging_filter_item
            .as_ref()
            .map(|p| p.label().to_owned())
    };
    let tl_pointer = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let canvas_area = Rect::from_min_max(Pos2::new(rect.min.x, tb_rect.max.y), rect.max);
    let dragging_over_timeline =
        dragging_media.is_some() && tl_pointer.is_some_and(|p| canvas_area.contains(p));
    let dragging_text_over_timeline =
        dragging_text_label.is_some() && tl_pointer.is_some_and(|p| canvas_area.contains(p));
    let dragging_any_over_timeline = dragging_over_timeline || dragging_text_over_timeline;
    let has_track_content = !state.timeline_clips.is_empty()
        || !state.caption_clips.is_empty()
        || dragging_any_over_timeline;
    let show_ruler = should_show_timeline_ruler(
        !state.timeline_clips.is_empty(),
        !state.caption_clips.is_empty(),
        dragging_media.is_some(),
        ui_state.dragging_audio_row.is_some(),
        dragging_over_timeline,
        dragging_text_label.is_some(),
    );
    let tl_canvas = compute_timeline_canvas_layout_ex(
        rect,
        tb_rect,
        state.timeline.playhead_fraction,
        ui_state.timeline_header_folded,
        has_track_content,
    );
    let viewport_w = (rect.max.x - 6.0 - tl_canvas.header_divider.max.x).max(60.0);
    let time_left_margin = (tl_canvas.playhead_min_x - tl_canvas.header_divider.max.x).max(0.0);
    let populated_header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
    let populated_viewport_w = (rect.width() - 6.0 - populated_header_w).max(60.0);
    ui_state.last_timeline_viewport_metrics = (populated_viewport_w, time_left_margin);
    if did_zoom_fit && state.has_any_timeline_content() {
        state.zoom_fit_to_viewport(viewport_w, time_left_margin);
        ui_state.timeline_scroll_x = 0.0;
    } else if !did_zoom_fit
        && (state.timeline.zoom_level - zoom_before_tb).abs() > 1e-5
        && state.has_any_timeline_content()
    {
        let old_pps = timeline_px_per_sec(zoom_before_tb);
        let new_pps = timeline_px_per_sec(state.timeline.zoom_level);
        ui_state.timeline_scroll_x = compute_playhead_anchored_scroll_x(
            state.timeline_playhead_secs,
            state.timeline_duration_secs(),
            old_pps,
            new_pps,
            ui_state.timeline_scroll_x,
            viewport_w,
            time_left_margin,
        );
    }
    let mut px_per_sec = timeline_px_per_sec(state.timeline.zoom_level);
    // CapCut 10.0 `VECreator.dll` `0x1811ddd10` (`kWidthRatioForEmptyProject = 0.33`, verified
    // `f_030`, `f_073`, `f_122`, `f_195`): while dragging media over an empty Timeline, preview
    // the exact auto-zoom scale (`~33%` of scrollable canvas width) on ruler, ghost, and placeholder.
    if !state.has_any_timeline_content() && dragging_any_over_timeline {
        if dragging_over_timeline {
            if let Some(lead_id) = dragging_media {
                let ids: &[u64] = if ui_state.dragging_media_ids.is_empty() {
                    std::slice::from_ref(&lead_id)
                } else {
                    ui_state.dragging_media_ids.as_slice()
                };
                let drag_total_dur: f64 = ids
                    .iter()
                    .filter_map(|&id| {
                        let asset = state.media_by_id(id)?;
                        let (in_r, out_r) = ui_state
                            .media_trim_ranges
                            .get(&id)
                            .copied()
                            .unwrap_or((0.0, 1.0));
                        Some((f64::from(out_r - in_r) * asset.duration_secs).max(0.1))
                    })
                    .sum();
                if drag_total_dur > 0.01 {
                    let preview_zoom = TimelineToolState::compute_empty_project_zoom_level(
                        drag_total_dur,
                        viewport_w,
                        time_left_margin,
                    );
                    px_per_sec = timeline_px_per_sec(preview_zoom);
                }
            }
        } else if dragging_text_over_timeline {
            let preview_zoom = TimelineToolState::compute_empty_project_zoom_level(
                ::timeline::DEFAULT_TEXT_DURATION_SECS,
                viewport_w,
                time_left_margin,
            );
            px_per_sec = timeline_px_per_sec(preview_zoom);
        }
    }

    // Wheel zoom (`tl_zoom_scroll`, default `Ctrl+Scroll`) / trackpad pinch, horizontal scroll
    // (`tl_left_right`, default `Alt+Scroll`, plus `Shift+Scroll`/horizontal wheel), and plain
    // vertical track scroll (`tl_up_down`, `Scroll`, `MainTimeLine.qml` L1045-1106).
    let mut manual_hscroll = false;
    if state.has_any_timeline_content() {
        if tl_pointer.is_some_and(|p| canvas_area.contains(p)) {
            let (mods, scroll, zoom_delta) = ui.input(|i| (i.modifiers, i.smooth_scroll_delta, i.zoom_delta()));
            let zoom_mod = ui_state.shortcuts_state.matches_wheel_modifier(mods, "tl_zoom_scroll");
            let hscroll_mod = ui_state.shortcuts_state.matches_wheel_modifier(mods, "tl_left_right")
                || (mods.shift && !mods.ctrl && !mods.command && !mods.alt);
            let is_zoom = (zoom_delta - 1.0).abs() > 1e-4 || (zoom_mod && scroll.y.abs() > 0.1);
            if is_zoom {
                let old_pps = px_per_sec;
                let dz = if (zoom_delta - 1.0).abs() > 1e-4 {
                    zoom_delta.ln() * 0.18
                } else {
                    (scroll.y / 120.0).clamp(-1.5, 1.5) * 0.045
                };
                state.timeline.zoom_level =
                    (state.timeline.zoom_level + dz).clamp(min_zoom_level, 1.0);
                px_per_sec = timeline_px_per_sec(state.timeline.zoom_level);
                ui_state.timeline_scroll_x = compute_playhead_anchored_scroll_x(
                    state.timeline_playhead_secs,
                    state.timeline_duration_secs(),
                    old_pps,
                    px_per_sec,
                    ui_state.timeline_scroll_x,
                    viewport_w,
                    time_left_margin,
                );
            } else if scroll.x.abs() > 0.1 || (hscroll_mod && scroll.y.abs() > 0.1) {
                let dx = if scroll.x.abs() > 0.1 { scroll.x } else { scroll.y };
                ui_state.timeline_scroll_x -= dx;
                manual_hscroll = true;
            } else if scroll.y.abs() > 0.1 {
                ui_state
                    .timeline_vscroll_pending_from
                    .get_or_insert(ui_state.timeline_scroll_y);
                ui_state.timeline_scroll_y =
                    (ui_state.timeline_scroll_y - scroll.y * 0.65).max(0.0);
            }
        }
    } else {
        ui_state.timeline_scroll_x = 0.0;
        ui_state.timeline_scroll_y = 0.0;
        ui_state.timeline_max_scroll_y = 0.0;
        ui_state.timeline_vscroll_opacity = 0.0;
        ui_state.timeline_vscroll_active_prev = false;
        ui_state.timeline_vscroll_inactive_since = None;
        ui_state.timeline_vscroll_pending_from = None;
        ui_state.timeline_auto_scroll_start = None;
        ui_state.dragging_timeline_clip = None;
        ui_state.dragging_timeline_caption = None;
        ui_state.trimming_caption = None;
        ui_state.caption_trim_snap_line_x = None;
        ui_state.timeline_follow_suppressed = false;
        ui_state.track_more_menu_open = false;
        ui_state.track_fold_menu_open = false;
    }
    let (content_timeline_w, max_scroll_x) = compute_timeline_scroll_bounds(
        state.timeline_duration_secs(),
        px_per_sec,
        viewport_w,
        time_left_margin,
        !state.timeline_clips.is_empty() || !state.caption_clips.is_empty(),
    );
    // CapCut 9.9 playback auto-page (`VECreator.dll` `0x1826a73ec–0x1826a747c` + `vtable+0x170` `0x1826ee840`):
    // when Timeline playback is active and the playhead leaves the visible viewport, immediately turn
    // the page so the playhead reappears at `viewport_w / 10.0` (`10%` from the left edge).
    let timeline_is_playing = state.is_playing
        && state.selected_media_id.is_none()
        && (!state.timeline_clips.is_empty() || !state.caption_clips.is_empty());
    let (followed_scroll_x, follow_suppressed) = compute_playback_playhead_follow_scroll(
        timeline_is_playing,
        manual_hscroll,
        state.timeline_playhead_secs,
        px_per_sec,
        ui_state.timeline_scroll_x,
        viewport_w,
        time_left_margin,
        max_scroll_x,
        ui_state.timeline_follow_suppressed,
    );
    ui_state.timeline_scroll_x = followed_scroll_x;
    ui_state.timeline_follow_suppressed = follow_suppressed;

    // CapCut 10.0 continuous edge auto-scroll (`MainTimeLine.qml` `cursorScrollTimer` / `dragScrollTimer` /
    // `dropScrollTimer` / `cutScrollTimer`, `autoScrollMargin: 20`, `VECreator.dll` `0x182b2c6a8–0x182b2c6bd`:
    // `20ms` tick, `12 -> 60 px/tick` horizontal, `0.8 -> 4 px/tick` vertical, plus overshoot boost).
    // Runs BEFORE computing `origin_x` so ruler, clips, scrollbar, and playhead move with 0-frame lag.
    let vp_left = tl_canvas.header_divider.max.x;
    let vp_right = (rect.max.x - 6.0).max(vp_left + 1.0);
    let (auto_any_down, auto_dt, auto_ptr) = ui.input(|i| {
        (
            i.pointer.primary_down() || i.pointer.secondary_down(),
            i.unstable_dt,
            i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()),
        )
    });
    let playhead_edge_active = ui_state.playhead_scrubbing && auto_any_down;
    let clip_drag_edge_active = ui_state
        .dragging_timeline_clip
        .as_ref()
        .is_some_and(|d| d.active)
        || ui_state
            .dragging_timeline_caption
            .as_ref()
            .is_some_and(|d| d.active)
        || ui_state
            .directional_group_drag
            .as_ref()
            .is_some_and(|d| d.active);
    let trim_edge_active = ui_state.trimming_clip.is_some() || ui_state.trimming_caption.is_some();
    let media_edge_active = dragging_over_timeline;
    let marquee_edge_active = ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active) && auto_any_down;
    let marquee_started_in_adsorb = ui_state
        .timeline_marquee
        .as_ref()
        .is_some_and(|m| m.started_in_bottom_adsorb);
    let mut edge_auto_scrolled = false;
    if (!state.timeline_clips.is_empty() || !state.caption_clips.is_empty())
        && (playhead_edge_active
            || clip_drag_edge_active
            || trim_edge_active
            || media_edge_active
            || marquee_edge_active)
    {
        if let Some(p) = auto_ptr {
            let vp_rect = Rect::from_min_max(
                Pos2::new(vp_left, tl_canvas.header_divider.min.y),
                Pos2::new(
                    vp_right,
                    (tl_canvas.scrollbar_rect.min.y - 2.0).max(tl_canvas.header_divider.min.y + 40.0),
                ),
            );
            let allow_v = clip_drag_edge_active
                || media_edge_active
                || (marquee_edge_active && !(marquee_started_in_adsorb && p.y > vp_rect.center().y));
            let prev_auto_sy = ui_state.timeline_scroll_y;
            let (nx, ny, nstart, moved) = step_timeline_edge_auto_scroll(
                p,
                vp_rect,
                ui_state.timeline_scroll_x,
                max_scroll_x,
                ui_state.timeline_scroll_y,
                ui_state.timeline_max_scroll_y,
                allow_v,
                ui_state.timeline_auto_scroll_start,
                now,
                auto_dt,
            );
            if (ny - prev_auto_sy).abs() > 0.01 {
                ui_state
                    .timeline_vscroll_pending_from
                    .get_or_insert(prev_auto_sy);
            }
            ui_state.timeline_scroll_x = nx;
            ui_state.timeline_scroll_y = ny;
            ui_state.timeline_auto_scroll_start = nstart;
            edge_auto_scrolled = moved;
            if moved {
                ui.ctx().request_repaint();
            }
        }
    } else {
        ui_state.timeline_auto_scroll_start = None;
    }
    let origin_x = (tl_canvas.playhead_min_x - ui_state.timeline_scroll_x).round();

    // 1. Interactive left `timeLineHeader` vertical divider (`MainTimeLine.qml` `foldLine` + `foldLineMouseArea`):
    //    idle `#141414`, hover `#686868` (`Alpha30W_White_03`), instant `#141414` `"Hide panel"` / `"Expand panel"`
    //    `LVToolTip`, and click/drag toggle between unfolded (`124px` populated / `28px` empty) and folded (`28px` populated / `6px` empty).
    let fold_hit = tl_canvas.header_divider.expand2(Vec2::new(4.0, 0.0));
    let fold_resp = ui.interact(fold_hit, egui::Id::NULL.with("ed_tl_fold_line"), Sense::click_and_drag());
    let fold_hovered = fold_resp.hovered() || fold_resp.dragged();
    if fold_hovered {
        let cursor = if ui_state.timeline_header_folded {
            &editor_icons.cursor_fold_open
        } else {
            &editor_icons.cursor_fold_close
        };
        ui.ctx().set_cursor_image(Some(cursor.clone()));
    }
    if fold_resp.drag_started() {
        ui_state.fold_line_drag_start_x = ui.input(|i| i.pointer.interact_pos().map(|p| p.x));
    }
    if fold_resp.dragged() {
        if let (Some(start_x), Some(cur_x)) = (
            ui_state.fold_line_drag_start_x,
            ui.input(|i| i.pointer.interact_pos().map(|p| p.x)),
        ) {
            let dx = cur_x - start_x;
            if !ui_state.timeline_header_folded && dx < -6.0 {
                ui_state.timeline_header_folded = true;
                ui_state.track_more_menu_open = false;
                ui_state.fold_line_drag_start_x = None;
            } else if ui_state.timeline_header_folded && dx > 6.0 {
                ui_state.timeline_header_folded = false;
                ui_state.track_fold_menu_open = false;
                ui_state.fold_line_drag_start_x = None;
            }
        }
    }
    if fold_resp.drag_stopped() {
        ui_state.fold_line_drag_start_x = None;
    }
    if fold_resp.clicked() {
        ui_state.timeline_header_folded = !ui_state.timeline_header_folded;
        ui_state.track_more_menu_open = false;
        ui_state.track_fold_menu_open = false;
    }
    let fold_color = if fold_hovered {
        Color32::from_rgb(0x68, 0x68, 0x68)
    } else {
        Color32::from_rgb(0x14, 0x14, 0x14)
    };
    ui.painter()
        .rect_filled(tl_canvas.header_divider, CornerRadius::ZERO, fold_color);

    // 2. Dashed empty dropzone (`MainTimeLine.qml` `timeLinePlaceHolder`: `height: 70`, `radius: 8`,
    //    fill `#2A2A2A` (`Alpha2W_White_002`), border `dashPattern: [1, 3]` `#3A3A3A` (`Alpha10W_White_01`)).
    //    Hidden as soon as media is dragged over the Timeline or clips exist.
    if !has_track_content {
        let drop_fill = Color32::from_rgb(0x2A, 0x2A, 0x2A);
        ui.painter().rect_filled(tl_canvas.drop_rect, CornerRadius::same(8), drop_fill);
        paint_dashed_rounded_rect(
            ui.painter(),
            tl_canvas.drop_rect.shrink(0.5),
            7.5,
            1.0,
            Color32::from_rgb(0x3A, 0x3A, 0x3A),
            1.0,
            3.0,
        );

        // `placeHolderIcon.png` (`32×32`, `leftMargin: 16`, vertically centered) +
        // `"Drag material here and start to create"` (`leftMargin: 8`, `SubtitleRegular12`, `#D4D4D4`).
        ui.painter().image(
            editor_icons.tl_placeholder_film.id(),
            tl_canvas.placeholder_icon,
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(
                (tl_canvas.placeholder_icon.max.x + 8.0).round(),
                tl_canvas.drop_rect.center().y.round(),
            ),
            "Drag material here and start to create",
            12.0,
            CtWeight::Regular,
            Color32::from_rgb(0xD4, 0xD4, 0xD4),
            drop_fill,
        );
    }

    let timeline_fps = active_timeline_fps(state);
    // 2b. Ruler + main track content (`TimelineRuler`, `TimeLineTrackHeader.qml`, `MainTimeLineSegmentVideo.qml`).
    // CapCut 10.0 `MainTimeLine.qml:1415,1430-1432,1456` (`rulerHeightSpan = 27px`, zero gap to
    // `timelineContainer.top`): clicking/dragging anywhere in `tb_rect.max.y .. header_divider.min.y`
    // seeks/scrubs the playhead while preserving active clip selection (verified `f_047`, `f_052`).
    let ruler_rect = Rect::from_min_max(
        Pos2::new(origin_x.max(tl_canvas.header_divider.max.x), tb_rect.max.y),
        Pos2::new(rect.max.x - 4.0, tl_canvas.header_divider.min.y),
    );
    // Exact CapCut 10.1 `timelineRuler` bounds (`tb_rect.max.y .. header_divider.min.y` = `27px`).
    let ruler_marker_clip = Rect::from_min_max(
        Pos2::new(tl_canvas.header_divider.max.x, tb_rect.max.y),
        Pos2::new(rect.max.x - 4.0, tl_canvas.header_divider.min.y),
    );
    if show_ruler {
        paint_timeline_ruler(
            ui,
            &tl_canvas,
            rect,
            tb_rect,
            origin_x,
            px_per_sec,
            timeline_fps,
            cleartype_text,
        );
        // Paint CapCut 10.0 `SelectRangeMask` cyan In/Out range bar on ruler (`Range >`).
        if let Some((ra, rb)) = state.effective_timeline_range() {
            let x0 = (origin_x + (ra as f32) * px_per_sec).max(ruler_rect.min.x);
            let x1 = (origin_x + (rb as f32) * px_per_sec).min(ruler_rect.max.x);
            if x1 > x0 + 1.0 {
                let rr = Rect::from_min_max(
                    Pos2::new(x0.round(), (ruler_rect.min.y + 2.0).round()),
                    Pos2::new(x1.round(), (ruler_rect.max.y - 2.0).round()),
                );
                ui.painter().rect_filled(
                    rr,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 52),
                );
                ui.painter().rect_stroke(
                    rr,
                    CornerRadius::same(2),
                    Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
        }
        // Paint CapCut 10.0 `Prerender` green status bar along the bottom edge of the ruler (`Render >`).
        for &(ps, pe) in &state.prerendered_ranges {
            let x0 = (origin_x + (ps as f32) * px_per_sec).max(ruler_rect.min.x);
            let x1 = (origin_x + (pe as f32) * px_per_sec).min(ruler_rect.max.x);
            if x1 > x0 + 1.0 {
                let pr = Rect::from_min_max(
                    Pos2::new(x0.round(), (ruler_rect.max.y - 2.5).round()),
                    Pos2::new(x1.round(), ruler_rect.max.y),
                );
                ui.painter()
                    .rect_filled(pr, CornerRadius::ZERO, Color32::from_rgb(0x29, 0xCC, 0x7A));
            }
        }
        // Register ruler background widget (`z = 0`) BEFORE clips, playhead, and markers (`z = 21`)
        // so CapCut Ruler Marker pins always win pointer hit-testing cleanly.
        let _ = ui.interact(ruler_rect, egui::Id::NULL.with("ed_tl_ruler"), Sense::click_and_drag());
    }
    ui_state.marker_ui.visible_clip_anchors.clear();
    ui_state.trim_snapped_to_playhead = false;
    let (over_any_clip, track_header_tip, cutting_axis_clip_band) = if has_track_content {
        show_main_track_content(
            ui,
            rect,
            &tl_canvas,
            origin_x,
            px_per_sec,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            dragging_media.filter(|_| dragging_over_timeline),
            if dragging_text_over_timeline {
                dragging_text_label.as_deref()
            } else {
                None
            },
            tl_pointer,
            fold_hovered,
        )
    } else {
        ui_state.timeline_marquee = None;
        ui_state.directional_group_drag = None;
        ui_state.track_more_menu_open = false;
        ui_state.track_more_submenu = None;
        ui_state.track_fold_menu_open = false;
        ui_state.timeline_scroll_x = 0.0;
        ui_state.timeline_scroll_y = 0.0;
        ui_state.timeline_vscroll_opacity = 0.0;
        ui_state.timeline_vscroll_active_prev = false;
        ui_state.timeline_vscroll_inactive_since = None;
        ui_state.timeline_vscroll_pending_from = None;
        (false, None, None)
    };

    // 3. Playhead cursor handle & full-stem hover/press/scrub (`MainTimeLine.qml` `TimelineCursor`
    //    L1800-2004 + `VECTimelineCursor::paint` `0x1829ca774–0x1829ca8cb`):
    //    - Idle: hollow white U-cap (`header_normal.svg`) + translucent 2-phys-px white stem (`rgba(255,255,255,120)`).
    //    - Pressed (Primary OR Secondary mouse button on cap, vertical stem outside clips, or ruler):
    //      solid white U-cap (`header_normal_pressed.svg`) + locked `movable_cursor` (`←|→`) that
    //      stays active even when scrubbing across clips until mouse release.
    let ppp = ui.ctx().pixels_per_point();
    let cur_playhead_x = if show_ruler {
        (origin_x + (state.timeline_playhead_secs as f32) * px_per_sec).round()
    } else {
        tl_canvas.playhead_head.center().x.round()
    };
    let cur_head = Rect::from_min_size(
        Pos2::new(cur_playhead_x - 7.0, tl_canvas.playhead_head.min.y),
        Vec2::splat(14.0),
    );
    let cur_stem_hit = Rect::from_min_max(
        Pos2::new(cur_playhead_x - 7.0, cur_head.max.y),
        Pos2::new(cur_playhead_x + 7.0, tl_canvas.playhead_stem.max.y),
    );
    let (any_pressed, any_down, pointer_pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed() || i.pointer.secondary_pressed(),
            i.pointer.primary_down() || i.pointer.secondary_down(),
            i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()),
        )
    });
    let playhead_clip = Rect::from_min_max(
        Pos2::new(vp_left, tl_canvas.playhead_head.min.y),
        Pos2::new(rect.max.x, tl_canvas.playhead_stem.max.y),
    );
    // Continue active ruler/clip marker drag BEFORE computing playhead scrub & preview axis for
    // 0-frame-lag golden `#D4A500` Preview Axis tracking (`f10_drag_preview.png`).
    marker_ui::update_active_marker_drag(ui, px_per_sec, state, ui_state);
    // O(log N) pre-scrub check: hovering, pressing, right-clicking, or dragging ANY Ruler or Clip
    // marker pin immediately blocks playhead scrub & `←|→` cursor — even directly on the playhead.
    let pointer_over_marker = marker_ui::is_pointer_over_visible_marker(
        pointer_pos,
        show_ruler.then_some(ruler_marker_clip),
        origin_x,
        px_per_sec,
        state,
        ui_state,
    );
    let in_head = pointer_pos.is_some_and(|p| cur_head.intersect(playhead_clip).contains(p));
    let in_stem = show_ruler
        && !over_any_clip
        && pointer_pos.is_some_and(|p| cur_stem_hit.intersect(playhead_clip).contains(p));
    let in_ruler = show_ruler && pointer_pos.is_some_and(|p| ruler_rect.contains(p));
    let scrub_blocked = ui_state.media_click_over_popup
        || ui_state.timeline_tabs.has_open_popup_or_modal()
        || ui_state.cover_editor.is_modal_open()
        || pointer_over_marker
        || ui_state.marker_ui.is_modal_open()
        || fold_hovered
        || ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_fade_clip.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.dragging_timeline_caption.is_some()
        || ui_state.timeline_marquee.is_some()
        || ui_state.directional_group_drag.as_ref().is_some_and(|d| d.active)
        || dragging_media.is_some()
        || dragging_text_label.is_some();

    let was_scrubbing = ui_state.playhead_scrubbing;
    let step = resolve_playhead_scrub_step(
        was_scrubbing,
        ui_state.playhead_scrub_last_x,
        any_pressed,
        any_down,
        pointer_pos.map(|p| p.x),
        in_head,
        in_stem,
        in_ruler,
        scrub_blocked,
    );
    ui_state.playhead_scrubbing = step.scrubbing;
    ui_state.playhead_scrub_last_x = step.last_x;
    if !was_scrubbing && step.scrubbing && state.is_playing {
        // Grabbing the playhead cap immediately pauses playback so the playhead never runs away.
        state.is_playing = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
        ui.ctx().request_repaint();
    }
    let effective_seek_x = step.seek_to_x.or_else(|| {
        (edge_auto_scrolled && step.scrubbing)
            .then(|| pointer_pos.map(|p| p.x))
            .flatten()
    });
    if let Some(sx) = effective_seek_x {
        if show_ruler {
            if state.has_any_timeline_content() {
                scrub_timeline_playhead(
                    state,
                    ui_state,
                    origin_x,
                    px_per_sec,
                    sx.clamp(vp_left, vp_right),
                    ui.ctx(),
                );
            }
        } else {
            let span = (tl_canvas.playhead_max_x - tl_canvas.playhead_min_x).max(1.0);
            state.timeline.playhead_fraction = ((sx - tl_canvas.playhead_min_x) / span).clamp(0.0, 1.0);
        }
        ui_state.timeline_preview_axis_suppressed = true;
        ui_state.timeline_preview_axis_last_pos = pointer_pos;
    } else if was_scrubbing && !step.scrubbing {
        // Releasing the playhead settles onto ONE crisp 1:1 Lanczos-3 frame in `show_player_panel`
        // and keeps the yellow preview axis suppressed until the pointer actually moves.
        ui_state.timeline_auto_scroll_start = None;
        ui_state.playhead_adsorbed = false;
        ui_state.timeline_still_key = None;
        ui_state.timeline_preview_axis_suppressed = true;
        ui_state.timeline_preview_axis_last_pos = pointer_pos;
        ui.ctx().request_repaint();
    }

    // Precompute CapCut `MainTimeLine.qml:1650,1660-1795` Timeline Preview Axis eligibility & hover
    // point BEFORE painting the white playhead's 1-frame ruler mask so `MainTimeLine.qml:1792`
    // (`!previewAxisLoader.previewAxisVisible`) hides the white 1-frame mask while yellow axis shows.
    // Horizontal bounds start at `origin_x.max(vp_left)` (`00:00`, excluding the left `Cover` column,
    // verified `frame_032.png`) and end at `origin_x + total * px_per_sec`.
    let total_tl_secs = state.timeline_duration_secs();
    let preview_axis_left = origin_x.max(vp_left);
    let preview_axis_right = (origin_x + (total_tl_secs as f32) * px_per_sec).min(vp_right);
    let pointer_in_preview_zone = show_ruler
        && total_tl_secs > 0.0
        && pointer_pos.is_some_and(|p| {
            p.x >= preview_axis_left
                && p.x <= preview_axis_right + 1.0
                && p.y >= tl_canvas.playhead_head.min.y
                && p.y <= tl_canvas.scrollbar_rect.min.y
        });
    if !pointer_in_preview_zone {
        ui_state.timeline_preview_axis_suppressed = false;
        ui_state.timeline_preview_axis_last_pos = None;
    }
    let marker_drag_preview = ui_state.marker_ui.active_drag_preview_secs();
    let preview_axis_blocked_for_non_marker = ui_state.media_click_over_popup
        || ui_state.timeline_tabs.has_open_popup_or_modal()
        || ui_state.cover_editor.is_modal_open()
        || ui_state.marker_ui.is_modal_open()
        || fold_hovered
        || ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_fade_clip.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.dragging_timeline_caption.is_some()
        || ui_state.timeline_marquee.is_some()
        || ui_state.directional_group_drag.as_ref().is_some_and(|d| d.active)
        || dragging_media.is_some()
        || dragging_text_label.is_some();
    let preview_axis_allowed = (state.timeline.preview_axis || marker_drag_preview.is_some())
        && show_ruler
        && state.has_any_timeline_content()
        && !state.is_playing
        && !preview_axis_blocked_for_non_marker
        && !ui_state.playhead_scrubbing
        && state.selected_media_id.is_none();
    let preview_hover_pt = if let Some(mt) = marker_drag_preview {
        // Exact CapCut `f10_drag_preview.png`: golden `#D4A500` preview axis tracks dragged marker live!
        let mx = (origin_x + (mt as f32) * px_per_sec).clamp(preview_axis_left, preview_axis_right);
        Some(Pos2::new(mx, tl_canvas.playhead_head.center().y))
    } else if preview_axis_allowed && pointer_in_preview_zone {
        let (next_sup, next_pos) = resolve_preview_axis_suppression(
            ui_state.timeline_preview_axis_suppressed,
            ui_state.timeline_preview_axis_last_pos,
            pointer_pos,
        );
        ui_state.timeline_preview_axis_suppressed = next_sup;
        ui_state.timeline_preview_axis_last_pos = next_pos;
        (!next_sup).then_some(pointer_pos).flatten()
    } else {
        None
    };

    // Recompute playhead geometry after any immediate press/scrub/auto-scroll seek for zero-lag rendering.
    let (playhead_x, playhead_head, playhead_stem, playhead_visible) = if show_ruler {
        let x = (origin_x + (state.timeline_playhead_secs as f32) * px_per_sec).round();
        let vis = x > vp_left - 7.0 && x < rect.max.x + 7.0;
        let head = Rect::from_min_size(Pos2::new(x - 7.0, tl_canvas.playhead_head.min.y), Vec2::splat(14.0));
        let stem = compute_playhead_stem_rect(x, head.max.y - 0.5, tl_canvas.playhead_stem.max.y, ppp);
        (x, head, stem, vis)
    } else {
        (
            tl_canvas.playhead_head.center().x.round(),
            tl_canvas.playhead_head,
            tl_canvas.playhead_stem,
            true,
        )
    };
    // CapCut 9.9 `MainTimeLine.qml` L1788–1795 single-frame ruler highlight rectangle:
    // visible whenever `!previewAxisVisible && zoomPixelSize > VECConstKeys.kRulerPixelSize1s` (`300 px/s`),
    // spanning `[playhead_x, playhead_x + frame_width]` across `timelineRuler.height` (`24px`) in
    // `White1A` (`#3F3F3F` over `#262626`), painted right beneath the playhead U-cap & stem.
    if show_ruler && preview_hover_pt.is_none() {
        let frame_clip = Rect::from_min_max(
            Pos2::new(vp_left, tl_canvas.playhead_head.min.y),
            Pos2::new(rect.max.x - 4.0, tl_canvas.playhead_head.min.y + RULER_HEIGHT_EXPANDED),
        );
        if let Some(frame_box) = compute_playhead_frame_highlight_rect(
            playhead_x,
            tl_canvas.playhead_head.min.y,
            px_per_sec,
            timeline_fps,
            frame_clip,
        ) {
            ui.painter()
                .rect_filled(frame_box, CornerRadius::ZERO, RULER_FRAME_MASK_COLOR);
        }
    }
    let pointer_moved_for_playhead = match (pointer_pos, ui_state.playhead_hover_last_pointer) {
        (Some(cur), Some(prev)) => (cur - prev).length_sq() > 0.01,
        _ => false,
    };
    ui_state.playhead_hover_last_pointer = pointer_pos;

    if playhead_visible {
        let head_hit = playhead_head.expand(4.0).intersect(playhead_clip);
        let head_hovered = head_hit.is_positive()
            && ui
                .interact(
                    head_hit,
                    egui::Id::NULL.with("ed_tl_playhead"),
                    Sense::click_and_drag(),
                )
                .hovered();
        let stem_hovered = if show_ruler
            && !over_any_clip
            && ui_state.trimming_clip.is_none()
            && ui_state.trimming_caption.is_none()
        {
            let stem_hit = Rect::from_min_max(
                Pos2::new(playhead_stem.center().x - 7.0, playhead_head.max.y),
                Pos2::new(playhead_stem.center().x + 7.0, playhead_stem.max.y),
            )
            .intersect(playhead_clip);
            stem_hit.is_positive()
                && ui
                    .interact(stem_hit, egui::Id::NULL.with("ed_tl_playhead_stem"), Sense::drag())
                    .hovered()
        } else {
            false
        };
        let raw_playhead_hovered = !scrub_blocked && (head_hovered || stem_hovered || in_head || in_stem);
        let playhead_pressed = ui_state.playhead_scrubbing;
        let pointer_in_canvas_x = pointer_pos.is_some_and(|p| p.x >= vp_left && p.x <= rect.max.x);
        let show_playhead_cursor = resolve_playhead_hover_cursor(
            ui_state.playhead_hover_cursor_active,
            raw_playhead_hovered,
            playhead_pressed,
            pointer_in_canvas_x,
            fold_hovered,
            pointer_moved_for_playhead,
        );
        ui_state.playhead_hover_cursor_active = show_playhead_cursor;

        if show_playhead_cursor {
            if show_ruler {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_movable_horizontal.clone()));
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
        }
        // Exact CapCut `10.1.0.4336` `MainTimeLine.qml:1813,1889`: when playhead is adsorbed during
        // scrubbing OR when an active clip/caption edge trim snaps onto the playhead, BOTH the U-cap
        // (`header_adsorb.svg`) AND the full vertical stem switch to `#00C1CD` (`Brand_Primary_Default`).
        let playhead_cyan = ui_state.playhead_adsorbed || ui_state.trim_snapped_to_playhead;
        let (head_tint, stem_color) = if show_ruler {
            let stem = if playhead_cyan {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                PLAYHEAD_STEM_COLOR
            };
            (Color32::WHITE, stem)
        } else if playhead_pressed {
            (Color32::WHITE, PLAYHEAD_STEM_COLOR)
        } else {
            (Color32::from_rgb(0x55, 0x55, 0x55), Color32::from_rgb(0x3B, 0x3B, 0x3F))
        };
        let head_tex = if show_ruler && playhead_cyan {
            if playhead_pressed {
                &editor_icons.tl_playhead_adsorb_pressed
            } else {
                &editor_icons.tl_playhead_adsorb
            }
        } else if show_ruler && playhead_pressed {
            &editor_icons.tl_playhead_pressed
        } else {
            &editor_icons.tl_playhead
        };
        // Clip U-cap & stem strictly to `[header_divider.max.x .. rect.max.x]` (`timeLineHeaderCoverArea` +
        // `timelineContainer.clip`), matching CapCut's crisp half-cap edge clipping during edge auto-scroll.
        ui.scope_builder(egui::UiBuilder::new().max_rect(playhead_clip), |ui| {
            ui.set_clip_rect(playhead_clip);
            ui.painter().rect_filled(playhead_stem, CornerRadius::ZERO, stem_color);
            ui.painter().image(head_tex.id(), playhead_head, uv, head_tint);
        });
    } else {
        ui_state.playhead_hover_cursor_active = false;
    }

    // CapCut 10.1 Timeline & Clip Markers (`TimelineTimeMarkItem.qml`, `segmentMarkZ = 21`):
    // Rendered & interacted AFTER `ed_tl_ruler`, clips, AND `ed_tl_playhead`/`ed_tl_playhead_stem`
    // so BOTH Ruler Markers (top) and Clip Markers (below) paint in front of the white stem AND
    // hold the highest pointer hit-test priority (hover, click, right-click, double-click, drag).
    marker_ui::begin_marker_frame(ui_state);
    if has_track_content {
        let tracks_marker_clip = Rect::from_min_max(
            Pos2::new(tl_canvas.header_divider.max.x, tl_canvas.header_divider.min.y),
            Pos2::new(rect.max.x - 4.0, rect.max.y - 10.0),
        );
        marker_ui::paint_and_interact_clip_markers(
            ui,
            tracks_marker_clip,
            origin_x,
            px_per_sec,
            f64::from(timeline_fps),
            state,
            ui_state,
        );
    }
    if show_ruler {
        marker_ui::paint_and_interact_ruler_markers(
            ui,
            ruler_marker_clip,
            origin_x,
            px_per_sec,
            f64::from(timeline_fps),
            state,
            ui_state,
        );
    }

    // CapCut 10.0 `MainTimeLine.qml:1660-1787` Preview Axis (`MainTimeLineAxis`):
    // Hovering across `[00:00 .. total]` while `preview_axis` is ON & paused paints a `1.5px` solid
    // (or dashed `[1, 3]` in Split mode) `#D4A500` (`LVColor.State_Warning_Default`) vertical axis
    // + optional 1-frame `White1A` ruler highlight, live-scrubbing Player frame/timecode (and
    // optional 60ms audio grain in `video and audio` mode) WITHOUT moving the committed white
    // playhead; exiting immediately restores the playhead frame, and pressing `Space` jumps the
    // white playhead to the yellow axis and starts playback (`PlayerControlModelImpl::playOrPauseClicked`).
    if let Some(hp) = preview_hover_pt {
        let total = total_tl_secs;
        let raw_t = (f64::from((hp.x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC))).clamp(0.0, total);
        let hover_t = if px_per_sec > RULER_PIXEL_SIZE_1S {
            let fps = f64::from(timeline_fps.max(1.0));
            ((raw_t * fps).round() / fps).clamp(0.0, total)
        } else {
            raw_t
        };
        let prev_x = (origin_x + (hover_t as f32) * px_per_sec).round();
        let (axis_y_min, axis_y_max) = compute_preview_axis_y_bounds(
            tl_canvas.playhead_head.min.y,
            tl_canvas.scrollbar_rect.min.y,
        );
        let axis_clip = Rect::from_min_max(
            Pos2::new(vp_left, tl_canvas.playhead_head.min.y),
            Pos2::new(vp_right, tl_canvas.scrollbar_rect.min.y),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(axis_clip), |ui| {
            ui.set_clip_rect(axis_clip);
            // 1-frame ruler highlight (`previewFrameMask`, `LVColor.White1A`) when zoomed past 1s.
            let frame_clip = Rect::from_min_max(
                Pos2::new(vp_left, tl_canvas.playhead_head.min.y),
                Pos2::new(vp_right, tl_canvas.playhead_head.min.y + RULER_HEIGHT_EXPANDED),
            );
            if let Some(frame_box) = compute_playhead_frame_highlight_rect(
                prev_x,
                tl_canvas.playhead_head.min.y,
                px_per_sec,
                timeline_fps,
                frame_clip,
            ) {
                ui.painter()
                    .rect_filled(frame_box, CornerRadius::ZERO, RULER_FRAME_MASK_COLOR);
            }
            if state.timeline.select_tool == TimelineSelectTool::Split {
                if let Some((clip_min_y, clip_max_y)) = cutting_axis_clip_band {
                    paint_cutting_axis_line(
                        ui.painter(),
                        prev_x,
                        axis_y_min,
                        axis_y_max,
                        clip_min_y,
                        clip_max_y,
                    );
                } else {
                    paint_preview_axis_line(
                        ui.painter(),
                        prev_x,
                        axis_y_min,
                        axis_y_max,
                        ppp,
                        true,
                    );
                }
            } else {
                paint_preview_axis_line(
                    ui.painter(),
                    prev_x,
                    axis_y_min,
                    axis_y_max,
                    ppp,
                    false,
                );
            }
        });
        let changed = ui_state
            .preview_axis_hover_secs
            .is_none_or(|prev| (prev - hover_t).abs() > 1e-4);
        ui_state.preview_axis_hover_secs = Some(hover_t);
        if changed {
            ui.ctx().request_repaint();
            // Audio scrub grain when `"Preview video and audio"` is enabled (`previewImageAudio`).
            let audio_ok = ui_state.preview_video_and_audio
                && !ui_state.voiceover_dialog.should_mute_project_audio();
            let moved_enough = ui_state
                .preview_axis_last_audio_secs
                .is_none_or(|prev| (prev - hover_t).abs() >= 0.04);
            if audio_ok && moved_enough && (now - ui_state.preview_axis_last_audio_at) >= 0.055 {
                let audible = state
                    .active_audio_clips_at(hover_t)
                    .into_iter()
                    .rev()
                    .find(|(clip, _)| {
                        !state.is_track_audio_silenced(clip.track_index)
                            && clip.volume_linear_gain() > 1e-4
                    });
                if let Some((clip, asset)) = audible {
                    let gain = clip.volume_linear_gain();
                    let src_t = timeline_clip_effective_source_secs(clip, hover_t);
                    ui_state.audio_scrub_worker.request_grain(
                        asset.path.clone(),
                        src_t,
                        gain,
                    );
                    ui_state.preview_axis_last_audio_secs = Some(hover_t);
                    ui_state.preview_axis_last_audio_at = now;
                }
            }
        }
    } else if ui_state.preview_axis_hover_secs.is_some() {
        ui_state.preview_axis_hover_secs = None;
        ui_state.preview_axis_last_audio_secs = None;
        ui_state.audio_scrub_worker.clear();
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        ui.ctx().request_repaint();
    }

    // CapCut 10.0 `MainTimeLine.qml:1668-1695` + `MainTimeLineCuttingAxis::paint`
    // (`VECreator.dll` `0x182a0c270..0x182a0c65c`):
    // Visible ONLY when `!previewEnabled && cuttingEnabled && !is_playing` while hovering an unlocked clip:
    // - Above & below hovered clip: `2px` solid `#3300C1CD` (`Alpha20CY2`).
    // - Inside hovered clip (`clip_top + 3 .. clip_bottom - 1`): `2px` dashed `[1, 2]` `#D4A500` (`State_Warning_Default`).
    let cutting_axis_allowed = state.timeline.select_tool == TimelineSelectTool::Split
        && !state.timeline.preview_axis
        && show_ruler
        && !state.is_playing
        && !scrub_blocked
        && !ui_state.playhead_scrubbing
        && !ui_state.playhead_hover_cursor_active;
    if cutting_axis_allowed {
        if let (Some((clip_min_y, clip_max_y)), Some(hp)) = (cutting_axis_clip_band, pointer_pos) {
            if hp.x >= vp_left && hp.x <= vp_right {
                let axis_x = hp.x.round();
                let axis_clip = Rect::from_min_max(
                    Pos2::new(vp_left, tl_canvas.playhead_head.min.y),
                    Pos2::new(vp_right, tl_canvas.scrollbar_rect.min.y),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(axis_clip), |ui| {
                    ui.set_clip_rect(axis_clip);
                    paint_cutting_axis_line(
                        ui.painter(),
                        axis_x,
                        tl_canvas.playhead_head.min.y,
                        tl_canvas.scrollbar_rect.min.y,
                        clip_min_y,
                        clip_max_y,
                    );
                });
            }
        }
    }

    // 4. Bottom horizontal scrollbar (`MainTimeLine.qml` `ScrollBar.horizontal`: starts right after `timeLineHeader`
    //    divider, `6px` tall pill `radius: 3`, `#404040` (`Transparency_White_012`), hover `#5C5C5C`).
    //    Interactive draggable thumb whenever timeline content exceeds the visible width.
    let sb_track = tl_canvas.scrollbar_rect;
    let sb_thumb = if max_scroll_x > 0.5 {
        let ratio = (viewport_w / content_timeline_w.max(1.0)).clamp(0.08, 1.0);
        let thumb_w = (sb_track.width() * ratio).max(36.0).min(sb_track.width()).round();
        let travel = (sb_track.width() - thumb_w).max(1.0);
        let frac = (ui_state.timeline_scroll_x / max_scroll_x).clamp(0.0, 1.0);
        Rect::from_min_size(
            Pos2::new((sb_track.min.x + frac * travel).round(), sb_track.min.y),
            Vec2::new(thumb_w, sb_track.height()),
        )
    } else {
        sb_track
    };
    let sb_resp = ui.interact(
        sb_track.expand2(Vec2::new(0.0, 3.0)),
        egui::Id::NULL.with("ed_tl_hscroll"),
        if max_scroll_x > 0.5 { Sense::click_and_drag() } else { Sense::hover() },
    );
    if max_scroll_x > 0.5 && sb_resp.dragged() {
        let travel = (sb_track.width() - sb_thumb.width()).max(1.0);
        ui_state.timeline_scroll_x = (ui_state.timeline_scroll_x
            + sb_resp.drag_delta().x / travel * max_scroll_x)
            .clamp(0.0, max_scroll_x);
        if timeline_is_playing {
            ui_state.timeline_follow_suppressed = true;
        }
    } else if max_scroll_x > 0.5 && sb_resp.clicked() {
        if let Some(p) = sb_resp.interact_pointer_pos() {
            let travel = (sb_track.width() - sb_thumb.width()).max(1.0);
            let frac = ((p.x - sb_track.min.x - sb_thumb.width() * 0.5) / travel).clamp(0.0, 1.0);
            ui_state.timeline_scroll_x = frac * max_scroll_x;
            if timeline_is_playing {
                ui_state.timeline_follow_suppressed = true;
            }
        }
    }
    let sb_color = if sb_resp.hovered() || sb_resp.dragged() {
        Color32::from_rgb(0x5C, 0x5C, 0x5C)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x40)
    };
    ui.painter().rect_filled(sb_thumb, CornerRadius::same(3), sb_color);

    // Track header context menus (`TimeLineTrackHeader.qml`: expanded `...` & folded `...`).
    if ui_state.track_more_menu_open {
        show_track_more_menu_popup(ui, state, ui_state, editor_icons, cleartype_text);
    }
    if ui_state.track_fold_menu_open {
        show_track_fold_menu_popup(ui, state, ui_state, cleartype_text);
    }

    // CapCut 10.1 Marker floating overlays (instant `%1\n%2` tooltip, right-click `LVMenu`,
    // and `350×(150+6)` `TimeMarkEditDialog.qml` popover).
    marker_ui::show_marker_floating_overlays(
        ui,
        ui.ctx().content_rect(),
        px_per_sec,
        f64::from(timeline_fps),
        Some(&editor_icons.cursor_split_h),
        state,
        ui_state,
        cleartype_text,
    );

    // CapCut 10.0 `VEToast.qml` white capsule pill centered over the Timeline panel (`3.0s`).
    show_timeline_white_toast(ui, rect, tl_canvas.playhead_head.min.y, ui_state, cleartype_text);

    // Instant `LVToolTip` (`LVToolTipWindow.qml`: `needDelayShow: false`, `#141414`, `r=4`, `4×2` padding,
    // `#C5C5C5` `11px` Regular) floating cleanly over toolbar buttons, track header icons, and `foldLine`.
    let active_tip = if ui_state.left_tb_popup_item.is_some() {
        None
    } else {
        split_hovered_tip.or(tl_hovered_tip)
    };
    if let Some((tip_pos, tip_text)) = active_tip {
        if ui_state.tl_tip_text.as_deref() != Some(tip_text) {
            ui_state.tl_tip_text = Some(tip_text.to_owned());
            ui_state.tl_tip_since = now;
        }
        let elapsed = now - ui_state.tl_tip_since;
        if elapsed >= 0.50 {
            if let Some((title, body)) = tip_text.split_once('\n') {
                paint_rich_feature_tooltip(ui, tip_pos, ui.ctx().content_rect(), title, body, cleartype_text);
            } else {
                paint_instant_lv_tooltip(ui, tip_pos, ui.ctx().content_rect(), tip_text, cleartype_text);
            }
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64((0.50 - elapsed).max(0.01)));
        }
    } else {
        ui_state.tl_tip_text = None;
        if let Some((tip_pos, tip_text)) = track_header_tip {
            paint_instant_lv_tooltip(ui, tip_pos, ui.ctx().content_rect(), tip_text, cleartype_text);
        } else if fold_hovered {
            let tip_text = if ui_state.timeline_header_folded {
                "Expand panel"
            } else {
                "Hide panel"
            };
            let pointer_y = ui
                .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
                .map_or(tl_canvas.header_divider.center().y, |p| p.y);
            paint_instant_lv_tooltip(
                ui,
                Pos2::new(tl_canvas.header_divider.center().x, pointer_y),
                rect,
                tip_text,
                cleartype_text,
            );
        }
    }
}

/// Which Z-pass of Timeline clips to render (`Overlay` above Main Track, `Main` track `0`, or
/// dedicated `Audio` tracks below Main Track).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimelineClipPass {
    Overlay,
    Main,
    Audio,
}

/// Renders one Z-pass of Timeline clips (`Overlay`, `Main`, or dedicated `Audio` tracks).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_timeline_clips_pass(
    ui: &mut egui::Ui,
    clips: &[TimelineClip],
    pass: TimelineClipPass,
    clip_bounds: Rect,
    stack: &TimelineTrackStackLayout,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    drag_media: Option<u64>,
    pointer: Option<Pos2>,
    out: &mut TimelineClipPassOut,
) {
    if !clip_bounds.is_positive() {
        return;
    }
    let (primary_down, alt_held) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.alt));
    let marquee_in_progress = ui_state.timeline_marquee.is_some();
    let select_tool = state.timeline.select_tool;
    let split_mode = select_tool == TimelineSelectTool::Split;
    let directional_mode = matches!(
        select_tool,
        TimelineSelectTool::SelectLeftward | TimelineSelectTool::SelectRightward
    ) && !alt_held;
    let normal_clip_edit = !split_mode && !directional_mode;
    let selected_ids_effective = state.selected_timeline_clip_ids_effective();
    let multi_selected_count = selected_ids_effective.len();
    let group_drag_active = ui_state.directional_group_drag.as_ref().is_some_and(|d| d.active);

    for clip in clips {
        let matches_pass = match pass {
            TimelineClipPass::Main => clip.track_index == 0,
            TimelineClipPass::Overlay => is_overlay_track_index(clip.track_index),
            TimelineClipPass::Audio => is_audio_track_index(clip.track_index),
        };
        if !matches_pass {
            continue;
        }
        // Hide actively dragged clip(s) in their source lane while they float on top of placeholders
        // (`MainTimeLineSegment.qml`: dragged clip(s) elevate above tracks and dark gray placeholders).
        if ui_state
            .dragging_timeline_clip
            .as_ref()
            .is_some_and(|d| d.active && d.clip_ids.contains(&clip.id))
            || ui_state
                .directional_group_drag
                .as_ref()
                .is_some_and(|d| d.active && d.clip_ids.contains(&clip.id))
        {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id).cloned() else {
            continue;
        };
        let (clip_min_y, clip_band_h) = stack.clip_vertical_band(clip.track_index);
        let track_locked = state.is_track_locked(clip.track_index);
        let track_muted = state.is_track_muted(clip.track_index);
        let clip_rect = compute_timeline_clip_rect(
            origin_x,
            clip.start_secs,
            clip.end_secs(),
            px_per_sec,
            clip_min_y,
            clip_band_h,
        );
        let vis = clip_rect.intersect(clip_bounds);
        let trimming_this_clip = ui_state.trimming_clip.is_some_and(|(id, _)| id == clip.id);
        if !vis.is_positive() && !trimming_this_clip {
            continue;
        }
        ui_state.marker_ui.visible_clip_anchors.push((
            clip.id,
            clip_rect,
            clip.disabled || state.is_track_hidden(clip.track_index),
        ));
        let is_currently_selected = !track_locked && state.is_timeline_clip_selected(clip.id);
        let minimal_mode = TrackHeightMode::is_minimal_clip_height(clip_rect.height());
        let is_audio_only =
            clip.quick_tools.is_extracted_audio || asset.kind == MediaAssetKind::Audio;
        let clip_head_h = if is_audio_only {
            AUDIO_CLIP_HEAD_H
        } else {
            TIMELINE_CLIP_HEAD_H
        };
        let has_audio_strip = !minimal_mode
            && asset.kind != MediaAssetKind::Photo
            && !clip.is_frozen()
            && !clip.quick_tools.audio_extracted;
        let clip_waveform_size = state.track_waveform_size(clip.track_index);
        let wave_h = if !has_audio_strip {
            0.0
        } else if is_audio_only {
            (clip_rect.height() - clip_head_h).max(0.0)
        } else {
            clip_waveform_size.waveform_height_for_track_px(
                clip_rect.height(),
                clip_head_h,
                clip.track_index == 0,
            )
        };
        let fade_anchor_hovered = vis.is_positive()
            && has_audio_strip
            && !track_locked
            && !split_mode
            && clip_rect.width() >= 24.0
            && pointer.is_some_and(|p| {
                // Keep the outer clip trim borders (`<= 2.5px` inside each edge + outer `3px` cap)
                // exclusively for trim handles so Audio clips (`anchor_y = top + 21px`, right beside
                // the vertical center of a `50px` audio clip) never lose their trim handles to the
                // adjacent `4px` fade-in/fade-out dot (`f_020.png`).
                p.x >= clip_rect.min.x + 2.5
                    && p.x <= clip_rect.max.x - 2.5
                    && {
                        let anchor_y = compute_fade_anchor_y_for_clip(clip_rect, is_audio_only);
                        let left_c = Pos2::new((clip_rect.min.x + 5.0).round(), anchor_y);
                        let right_c = Pos2::new((clip_rect.max.x - 5.0).round(), anchor_y);
                        p.distance(left_c) <= 4.0 || p.distance(right_c) <= 4.0
                    }
            });
        let pointer_in_clip = vis.is_positive() && !track_locked && pointer.is_some_and(|p| vis.contains(p));
        if pointer_in_clip {
            out.over_any_clip = true;
            if split_mode && !marquee_in_progress && !ui_state.playhead_scrubbing {
                out.hovered_clip_band = Some((clip_rect.min.y, clip_rect.max.y));
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_split_cut.clone()));
            } else if directional_mode
                && !fade_anchor_hovered
                && !marquee_in_progress
                && !ui_state.playhead_scrubbing
                && !group_drag_active
            {
                let cur = if select_tool == TimelineSelectTool::SelectLeftward {
                    &editor_icons.cursor_select_leftward
                } else {
                    &editor_icons.cursor_select_rightward
                };
                ui.ctx().set_cursor_image(Some(cur.clone()));
            }
        }

        let resp = vis.is_positive().then(|| {
            ui.interact(
                vis,
                egui::Id::NULL.with(("ed_tl_clip", clip.id)),
                if track_locked {
                    Sense::click()
                } else {
                    Sense::click_and_drag()
                },
            )
        });
        if resp.as_ref().is_some_and(egui::Response::secondary_clicked)
            && !marquee_in_progress
            && !ui_state.media_click_over_popup
        {
            let anchor = resp
                .as_ref()
                .and_then(egui::Response::interact_pointer_pos)
                .or(pointer)
                .unwrap_or(vis.center());
            out.right_clicked_clip = Some((clip.id, anchor));
        }
        if !track_locked
            && resp.as_ref().is_some_and(egui::Response::clicked)
            && !marquee_in_progress
            && !ui_state.media_click_over_popup
        {
            out.clicked_clip = Some(clip.id);
            out.clicked_clip_x = resp
                .as_ref()
                .and_then(egui::Response::interact_pointer_pos)
                .or(pointer)
                .map(|p| p.x);
        }

        // Left / right clip edge trim handles (`MainTimeLineSegment.qml` L99-101, L1074-1086, L1352, L1563):
        // Active in `Select`, `Select leftward`, and `Select rightward` (disabled only in `Split` mode!).
        // Keep the active trim widget alive even if the cursor passes over the adjacent fade anchor
        // or the edge auto-scrolls outside `clip_bounds`, so `<|>` stays locked and drag never drops.
        let mut edge_hovered = false;
        let can_show_trim_edges = (is_currently_selected && clip_rect.width() >= 4.0)
            || clip_rect.width() >= 8.0
            || trimming_this_clip;
        if !split_mode
            && !track_locked
            && !marquee_in_progress
            && (!fade_anchor_hovered || trimming_this_clip)
            && can_show_trim_edges
            && !ui_state.dragging_timeline_clip.as_ref().is_some_and(|d| d.active)
            && !group_drag_active
        {
            let inner_w = (clip_rect.width() * 0.35).clamp(2.0, 6.0);
            for is_left in [true, false] {
                let trimming_this_edge = ui_state.trimming_clip == Some((clip.id, is_left));
                let edge_rect = if is_currently_selected {
                    if is_left {
                        Rect::from_min_size(
                            Pos2::new(clip_rect.min.x - TIMELINE_RANGE_SLIDER_W, clip_rect.min.y),
                            Vec2::new(TIMELINE_RANGE_SLIDER_W + inner_w, clip_rect.height()),
                        )
                    } else {
                        Rect::from_min_size(
                            Pos2::new(clip_rect.max.x - inner_w, clip_rect.min.y),
                            Vec2::new(inner_w + TIMELINE_RANGE_SLIDER_W, clip_rect.height()),
                        )
                    }
                } else if is_left {
                    Rect::from_min_size(clip_rect.min, Vec2::new(inner_w, clip_rect.height()))
                } else {
                    Rect::from_min_size(
                        Pos2::new(clip_rect.max.x - inner_w, clip_rect.min.y),
                        Vec2::new(inner_w, clip_rect.height()),
                    )
                };
                let raw_edge_vis = edge_rect.intersect(clip_bounds);
                let edge_vis = if raw_edge_vis.is_positive() {
                    raw_edge_vis
                } else if trimming_this_edge && clip_bounds.is_positive() {
                    let cx = edge_rect
                        .center()
                        .x
                        .clamp(clip_bounds.min.x, (clip_bounds.max.x - 1.0).max(clip_bounds.min.x));
                    let cy = edge_rect
                        .center()
                        .y
                        .clamp(clip_bounds.min.y, (clip_bounds.max.y - 1.0).max(clip_bounds.min.y));
                    Rect::from_min_size(Pos2::new(cx, cy), Vec2::splat(1.0))
                } else {
                    continue;
                };
                let eresp = ui.interact(
                    edge_vis,
                    egui::Id::NULL.with(("ed_tl_clip_trim", clip.id, is_left)),
                    Sense::click_and_drag(),
                );
                if eresp.secondary_clicked()
                    && !marquee_in_progress
                    && !ui_state.media_click_over_popup
                {
                    let anchor = eresp.interact_pointer_pos().or(pointer).unwrap_or(edge_vis.center());
                    out.right_clicked_clip = Some((clip.id, anchor));
                }
                if eresp.clicked() && !marquee_in_progress && !ui_state.media_click_over_popup {
                    out.clicked_clip = Some(clip.id);
                    out.clicked_clip_x = eresp.interact_pointer_pos().or(pointer).map(|p| p.x);
                }
                if eresp.hovered()
                    || eresp.dragged()
                    || eresp.is_pointer_button_down_on()
                    || (trimming_this_edge && primary_down)
                {
                    edge_hovered = true;
                    out.over_any_clip = true;
                    out.any_edge_hovered = true;
                    let use_multi_cursor = is_currently_selected && multi_selected_count > 1;
                    let cur = match (use_multi_cursor, is_left) {
                        (true, true) => &editor_icons.cursor_multi_cut_left,
                        (true, false) => &editor_icons.cursor_multi_cut_right,
                        (false, true) => &editor_icons.cursor_cut_left,
                        (false, false) => &editor_icons.cursor_cut_right,
                    };
                    ui.ctx().set_cursor_image(Some(cur.clone()));
                }
                if eresp.drag_started() || eresp.dragged() || eresp.drag_stopped() {
                    let dx_secs = f64::from(eresp.drag_delta().x / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
                    out.trim_delta = Some((
                        clip.id,
                        is_left,
                        dx_secs,
                        eresp.drag_started(),
                        eresp.drag_stopped(),
                    ));
                }
            }
        }
        if !vis.is_positive() {
            continue;
        }

        // Interactive horizontal audio volume line (`MainTimeLineSegmentVideo.qml` `SegmentKeyFrameAudioLine`
        // L1587-1693 + `VECreator.dll` `0x182a0b460`/`0x182a0b530` log dB curve + `0x182a0889a` `SizeVerCursor`),
        // plus draggable Fade-in / Fade-out circular anchors (`MainTimeLineSegmentAudio.qml` L952-1165).
        let mut live_clip = clip.clone();
        let wave_rect = Rect::from_min_max(
            Pos2::new(
                clip_rect.min.x,
                (clip_rect.max.y - wave_h).max(clip_rect.min.y + clip_head_h),
            ),
            clip_rect.max,
        );
        let mut fade_hovered_or_dragged = false;
        let is_dragging_fade_in = ui_state.dragging_fade_clip == Some((clip.id, true));
        let is_dragging_fade_out = ui_state.dragging_fade_clip == Some((clip.id, false));
        let is_dragging_fade_this = is_dragging_fade_in || is_dragging_fade_out;
        if normal_clip_edit
            && has_audio_strip
            && live_clip.meta.audio_basic.basic_enabled
            && !track_locked
            && !marquee_in_progress
            && ui_state.trimming_clip.is_none()
            && ui_state.dragging_volume_clip_id.is_none()
            && !ui_state.dragging_timeline_clip.as_ref().is_some_and(|d| d.active)
            && clip_rect.width() >= 24.0
        {
            let anchor_y = compute_fade_anchor_y_for_clip(clip_rect, is_audio_only);
            let max_fade = live_clip.max_fade_duration_secs();
            let safe_pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
            let fin_px = live_clip.meta.audio_basic.fade_in_secs.clamp(0.0, max_fade) * safe_pps;
            let fout_px = live_clip.meta.audio_basic.fade_out_secs.clamp(0.0, max_fade) * safe_pps;
            let left_ax = (clip_rect.min.x + fin_px).clamp(clip_rect.min.x + 5.0, clip_rect.max.x - 5.0);
            let right_ax = (clip_rect.max.x - fout_px).clamp(clip_rect.min.x + 5.0, clip_rect.max.x - 5.0);

            for (is_fade_in, ax, dragging_this) in [
                (true, left_ax, is_dragging_fade_in),
                (false, right_ax, is_dragging_fade_out),
            ] {
                if is_dragging_fade_this && !dragging_this {
                    continue;
                }
                let raw_hit = if is_fade_in && fin_px < 4.0 {
                    Rect::from_min_max(
                        Pos2::new(clip_rect.min.x + 4.5, anchor_y - 6.0),
                        Pos2::new(clip_rect.min.x + 13.5, anchor_y + 6.0),
                    )
                } else if !is_fade_in && fout_px < 4.0 {
                    Rect::from_min_max(
                        Pos2::new(clip_rect.max.x - 13.5, anchor_y - 6.0),
                        Pos2::new(clip_rect.max.x - 4.5, anchor_y + 6.0),
                    )
                } else {
                    Rect::from_center_size(Pos2::new(ax, anchor_y), Vec2::splat(13.0))
                };
                let hit = raw_hit.intersect(clip_bounds);
                let interact_rect = if dragging_this && !hit.is_positive() {
                    vis
                } else {
                    hit
                };
                if interact_rect.is_positive() {
                    let fresp = ui.interact(
                        interact_rect,
                        egui::Id::NULL.with(("ed_tl_clip_fade", clip.id, is_fade_in)),
                        Sense::click_and_drag(),
                    );
                    let fade_pressed = fresp.is_pointer_button_down_on() || fresp.dragged();
                    if !edge_hovered && (fresp.hovered() || fade_pressed || dragging_this) {
                        fade_hovered_or_dragged = true;
                        out.over_any_clip = true;
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    if fade_pressed {
                        let started = !dragging_this;
                        if let Some(p) = fresp.interact_pointer_pos().or(pointer) {
                            let raw_secs = if is_fade_in {
                                (p.x - clip_rect.min.x) / safe_pps
                            } else {
                                (clip_rect.max.x - p.x) / safe_pps
                            };
                            let rounded = ((raw_secs.clamp(0.0, max_fade)) * 10.0).round() / 10.0;
                            let new_secs = if rounded < 0.05 { 0.0 } else { rounded };
                            if is_fade_in {
                                live_clip.meta.audio_basic.fade_in_secs = new_secs;
                            } else {
                                live_clip.meta.audio_basic.fade_out_secs = new_secs;
                            }
                            out.fade_update = Some((clip.id, is_fade_in, new_secs, started, false));
                            let tip_anchor = Pos2::new(
                                p.x.clamp(vis.min.x, vis.max.x),
                                anchor_y,
                            );
                            out.volume_tooltip = Some((tip_anchor, format!("{new_secs:.1}s")));
                        }
                    } else if dragging_this || fresp.drag_stopped() {
                        let cur_secs = if is_fade_in {
                            live_clip.meta.audio_basic.fade_in_secs
                        } else {
                            live_clip.meta.audio_basic.fade_out_secs
                        };
                        out.fade_update = Some((clip.id, is_fade_in, cur_secs, false, true));
                    }
                }
            }
        }

        let mut vol_hovered_or_dragged = false;
        if normal_clip_edit
            && has_audio_strip
            && !track_locked
            && !marquee_in_progress
            && !fade_hovered_or_dragged
            && ui_state.dragging_fade_clip.is_none()
            && ui_state.trimming_clip.is_none()
            && !ui_state.dragging_timeline_clip.as_ref().is_some_and(|d| d.active)
            && wave_rect.height() >= 4.0
            && clip_rect.width() >= 16.0
        {
            let cur_vol_y = wave_rect.min.y
                + volume_db_to_y(
                    live_clip.effective_volume_db_at(state.timeline_playhead_secs),
                    wave_rect.height(),
                );
            let vol_hit = Rect::from_min_max(
                Pos2::new(clip_rect.min.x + 6.0, cur_vol_y - 3.0),
                Pos2::new(clip_rect.max.x - 6.0, cur_vol_y + 3.0),
            )
            .intersect(clip_bounds);
            let is_dragging_this = ui_state.dragging_volume_clip_id == Some(clip.id);
            let interact_rect = if is_dragging_this && !vol_hit.is_positive() {
                vis
            } else {
                vol_hit
            };
            if interact_rect.is_positive() {
                let vresp = ui.interact(
                    interact_rect,
                    egui::Id::NULL.with(("ed_tl_clip_vol", clip.id)),
                    Sense::click_and_drag(),
                );
                let vol_pressed = vresp.is_pointer_button_down_on() || vresp.dragged();
                if !edge_hovered && (vresp.hovered() || vol_pressed) {
                    vol_hovered_or_dragged = true;
                    out.over_any_clip = true;
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }
                if vol_pressed {
                    let started = !is_dragging_this;
                    if let Some(p) = vresp.interact_pointer_pos().or(pointer) {
                        let new_db = if vresp.dragged() {
                            let local_y = (p.y - wave_rect.min.y).clamp(0.0, wave_rect.height());
                            let raw_db = y_to_volume_db(local_y, wave_rect.height());
                            let rounded = (raw_db * 10.0).round() / 10.0;
                            if rounded.abs() < 0.05 { 0.0 } else { rounded }
                        } else {
                            live_clip.volume_db
                        };
                        live_clip.volume_db = new_db;
                        out.volume_update = Some((clip.id, new_db, started, false));
                        let tip_local_y = (p.y - wave_rect.min.y)
                            .clamp(-wave_rect.height() * 0.5, wave_rect.height());
                        let tip_anchor = Pos2::new(
                            p.x.clamp(vis.min.x, vis.max.x),
                            wave_rect.min.y + tip_local_y,
                        );
                        out.volume_tooltip = Some((tip_anchor, format_volume_db_tip(new_db)));
                    }
                } else if is_dragging_this || vresp.drag_stopped() {
                    out.volume_update = Some((clip.id, live_clip.volume_db, false, true));
                }
            }
        }

        // Start unified 2D intra-timeline clip body drag (single clip OR multi-selected clip group!)
        // outside trim edges and the audio volume line (`MainTimeLineSegment.qml:854-891`).
        if let Some(resp) = resp.as_ref() {
            if normal_clip_edit
                && !track_locked
                && !marquee_in_progress
                && !edge_hovered
                && !vol_hovered_or_dragged
                && !fade_hovered_or_dragged
                && ui_state.trimming_clip.is_none()
                && ui_state.dragging_volume_clip_id.is_none()
                && ui_state.dragging_fade_clip.is_none()
                && ui_state.dragging_timeline_clip.is_none()
                && ui_state.directional_group_drag.is_none()
                && drag_media.is_none()
                && !ui_state.playhead_scrubbing
                && out.started_body_drag.is_none()
                && resp.is_pointer_button_down_on()
                && primary_down
            {
                if let Some(p) = resp.interact_pointer_pos().or(pointer) {
                    let clip_ids: Vec<u64> = if is_currently_selected && multi_selected_count > 1 {
                        selected_ids_effective
                            .iter()
                            .copied()
                            .filter(|id| {
                                state
                                    .timeline_clips
                                    .iter()
                                    .find(|c| c.id == *id)
                                    .is_some_and(|c| !state.is_track_locked(c.track_index))
                            })
                            .collect()
                    } else {
                        vec![clip.id]
                    };
                    out.started_body_drag = Some(TimelineClipDragState {
                        clip_id: clip.id,
                        clip_ids,
                        grab_offset_x: p.x - clip_rect.min.x,
                        grab_offset_y: p.y - clip_rect.min.y,
                        orig_clip_h: clip_rect.height(),
                        press_pos: p,
                        active: false,
                        float_dx_px: 0.0,
                        float_dy_px: 0.0,
                        commit_delta_secs: 0.0,
                        float_rect: clip_rect,
                        target: None,
                    });
                }
            }
        }

        let selected = is_currently_selected
            || out
                .volume_update
                .is_some_and(|(id, _, _, stopped)| id == clip.id && !stopped)
            || out
                .fade_update
                .is_some_and(|(id, _, _, _, stopped)| id == clip.id && !stopped);
        let clip_hovered = !marquee_in_progress
            && (pointer_in_clip
                || edge_hovered
                || vol_hovered_or_dragged
                || fade_hovered_or_dragged
                || ui_state.trimming_clip.is_some_and(|(id, _)| id == clip.id)
                || ui_state
                    .dragging_timeline_clip
                    .as_ref()
                    .is_some_and(|d| d.active && d.clip_id == clip.id));
        ui.scope_builder(egui::UiBuilder::new().max_rect(vis), |ui| {
            ui.set_clip_rect(vis);
            paint_timeline_clip(
                ui,
                clip_rect,
                &live_clip,
                &asset,
                px_per_sec,
                clip_waveform_size,
                track_muted,
                vol_hovered_or_dragged,
                selected,
                ui_state,
                cleartype_text,
            );
            // Hover fade-in / fade-out circular anchors (`MainTimeLineSegmentVideo.qml` L124-127, L3014-3142;
            // `MainTimeLineSegmentAudio.qml` L958-990: `clip_top + 21px` for Audio, `clip_bot - 16px` for Video),
            // positioned at `fadeInDuration * px_per_sec` / `width - fadeOutDuration * px_per_sec` when `Basic` is checked.
            if clip_hovered
                && has_audio_strip
                && live_clip.meta.audio_basic.basic_enabled
                && !track_locked
                && clip_rect.width() >= 24.0
            {
                let anchor_y = compute_fade_anchor_y_for_clip(clip_rect, is_audio_only);
                let max_fade = live_clip.max_fade_duration_secs();
                let fin_px = live_clip.meta.audio_basic.fade_in_secs.clamp(0.0, max_fade) * px_per_sec;
                let fout_px = live_clip.meta.audio_basic.fade_out_secs.clamp(0.0, max_fade) * px_per_sec;
                let left_ax = (clip_rect.min.x + fin_px)
                    .clamp(clip_rect.min.x + 5.0, clip_rect.max.x - 5.0);
                let right_ax = (clip_rect.max.x - fout_px)
                    .clamp(clip_rect.min.x + 5.0, clip_rect.max.x - 5.0);
                for ax in [left_ax, right_ax] {
                    let center = Pos2::new(ax.round(), anchor_y);
                    ui.painter().circle_filled(center, 4.0, Color32::WHITE);
                    ui.painter()
                        .circle_filled(center, 2.0, Color32::from_rgb(0x14, 0x14, 0x14));
                }
            }
            // CapCut 10.0 Transform keyframe diamond markers (`MainTimeLineSegmentVideo.qml`):
            // solid `#00C1CD` cyan when playhead sits on the keyframe, crisp white diamond otherwise.
            if !live_clip.transform_keyframes.is_empty() {
                let kf_y = (clip_rect.min.y + TIMELINE_CLIP_HEAD_H + 8.0)
                    .min(clip_rect.max.y - 7.0)
                    .round();
                let local_playhead = live_clip.local_offset_secs(state.timeline_playhead_secs);
                let playhead_in_clip = state.timeline_playhead_secs >= live_clip.start_secs - 1e-4
                    && state.timeline_playhead_secs <= live_clip.end_secs() + 1e-4;
                for offset in live_clip.transform_keyframes.all_unique_offsets() {
                    let kx = (clip_rect.min.x + (offset as f32) * px_per_sec)
                        .clamp(clip_rect.min.x + 4.0, clip_rect.max.x - 4.0)
                        .round();
                    let active = playhead_in_clip
                        && (offset - local_playhead).abs() <= capcut_core::editor::KEYFRAME_TIME_EPS_SECS;
                    let d = 4.2_f32;
                    let pts = vec![
                        Pos2::new(kx, kf_y - d),
                        Pos2::new(kx + d, kf_y),
                        Pos2::new(kx, kf_y + d),
                        Pos2::new(kx - d, kf_y),
                    ];
                    let fill = if active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::WHITE
                    };
                    ui.painter().add(egui::Shape::convex_polygon(
                        pts,
                        fill,
                        Stroke::new(1.0, Color32::from_rgb(0x14, 0x14, 0x18)),
                    ));
                }
            }
            // CapCut 10.0 `KFTypeVolume` keyframe diamond markers along `SegmentKeyFrameAudioLine`:
            // solid `#00C1CD` cyan when playhead sits on the keyframe, crisp white diamond otherwise.
            if has_audio_strip
                && !live_clip.meta.audio_basic.volume_keyframes.is_empty()
                && wave_rect.height() >= 4.0
            {
                let local_playhead = live_clip.local_offset_secs(state.timeline_playhead_secs);
                let playhead_in_clip = state.timeline_playhead_secs >= live_clip.start_secs - 1e-4
                    && state.timeline_playhead_secs <= live_clip.end_secs() + 1e-4;
                let kf_painter = ui.painter().with_clip_rect(vis);
                for kf in &live_clip.meta.audio_basic.volume_keyframes {
                    let kx = (clip_rect.min.x + (kf.offset_secs as f32) * px_per_sec)
                        .clamp(clip_rect.min.x + 4.0, clip_rect.max.x - 4.0)
                        .round();
                    let ky = (wave_rect.min.y + volume_db_to_y(kf.value, wave_rect.height()))
                        .clamp(wave_rect.min.y + 4.0, wave_rect.max.y - 4.0)
                        .round();
                    let active = playhead_in_clip
                        && (kf.offset_secs - local_playhead).abs()
                            <= capcut_core::editor::KEYFRAME_TIME_EPS_SECS;
                    let d = 4.0_f32;
                    let pts = vec![
                        Pos2::new(kx, ky - d),
                        Pos2::new(kx + d, ky),
                        Pos2::new(kx, ky + d),
                        Pos2::new(kx - d, ky),
                    ];
                    let fill = if !live_clip.meta.audio_basic.basic_enabled {
                        Color32::from_rgb(0x8E, 0x8E, 0x93)
                    } else if active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::WHITE
                    };
                    kf_painter.add(egui::Shape::convex_polygon(
                        pts,
                        fill,
                        Stroke::new(1.0, Color32::from_rgb(0x14, 0x14, 0x18)),
                    ));
                }
            }
            // CapCut 10.0 inline Variable Speed Animation curve overlay (`Show variable speed animation`):
            // interactive polyline + draggable cyan speed control dots directly on the clip body.
            if live_clip.has_variable_speed()
                && ui_state.expanded_speed_curve_clips.contains(&live_clip.id)
                && clip_rect.width() >= 28.0
            {
                let top_y = (clip_rect.min.y + TIMELINE_CLIP_HEAD_H + 4.0).min(clip_rect.max.y - 6.0);
                let bot_y = (clip_rect.max.y - 4.0).max(top_y + 4.0);
                let span_y = (bot_y - top_y).max(1.0);
                let pts_screen: Vec<Pos2> = live_clip
                    .meta
                    .speed_curve_points
                    .iter()
                    .map(|p| {
                        let px = clip_rect.min.x + p.t.clamp(0.0, 1.0) * clip_rect.width();
                        // Log-scaled speed mapping: 0.1x -> bottom, 1.0x -> mid, 10.0x -> top
                        let norm = ((p.speed.clamp(0.1, 10.0).log10() + 1.0) * 0.5).clamp(0.0, 1.0);
                        let py = bot_y - norm * span_y;
                        Pos2::new(px, py)
                    })
                    .collect();
                if pts_screen.len() >= 2 {
                    ui.painter().add(egui::Shape::line(
                        pts_screen.clone(),
                        Stroke::new(1.8, rgb(EditorPalette::BRAND_CYAN)),
                    ));
                }
                for (pidx, pt_pos) in pts_screen.iter().enumerate() {
                    let dot_r = Rect::from_center_size(*pt_pos, Vec2::splat(10.0));
                    let dresp = ui.interact(
                        dot_r,
                        egui::Id::NULL.with(("ed_tl_speed_pt", live_clip.id, pidx)),
                        Sense::drag(),
                    );
                    if dresp.hovered() || dresp.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                    }
                    if dresp.dragged()
                        && let Some(cur_p) = dresp.interact_pointer_pos()
                    {
                        let norm = ((bot_y - cur_p.y) / span_y).clamp(0.0, 1.0);
                        let new_speed = 10.0_f32.powf(norm * 2.0 - 1.0).clamp(0.1, 10.0);
                        out.speed_curve_update = Some((live_clip.id, pidx, new_speed));
                    }
                    ui.painter().circle_filled(*pt_pos, 3.6, Color32::WHITE);
                    ui.painter().circle_stroke(
                        *pt_pos,
                        3.6,
                        Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN)),
                    );
                }
            }
        });
        if selected {
            out.selected_borders.push((clip_rect, clip_bounds));
        }
    }
}

/// Renders the populated timeline track stack in exact CapCut Z-order:
/// 1. Vertically scrollable overlay video tracks (`track_index >= 1`) + 5-icon headers + overlay clips,
///    clipped strictly above `bottomAdsorbRect` when adsorbed.
/// 2. CapCut `bottomAdsorbRect` (`Fill_Background_Level4` `#2F2F2F` + `1px #000000` top hairline).
/// 3. Main video track (`track_index == 0`) lane, 5-icon header, `Cover` tile, and main clips.
/// 4. Active clip/media drag cues (placeholders, cyan insert/snap lines, `50px` ghost) + vertical scrollbar.
/// Returns `(over_any_clip, hovered_header_tooltip, hovered_cutting_clip_y_band)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_main_track_content(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    origin_x: f32,
    px_per_sec: f32,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    drag_media: Option<u64>,
    drag_text_label: Option<&str>,
    pointer: Option<Pos2>,
    fold_hovered: bool,
) -> (bool, Option<(Pos2, &'static str)>, Option<(f32, f32)>) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);
    let has_clips = state.has_any_timeline_content();
    let clip_h = if has_clips {
        state.main_track.height_mode.clip_height_px()
    } else {
        TIMELINE_EMPTY_MAIN_CLIP_H
    };
    let overlay_heights = state.overlay_track_heights();
    let audio_heights = state.audio_track_heights();
    let caption_lane_count = state.caption_lane_count();
    let mut stack = compute_timeline_track_stack_with_heights_and_captions(
        panel_rect,
        canvas,
        clip_h,
        &overlay_heights,
        &audio_heights,
        caption_lane_count,
        ui_state.timeline_scroll_x,
        ui_state.timeline_scroll_y,
    );
    ui_state.timeline_scroll_y = stack.scroll_y;
    ui_state.timeline_max_scroll_y = stack.max_scroll_y;
    let vscroll_moved_by_input = ui_state
        .timeline_vscroll_pending_from
        .take()
        .is_some_and(|prev| (stack.scroll_y - prev).abs() > 0.01);

    // Process active intra-timeline clip body drag (`MainTimeLineSegment.qml:888-911`):
    // - Keeps `state.timeline_clips` rock-solid while dragging (no mid-drag track collapse/bounce).
    // - Floats the dragged clip freely in 2D `(X, Y)` over gray bordered placeholders (`74px` main /
    //   `50px` overlay) or full-width `1.5px` `#004D52` cyan track-insertion lines.
    // - Commits cleanly ONCE on mouse release (collapsing empty tracks & updating `bottomAdsorbRect`).
    let (primary_pressed, primary_down, esc_pressed, ctrl_held, alt_held) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.key_pressed(egui::Key::Escape),
            i.modifiers.ctrl || i.modifiers.command,
            i.modifiers.alt,
        )
    });
    if primary_pressed && pointer.is_some_and(|p| panel_rect.contains(p)) {
        ui_state.previewing_sticker = None;
        ui_state.hover_preview_sticker = None;
    }
    let select_tool = state.timeline.select_tool;
    let split_mode = select_tool == TimelineSelectTool::Split;
    let directional_mode = matches!(
        select_tool,
        TimelineSelectTool::SelectLeftward | TimelineSelectTool::SelectRightward
    ) && !alt_held;

    let mut just_finished_clip_drag = false;
    let mut released_clip_click: Option<u64> = None;

    // Process active CapCut 10.0 horizontal directional group drag (`Select leftward` / `Select rightward` —
    // `MainTimeLine.qml:892-996`, `Y` locked to `lastInNull.y`):
    // - Keeps `state.timeline_clips` intact while dragging (no mid-drag track mutation or gap flash).
    // - Floats all dragged clips horizontally above Main Track dark gray per-clip placeholders (`#3A3A3A`
    //   + `1px #444444`) with all-edge `6px` snapping (`#004D52` vertical snap line).
    // - Commits ONCE on mouse release (respecting `main_track_magnet` compaction/reordering on Main Track!).
    if split_mode
        || ui_state.trimming_clip.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.playhead_scrubbing
        || drag_media.is_some()
        || drag_text_label.is_some()
    {
        ui_state.directional_group_drag = None;
    } else if let Some(mut gdrag) = ui_state.directional_group_drag.take() {
        if esc_pressed {
            // Cancel cleanly without touching `state.timeline_clips`.
        } else if !primary_down {
            if gdrag.active {
                just_finished_clip_drag = true;
                if state.commit_group_drag_horizontally(&gdrag.clip_ids, gdrag.commit_delta_secs) {
                    ui_state.reset_player_cache();
                }
            }
        } else {
            if let Some(p) = pointer {
                if !gdrag.active && ((p.x - gdrag.press_pos.x).abs() > 6.0 || (p.y - gdrag.press_pos.y).abs() > 6.0) {
                    gdrag.active = true;
                }
                if gdrag.active {
                    let min_start = state
                        .timeline_clips
                        .iter()
                        .filter(|c| gdrag.clip_ids.contains(&c.id) && !state.is_track_locked(c.track_index))
                        .map(|c| c.start_secs)
                        .fold(f64::INFINITY, f64::min);
                    let group_min_start = if min_start.is_finite() { min_start } else { 0.0 };
                    let raw_dx_px = p.x - gdrag.press_pos.x;
                    let raw_delta_secs = f64::from(raw_dx_px / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
                    let (snapped_delta, snap_x) = snap_group_drag_delta_secs(
                        raw_delta_secs,
                        &gdrag.clip_ids,
                        group_min_start,
                        origin_x,
                        px_per_sec,
                        state,
                    );
                    if let Some(sd) = snapped_delta {
                        gdrag.drag_dx_px = (sd as f32) * px_per_sec;
                        gdrag.commit_delta_secs = sd.max(-group_min_start);
                        gdrag.snap_line_x = snap_x;
                    } else {
                        gdrag.drag_dx_px = raw_dx_px;
                        gdrag.commit_delta_secs = raw_delta_secs.max(-group_min_start);
                        gdrag.snap_line_x = None;
                    }
                    if directional_mode {
                        let cur = if select_tool == TimelineSelectTool::SelectLeftward {
                            &editor_icons.cursor_select_leftward
                        } else {
                            &editor_icons.cursor_select_rightward
                        };
                        ui.ctx().set_cursor_image(Some(cur.clone()));
                    }
                    ui.ctx().request_repaint();
                }
            }
            ui_state.directional_group_drag = Some(gdrag);
        }
    }
    if ui_state.trimming_clip.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.playhead_scrubbing
        || drag_media.is_some()
    {
        ui_state.dragging_timeline_clip = None;
    } else if let Some(mut drag) = ui_state.dragging_timeline_clip.take() {
        let mut recompute_stack = false;
        if esc_pressed {
            // Cancel cleanly without mutating `state.timeline_clips`.
        } else if !primary_down {
            if drag.active {
                just_finished_clip_drag = true;
                if let Some(target) = drag.target {
                    let prev_snapshot = state.timeline_clips.clone();
                    let prev_ov = state.overlay_track_count();
                    let (target_track, insert_new) = match target {
                        TimelineDragTarget::ExistingTrack { track_index, .. } => (track_index, false),
                        TimelineDragTarget::InsertOverlayTrack {
                            insert_track_index, ..
                        }
                        | TimelineDragTarget::InsertAudioTrack {
                            insert_track_index, ..
                        } => (insert_track_index, true),
                    };
                    let moved = state.move_timeline_clips_group(
                        &drag.clip_ids,
                        drag.clip_id,
                        target_track,
                        drag.commit_delta_secs,
                        insert_new,
                    );
                    if moved {
                        state.finish_clip_move_cleanup();
                        if state.timeline_clips != prev_snapshot {
                            state.timeline_undo_stack.push(prev_snapshot);
                            state.timeline_redo_stack.clear();
                        }
                        if state.overlay_track_count() > prev_ov {
                            // Keep newly inserted top overlay track cleanly visible below the ruler
                            // (`f_016`: `scroll_y = 0`; `f_095`: Track 3 at `vp_top + 4` = `scroll_y <= 43`)
                            // without slamming already-scrolled lower tracks behind `bottomAdsorbRect`.
                            ui_state.timeline_scroll_y = ui_state
                                .timeline_scroll_y
                                .min((TIMELINE_UPPER_RESERVED_AREA - 4.0).max(0.0));
                        }
                        ui_state.reset_player_cache();
                        recompute_stack = true;
                    }
                }
            } else {
                // Exact CapCut 10.0 `MainTimeLineSegment.qml:906-919` (`onReleased` when `!dragging`):
                // ALWAYS dispatch clip click selection regardless of hold duration (`> 0.8s`) or
                // sub-threshold diagonal jitter where `egui::Response::clicked()` may return `false`.
                released_clip_click = Some(drag.clip_id);
            }
        } else if let Some(p) = pointer {
            if !drag.active
                && ((p.x - drag.press_pos.x).abs() > 6.0 || (p.y - drag.press_pos.y).abs() > 6.0)
            {
                drag.active = true;
                if drag.clip_ids.len() <= 1 {
                    state.select_single_timeline_clip(drag.clip_id);
                }
            }
            if drag.active {
                ui.ctx().request_repaint();
                let (float_rect, float_dx_px, float_dy_px, commit_delta_secs, target) =
                    compute_clip_group_drag_target_and_float(
                        p,
                        drag.press_pos,
                        drag.grab_offset_x,
                        drag.grab_offset_y,
                        drag.orig_clip_h,
                        drag.clip_id,
                        &drag.clip_ids,
                        origin_x,
                        px_per_sec,
                        &stack,
                        state,
                    );
                drag.float_rect = float_rect;
                drag.float_dx_px = float_dx_px;
                drag.float_dy_px = float_dy_px;
                drag.commit_delta_secs = commit_delta_secs;
                drag.target = Some(target);
            }
            ui_state.dragging_timeline_clip = Some(drag);
        } else {
            ui_state.dragging_timeline_clip = Some(drag);
        }
        if recompute_stack {
            let ov_h = state.overlay_track_heights();
            let au_h = state.audio_track_heights();
            let cap_lanes = state.caption_lane_count();
            stack = compute_timeline_track_stack_with_heights_and_captions(
                panel_rect,
                canvas,
                clip_h,
                &ov_h,
                &au_h,
                cap_lanes,
                ui_state.timeline_scroll_x,
                ui_state.timeline_scroll_y,
            );
            ui_state.timeline_scroll_y = stack.scroll_y;
            ui_state.timeline_max_scroll_y = stack.max_scroll_y;
        }
    }

    // Process active intra-timeline 2D caption drag (`media_1797385984829_6ce7008e.png` &
    // `media_1797386001344_a43a2a03.png`): supports dragging single or multi-selected captions
    // horizontally with snapping AND vertically across existing or newly inserted stacked caption
    // tracks (`1.5px #00C1CD` cyan horizontal track-insertion line), committing cleanly ONCE on release.
    let mut released_caption_click: Option<u64> = None;
    let mut just_finished_caption_drag = false;
    if split_mode
        || ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_fade_clip.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.playhead_scrubbing
        || drag_media.is_some()
    {
        ui_state.dragging_timeline_caption = None;
    } else if let Some(mut cdrag) = ui_state.dragging_timeline_caption.take() {
        let mut recompute_stack_cap = false;
        if esc_pressed {
            // Cancel cleanly without mutating `state.caption_clips`.
        } else if !primary_down {
            if cdrag.active {
                just_finished_caption_drag = true;
                if let Some(target) = cdrag.target {
                    let prev_lanes = state.caption_lane_count();
                    let (target_lane, insert_new) = match target {
                        TimelineCaptionDragTarget::ExistingLane { lane, .. } => (lane, false),
                        TimelineCaptionDragTarget::InsertLane { insert_lane, .. } => {
                            (insert_lane, true)
                        }
                    };
                    if state.move_caption_clips_group(
                        &cdrag.clip_ids,
                        cdrag.clip_id,
                        target_lane,
                        cdrag.commit_delta_secs,
                        insert_new,
                    ) {
                        if state.caption_lane_count() > prev_lanes {
                            ui_state.timeline_scroll_y = ui_state
                                .timeline_scroll_y
                                .min((TIMELINE_UPPER_RESERVED_AREA - 4.0).max(0.0));
                        }
                        recompute_stack_cap = true;
                        ui.ctx().request_repaint();
                    }
                }
            } else {
                released_caption_click = Some(cdrag.clip_id);
            }
        } else if let Some(p) = pointer {
            if !cdrag.active
                && ((p.x - cdrag.press_pos.x).abs() > 6.0 || (p.y - cdrag.press_pos.y).abs() > 6.0)
            {
                cdrag.active = true;
                if cdrag.clip_ids.len() <= 1 {
                    state.select_single_caption_clip(cdrag.clip_id);
                }
            }
            if cdrag.active {
                let video_top_y = stack
                    .overlays
                    .last()
                    .map_or(stack.main.lane.min.y, |o| o.lane.min.y);
                let lane_count = state.caption_lane_count().max(1);
                let (float_dx, float_dy, commit_dt, target) = compute_caption_drag_target(
                    p,
                    cdrag.press_pos,
                    cdrag.orig_lane,
                    cdrag.orig_start_secs,
                    &cdrag.clip_ids,
                    origin_x,
                    px_per_sec,
                    video_top_y,
                    lane_count,
                    state,
                );
                cdrag.float_dx_px = float_dx;
                cdrag.float_dy_px = float_dy;
                cdrag.commit_delta_secs = commit_dt;
                cdrag.target = Some(target);
                ui.ctx().request_repaint();
            }
            ui_state.dragging_timeline_caption = Some(cdrag);
        } else {
            ui_state.dragging_timeline_caption = Some(cdrag);
        }
        if recompute_stack_cap {
            let ov_h = state.overlay_track_heights();
            let au_h = state.audio_track_heights();
            let cap_lanes = state.caption_lane_count();
            stack = compute_timeline_track_stack_with_heights_and_captions(
                panel_rect,
                canvas,
                clip_h,
                &ov_h,
                &au_h,
                cap_lanes,
                ui_state.timeline_scroll_x,
                ui_state.timeline_scroll_y,
            );
            ui_state.timeline_scroll_y = stack.scroll_y;
            ui_state.timeline_max_scroll_y = stack.max_scroll_y;
        }
    }

    let layout = stack.main;
    let canvas_clip = Rect::from_min_max(
        Pos2::new(canvas.header_divider.max.x, canvas.header_divider.min.y),
        Pos2::new(panel_rect.max.x - 6.0, canvas.scrollbar_rect.min.y - 2.0),
    );
    let overlay_canvas_clip = Rect::from_min_max(
        canvas_clip.min,
        Pos2::new(canvas_clip.max.x, stack.overlay_clip_max_y.min(canvas_clip.max.y)),
    );
    let overlay_header_clip = Rect::from_min_max(
        Pos2::new(panel_rect.min.x, canvas.header_divider.min.y),
        Pos2::new(canvas.header_divider.min.x, stack.overlay_clip_max_y),
    );
    let main_header_clip = Rect::from_min_max(
        Pos2::new(panel_rect.min.x, canvas.header_divider.min.y),
        Pos2::new(canvas.header_divider.min.x, canvas.scrollbar_rect.min.y),
    );
    let mut header_tip: Option<(Pos2, &'static str)> = None;
    let mut header_icon_interacted = false;
    ui_state.pending_timeline_drop = None;
    ui_state.pending_text_drop_secs = None;

    // Process active CapCut `MainTimeLine.qml` L604-768 marquee box drag BEFORE rendering lanes/clips
    // so live selection borders (`SelectBoxDrawItem`) and Player bounding box update with 0-frame lag.
    if ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.dragging_timeline_caption.is_some()
        || ui_state.playhead_scrubbing
        || drag_media.is_some()
        || drag_text_label.is_some()
    {
        ui_state.timeline_marquee = None;
    } else if let Some(mut marquee) = ui_state.timeline_marquee.take() {
        if esc_pressed {
            state.set_timeline_clip_selection(marquee.base_selection);
            state.set_caption_clip_selection(marquee.base_caption_selection);
        } else if !primary_down {
            if !marquee.active {
                // Pure click on empty canvas (`< 4px` drag): deselect & jump playhead (`MainTimeLine.qml` L720-742).
                if !marquee.additive {
                    state.clear_timeline_selection();
                    state.project_inspector_tab = ProjectInspectorTab::Project;
                }
                let click_x = pointer
                    .map_or(origin_x + marquee.start_time_x, |p| p.x)
                    .clamp(canvas_clip.min.x, canvas_clip.max.x);
                scrub_timeline_playhead(state, ui_state, origin_x, px_per_sec, click_x, ui.ctx());
            }
            // When `marquee.active`, live selection commits cleanly without moving the playhead.
        } else {
            let anchor_y = if marquee.started_in_bottom_adsorb {
                marquee.start_screen_y
            } else {
                marquee.start_screen_y - (ui_state.timeline_scroll_y - marquee.start_scroll_y)
            };
            let anchor = Pos2::new(origin_x + marquee.start_time_x, anchor_y);
            let cur = pointer.map_or(anchor, |p| {
                Pos2::new(
                    p.x.clamp(canvas_clip.min.x, canvas_clip.max.x),
                    p.y.clamp(canvas_clip.min.y, canvas_clip.max.y),
                )
            });
            if let Some(rect) = resolve_timeline_marquee_rect(anchor, cur, marquee.active) {
                marquee.active = true;
                marquee.current_rect = rect;
                let mut visible_clips: Vec<(u64, Rect)> = Vec::with_capacity(state.timeline_clips.len());
                for c in &state.timeline_clips {
                    if state.is_track_locked(c.track_index) {
                        continue;
                    }
                    let (clip_min_y, clip_band_h) = stack.clip_vertical_band(c.track_index);
                    let clip_rect = compute_timeline_clip_rect(
                        origin_x,
                        c.start_secs,
                        c.end_secs(),
                        px_per_sec,
                        clip_min_y,
                        clip_band_h,
                    );
                    let bounds = if is_overlay_track_index(c.track_index) {
                        overlay_canvas_clip
                    } else {
                        canvas_clip
                    };
                    let vis = clip_rect.intersect(bounds);
                    if vis.is_positive() {
                        visible_clips.push((c.id, vis));
                    }
                }
                let hits = collect_marquee_hit_clip_ids(
                    rect,
                    &visible_clips,
                    marquee.additive,
                    &marquee.base_selection,
                );
                state.set_timeline_clip_selection(hits);

                // Also intersect all unlocked Caption / Subtitle clips (`media_1797351516677_3e540011.png`
                // & `media_1797351543827_6bdf1939.png`) so marquee selects captions alone OR captions +
                // video/audio clips simultaneously with 0-frame lag!
                let cap_hits = if state.caption_track_locked || state.caption_clips.is_empty() {
                    if marquee.additive {
                        marquee.base_caption_selection.clone()
                    } else {
                        Vec::new()
                    }
                } else {
                    let video_top_y = stack
                        .overlays
                        .last()
                        .map_or(stack.main.lane.min.y, |o| o.lane.min.y);
                    let visible_captions = collect_visible_caption_clip_rects(
                        &state.caption_clips,
                        origin_x,
                        px_per_sec,
                        video_top_y,
                        canvas_clip,
                    );
                    collect_marquee_hit_clip_ids(
                        rect,
                        &visible_captions,
                        marquee.additive,
                        &marquee.base_caption_selection,
                    )
                };
                state.set_caption_clip_selection(cap_hits);
                ui.ctx().request_repaint();
            }
            ui_state.timeline_marquee = Some(marquee);
        }
    }

    let dragging_clip_active = ui_state
        .dragging_timeline_clip
        .as_ref()
        .is_some_and(|d| d.active);
    // Exact CapCut 10.0 `MainTimeLineTrackBase.qml` L12 + `VECreator.dll` `0x1826fecfd`:
    // while dragging clip(s) over an existing track (`ExistingTrack`), highlight that target track
    // (`#2E2E2E` + `1px #333333` borders); when lifting into `InsertOverlayTrack`, turn highlight OFF!
    let drag_highlight_track: Option<usize> = ui_state
        .dragging_timeline_clip
        .as_ref()
        .filter(|d| d.active)
        .and_then(|d| match d.target {
            Some(TimelineDragTarget::ExistingTrack { track_index, .. }) => Some(track_index),
            _ => None,
        });
    let marquee_active = ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active);
    let clips = state.timeline_clips.clone();
    let mut clip_pass_out = TimelineClipPassOut {
        over_any_clip: ui_state.trimming_clip.is_some()
            || ui_state.dragging_volume_clip_id.is_some()
            || ui_state.dragging_timeline_clip.is_some(),
        ..TimelineClipPassOut::default()
    };

    // --- Z-Pass 1: Overlay video tracks (`track_index >= 1`) clipped strictly above `bottomAdsorbRect` ---
    if has_clips || drag_media.is_some() {
        for ov in &stack.overlays {
            let highlighted = if dragging_clip_active {
                drag_highlight_track == Some(ov.track_index)
            } else {
                !marquee_active && state.is_track_selected(ov.track_index)
            };
            let lane_bg = if highlighted {
                Color32::from_rgb(0x2E, 0x2E, 0x2E)
            } else {
                Color32::from_rgb(0x28, 0x28, 0x28)
            };
            let ov_canvas_lane = compute_track_lane_canvas_rect(origin_x, ov.lane, overlay_canvas_clip);
            if ov_canvas_lane.is_positive() {
                ui.painter()
                    .rect_filled(ov_canvas_lane, CornerRadius::ZERO, lane_bg);
                if highlighted {
                    let line_col = Color32::from_rgb(0x33, 0x33, 0x33);
                    if ov.lane.min.y >= overlay_canvas_clip.min.y {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(ov_canvas_lane.min.x, ov.lane.min.y),
                                Vec2::new(ov_canvas_lane.width(), 1.0),
                            ),
                            CornerRadius::ZERO,
                            line_col,
                        );
                    }
                    if ov.lane.max.y - 1.0 <= overlay_canvas_clip.max.y {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(ov_canvas_lane.min.x, ov.lane.max.y - 1.0),
                                Vec2::new(ov_canvas_lane.width(), 1.0),
                            ),
                            CornerRadius::ZERO,
                            line_col,
                        );
                    }
                }
            }
            let ov_header_band = Rect::from_min_max(
                Pos2::new(panel_rect.min.x, ov.lane.min.y),
                Pos2::new(canvas.header_divider.min.x, ov.lane.max.y),
            )
            .intersect(overlay_header_clip);
            if ov_header_band.is_positive() {
                ui.painter().rect_filled(
                    ov_header_band,
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x29, 0x29, 0x29),
                );
                if !ui_state.timeline_header_folded {
                    let hlane_resp = ui.interact(
                        ov_header_band,
                        egui::Id::NULL.with(("ed_ov_th_lane_ctx", ov.track_index)),
                        Sense::click(),
                    );
                    if hlane_resp.secondary_clicked() {
                        let anchor = hlane_resp.interact_pointer_pos().unwrap_or_else(|| {
                            Pos2::new(ov.header_icons[4].min.x, ov.header_icons[4].max.y + 4.0)
                        });
                        ui_state.track_more_anchor = anchor;
                        ui_state.track_more_target_track = ov.track_index;
                        ui_state.track_more_menu_open = true;
                        ui_state.track_more_submenu = None;
                        ui_state.track_fold_menu_open = false;
                    }
                    let is_sticker_track = state.is_sticker_overlay_track(ov.track_index);
                    let ov_locked = state.is_track_locked(ov.track_index);
                    let ov_hidden = state.is_track_hidden(ov.track_index);
                    let ov_muted = state.is_track_muted(ov.track_index);
                    let ov_icons: [(&egui::TextureHandle, u8); 5] = [
                        (
                            if is_sticker_track {
                                &editor_icons.th_sticker
                            } else {
                                &editor_icons.th_video
                            },
                            0,
                        ),
                        (if ov_locked { &editor_icons.th_lock_on } else { &editor_icons.th_lock_off }, 1),
                        (if ov_hidden { &editor_icons.th_hide_on } else { &editor_icons.th_hide_off }, 2),
                        (if ov_muted { &editor_icons.th_mute_on } else { &editor_icons.th_mute_off }, 3),
                        (&editor_icons.th_more, 4),
                    ];
                    ui.scope_builder(egui::UiBuilder::new().max_rect(overlay_header_clip), |ui| {
                        ui.set_clip_rect(overlay_header_clip);
                        for (tex, code) in ov_icons {
                            if is_sticker_track && (code == 3 || code == 4) {
                                continue;
                            }
                            let r = ov.header_icons[code as usize];
                            if !r.intersect(overlay_header_clip).is_positive() {
                                continue;
                            }
                            if code > 0 {
                                let hit = r.expand(1.0).intersect(overlay_header_clip);
                                if hit.height() >= 8.0 {
                                    let resp = ui.interact(
                                        hit,
                                        egui::Id::NULL.with(("ed_ov_th_icon", ov.track_index, code)),
                                        Sense::click(),
                                    );
                                    let pressed = resp.is_pointer_button_down_on();
                                    let muted_blocked = code == 3 && ov_hidden;
                                    if resp.hovered() || pressed {
                                        header_icon_interacted = true;
                                        if !muted_blocked {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        paint_track_header_button_mask(
                                            ui.painter(),
                                            r,
                                            resp.hovered(),
                                            pressed,
                                        );
                                        if resp.hovered() {
                                            if let Some(tip) = resolve_track_header_button_tooltip(
                                                code,
                                                ov_locked,
                                                ov_hidden,
                                                ov_muted,
                                                ui_state.track_more_menu_open,
                                            ) {
                                                header_tip = Some((
                                                    Pos2::new(
                                                        r.center().x,
                                                        r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                                    ),
                                                    tip,
                                                ));
                                            }
                                        }
                                    }
                                    if resp.secondary_clicked() {
                                        let anchor = resp.interact_pointer_pos().unwrap_or_else(|| {
                                            Pos2::new(ov.header_icons[4].min.x, ov.header_icons[4].max.y + 6.0)
                                        });
                                        ui_state.track_more_anchor = anchor;
                                        ui_state.track_more_target_track = ov.track_index;
                                        ui_state.track_more_menu_open = true;
                                        ui_state.track_more_submenu = None;
                                        ui_state.track_fold_menu_open = false;
                                    }
                                    if resp.clicked() {
                                        header_icon_interacted = true;
                                        match code {
                                            1 | 2 | 3 => handle_track_header_toggle(
                                                state,
                                                ui_state,
                                                ov.track_index,
                                                code,
                                                ui.ctx(),
                                            ),
                                            _ => {
                                                let same = ui_state.track_more_menu_open
                                                    && ui_state.track_more_target_track == ov.track_index;
                                                if same {
                                                    ui_state.track_more_menu_open = false;
                                                } else {
                                                    ui_state.track_more_menu_open = true;
                                                    ui_state.track_more_target_track = ov.track_index;
                                                    ui_state.track_more_submenu = None;
                                                    ui_state.track_more_anchor = Pos2::new(
                                                        r.min.x.round(),
                                                        (r.max.y + 6.0).round(),
                                                    );
                                                }
                                                ui_state.track_fold_menu_open = false;
                                            }
                                        }
                                    }
                                }
                            }
                            ui.painter().image(tex.id(), r, uv, Color32::WHITE);
                        }
                    });
                } else {
                    // Folded populated overlay header (`TimeLineTrackHeader.qml` L123-148): clickable `...`.
                    ui.scope_builder(egui::UiBuilder::new().max_rect(overlay_header_clip), |ui| {
                        ui.set_clip_rect(overlay_header_clip);
                        let r = Rect::from_center_size(
                            Pos2::new((panel_rect.min.x + 14.0).round(), ov.lane.center().y.round()),
                            Vec2::splat(16.0),
                        );
                        let hit = r.expand(1.0).intersect(overlay_header_clip);
                        if hit.height() >= 8.0 {
                            let resp = ui.interact(
                                hit,
                                egui::Id::NULL.with(("ed_ov_th_fold_more", ov.track_index)),
                                Sense::click(),
                            );
                            let pressed = resp.is_pointer_button_down_on();
                            let active_here = ui_state.track_fold_menu_open
                                && ui_state.track_fold_target_track == ov.track_index;
                            if resp.hovered() || pressed {
                                header_icon_interacted = true;
                            }
                            if resp.hovered() || active_here || pressed {
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    if !ui_state.track_fold_menu_open {
                                        header_tip = Some((
                                            Pos2::new(
                                                r.center().x,
                                                r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                            ),
                                            "Track settings",
                                        ));
                                    }
                                }
                                paint_track_header_button_mask(
                                    ui.painter(),
                                    r,
                                    resp.hovered() || active_here,
                                    pressed,
                                );
                            }
                            if resp.clicked() {
                                header_icon_interacted = true;
                                if active_here {
                                    ui_state.track_fold_menu_open = false;
                                } else {
                                    ui_state.track_fold_menu_open = true;
                                    ui_state.track_fold_target_track = ov.track_index;
                                    ui_state.track_fold_anchor = Pos2::new(
                                        (panel_rect.min.x + 10.0).round(),
                                        (hit.max.y + 4.0).round(),
                                    );
                                }
                                ui_state.track_more_menu_open = false;
                            }
                            ui.painter().image(editor_icons.th_more.id(), r, uv, Color32::WHITE);
                        }
                    });
                }
            }
        }

        // Overlay clips (`track_index >= 1`), clipped strictly above `bottomAdsorbRect`.
        show_timeline_clips_pass(
            ui,
            &clips,
            TimelineClipPass::Overlay,
            overlay_canvas_clip,
            &stack,
            origin_x,
            px_per_sec,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            drag_media,
            pointer,
            &mut clip_pass_out,
        );

        // Overlay track Hide (`z: 1000` `#1B1B1C @ 0.8`) and Lock (`z: 2000` tiled diagonal stripes)
        // overlays (`MainTimeLineTrack.qml` L50-78), clipped strictly above `bottomAdsorbRect`.
        for ov in &stack.overlays {
            paint_track_hide_and_lock_overlays(
                ui,
                ov.lane,
                origin_x,
                overlay_canvas_clip,
                state.is_track_hidden(ov.track_index),
                state.is_track_locked(ov.track_index),
                editor_icons,
            );
        }
    }

    // --- Z-Pass 2: CapCut `bottomAdsorbRect` (`MainTimeLine.qml:1172-1193`: `#2F2F2F` + `1px #000000` top border) ---
    let adsorbed = stack.bottom_adsorb_rect.is_some();
    if let Some(adsorb_rect) = stack.bottom_adsorb_rect {
        ui.painter().rect_filled(
            adsorb_rect,
            CornerRadius::ZERO,
            Color32::from_rgb(0x2F, 0x2F, 0x2F),
        );
        ui.painter().rect_filled(
            Rect::from_min_size(adsorb_rect.min, Vec2::new(adsorb_rect.width(), 1.0)),
            CornerRadius::ZERO,
            Color32::BLACK,
        );
        let div_seg = Rect::from_min_max(
            Pos2::new(canvas.header_divider.min.x, adsorb_rect.min.y + 1.0),
            Pos2::new(canvas.header_divider.max.x, adsorb_rect.max.y),
        );
        if div_seg.is_positive() {
            ui.painter().rect_filled(
                div_seg,
                CornerRadius::ZERO,
                Color32::from_rgb(0x14, 0x14, 0x14),
            );
        }
    }

    // --- Z-Pass 3: Main track (`track_index == 0`) lane, 5-icon header, `Cover`, and main clips ---
    if has_clips || drag_media.is_some() || drag_text_label.is_some() {
        let main_highlighted = if dragging_clip_active {
            drag_highlight_track == Some(0)
        } else {
            !marquee_active && state.is_track_selected(0)
        };
        let main_lane_bg = match (adsorbed, main_highlighted) {
            (true, true) => Color32::from_rgb(0x37, 0x37, 0x37),
            (true, false) => Color32::from_rgb(0x32, 0x32, 0x32),
            (false, true) => Color32::from_rgb(0x2E, 0x2E, 0x2E),
            (false, false) => Color32::from_rgb(0x28, 0x28, 0x28),
        };
        let main_canvas_lane = compute_track_lane_canvas_rect(origin_x, layout.lane, canvas_clip);
        if main_canvas_lane.is_positive()
            && (state.has_main_track_clips() || drag_media.is_some() || drag_text_label.is_some())
        {
            ui.painter()
                .rect_filled(main_canvas_lane, CornerRadius::ZERO, main_lane_bg);
            if main_highlighted {
                let border_col = if adsorbed {
                    Color32::from_rgb(0x3D, 0x3D, 0x3D)
                } else {
                    Color32::from_rgb(0x33, 0x33, 0x33)
                };
                if layout.lane.min.y >= canvas_clip.min.y {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(main_canvas_lane.min.x, layout.lane.min.y),
                            Vec2::new(main_canvas_lane.width(), 1.0),
                        ),
                        CornerRadius::ZERO,
                        border_col,
                    );
                }
                if layout.lane.max.y - 1.0 <= canvas_clip.max.y {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(main_canvas_lane.min.x, layout.lane.max.y - 1.0),
                            Vec2::new(main_canvas_lane.width(), 1.0),
                        ),
                        CornerRadius::ZERO,
                        border_col,
                    );
                }
            }
        }
        let header_band = Rect::from_min_max(
            Pos2::new(panel_rect.min.x, layout.lane.min.y),
            Pos2::new(canvas.header_divider.min.x, layout.lane.max.y),
        )
        .intersect(main_header_clip);
        if header_band.is_positive() {
            let hdr_bg = if adsorbed {
                Color32::from_rgb(0x2F, 0x2F, 0x2F)
            } else {
                Color32::from_rgb(0x2A, 0x2A, 0x2A)
            };
            ui.painter()
                .rect_filled(header_band, CornerRadius::ZERO, hdr_bg);
        }
    }

    // Main track header icons (`TimeLineTrackHeader.qml` L123-245):
    // - Expanded (`124px`): `video | lock | hide | mute | more (...)` + right-click track settings menu.
    // - Folded (`28px` populated): single centered `...` (`th_more`) opening Lock/Hide/Mute menu.
    if !ui_state.timeline_header_folded {
        if has_clips {
            let header_lane = Rect::from_min_max(
                Pos2::new(panel_rect.min.x, layout.lane.min.y),
                Pos2::new(canvas.header_divider.min.x, layout.lane.max.y),
            )
            .intersect(main_header_clip);
            if header_lane.is_positive() {
                let hlane_resp = ui.interact(
                    header_lane,
                    egui::Id::NULL.with("ed_th_lane_ctx"),
                    Sense::click(),
                );
                if hlane_resp.secondary_clicked() {
                    let anchor = hlane_resp.interact_pointer_pos().unwrap_or_else(|| {
                        Pos2::new(layout.header_icons[4].min.x, layout.header_icons[4].max.y + 4.0)
                    });
                    ui_state.track_more_anchor = anchor;
                    ui_state.track_more_target_track = 0;
                    ui_state.track_more_menu_open = true;
                    ui_state.track_more_submenu = None;
                    ui_state.track_fold_menu_open = false;
                }
            }
        }
        let icons: [(Option<&egui::TextureHandle>, u8); 5] = if has_clips {
            [
                (Some(&editor_icons.th_video), 0),
                (
                    Some(if state.main_track.locked { &editor_icons.th_lock_on } else { &editor_icons.th_lock_off }),
                    1,
                ),
                (
                    Some(if state.main_track.hidden { &editor_icons.th_hide_on } else { &editor_icons.th_hide_off }),
                    2,
                ),
                (
                    Some(if state.main_track.muted { &editor_icons.th_mute_on } else { &editor_icons.th_mute_off }),
                    3,
                ),
                (Some(&editor_icons.th_more), 4),
            ]
        } else {
            [
                (None, 0),
                (Some(&editor_icons.th_lock_off), 1),
                (Some(&editor_icons.th_hide_off), 2),
                (None, 3),
                (None, 4),
            ]
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(main_header_clip), |ui| {
            ui.set_clip_rect(main_header_clip);
            for (tex, code) in icons {
                let Some(tex) = tex else { continue };
                let r = layout.header_icons[code as usize];
                if has_clips && code > 0 {
                    let hit = r.expand(1.0).intersect(main_header_clip);
                    if hit.is_positive() {
                        let resp = ui.interact(hit, egui::Id::NULL.with(("ed_th_icon", code)), Sense::click());
                        let pressed = resp.is_pointer_button_down_on();
                        let muted_blocked = code == 3 && state.main_track.hidden;
                        if resp.hovered() || pressed {
                            header_icon_interacted = true;
                            if !muted_blocked {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            paint_track_header_button_mask(
                                ui.painter(),
                                r,
                                resp.hovered(),
                                pressed,
                            );
                            if resp.hovered() {
                                if let Some(tip) = resolve_track_header_button_tooltip(
                                    code,
                                    state.main_track.locked,
                                    state.main_track.hidden,
                                    state.main_track.muted,
                                    ui_state.track_more_menu_open,
                                ) {
                                    header_tip = Some((
                                        Pos2::new(
                                            r.center().x,
                                            r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                        ),
                                        tip,
                                    ));
                                }
                            }
                        }
                        if resp.secondary_clicked() {
                            let anchor = resp.interact_pointer_pos().unwrap_or_else(|| {
                                Pos2::new(layout.header_icons[4].min.x, layout.header_icons[4].max.y + 6.0)
                            });
                            ui_state.track_more_anchor = anchor;
                            ui_state.track_more_target_track = 0;
                            ui_state.track_more_menu_open = true;
                            ui_state.track_more_submenu = None;
                            ui_state.track_fold_menu_open = false;
                        }
                        if resp.clicked() {
                            header_icon_interacted = true;
                            match code {
                                1 | 2 | 3 => handle_track_header_toggle(
                                    state,
                                    ui_state,
                                    0,
                                    code,
                                    ui.ctx(),
                                ),
                                _ => {
                                    let same = ui_state.track_more_menu_open
                                        && ui_state.track_more_target_track == 0;
                                    if same {
                                        ui_state.track_more_menu_open = false;
                                    } else {
                                        ui_state.track_more_menu_open = true;
                                        ui_state.track_more_target_track = 0;
                                        ui_state.track_more_submenu = None;
                                        ui_state.track_more_anchor =
                                            Pos2::new(r.min.x.round(), (r.max.y + 6.0).round());
                                    }
                                    ui_state.track_fold_menu_open = false;
                                }
                            }
                        }
                    }
                }
                ui.painter().image(tex.id(), r, uv, Color32::WHITE);
            }
        });
    } else if has_clips {
        // Folded populated header (`28px`, `TimeLineTrackHeader.qml` L123-148): centered `...` icon.
        let r = Rect::from_center_size(
            Pos2::new((panel_rect.min.x + 14.0).round(), layout.lane.center().y.round()),
            Vec2::splat(16.0),
        );
        let hit = r.expand(1.0);
        let resp = ui.interact(hit, egui::Id::NULL.with("ed_th_fold_more"), Sense::click());
        let pressed = resp.is_pointer_button_down_on();
        let active_here = ui_state.track_fold_menu_open && ui_state.track_fold_target_track == 0;
        if resp.hovered() || pressed {
            header_icon_interacted = true;
        }
        if resp.hovered() || active_here || pressed {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if !ui_state.track_fold_menu_open {
                    header_tip = Some((
                        Pos2::new(r.center().x, r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET),
                        "Track settings",
                    ));
                }
            }
            paint_track_header_button_mask(
                ui.painter(),
                r,
                resp.hovered() || active_here,
                pressed,
            );
        }
        ui.painter().image(editor_icons.th_more.id(), r, uv, Color32::WHITE);
        if resp.clicked() {
            header_icon_interacted = true;
            if active_here {
                ui_state.track_fold_menu_open = false;
            } else {
                ui_state.track_fold_menu_open = true;
                ui_state.track_fold_target_track = 0;
                ui_state.track_fold_anchor =
                    Pos2::new((panel_rect.min.x + 10.0).round(), (hit.max.y + 4.0).round());
            }
            ui_state.track_more_menu_open = false;
        }
    }

    // `Cover` tile (`MainTimeLineMainTrackInnerHeader.qml` L355-568): `38×38`, `#3B3B3B` (`Fill_Background_Level5`),
    // `radius: 4`, dashed `Alpha10W_White_01` (`dashPattern: [1, 3]`), `btncoverEdit.svg` (`14×14`, `topMargin: 5`),
    // `"Cover"` (`OverlineRegular10`, `bottomMargin: 5`). When a custom Cover is active (`viewModel.hasCover`),
    // paints `PreserveAspectCrop` rounded-4 thumbnail, shows `12×12` `btncoverDel.svg` (`topMargin: -6, rightMargin: -4`)
    // on hover with `"Remove cover"` tooltip, drives live Player cover preview (`showCoverPreview` / `hideCoverPreview`),
    // and opens `"Select a cover"` directly on click so clicking `Save` applies immediately.
    ui_state.cover_editor.sync_committed_cover_texture(state, ui.ctx());
    let mut cover_clicked = false;
    let mut cover_hover_active = false;
    let cover_hit = layout.cover.intersect(canvas_clip);
    if cover_hit.is_positive() {
        let has_custom_cover = state.has_custom_cover();
        let cresp = ui.interact(cover_hit, egui::Id::NULL.with("ed_tl_cover"), Sense::click());
        // `coverDelBtnMouseArea` (`MainTimeLineMainTrackInnerHeader.qml:518-568`): `12×12`,
        // `topMargin: -6`, `rightMargin: -4` -> registered AFTER `ed_tl_cover` for hit-test priority.
        let del_rect = Rect::from_min_size(
            Pos2::new((layout.cover.max.x - 12.0 + 4.0).round(), (layout.cover.min.y - 6.0).round()),
            Vec2::splat(12.0),
        );
        let del_resp = if has_custom_cover && has_clips {
            Some(ui.interact(del_rect, egui::Id::NULL.with("ed_tl_cover_del"), Sense::click()))
        } else {
            None
        };
        let del_hovered = del_resp.as_ref().is_some_and(egui::Response::hovered);
        let tile_hovered = (cresp.hovered() || del_hovered) && has_clips;
        let can_show_tip = !ui_state.track_more_menu_open
            && !ui_state.track_fold_menu_open
            && ui_state.trimming_clip.is_none()
            && ui_state.trimming_caption.is_none()
            && ui_state.dragging_timeline_clip.is_none()
            && !ui_state.playhead_scrubbing
            && !ui_state.cover_editor.is_modal_open();

        if tile_hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if has_custom_cover && can_show_tip {
                cover_hover_active = true;
            }
            if can_show_tip {
                if del_hovered {
                    header_tip = Some((
                        Pos2::new(
                            del_rect.center().x,
                            del_rect.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                        ),
                        ::timeline::COVER_REMOVE_TOOLTIP,
                    ));
                } else {
                    header_tip = Some((
                        Pos2::new(
                            layout.cover.center().x,
                            layout.cover.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                        ),
                        ::timeline::COVER_TITLE_SELECT,
                    ));
                }
            }
        }

        let cover_bg = if tile_hovered {
            Color32::from_rgb(0x45, 0x45, 0x45)
        } else {
            Color32::from_rgb(0x3B, 0x3B, 0x3B)
        };
        let cover_inner = compute_cover_inner_layout(layout.cover);
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            if has_custom_cover {
                if let Some(ref ctex) = ui_state.cover_editor.committed_cover_tex {
                    let ts = ctex.resolution_vec2();
                    let crop_uv = crate::cover_designer::compute_cover_tile_aspect_crop_uv(
                        ts.x,
                        ts.y,
                        layout.cover.width(),
                        layout.cover.height(),
                    );
                    ui.painter().add(egui::Shape::Rect(
                        egui::epaint::RectShape::filled(
                            layout.cover,
                            CornerRadius::same(4),
                            Color32::WHITE,
                        )
                        .with_texture(ctex.id(), crop_uv),
                    ));
                    // Subtle scrim matching CapCut's readable icon+label overlay over cover thumbnails.
                    ui.painter().rect_filled(
                        layout.cover,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0, 0, 0, if tile_hovered { 104 } else { 72 }),
                    );
                } else {
                    ui.painter().rect_filled(layout.cover, CornerRadius::same(4), cover_bg);
                }
            } else {
                ui.painter().rect_filled(layout.cover, CornerRadius::same(4), cover_bg);
                paint_dashed_rounded_rect(
                    ui.painter(),
                    layout.cover.shrink(0.5),
                    3.5,
                    1.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                    1.0,
                    3.0,
                );
            }
            ui.painter().image(
                editor_icons.th_cover_edit.id(),
                cover_inner.icon_rect,
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_center_w(
                ui,
                cover_inner.label_center,
                "Cover",
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                if has_custom_cover {
                    Color32::from_rgb(0x28, 0x28, 0x2C)
                } else {
                    cover_bg
                },
            );
        });

        // Paint `12×12` `btncoverDel.svg` outside `canvas_clip` so top-right `(-6, -4)` protrusion is crisp.
        if has_custom_cover && tile_hovered && !ui_state.cover_editor.is_modal_open() {
            ui.painter().image(
                editor_icons.th_cover_del.id(),
                del_rect,
                uv,
                Color32::WHITE,
            );
        }

        if del_resp.as_ref().is_some_and(egui::Response::clicked) {
            cover_clicked = true;
            ui_state.cover_editor.delete_confirm_open = true;
            ui_state.cover_editor.hover_preview_active = false;
        } else if cresp.clicked() && has_clips {
            cover_clicked = true;
            ui_state
                .cover_editor
                .open_from_workspace(state, Some(ui.ctx()));
        }
    }
    ui_state.cover_editor.hover_preview_active = cover_hover_active;

    // Main track clips (`track_index == 0`) or CapCut's `MainTimeLineTrackBase.qml` empty Main Track
    // `trackPlaceHolder` (`#2D2D2D`, `r=8`, `32×32` filmstrip icon at `leftMargin: 16`) when only
    // Audio or Overlay clips exist (`f_126`, `f_130`).
    if has_clips {
        if state.has_main_track_clips() {
            show_timeline_clips_pass(
                ui,
                &clips,
                TimelineClipPass::Main,
                canvas_clip,
                &stack,
                origin_x,
                px_per_sec,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                drag_media,
                pointer,
                &mut clip_pass_out,
            );
        } else {
            // Exact CapCut 10.0 `MainTimeLineTrackBase.qml` L80-110 (`trackPlaceHolder`):
            // `anchors.top: parent.top; left: parent.left (origin_x); rightMargin: 12; height: root.height - 2; radius: 8`.
            let ph_left = origin_x.round();
            let ph_right = (canvas_clip.max.x - 12.0).max(ph_left + 48.0).round();
            let ph_rect = Rect::from_min_max(
                Pos2::new(ph_left, layout.lane.min.y),
                Pos2::new(ph_right, (layout.lane.max.y - 2.0).max(layout.lane.min.y + 16.0)),
            );
            if ph_rect.intersect(canvas_clip).is_positive() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
                    ui.set_clip_rect(canvas_clip);
                    ui.painter()
                        .rect_filled(ph_rect, CornerRadius::same(8), Color32::from_rgb(0x2D, 0x2D, 0x2D));
                    let icon_rect = Rect::from_min_size(
                        Pos2::new(
                            (ph_rect.min.x + 16.0).round(),
                            (ph_rect.center().y - 16.0).round(),
                        ),
                        Vec2::splat(32.0),
                    );
                    if icon_rect.intersect(ph_rect).is_positive() {
                        ui.painter().image(
                            editor_icons.tl_placeholder_film.id(),
                            icon_rect,
                            uv,
                            Color32::WHITE,
                        );
                    }
                });
            }
        }

        // Main track Hide (`z: 1000` `#1B1B1C @ 0.8`, leaves `Cover` bright) and Lock (`z: 2000`
        // tiled `horizontalStripes.png`, `r=4`, starts at `00:00`) overlays (`MainTimeLineTrack.qml`).
        paint_track_hide_and_lock_overlays(
            ui,
            layout.lane,
            origin_x,
            canvas_clip,
            state.is_track_hidden(0),
            state.is_track_locked(0),
            editor_icons,
        );
    }

    // --- Z-Pass 4: Dedicated Audio tracks below Main Track (`track_index >= AUDIO_TRACK_INDEX_BASE`) ---
    if has_clips && !stack.audio_tracks.is_empty() {
        for au in &stack.audio_tracks {
            let highlighted = if dragging_clip_active {
                drag_highlight_track == Some(au.track_index)
            } else {
                !marquee_active && state.is_track_selected(au.track_index)
            };
            let lane_bg = if highlighted {
                Color32::from_rgb(0x2E, 0x2E, 0x2E)
            } else {
                Color32::from_rgb(0x28, 0x28, 0x28)
            };
            let au_canvas_lane = compute_track_lane_canvas_rect(origin_x, au.lane, canvas_clip);
            if au_canvas_lane.is_positive() {
                ui.painter()
                    .rect_filled(au_canvas_lane, CornerRadius::ZERO, lane_bg);
                if highlighted {
                    let line_col = Color32::from_rgb(0x33, 0x33, 0x33);
                    if au.lane.min.y >= canvas_clip.min.y {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(au_canvas_lane.min.x, au.lane.min.y),
                                Vec2::new(au_canvas_lane.width(), 1.0),
                            ),
                            CornerRadius::ZERO,
                            line_col,
                        );
                    }
                    if au.lane.max.y - 1.0 <= canvas_clip.max.y {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(au_canvas_lane.min.x, au.lane.max.y - 1.0),
                                Vec2::new(au_canvas_lane.width(), 1.0),
                            ),
                            CornerRadius::ZERO,
                            line_col,
                        );
                    }
                }
            }
            let au_header_band = Rect::from_min_max(
                Pos2::new(panel_rect.min.x, au.lane.min.y),
                Pos2::new(canvas.header_divider.min.x, au.lane.max.y),
            )
            .intersect(main_header_clip);
            if au_header_band.is_positive() {
                ui.painter().rect_filled(
                    au_header_band,
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x29, 0x29, 0x29),
                );
                if !ui_state.timeline_header_folded {
                    let hlane_resp = ui.interact(
                        au_header_band,
                        egui::Id::NULL.with(("ed_au_th_lane_ctx", au.slot)),
                        Sense::click(),
                    );
                    if hlane_resp.secondary_clicked() {
                        let anchor = hlane_resp.interact_pointer_pos().unwrap_or_else(|| {
                            Pos2::new(au.header_icons[4].min.x, au.header_icons[4].max.y + 4.0)
                        });
                        ui_state.track_more_anchor = anchor;
                        ui_state.track_more_target_track = au.track_index;
                        ui_state.track_more_menu_open = true;
                        ui_state.track_more_submenu = None;
                        ui_state.track_fold_menu_open = false;
                    }
                    let au_locked = state.is_track_locked(au.track_index);
                    let au_muted = state.is_track_muted(au.track_index);
                    // CapCut 10.0 `TimeLineTrackHeader.qml` (verified `f_126`, `f_130`):
                    // Audio track header has `[audio, lock, (blank hide slot), mute, more]` — NO Eye icon!
                    let au_icons: [(Option<&egui::TextureHandle>, u8); 5] = [
                        (Some(&editor_icons.th_audio), 0),
                        (
                            Some(if au_locked {
                                &editor_icons.th_lock_on
                            } else {
                                &editor_icons.th_lock_off
                            }),
                            1,
                        ),
                        (None, 2),
                        (
                            Some(if au_muted {
                                &editor_icons.th_mute_on
                            } else {
                                &editor_icons.th_mute_off
                            }),
                            3,
                        ),
                        (Some(&editor_icons.th_more), 4),
                    ];
                    ui.scope_builder(egui::UiBuilder::new().max_rect(main_header_clip), |ui| {
                        ui.set_clip_rect(main_header_clip);
                        for (tex_opt, code) in au_icons {
                            let Some(tex) = tex_opt else { continue };
                            let r = au.header_icons[code as usize];
                            if !r.intersect(main_header_clip).is_positive() {
                                continue;
                            }
                            if code > 0 {
                                let hit = r.expand(1.0).intersect(main_header_clip);
                                if hit.height() >= 8.0 {
                                    let resp = ui.interact(
                                        hit,
                                        egui::Id::NULL.with(("ed_au_th_icon", au.slot, code)),
                                        Sense::click(),
                                    );
                                    let pressed = resp.is_pointer_button_down_on();
                                    if resp.hovered() || pressed {
                                        header_icon_interacted = true;
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        paint_track_header_button_mask(
                                            ui.painter(),
                                            r,
                                            resp.hovered(),
                                            pressed,
                                        );
                                        if resp.hovered() {
                                            if let Some(tip) = resolve_track_header_button_tooltip(
                                                code,
                                                au_locked,
                                                false,
                                                au_muted,
                                                ui_state.track_more_menu_open,
                                            ) {
                                                header_tip = Some((
                                                    Pos2::new(
                                                        r.center().x,
                                                        r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                                    ),
                                                    tip,
                                                ));
                                            }
                                        }
                                    }
                                    if resp.secondary_clicked() {
                                        let anchor = resp.interact_pointer_pos().unwrap_or_else(|| {
                                            Pos2::new(
                                                au.header_icons[4].min.x,
                                                au.header_icons[4].max.y + 6.0,
                                            )
                                        });
                                        ui_state.track_more_anchor = anchor;
                                        ui_state.track_more_target_track = au.track_index;
                                        ui_state.track_more_menu_open = true;
                                        ui_state.track_more_submenu = None;
                                        ui_state.track_fold_menu_open = false;
                                    }
                                    if resp.clicked() {
                                        header_icon_interacted = true;
                                        match code {
                                            1 | 3 => handle_track_header_toggle(
                                                state,
                                                ui_state,
                                                au.track_index,
                                                code,
                                                ui.ctx(),
                                            ),
                                            _ => {
                                                let same = ui_state.track_more_menu_open
                                                    && ui_state.track_more_target_track == au.track_index;
                                                if same {
                                                    ui_state.track_more_menu_open = false;
                                                } else {
                                                    ui_state.track_more_menu_open = true;
                                                    ui_state.track_more_target_track = au.track_index;
                                                    ui_state.track_more_submenu = None;
                                                    ui_state.track_more_anchor = Pos2::new(
                                                        r.min.x.round(),
                                                        (r.max.y + 6.0).round(),
                                                    );
                                                }
                                                ui_state.track_fold_menu_open = false;
                                            }
                                        }
                                    }
                                }
                            }
                            ui.painter().image(tex.id(), r, uv, Color32::WHITE);
                        }
                    });
                } else {
                    // Folded populated audio header (`TimeLineTrackHeader.qml` L123-148): clickable `...`.
                    ui.scope_builder(egui::UiBuilder::new().max_rect(main_header_clip), |ui| {
                        ui.set_clip_rect(main_header_clip);
                        let r = Rect::from_center_size(
                            Pos2::new((panel_rect.min.x + 14.0).round(), au.lane.center().y.round()),
                            Vec2::splat(16.0),
                        );
                        let hit = r.expand(1.0).intersect(main_header_clip);
                        if hit.height() >= 8.0 {
                            let resp = ui.interact(
                                hit,
                                egui::Id::NULL.with(("ed_au_th_fold_more", au.slot)),
                                Sense::click(),
                            );
                            let pressed = resp.is_pointer_button_down_on();
                            let active_here = ui_state.track_fold_menu_open
                                && ui_state.track_fold_target_track == au.track_index;
                            if resp.hovered() || pressed {
                                header_icon_interacted = true;
                            }
                            if resp.hovered() || active_here || pressed {
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    if !ui_state.track_fold_menu_open {
                                        header_tip = Some((
                                            Pos2::new(
                                                r.center().x,
                                                r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                            ),
                                            "Track settings",
                                        ));
                                    }
                                }
                                paint_track_header_button_mask(
                                    ui.painter(),
                                    r,
                                    resp.hovered() || active_here,
                                    pressed,
                                );
                            }
                            if resp.clicked() {
                                header_icon_interacted = true;
                                if active_here {
                                    ui_state.track_fold_menu_open = false;
                                } else {
                                    ui_state.track_fold_menu_open = true;
                                    ui_state.track_fold_target_track = au.track_index;
                                    ui_state.track_fold_anchor = Pos2::new(
                                        (panel_rect.min.x + 10.0).round(),
                                        (hit.max.y + 4.0).round(),
                                    );
                                }
                                ui_state.track_more_menu_open = false;
                            }
                            ui.painter().image(editor_icons.th_more.id(), r, uv, Color32::WHITE);
                        }
                    });
                }
            }
        }

        show_timeline_clips_pass(
            ui,
            &clips,
            TimelineClipPass::Audio,
            canvas_clip,
            &stack,
            origin_x,
            px_per_sec,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            drag_media,
            pointer,
            &mut clip_pass_out,
        );

        for au in &stack.audio_tracks {
            paint_track_hide_and_lock_overlays(
                ui,
                au.lane,
                origin_x,
                canvas_clip,
                false,
                state.is_track_locked(au.track_index),
                editor_icons,
            );
        }
    }

    let TimelineClipPassOut {
        clicked_clip,
        clicked_clip_x,
        right_clicked_clip,
        hovered_clip_band,
        mut over_any_clip,
        mut any_edge_hovered,
        trim_delta,
        volume_update,
        fade_update,
        volume_tooltip,
        started_body_drag,
        selected_borders,
        speed_curve_update,
    } = clip_pass_out;

    if let Some((sc_cid, pt_idx, new_speed)) = speed_curve_update {
        let _ = state.update_clip_speed_curve_point(sc_cid, pt_idx, new_speed);
    }
    if let Some((rc_cid, rc_pos)) = right_clicked_clip {
        open_timeline_clip_context_menu(state, ui_state, rc_cid, rc_pos);
    }

    // --- Z-Pass 5: CapCut 10.0 Caption / Subtitle Track (`LVColor.Track_Brown` `#9C4937`, `r=4`) ---
    let mut selected_caption_borders: Vec<(Rect, bool)> = Vec::new();
    let mut selected_caption_count: usize = 0;
    let mut caption_trim_delta: Option<(u64, bool, f64, bool, bool)> = None;
    let mut started_caption_drag: Option<TimelineCaptionDragState> = None;
    if !state.caption_clips.is_empty() {
        let video_top_y = stack
            .overlays
            .last()
            .map_or(stack.main.lane.min.y, |o| o.lane.min.y);
        let cap_out = render_timeline_caption_tracks(
            ui,
            panel_rect,
            canvas,
            canvas_clip,
            main_header_clip,
            origin_x,
            px_per_sec,
            video_top_y,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            uv,
            pointer,
            primary_down,
            ctrl_held,
            split_mode,
            marquee_active,
            released_caption_click,
            just_finished_caption_drag,
            &mut selected_caption_borders,
        );
        if cap_out.over_caption {
            over_any_clip = true;
        }
        if cap_out.any_edge_hovered {
            any_edge_hovered = true;
        }
        if cap_out.header_icon_interacted {
            header_icon_interacted = true;
        }
        if let Some(tip) = cap_out.header_tip {
            header_tip = Some(tip);
        }
        selected_caption_count = cap_out.selected_count;
        caption_trim_delta = cap_out.trim_delta;
        started_caption_drag = cap_out.started_drag;
    }

    if let Some(cap_drag) = started_caption_drag {
        if ui_state.dragging_timeline_caption.is_none()
            && ui_state.dragging_timeline_clip.is_none()
            && ui_state.directional_group_drag.is_none()
            && ui_state.timeline_marquee.is_none()
            && caption_trim_delta.is_none()
            && trim_delta.is_none()
            && volume_update.is_none()
        {
            ui_state.dragging_timeline_caption = Some(cap_drag);
        }
    }

    if let Some((cid, is_left, dx_secs, started, stopped)) = caption_trim_delta {
        if started {
            if state.is_playing {
                state.is_playing = false;
                ui_state.stop_playback();
                ui_state.scrub_cache.set_playback_active(false);
            }
            let prev_caps = state.caption_clips.clone();
            state.push_caption_undo_snapshot(prev_caps);
            if !state.is_caption_clip_selected(cid) {
                state.select_single_caption_clip(cid);
            }
            ui_state.trimming_caption = Some((cid, is_left));
            ui_state.caption_trim_snap_line_x = None;
            ui.ctx().request_repaint();
        }
        let mut effective_dx = dx_secs;
        let mut snap_candidate: Option<(f64, f32)> = None;
        if let Some(clip) = state.caption_clips.iter().find(|c| c.id == cid) {
            if let Some(p) = pointer {
                let cur_edge = if is_left { clip.start_secs } else { clip.end_secs };
                let raw_edge = f64::from((p.x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC)).max(0.0);
                let (snapped_edge, sx) =
                    snap_caption_edge_secs(cid, raw_edge, origin_x, px_per_sec, state);
                effective_dx = snapped_edge - cur_edge;
                snap_candidate = sx.map(|x| (snapped_edge, x));
            }
        }
        if effective_dx.abs() > 1e-4 && state.trim_caption_clip(cid, is_left, effective_dx) {
            ui.ctx().request_repaint();
        }
        let matched_cap_snap = if stopped {
            None
        } else {
            snap_candidate.and_then(|(snapped_edge, sx)| {
                state.caption_clips.iter().find(|c| c.id == cid).and_then(|c| {
                    let actual_edge = if is_left { c.start_secs } else { c.end_secs };
                    ((actual_edge - snapped_edge).abs() <= 1e-3).then_some((snapped_edge, sx))
                })
            })
        };
        if let Some((snapped_edge, sx)) = matched_cap_snap {
            if (snapped_edge - state.timeline_playhead_secs).abs() <= 1e-3 {
                ui_state.trim_snapped_to_playhead = true;
                ui_state.caption_trim_snap_line_x = None;
            } else {
                ui_state.caption_trim_snap_line_x = (snapped_edge > 1e-3).then_some(sx);
            }
        } else {
            ui_state.caption_trim_snap_line_x = None;
        }
        if stopped {
            if state
                .caption_undo_stack
                .last()
                .is_some_and(|(idx, prev)| {
                    *idx + 1 == state.timeline_undo_stack.len() && *prev == state.caption_clips
                })
            {
                state.caption_undo_stack.pop();
                state.timeline_undo_stack.pop();
            }
            ui_state.trimming_caption = None;
            ui_state.caption_trim_snap_line_x = None;
            ui_state.trim_snapped_to_playhead = false;
            ui.ctx().request_repaint();
        }
    } else if !primary_down {
        ui_state.trimming_caption = None;
        ui_state.caption_trim_snap_line_x = None;
    } else if ui_state.trimming_caption.is_none() {
        ui_state.caption_trim_snap_line_x = None;
    }
    if let Some(sx) = ui_state.caption_trim_snap_line_x {
        if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(sx, canvas_clip.min.y),
                    Vec2::new(1.5, canvas_clip.height()),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(0x00, 0xC1, 0xCD),
            );
        }
    }

    if let Some(body_drag) = started_body_drag {
        if ui_state.dragging_timeline_clip.is_none()
            && ui_state.directional_group_drag.is_none()
            && ui_state.timeline_marquee.is_none()
            && trim_delta.is_none()
            && volume_update.is_none()
            && fade_update.is_none()
        {
            ui_state.dragging_timeline_clip = Some(body_drag);
        }
    }

    if let Some((cid, is_fade_in, new_secs, started, stopped)) = fade_update {
        if started {
            state.timeline_undo_stack.push(state.timeline_clips.clone());
            state.timeline_redo_stack.clear();
            state.select_single_timeline_clip(cid);
            ui_state.dragging_fade_clip = Some((cid, is_fade_in));
        }
        if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == cid) {
            let max_fade = c.max_fade_duration_secs();
            let clamped = new_secs.clamp(0.0, max_fade);
            if is_fade_in {
                c.meta.audio_basic.fade_in_secs = clamped;
            } else {
                c.meta.audio_basic.fade_out_secs = clamped;
            }
        }
        sync_track_live_audio(state, ui_state);
        if stopped {
            ui_state.dragging_fade_clip = None;
        }
    } else if ui_state.dragging_fade_clip.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        ui_state.dragging_fade_clip = None;
    }

    if let Some((cid, new_db, started, stopped)) = volume_update {
        if started {
            state.timeline_undo_stack.push(state.timeline_clips.clone());
            state.timeline_redo_stack.clear();
            state.select_single_timeline_clip(cid);
            ui_state.dragging_volume_clip_id = Some(cid);
        }
        let clip_track = state
            .timeline_clips
            .iter()
            .find(|c| c.id == cid)
            .map_or(0, |c| c.track_index);
        let track_audio_silenced = state.is_track_audio_silenced(clip_track);
        if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == cid) {
            c.volume_db = new_db.clamp(
                VOLUME_DB_MIN,
                VOLUME_DB_MAX,
            );
            let live_gain = if track_audio_silenced { 0.0 } else { c.volume_linear_gain() };
            if let Some(tpb) = ui_state.timeline_playback.as_ref() {
                tpb.set_clip_gain(cid, live_gain);
            } else if ui_state.playback_clip_id == Some(cid) {
                if let Some(pb) = ui_state.playback.as_ref() {
                    pb.set_audio_gain(live_gain);
                }
            }
        }
        if stopped {
            ui_state.dragging_volume_clip_id = None;
        }
    } else if ui_state.dragging_volume_clip_id.is_some()
        && !ui.input(|i| i.pointer.primary_down())
    {
        ui_state.dragging_volume_clip_id = None;
    }

    // Floating jet-black dB tooltip pill (`MainTimeLineSegmentVideo.qml` L1678-1692: `Black0`, `r=4`,
    // `ButtonRegular11`, `Text_Primary`, `x: tipX + 10`, `y: tipY - height - 10`).
    if let Some((anchor, tip_text)) = volume_tooltip {
        let pill_bg = Color32::BLACK;
        let pill_fg = Color32::WHITE;
        let tw = cleartype_text.measure_width(ui, &tip_text, 11.0, CtWeight::Regular, pill_fg, pill_bg);
        let pill_w = (tw + 14.0).round();
        let pill_h = 22.0;
        let px = (anchor.x + 10.0)
            .clamp(canvas_clip.min.x + 4.0, (canvas_clip.max.x - pill_w - 4.0).max(canvas_clip.min.x + 4.0))
            .round();
        let py = (anchor.y - pill_h - 10.0)
            .clamp(panel_rect.min.y + 4.0, (panel_rect.max.y - pill_h - 4.0).max(panel_rect.min.y + 4.0))
            .round();
        egui::Area::new(egui::Id::NULL.with("ed_tl_vol_tip"))
            .order(egui::Order::Tooltip)
            .fixed_pos(Pos2::new(px, py))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                let (tr, _) = ui.allocate_exact_size(Vec2::new(pill_w, pill_h), Sense::hover());
                ui.painter().rect_filled(tr, CornerRadius::same(4), pill_bg);
                cleartype_text.paint_center_w(
                    ui,
                    tr.center().round(),
                    &tip_text,
                    11.0,
                    CtWeight::Regular,
                    pill_fg,
                    pill_bg,
                );
            });
    }

    if let Some((cid, is_left, dx_secs, started, stopped)) = trim_delta {
        let safe_pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
        if started {
            if state.is_playing {
                state.is_playing = false;
                ui_state.stop_playback();
                ui_state.scrub_cache.set_playback_active(false);
            }
            state.timeline_undo_stack.push(state.timeline_clips.clone());
            state.timeline_redo_stack.clear();
            let preserve_multi = state.is_timeline_clip_selected(cid)
                && state.selected_timeline_clip_ids_effective().len() > 1;
            if !preserve_multi {
                state.select_single_timeline_clip(cid);
            }
            ui_state.trimming_clip = Some((cid, is_left));
            ui_state.trimming_pre_total_secs = Some(state.timeline_duration_secs());
            if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid) {
                ui_state.trimming_orig_start_secs = Some(clip.start_secs);
                ui_state.trimming_orig_trim_in_secs = Some(clip.trim_in_secs);
                let cur_edge = if is_left { clip.start_secs } else { clip.end_secs() };
                let cur_edge_x = origin_x + (cur_edge as f32) * safe_pps;
                ui_state.trimming_grab_offset_x = pointer
                    .map(|p| {
                        let press_x = p.x - (dx_secs as f32) * safe_pps;
                        (press_x - cur_edge_x).clamp(-12.0, 12.0)
                    })
                    .unwrap_or(0.0);
                let defer_magnet =
                    is_left && clip.track_index == 0 && state.timeline.main_track_magnet;
                ui_state.trimming_defer_magnet = defer_magnet;
                ui_state.trimming_pre_drag_main_clips = if defer_magnet {
                    state.snapshot_main_track_clips()
                } else {
                    Vec::new()
                };
            } else {
                ui_state.trimming_orig_start_secs = None;
                ui_state.trimming_orig_trim_in_secs = None;
                ui_state.trimming_grab_offset_x = 0.0;
                ui_state.trimming_defer_magnet = false;
                ui_state.trimming_pre_drag_main_clips.clear();
            }
            ui_state.trim_snap_line_x = None;
            ui_state.trim_snapped_to_playhead = false;
            ui.ctx().request_repaint();
        }
        let mut effective_dx = dx_secs;
        let mut snap_candidate: Option<(f64, f32)> = None;
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid) {
            if let Some(p) = pointer {
                let cur_edge = if is_left { clip.start_secs } else { clip.end_secs() };
                let raw_edge_unclamped =
                    f64::from((p.x - ui_state.trimming_grab_offset_x - origin_x) / safe_pps);
                let prev_neighbor_end = if is_left && ui_state.trimming_defer_magnet {
                    state
                        .timeline_clips
                        .iter()
                        .filter(|c| {
                            c.id != cid
                                && c.track_index == 0
                                && c.end_secs() <= clip.start_secs + 1e-4
                        })
                        .map(TimelineClip::end_secs)
                        .fold(0.0_f64, f64::max)
                } else {
                    0.0
                };
                if is_left
                    && ui_state.trimming_defer_magnet
                    && raw_edge_unclamped < prev_neighbor_end
                    && clip.start_secs <= prev_neighbor_end + 1e-4
                {
                    // Dragging left of `00:00` (or the previous Main Track clip) while flush:
                    // unwind or re-trim source `trim_in_secs` using incremental pointer delta
                    // so holding still in the left gutter never drifts.
                    let orig_in = ui_state.trimming_orig_trim_in_secs.unwrap_or(clip.trim_in_secs);
                    let speed = f64::from(clip.meta.speed_rate.clamp(
                        capcut_core::editor::AUDIO_SPEED_MIN,
                        capcut_core::editor::AUDIO_SPEED_MAX,
                    ));
                    if dx_secs > 0.0 && clip.trim_in_secs < orig_in {
                        effective_dx = dx_secs.min((orig_in - clip.trim_in_secs) / speed);
                    } else if dx_secs < 0.0 {
                        effective_dx = dx_secs;
                    } else {
                        effective_dx = 0.0;
                    }
                } else {
                    let raw_edge = raw_edge_unclamped.max(prev_neighbor_end);
                    let (snapped_edge, sx) =
                        snap_trim_edge_secs(cid, raw_edge, origin_x, safe_pps, state);
                    effective_dx = snapped_edge - cur_edge;
                    snap_candidate = sx.map(|x| (snapped_edge, x));
                }
            }
        }
        let mut trimmed = false;
        if effective_dx.abs() > 1e-4
            && state.trim_selected_timeline_clips_live(
                cid,
                is_left,
                effective_dx,
                ui_state.trimming_defer_magnet,
            )
        {
            trimmed = true;
            // Flicker-free Player scrub while trimming: preserve `player_live_texture` instead of
            // calling `reset_player_cache()`, so Video & Photo frames live-preview with zero black flash.
            ui_state.timeline_still_key = None;
            ui_state.last_fast_scrub_key = None;
            ui.ctx().request_repaint();
        }
        let matched_snap = if stopped {
            None
        } else {
            snap_candidate.and_then(|(snapped_edge, sx)| {
                state.timeline_clips.iter().find(|c| c.id == cid).and_then(|c| {
                    let actual_edge = if is_left { c.start_secs } else { c.end_secs() };
                    ((actual_edge - snapped_edge).abs() <= 1e-3).then_some((snapped_edge, sx))
                })
            })
        };
        if let Some((snapped_edge, sx)) = matched_snap {
            if (snapped_edge - state.timeline_playhead_secs).abs() <= 1e-3 {
                ui_state.trim_snapped_to_playhead = true;
                ui_state.trim_snap_line_x = None;
            } else {
                ui_state.trim_snap_line_x = (snapped_edge > 1e-3).then_some(sx);
            }
        } else {
            ui_state.trim_snap_line_x = None;
        }
        if stopped {
            if ui_state.trimming_defer_magnet {
                let main_before = std::mem::take(&mut ui_state.trimming_pre_drag_main_clips);
                state.finish_main_track_trim_magnet(&main_before);
            }
            if state
                .timeline_undo_stack
                .last()
                .is_some_and(|prev| *prev == state.timeline_clips)
            {
                state.timeline_undo_stack.pop();
            }
            ui_state.trimming_clip = None;
            ui_state.trimming_pre_total_secs = None;
            ui_state.trimming_orig_start_secs = None;
            ui_state.trimming_orig_trim_in_secs = None;
            ui_state.trimming_grab_offset_x = 0.0;
            ui_state.trimming_defer_magnet = false;
            ui_state.trimming_pre_drag_main_clips.clear();
            ui_state.trim_snap_line_x = None;
            ui_state.trim_snapped_to_playhead = false;
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            ui.ctx().request_repaint();
        } else if trimmed {
            ui_state.timeline_seek_dirty = false;
        }
    } else if !primary_down {
        // Safety release guard matching `dragging_volume_clip_id`: releasing the mouse anywhere
        // (even after touching a fade anchor or leaving the viewport) MUST commit deferred magnet
        // compaction and clear `trimming_clip` so drag state can never deadlock.
        if ui_state.trimming_clip.is_some() {
            if ui_state.trimming_defer_magnet {
                let main_before = std::mem::take(&mut ui_state.trimming_pre_drag_main_clips);
                state.finish_main_track_trim_magnet(&main_before);
            }
            if state
                .timeline_undo_stack
                .last()
                .is_some_and(|prev| *prev == state.timeline_clips)
            {
                state.timeline_undo_stack.pop();
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
        }
        ui_state.trimming_clip = None;
        ui_state.trimming_pre_total_secs = None;
        ui_state.trimming_orig_start_secs = None;
        ui_state.trimming_orig_trim_in_secs = None;
        ui_state.trimming_grab_offset_x = 0.0;
        ui_state.trimming_defer_magnet = false;
        ui_state.trimming_pre_drag_main_clips.clear();
        ui_state.trim_snap_line_x = None;
        ui_state.trim_snapped_to_playhead = false;
    } else if ui_state.trimming_clip.is_none() {
        ui_state.trimming_pre_total_secs = None;
        ui_state.trimming_orig_start_secs = None;
        ui_state.trimming_orig_trim_in_secs = None;
        ui_state.trimming_grab_offset_x = 0.0;
        ui_state.trimming_defer_magnet = false;
        ui_state.trimming_pre_drag_main_clips.clear();
        ui_state.trim_snap_line_x = None;
    }
    if let Some(sx) = ui_state.trim_snap_line_x {
        if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(sx, canvas_clip.min.y),
                    Vec2::new(1.5, canvas_clip.height()),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(0x00, 0xC1, 0xCD),
            );
        }
    }

    // CapCut 10.0 `MainTimeLine.qml:445` -> `QtQuick/Controls/Basic/ScrollBar.qml`:
    // `padding: 2`, `implicitWidth: 6`, `radius: 3`, `policy: ScrollBar.AsNeeded` (auto-fades to
    // `opacity: 0.0` at rest; wakes on hover, drag, or active vertical wheel/edge scrolling).
    let vsb_track_rect = (stack.max_scroll_y > 0.5).then(|| {
        Rect::from_min_max(
            Pos2::new(panel_rect.max.x - 8.0, canvas.header_divider.min.y + 2.0),
            Pos2::new(
                panel_rect.max.x - 2.0,
                (canvas.scrollbar_rect.min.y - 4.0).max(canvas.header_divider.min.y + 26.0),
            ),
        )
    });
    let vsb_hit_rect = vsb_track_rect.map(|r| r.expand2(Vec2::new(2.0, 0.0)));

    // Surrender any lingering Inspector `TextEdit` focus when the user clicks in the Timeline
    // canvas so single-key shortcuts (`D`, `C`, `Q`, `W`, `Space`) fire immediately.
    if primary_pressed
        && !ui_state.media_click_over_popup
        && pointer.is_some_and(|p| canvas_clip.contains(p))
    {
        if let Some(focused) = ui.ctx().memory(|m| m.focused()) {
            ui.ctx().memory_mut(|m| m.surrender_focus(focused));
        }
    }

    if !ui_state.playhead_scrubbing {
        if directional_mode
            && primary_pressed
            && !any_edge_hovered
            && trim_delta.is_none()
            && !cover_clicked
            && !fold_hovered
            && !ui_state.media_click_over_popup
            && drag_media.is_none()
            && ui_state.trimming_clip.is_none()
            && ui_state.trimming_caption.is_none()
            && ui_state.dragging_volume_clip_id.is_none()
            && ui_state.dragging_fade_clip.is_none()
            && ui_state.dragging_timeline_clip.is_none()
            && ui_state.dragging_timeline_caption.is_none()
        {
            // CapCut 10.0 `MainTimeLine.qml:933-947` + `VECreator.dll` `selectForwardSegments`/`selectBackwardSegments`:
            // clicking anywhere in the Timeline canvas (on a clip OR empty track area) selects all unlocked
            // clips leftward (`start_secs < cursor_t`) or rightward (`end_secs() > cursor_t`) across all tracks
            // WITHOUT moving the playhead, and arms horizontal group dragging (`6px` threshold).
            if let Some(p) = pointer.filter(|p| canvas_clip.contains(*p)) {
                let ph_x = (origin_x + (state.timeline_playhead_secs as f32) * px_per_sec).round();
                let over_playhead_stem = !over_any_clip
                    && (p.x - ph_x).abs() <= 7.0
                    && p.y <= canvas.playhead_stem.max.y;
                let over_cover = cover_hit.is_positive() && cover_hit.contains(p);
                let over_vscroll = vsb_hit_rect.is_some_and(|r| r.contains(p));
                if !over_playhead_stem && !over_cover && !over_vscroll {
                    let cursor_t = f64::from((p.x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC)).max(0.0);
                    let selected_ids = if select_tool == TimelineSelectTool::SelectLeftward {
                        state.select_timeline_clips_leftward(cursor_t)
                    } else {
                        state.select_timeline_clips_rightward(cursor_t)
                    };
                    let selected_cap_ids: Vec<u64> = if state.caption_track_locked {
                        Vec::new()
                    } else {
                        state
                            .caption_clips
                            .iter()
                            .filter(|c| {
                                if select_tool == TimelineSelectTool::SelectLeftward {
                                    c.start_secs < cursor_t + 1e-4
                                } else {
                                    c.end_secs > cursor_t - 1e-4
                                }
                            })
                            .map(|c| c.id)
                            .collect()
                    };
                    state.set_caption_clip_selection(selected_cap_ids);
                    if selected_ids.is_empty() {
                        state.project_inspector_tab = ProjectInspectorTab::Project;
                    } else {
                        ui_state.directional_group_drag = Some(DirectionalGroupDragState {
                            press_pos: p,
                            drag_dx_px: 0.0,
                            commit_delta_secs: 0.0,
                            snap_line_x: None,
                            clip_ids: selected_ids,
                            active: false,
                        });
                    }
                    ui.ctx().request_repaint();
                }
            }
        } else if let Some(id) = clicked_clip
            .or(released_clip_click)
            .filter(|_| !just_finished_clip_drag)
        {
            if split_mode {
                let click_x = clicked_clip_x.or_else(|| pointer.map(|p| p.x)).unwrap_or(origin_x);
                handle_split_mode_clip_click(state, ui_state, id, click_x, origin_x, px_per_sec, now);
                ui.ctx().request_repaint();
            } else if !directional_mode {
                if ctrl_held {
                    state.toggle_timeline_clip_selected(id);
                } else {
                    state.select_single_timeline_clip(id);
                }
                ui.ctx().request_repaint();
            }
        } else if primary_pressed
            && ui_state.timeline_marquee.is_none()
            && !cover_clicked
            && !over_any_clip
            && !fold_hovered
            && !ui_state.media_click_over_popup
            && drag_media.is_none()
            && ui_state.trimming_clip.is_none()
            && ui_state.trimming_caption.is_none()
            && ui_state.dragging_volume_clip_id.is_none()
            && ui_state.dragging_fade_clip.is_none()
            && ui_state.dragging_timeline_clip.is_none()
            && ui_state.dragging_timeline_caption.is_none()
        {
            if let Some(p) = pointer.filter(|p| canvas_clip.contains(*p)) {
                let ph_x = (origin_x + (state.timeline_playhead_secs as f32) * px_per_sec).round();
                let over_playhead_stem =
                    (p.x - ph_x).abs() <= 7.0 && p.y <= canvas.playhead_stem.max.y;
                let over_cover = cover_hit.is_positive() && cover_hit.contains(p);
                let over_vscroll = vsb_hit_rect.is_some_and(|r| r.contains(p));
                if !over_playhead_stem && !over_cover && !over_vscroll {
                    if split_mode {
                        // CapCut 10.0 `MainTimeLine.qml:752`: no marquee box in `Split (B)` mode;
                        // clicking empty canvas simply seeks the playhead.
                        if !ctrl_held {
                            state.clear_timeline_selection();
                            state.project_inspector_tab = ProjectInspectorTab::Project;
                        }
                        scrub_timeline_playhead(
                            state,
                            ui_state,
                            origin_x,
                            px_per_sec,
                            p.x.clamp(canvas_clip.min.x, canvas_clip.max.x),
                            ui.ctx(),
                        );
                    } else {
                        let base_selection = state.selected_timeline_clip_ids_effective();
                        let base_caption_selection = state.selected_caption_clip_ids_effective();
                        let started_in_bottom_adsorb = stack
                            .bottom_adsorb_rect
                            .is_some_and(|r| p.y >= r.min.y);
                        if !ctrl_held {
                            state.clear_timeline_selection();
                            state.project_inspector_tab = ProjectInspectorTab::Project;
                        }
                        if primary_down {
                            ui_state.timeline_marquee = Some(TimelineMarqueeState {
                                start_time_x: p.x - origin_x,
                                start_screen_y: p.y,
                                start_scroll_y: ui_state.timeline_scroll_y,
                                started_in_bottom_adsorb,
                                additive: ctrl_held,
                                base_selection,
                                base_caption_selection,
                                active: false,
                                current_rect: Rect::from_min_size(p, Vec2::ZERO),
                            });
                        } else {
                            // Fast single-frame click+release tap: seek playhead immediately without
                            // leaving a 1-frame stale `timeline_marquee` waiting for the next pointer move.
                            scrub_timeline_playhead(
                                state,
                                ui_state,
                                origin_x,
                                px_per_sec,
                                p.x.clamp(canvas_clip.min.x, canvas_clip.max.x),
                                ui.ctx(),
                            );
                        }
                        ui.ctx().request_repaint();
                    }
                }
            } else if let Some(p) = pointer.filter(|p| main_header_clip.contains(*p)) {
                // Exact CapCut 10.0 `MainTimeLine.qml:2067-2074` (`trackHeaderMouseArea` ->
                // `trackHeaderEmptyClicked` -> `VECreator.dll` `0x1827101e0` / `0x1824c6500`):
                // left-clicking blank space in `timeLineHeader` (outside Lock/Hide/Mute/More buttons
                // and `foldLine`) deselects all Timeline clips WITHOUT moving the playhead.
                if !header_icon_interacted && !ctrl_held && p.x < canvas.header_divider.min.x - 4.0 {
                    state.clear_timeline_selection();
                    state.project_inspector_tab = ProjectInspectorTab::Project;
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    // Paint CapCut `selectedBox` (`ScalableSelectBox`: `8%` white fill + `1px` `12%` white border,
    // sharp corners) ON TOP of clips/tracks and BENEATH `SelectBoxDrawItem` `1px` clip outlines.
    if let Some(m) = ui_state.timeline_marquee.as_ref().filter(|m| m.active) {
        let box_vis = m.current_rect.intersect(canvas_clip);
        if box_vis.is_positive() {
            ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
                ui.set_clip_rect(canvas_clip);
                ui.painter().rect(
                    m.current_rect,
                    CornerRadius::ZERO,
                    TIMELINE_MARQUEE_FILL_COLOR,
                    Stroke::new(1.0, TIMELINE_MARQUEE_BORDER_COLOR),
                    StrokeKind::Inside,
                );
            });
        }
    }

    // Paint selected-clip borders ON TOP of clips and `selectedBox` (`MainTimeLine.qml` L1309
    // `SelectBoxDrawItem` `1.5px #FFFFFF` rounded `r=4` during marquee drag; `rangeSliderZ = 20`
    // `3px` outer caps + `1px` top/bottom white bars once committed), each clipped strictly to its
    // pass `clip_bounds`, matching `media_1797351516677_3e540011.png` & `media_1797351543827_6bdf1939.png`.
    for (sel_rect, sel_clip_bounds) in selected_borders {
        ui.scope_builder(egui::UiBuilder::new().max_rect(sel_clip_bounds), |ui| {
            ui.set_clip_rect(sel_clip_bounds);
            if marquee_active {
                ui.painter().rect_stroke(
                    sel_rect,
                    CornerRadius::same(4),
                    Stroke::new(1.5, Color32::WHITE),
                    StrokeKind::Inside,
                );
            } else {
                paint_timeline_selection_border(ui, sel_rect);
            }
        });
    }
    // CapCut 10.0 `MainTimeLine.qml:1309` (`SelectBoxDrawItem`) + `MainTimeLineSegment.qml:44`
    // (`needShowOriBorder`):
    // - During marquee drag OR non-hovered multi-selection (`selected_count > 1`), draw ONLY a
    //   crisp `1.25px` `#FFFFFF` rounded outline (`CornerRadius::same(4)`, `StrokeKind::Inside`)
    //   so adjacent narrow caption pills never collide with `3px` outer trim slabs.
    // - On a single selected caption OR the single hovered/actively-trimmed caption in a
    //   multi-selection (`media_1797387796145_b6c47cd0.png`), paint full `3px` white trim handles
    //   ON TOP in Pass 2.
    if !selected_caption_borders.is_empty() {
        let sel_count = selected_caption_count.max(selected_caption_borders.len());
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            for &(cap_r, is_hovered_or_trimmed) in &selected_caption_borders {
                if !caption_selection_uses_trim_handles(sel_count, is_hovered_or_trimmed, marquee_active) {
                    ui.painter().rect_stroke(
                        cap_r,
                        CornerRadius::same(4),
                        Stroke::new(1.25, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                }
            }
            for &(cap_r, is_hovered_or_trimmed) in &selected_caption_borders {
                if caption_selection_uses_trim_handles(sel_count, is_hovered_or_trimmed, marquee_active) {
                    paint_timeline_selection_border(ui, cap_r);
                }
            }
        });
    }

    // Active CapCut 10.0 2D Caption Drag overlay (`media_1797385984829_6ce7008e.png` &
    // `media_1797386001344_a43a2a03.png`): dark gray placeholder slots on existing lane OR
    // `1.5px #00C1CD` cyan horizontal track-insertion line for new stacked caption track, vertical
    // snap guide line, and live floating terracotta caption pill(s) with thick white trim borders.
    if let Some(cdrag) = ui_state.dragging_timeline_caption.as_ref().filter(|d| d.active).cloned() {
        let video_top_y = stack
            .overlays
            .last()
            .map_or(stack.main.lane.min.y, |o| o.lane.min.y);
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            let dragged_id_set: std::collections::HashSet<u64> =
                cdrag.clip_ids.iter().copied().collect();
            let mut dragged_indices: Vec<usize> = state
                .caption_clips
                .iter()
                .enumerate()
                .filter(|(_, c)| dragged_id_set.contains(&c.id))
                .map(|(i, _)| i)
                .collect();
            dragged_indices.sort_by(|&a, &b| {
                let ca = &state.caption_clips[a];
                let cb = &state.caption_clips[b];
                ca.lane_index
                    .cmp(&cb.lane_index)
                    .then_with(|| ca.start_secs.total_cmp(&cb.start_secs))
                    .then_with(|| ca.id.cmp(&cb.id))
            });

            if let Some(target) = cdrag.target {
                match target {
                    TimelineCaptionDragTarget::ExistingLane { lane, .. } => {
                        let lane_delta = lane as isize - cdrag.orig_lane as isize;
                        let same_src = dragged_indices
                            .iter()
                            .all(|&i| state.caption_clips[i].lane_index == cdrag.orig_lane);
                        let mut merged_ph: Vec<Rect> = Vec::new();
                        for &i in &dragged_indices {
                            let c = &state.caption_clips[i];
                            let dst_lane = if same_src {
                                lane
                            } else {
                                (c.lane_index as isize + lane_delta).max(0) as usize
                            };
                            let s = (c.start_secs + cdrag.commit_delta_secs).max(0.0);
                            let e = s + c.duration_secs();
                            let ph = compute_caption_clip_rect(
                                origin_x,
                                s,
                                e,
                                None,
                                px_per_sec,
                                video_top_y,
                                dst_lane,
                            );
                            if !ph.intersect(canvas_clip).is_positive() {
                                continue;
                            }
                            if let Some(last) = merged_ph.last_mut()
                                && (last.min.y - ph.min.y).abs() < 0.5
                                && ph.min.x <= last.max.x + 1.5
                                && (e - s) as f32 * px_per_sec < 4.0
                            {
                                last.max.x = last.max.x.max(ph.max.x);
                                continue;
                            }
                            merged_ph.push(ph);
                        }
                        for ph in merged_ph {
                            ui.painter().rect(
                                ph,
                                CornerRadius::same(4),
                                Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    TimelineCaptionDragTarget::InsertLane { insert_line_y, .. } => {
                        // Exact CapCut `MainTimeLineHighlightTipsTrack.qml`: `1.5px` `#00C1CD` cyan line.
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(canvas_clip.min.x, insert_line_y),
                                Vec2::new(canvas_clip.width(), 1.5),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0xC1, 0xCD),
                        );
                    }
                }
                if let Some(sx) = target.snap_line_x() {
                    if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sx, canvas_clip.min.y),
                                Vec2::new(1.5, canvas_clip.height()),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0xC1, 0xCD),
                        );
                    }
                }
            }

            let track_brown = Color32::from_rgb(0x9C, 0x49, 0x37);
            let float_offset = Vec2::new(cdrag.float_dx_px.round(), cdrag.float_dy_px.round());
            let mut float_borders: Vec<(Rect, bool)> = Vec::new();
            let mut active_dense_float: Option<Rect> = None;
            let flush_dense_float = |ui: &mut egui::Ui,
                                     dense: &mut Option<Rect>,
                                     borders: &mut Vec<(Rect, bool)>| {
                if let Some(dr) = dense.take() {
                    ui.painter().rect_filled(dr, CornerRadius::same(4), track_brown);
                    borders.push((dr, false));
                }
            };
            for &i in &dragged_indices {
                let c = &state.caption_clips[i];
                let true_w = (c.duration_secs() as f32) * px_per_sec;
                let base_r = compute_caption_clip_rect(
                    origin_x,
                    c.start_secs,
                    c.end_secs,
                    None,
                    px_per_sec,
                    video_top_y,
                    c.lane_index,
                );
                let float_r = base_r.translate(float_offset);
                if !float_r.intersect(canvas_clip).is_positive() {
                    continue;
                }
                if true_w < 4.0 && dragged_indices.len() > 1 {
                    if let Some(dr) = active_dense_float.as_mut()
                        && (dr.min.y - float_r.min.y).abs() < 0.5
                        && float_r.min.x <= dr.max.x + 2.0
                    {
                        dr.max.x = dr.max.x.max(float_r.max.x);
                        continue;
                    }
                    flush_dense_float(ui, &mut active_dense_float, &mut float_borders);
                    active_dense_float = Some(float_r);
                } else {
                    flush_dense_float(ui, &mut active_dense_float, &mut float_borders);
                    paint_caption_clip_bar(ui, float_r, c, track_brown, canvas_clip, cleartype_text);
                    float_borders.push((float_r, c.id == cdrag.clip_id));
                }
            }
            flush_dense_float(ui, &mut active_dense_float, &mut float_borders);
            let float_count = dragged_indices.len().max(float_borders.len());
            for &(fr, is_anchor) in &float_borders {
                if !caption_selection_uses_trim_handles(float_count, is_anchor, false) {
                    ui.painter().rect_stroke(
                        fr,
                        CornerRadius::same(4),
                        Stroke::new(1.25, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                }
            }
            for &(fr, is_anchor) in &float_borders {
                if caption_selection_uses_trim_handles(float_count, is_anchor, false) {
                    paint_timeline_selection_border(ui, fr);
                }
            }
        });
    }

    // Active CapCut 10.0 directional horizontal group drag visuals (`Select leftward`/`Select rightward`,
    // `crop_hi07_drag.png` + `MainTimeLineHighlightTipsSegment.qml`):
    // 1. Main-track dark gray rounded placeholder slots (`#3A3A3A` fill + `1px #444444` border, `r=4`).
    // 2. Vertical `1.5px` `#004D52` snap line (`MainTimeLineHighlightTipsLine.qml`) when snapped.
    // 3. Live floating multi-clip group sliding horizontally on top with full white `3px` selection borders.
    if let Some(gdrag) = ui_state.directional_group_drag.as_ref().filter(|d| d.active).cloned() {
        let placeholders = state.preview_group_drag_placeholders(&gdrag.clip_ids, gdrag.commit_delta_secs);
        for (track_index, start_s, end_s) in placeholders {
            if track_index != 0 {
                continue;
            }
            let (band_min_y, band_h) = stack.clip_vertical_band(track_index);
            let ph_rect = compute_timeline_clip_rect(origin_x, start_s, end_s, px_per_sec, band_min_y, band_h);
            if ph_rect.intersect(canvas_clip).is_positive() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
                    ui.set_clip_rect(canvas_clip);
                    ui.painter().rect(
                        ph_rect,
                        CornerRadius::same(4),
                        Color32::from_rgb(0x3A, 0x3A, 0x3A),
                        Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                        StrokeKind::Inside,
                    );
                });
            }
        }
        if let Some(sx) = gdrag.snap_line_x {
            if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
                ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
                    ui.set_clip_rect(canvas_clip);
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(sx, canvas_clip.min.y),
                            Vec2::new(1.5, canvas_clip.height()),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(0x00, 0x4D, 0x52),
                    );
                });
            }
        }
        let mut dragged_clips: Vec<TimelineClip> = state
            .timeline_clips
            .iter()
            .filter(|c| gdrag.clip_ids.contains(&c.id) && !state.is_track_locked(c.track_index))
            .cloned()
            .collect();
        dragged_clips.sort_by(|a, b| {
            a.track_index
                .cmp(&b.track_index)
                .then(a.start_secs.total_cmp(&b.start_secs))
                .then(a.id.cmp(&b.id))
        });
        let mut float_borders: Vec<(Rect, Rect)> = Vec::with_capacity(dragged_clips.len());
        for clip in &dragged_clips {
            let Some(asset) = state.media_by_id(clip.media_id).cloned() else {
                continue;
            };
            let (band_min_y, band_h) = stack.clip_vertical_band(clip.track_index);
            let base_rect = compute_timeline_clip_rect(
                origin_x,
                clip.start_secs,
                clip.end_secs(),
                px_per_sec,
                band_min_y,
                band_h,
            );
            let float_rect = base_rect.translate(Vec2::new(gdrag.drag_dx_px.round(), 0.0));
            let bounds = if is_overlay_track_index(clip.track_index) {
                overlay_canvas_clip
            } else {
                canvas_clip
            };
            let float_vis = float_rect.intersect(bounds);
            if float_vis.is_positive() {
                let track_muted = state.is_track_muted(clip.track_index);
                ui.scope_builder(egui::UiBuilder::new().max_rect(float_vis), |ui| {
                    ui.set_clip_rect(float_vis);
                    paint_timeline_clip(
                        ui,
                        float_rect,
                        clip,
                        &asset,
                        px_per_sec,
                        state.track_waveform_size(clip.track_index),
                        track_muted,
                        false,
                        true,
                        ui_state,
                        cleartype_text,
                    );
                });
                float_borders.push((float_rect, bounds));
            }
        }
        for (float_rect, bounds) in float_borders {
            ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
                ui.set_clip_rect(bounds);
                paint_timeline_selection_border(ui, float_rect);
            });
        }
    }

    // Active unified 2D intra-timeline clip drag feedback (1 clip OR multi-selected clip group —
    // `MainTimeLineSegment.qml:888-911`, `MainTimeLineHighlightTipsSegment.qml`,
    // `MainTimeLineHighlightTipsTrack.qml`, `MainTimeLineHighlightTipsLine.qml`):
    // - Main Track (`track_index == 0`): per-clip rounded dark gray placeholders (`#3A3A3A` + `1px #444444`).
    // - Overlay Track (`track_index >= 1`): NO gray placeholders (target lane already highlighted `#2E2E2E`).
    // - InsertOverlayTrack: full-width crisp `1.5px` `#004D52` horizontal track-insertion line.
    // - Snapping: full-height `1.5px` `#004D52` vertical snap line across ALL clip edges & internal seams.
    // - Floating clip(s) move rigidly in 2D (`float_dx_px`, `float_dy_px`), showing `8×8` white fade
    //   circles ONLY on the cursor-hovered anchor clip (`clip.id == drag.clip_id`, `seg2_06`/`seg3_16`).
    if let Some(drag) = ui_state.dragging_timeline_clip.as_ref().filter(|d| d.active).cloned() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            let mut dragged_clips: Vec<TimelineClip> = state
                .timeline_clips
                .iter()
                .filter(|c| drag.clip_ids.contains(&c.id) && !state.is_track_locked(c.track_index))
                .cloned()
                .collect();
            dragged_clips.sort_by(|a, b| {
                a.track_index
                    .cmp(&b.track_index)
                    .then(a.start_secs.total_cmp(&b.start_secs))
                    .then(a.id.cmp(&b.id))
            });

            if let Some(target) = drag.target {
                match target {
                    TimelineDragTarget::ExistingTrack {
                        track_index: 0,
                        placeholder_rect,
                        ..
                    } => {
                        if dragged_clips.len() <= 1 {
                            ui.painter().rect(
                                placeholder_rect,
                                CornerRadius::same(4),
                                Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                                StrokeKind::Inside,
                            );
                        } else if state.timeline.main_track_magnet {
                            let mut unselected: Vec<&TimelineClip> = state
                                .timeline_clips
                                .iter()
                                .filter(|c| c.track_index == 0 && !drag.clip_ids.contains(&c.id))
                                .collect();
                            unselected.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
                            let first_s = dragged_clips
                                .iter()
                                .map(|c| c.start_secs)
                                .fold(f64::INFINITY, f64::min);
                            let target_first = (first_s + drag.commit_delta_secs).max(0.0);
                            let ins = unselected
                                .iter()
                                .take_while(|c| (c.start_secs + c.duration_secs() * 0.5) < target_first)
                                .count();
                            let mut cursor: f64 = unselected[..ins].iter().map(|c| c.duration_secs()).sum();
                            for c in &dragged_clips {
                                let dur = c.duration_secs();
                                let ph = compute_timeline_clip_rect(
                                    origin_x,
                                    cursor,
                                    cursor + dur,
                                    px_per_sec,
                                    stack.main_clip_min_y,
                                    stack.main_clip_h,
                                );
                                ui.painter().rect(
                                    ph,
                                    CornerRadius::same(4),
                                    Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                    Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                                    StrokeKind::Inside,
                                );
                                cursor += dur;
                            }
                        } else {
                            for c in &dragged_clips {
                                let s = (c.start_secs + drag.commit_delta_secs).max(0.0);
                                let ph = compute_timeline_clip_rect(
                                    origin_x,
                                    s,
                                    s + c.duration_secs(),
                                    px_per_sec,
                                    stack.main_clip_min_y,
                                    stack.main_clip_h,
                                );
                                ui.painter().rect(
                                    ph,
                                    CornerRadius::same(4),
                                    Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                    Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                    }
                    TimelineDragTarget::ExistingTrack { track_index, .. } => {
                        // CapCut 10.0 `MainTimeLineHighlightTipsSegment.qml` (verified `f_124.png`):
                        // per-clip dark gray rounded placeholder slots behind floating overlay/audio clips.
                        let anchor_old_track = dragged_clips
                            .iter()
                            .find(|c| c.id == drag.clip_id)
                            .map_or(track_index, |c| c.track_index);
                        let same_src = dragged_clips.iter().all(|c| c.track_index == anchor_old_track);
                        let target_is_audio = is_audio_track_index(track_index);
                        let clip_scope = if target_is_audio {
                            canvas_clip
                        } else {
                            overlay_canvas_clip
                        };
                        let track_delta = if target_is_audio {
                            audio_track_slot(track_index).unwrap_or(0) as isize
                                - audio_track_slot(anchor_old_track).unwrap_or(0) as isize
                        } else {
                            track_index as isize - anchor_old_track as isize
                        };
                        for c in &dragged_clips {
                            let dst_track = if same_src {
                                track_index
                            } else if target_is_audio {
                                let c_slot = audio_track_slot(c.track_index).unwrap_or(0) as isize;
                                audio_track_index((c_slot + track_delta).max(0) as usize)
                            } else {
                                (c.track_index as isize + track_delta).max(1) as usize
                            };
                            let (band_min_y, band_h) = stack.clip_vertical_band(dst_track);
                            let s = (c.start_secs + drag.commit_delta_secs).max(0.0);
                            let ph = compute_timeline_clip_rect(
                                origin_x,
                                s,
                                s + c.duration_secs(),
                                px_per_sec,
                                band_min_y,
                                band_h,
                            );
                            if ph.intersect(clip_scope).is_positive() {
                                ui.scope_builder(egui::UiBuilder::new().max_rect(clip_scope), |ui| {
                                    ui.set_clip_rect(clip_scope);
                                    ui.painter().rect(
                                        ph,
                                        CornerRadius::same(4),
                                        Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                        Stroke::new(1.0, Color32::from_rgb(0x44, 0x44, 0x44)),
                                        StrokeKind::Inside,
                                    );
                                });
                            }
                        }
                    }
                    TimelineDragTarget::InsertOverlayTrack { insert_line_y, .. }
                    | TimelineDragTarget::InsertAudioTrack { insert_line_y, .. } => {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(canvas_clip.min.x, insert_line_y),
                                Vec2::new(canvas_clip.width(), 1.5),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0x4D, 0x52),
                        );
                    }
                }
                if let Some(sx) = target.snap_line_x() {
                    if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sx, canvas_clip.min.y),
                                Vec2::new(1.5, canvas_clip.height()),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0x4D, 0x52),
                        );
                    }
                }
            }

            let mut float_borders: Vec<Rect> = Vec::with_capacity(dragged_clips.len());
            for clip in &dragged_clips {
                let Some(asset) = state.media_by_id(clip.media_id).cloned() else {
                    continue;
                };
                let (band_min_y, band_h) = stack.clip_vertical_band(clip.track_index);
                let base_rect = compute_timeline_clip_rect(
                    origin_x,
                    clip.start_secs,
                    clip.end_secs(),
                    px_per_sec,
                    band_min_y,
                    band_h,
                );
                let float_rect = if clip.id == drag.clip_id && dragged_clips.len() == 1 {
                    drag.float_rect
                } else {
                    base_rect.translate(Vec2::new(drag.float_dx_px.round(), drag.float_dy_px.round()))
                };
                let float_vis = float_rect.intersect(canvas_clip);
                if float_vis.is_positive() {
                    let track_muted = state.is_track_muted(clip.track_index);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(float_vis), |ui| {
                        ui.set_clip_rect(float_vis);
                        paint_timeline_clip(
                            ui,
                            float_rect,
                            clip,
                            &asset,
                            px_per_sec,
                            state.track_waveform_size(clip.track_index),
                            track_muted,
                            false,
                            true,
                            ui_state,
                            cleartype_text,
                        );
                        // CapCut `MainTimeLineSegmentVideo.qml:124-127, 3003` & `MainTimeLineSegmentAudio.qml:958`:
                        // fade-in / fade-out `8×8` white circles show ONLY on the mouse-hovered anchor clip.
                        let float_is_audio_only = clip.quick_tools.is_extracted_audio
                            || asset.kind == MediaAssetKind::Audio;
                        let float_has_audio = !TrackHeightMode::is_minimal_clip_height(float_rect.height())
                            && asset.kind != MediaAssetKind::Photo
                            && !clip.quick_tools.audio_extracted;
                        if clip.id == drag.clip_id && float_has_audio && float_rect.width() >= 24.0 {
                            let anchor_y = compute_fade_anchor_y_for_clip(float_rect, float_is_audio_only);
                            for ax in [float_rect.min.x + 5.0, float_rect.max.x - 5.0] {
                                let center = Pos2::new(ax.round(), anchor_y);
                                ui.painter().circle_filled(center, 4.0, Color32::WHITE);
                                ui.painter()
                                    .circle_filled(center, 2.0, Color32::from_rgb(0x14, 0x14, 0x14));
                            }
                        }
                    });
                    float_borders.push(float_rect);
                }
            }
            for float_rect in float_borders {
                paint_timeline_selection_border(ui, float_rect);
            }
        });
    }

    // Drag-over feedback (`MainTimeLineHighlightTipsSegment.qml`, `MainTimeLineHighlightTipsTrack.qml`,
    // `MainTimeLineHighlightTipsLine.qml`, and `MainTimeLineFollowSegments.qml`):
    // - On main/overlay track: one rounded gray drop slot (`#3A3A3A` + `1px #404040`) PER dragged clip,
    //   placed side-by-side sequentially (matching CapCut 10.0 multi-media drag).
    // - Above main track (or between/over overlay tracks): full-width `1.5px` `#004D52` horizontal
    //   cyan track-insertion line (with NO main-track gray placeholder!) + side-by-side `50px` dark-teal
    //   ghost clip bars separated by a `1px` seam gap, each with its own clipped filename pill.
    if let (Some(media_id), Some(p)) = (drag_media, pointer) {
        let drag_ids: Vec<u64> = if ui_state.dragging_media_ids.is_empty() {
            vec![media_id]
        } else {
            ui_state.dragging_media_ids.clone()
        };
        let drag_items: Vec<(f64, String, MediaAssetKind)> = drag_ids
            .iter()
            .filter_map(|&id| {
                let asset = state.media_by_id(id)?;
                let (in_r, out_r) = ui_state
                    .media_trim_ranges
                    .get(&id)
                    .copied()
                    .unwrap_or((0.0, 1.0));
                let dur = (f64::from(out_r - in_r) * asset.duration_secs).max(0.1);
                Some((dur, asset.file_name.clone(), asset.kind))
            })
            .collect();
        if !drag_items.is_empty() {
            let durs: Vec<f64> = drag_items.iter().map(|(d, _, _)| *d).collect();
            let total_dur: f64 = durs.iter().sum();
            let primary_is_audio = drag_items.iter().all(|(_, _, k)| *k == MediaAssetKind::Audio);
            let target = compute_timeline_drag_target_for_kind(
                p,
                origin_x,
                px_per_sec,
                total_dur,
                &stack,
                state,
                primary_is_audio,
            );
            ui_state.pending_timeline_drop = Some(target);

            let ghost_x = match target {
                TimelineDragTarget::ExistingTrack { track_index: 0, .. } => (p.x - 2.0).round(),
                _ if target.snap_line_x().is_some() => {
                    (origin_x + (target.start_secs() as f32) * px_per_sec).round()
                }
                _ => (p.x - 2.0).round(),
            };
            // CapCut 10.0 `65c99dba.png`: for Audio clip drag over Timeline, anchor the `50px`
            // `#0E3058` ghost so `cursor_drag_copy`'s arrow tip sits right at the bottom-left corner.
            let ghost_y = if primary_is_audio {
                (p.y - 40.0).round()
            } else {
                (p.y - 36.0).round()
            };
            let ghost_rects = compute_multi_drag_segment_rects(
                ghost_x,
                ghost_y,
                TIMELINE_DRAG_GHOST_H,
                &durs,
                px_per_sec,
                1.0,
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
                ui.set_clip_rect(canvas_clip);
                match target {
                    TimelineDragTarget::ExistingTrack { placeholder_rect, .. } => {
                        let slot_rects = if durs.len() == 1 {
                            vec![placeholder_rect]
                        } else {
                            compute_multi_drag_segment_rects(
                                placeholder_rect.min.x,
                                placeholder_rect.min.y,
                                placeholder_rect.height(),
                                &durs,
                                px_per_sec,
                                0.0,
                            )
                        };
                        for slot in slot_rects {
                            ui.painter().rect(
                                slot,
                                CornerRadius::same(4),
                                Color32::from_rgb(0x3A, 0x3A, 0x3A),
                                Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    TimelineDragTarget::InsertOverlayTrack { insert_line_y, .. }
                    | TimelineDragTarget::InsertAudioTrack { insert_line_y, .. } => {
                        let soft = Color32::from_rgba_unmultiplied(0x00, 0x4D, 0x52, 90);
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(canvas_clip.min.x, insert_line_y - 1.0),
                                Vec2::new(canvas_clip.width(), 3.0),
                            ),
                            CornerRadius::ZERO,
                            soft,
                        );
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(canvas_clip.min.x, insert_line_y),
                                Vec2::new(canvas_clip.width(), 1.5),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0x4D, 0x52),
                        );
                    }
                }
                if let Some(sx) = target.snap_line_x() {
                    if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sx, canvas_clip.min.y),
                                Vec2::new(1.5, canvas_clip.height()),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgb(0x00, 0x4D, 0x52),
                        );
                    }
                }

                // `MainTimeLineFollowSegments.qml` L100-130 & L218-255 (`50px` tall `r=4`,
                // `#0E3058` Track_Steel + `#224266` pill for Audio [`f_122`, `f_195`],
                // `#014A51` + `#1A5F64` pill for Video/Photo).
                let pill_fg = Color32::from_rgb(0xF0, 0xF0, 0xF0);
                for (ghost, (_, file_name, item_kind)) in ghost_rects.into_iter().zip(drag_items.iter()) {
                    let is_item_audio = *item_kind == MediaAssetKind::Audio;
                    let ghost_bg = if is_item_audio {
                        Color32::from_rgba_unmultiplied(
                            WAVE_STRIP_AUDIO_BG.r(),
                            WAVE_STRIP_AUDIO_BG.g(),
                            WAVE_STRIP_AUDIO_BG.b(),
                            242,
                        )
                    } else {
                        Color32::from_rgba_unmultiplied(0x01, 0x4A, 0x51, 242)
                    };
                    let pill_bg = if is_item_audio {
                        AUDIO_CLIP_PILL_BG
                    } else {
                        Color32::from_rgb(0x1A, 0x5F, 0x64)
                    };
                    ui.painter().rect_filled(ghost, CornerRadius::same(4), ghost_bg);
                    let max_pill_w = (ghost.width() - 8.0).max(0.0);
                    if max_pill_w >= 8.0 {
                        let tw = cleartype_text.measure_width(
                            ui,
                            file_name,
                            10.0,
                            CtWeight::Regular,
                            pill_fg,
                            pill_bg,
                        );
                        let pill = Rect::from_min_size(
                            Pos2::new(ghost.min.x + 4.0, ghost.min.y + 2.0),
                            Vec2::new((tw + 6.0).round().min(max_pill_w).max(8.0), 14.0),
                        );
                        ui.painter().rect_filled(pill, CornerRadius::same(2), pill_bg);
                        let pill_clip = pill.intersect(canvas_clip);
                        if pill_clip.is_positive() {
                            ui.scope_builder(egui::UiBuilder::new().max_rect(pill_clip), |ui| {
                                ui.set_clip_rect(pill_clip);
                                cleartype_text.paint_left_center_w(
                                    ui,
                                    Pos2::new(pill.min.x + 3.0, pill.center().y.round()),
                                    file_name,
                                    10.0,
                                    CtWeight::Regular,
                                    pill_fg,
                                    pill_bg,
                                );
                            });
                        }
                    }
                }
            });
        }
    }

    // Live Text / Default text drop preview on Timeline (`media_1797901388601_fecb22e6.png`):
    // - Full-width `1.5px` `#004D52` cyan track-insertion line (plus `3px` soft glow) above Main/Overlay track.
    // - Live `20px` tall `r=4` terracotta `#9C4937` bar (`3.0s` wide) with `#A65C4B` `"Default text"`
    //   label pill tracking cursor X (clamped `>= 00:00`, snapped to `00:00` / playhead / clip edges).
    if let (Some(text_label), Some(p)) = (drag_text_label, pointer) {
        let video_top_y = stack
            .overlays
            .last()
            .map_or(stack.main.lane.min.y, |o| o.lane.min.y);
        let insert_line_y = (video_top_y - 2.0)
            .clamp(canvas_clip.min.y + 28.0, canvas_clip.max.y - 4.0)
            .round();
        let safe_pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
        let raw_secs = f64::from((p.x - origin_x) / safe_pps).max(0.0);
        let mut drop_secs = raw_secs;
        let mut snap_line_x: Option<f32> = None;
        if state.timeline.auto_snapping {
            let snap_tol_secs = f64::from(8.0 / safe_pps);
            let mut candidates: Vec<f64> = vec![0.0, state.timeline_playhead_secs];
            for c in &state.timeline_clips {
                candidates.push(c.start_secs);
                candidates.push(c.end_secs());
            }
            for cap in &state.caption_clips {
                candidates.push(cap.start_secs);
                candidates.push(cap.end_secs);
            }
            let mut best_dist = snap_tol_secs;
            for cand in candidates {
                let d = (raw_secs - cand).abs();
                if d <= best_dist {
                    best_dist = d;
                    drop_secs = cand.max(0.0);
                    snap_line_x = Some((origin_x + (drop_secs as f32) * px_per_sec).round());
                }
            }
        }
        ui_state.pending_text_drop_secs = Some(drop_secs);

        let bar_x = (origin_x + (drop_secs as f32) * px_per_sec)
            .round()
            .max(origin_x.round());
        let bar_w = (::timeline::DEFAULT_TEXT_DURATION_SECS as f32 * px_per_sec)
            .round()
            .max(24.0);
        let is_sticker_drag = ui_state.dragging_sticker_item.is_some();
        let bar_h = if is_sticker_drag { 22.0_f32 } else { 20.0_f32 };
        let max_bar_y = (insert_line_y - bar_h - 4.0).max(canvas_clip.min.y + 4.0);
        let bar_y = (p.y - 13.0).clamp(canvas_clip.min.y + 4.0, max_bar_y).round();
        let bar_rect = Rect::from_min_size(Pos2::new(bar_x, bar_y), Vec2::new(bar_w, bar_h));

        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            let soft = Color32::from_rgba_unmultiplied(0x00, 0x4D, 0x52, 90);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(canvas_clip.min.x, insert_line_y - 1.0),
                    Vec2::new(canvas_clip.width(), 3.0),
                ),
                CornerRadius::ZERO,
                soft,
            );
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(canvas_clip.min.x, insert_line_y),
                    Vec2::new(canvas_clip.width(), 1.5),
                ),
                CornerRadius::ZERO,
                Color32::from_rgb(0x00, 0x4D, 0x52),
            );
            if let Some(sx) = snap_line_x {
                if sx >= canvas_clip.min.x && sx <= canvas_clip.max.x && drop_secs > 1e-4 {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(sx, canvas_clip.min.y),
                            Vec2::new(1.5, canvas_clip.height()),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(0x00, 0x4D, 0x52),
                    );
                }
            }
            let bar_fill = if is_sticker_drag {
                Color32::from_rgb(0xD4, 0x91, 0x2A)
            } else {
                Color32::from_rgb(0x9C, 0x49, 0x37)
            };
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(4), bar_fill);
            if let Some(ref drag_stk) = ui_state.dragging_sticker_item {
                // CapCut `10.2.0.4372` `MainTimeLineSegmentSticker.qml`: paint crisp `14×14`
                // sticker miniature at `leftMargin: 4` inside the `22px` amber drag bar.
                let icon_size = 14.0_f32;
                let icon_r = Rect::from_min_size(
                    Pos2::new((bar_rect.min.x + 4.0).round(), (bar_rect.center().y - icon_size * 0.5).round()),
                    Vec2::splat(icon_size),
                );
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                match drag_stk {
                    super::stickers_panel_ui::StickerDragPayload::LiveCapCut {
                        effect_id,
                        thumb_path,
                        ..
                    } => {
                        if let Some((tex, [tw, th])) =
                            super::sticker_catalog_win::with_sticker_texture_cache(ui.ctx(), |c| {
                                c.get_or_request_thumb(ui.ctx(), effect_id, thumb_path)
                            })
                        {
                            let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
                            let (dw, dh) = if aspect >= 1.0 {
                                (icon_size, (icon_size / aspect).max(1.0))
                            } else {
                                ((icon_size * aspect).max(1.0), icon_size)
                            };
                            let dst = Rect::from_center_size(icon_r.center(), Vec2::new(dw, dh));
                            ui.painter().image(tex.id(), dst, uv, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(
                                icon_r,
                                CornerRadius::same(2),
                                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 44),
                            );
                        }
                    }
                    super::stickers_panel_ui::StickerDragPayload::Builtin {
                        motif,
                        accent_rgb,
                        ..
                    } => {
                        super::sticker_raster::paint_sticker_card_artwork(
                            ui.painter(),
                            icon_r,
                            *motif,
                            *accent_rgb,
                        );
                    }
                }
            } else {
                let max_pill_w = (bar_rect.width() - 8.0).max(0.0);
                if max_pill_w >= 8.0 {
                    let pill_bg = Color32::from_rgb(0xA6, 0x5C, 0x4B);
                    let pill_fg = Color32::from_rgb(0xE5, 0xE5, 0xE5);
                    let tw = cleartype_text.measure_width(
                        ui,
                        text_label,
                        10.0,
                        CtWeight::Regular,
                        pill_fg,
                        pill_bg,
                    );
                    let pill_r = Rect::from_min_size(
                        Pos2::new((bar_rect.min.x + 4.0).round(), (bar_rect.min.y + 3.0).round()),
                        Vec2::new((tw + 6.0).round().min(max_pill_w).max(8.0), 14.0),
                    );
                    ui.painter()
                        .rect_filled(pill_r, CornerRadius::same(2), pill_bg);
                    let pill_clip = pill_r.intersect(canvas_clip);
                    if pill_clip.is_positive() {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(pill_clip), |ui| {
                            ui.set_clip_rect(pill_clip);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(pill_r.min.x + 3.0, pill_r.center().y.round()),
                                text_label,
                                10.0,
                                CtWeight::Regular,
                                pill_fg,
                                pill_bg,
                            );
                        });
                    }
                }
            }
        });
    }

    // Right-edge draggable vertical scrollbar matching CapCut 10.0 `MainTimeLine.qml:445` +
    // `QtQuick/Controls/Basic/ScrollBar.qml`: `opacity: 0.0` at rest, `0.75` when active
    // (hovered, dragged/pressed, or actively scrolling vertically), `450ms` hold + `200ms` fade.
    if let (Some(vsb_track), Some(vsb_hit)) = (vsb_track_rect, vsb_hit_rect) {
        let vp_h = (canvas_clip.height()).max(40.0);
        let ratio = (vp_h / (vp_h + stack.max_scroll_y)).clamp(0.15, 0.92);
        let thumb_h = (vsb_track.height() * ratio)
            .max(24.0)
            .min(vsb_track.height())
            .round();
        let travel = (vsb_track.height() - thumb_h).max(1.0);
        let frac = (ui_state.timeline_scroll_y / stack.max_scroll_y).clamp(0.0, 1.0);
        let thumb_rect = Rect::from_min_size(
            Pos2::new(vsb_track.min.x, (vsb_track.min.y + frac * travel).round()),
            Vec2::new(vsb_track.width(), thumb_h),
        );
        let vsb_resp = ui.interact(
            vsb_hit,
            egui::Id::NULL.with("ed_tl_vscroll"),
            Sense::click_and_drag(),
        );
        if vsb_resp.dragged() {
            ui_state.timeline_scroll_y = (ui_state.timeline_scroll_y
                + vsb_resp.drag_delta().y / travel * stack.max_scroll_y)
                .clamp(0.0, stack.max_scroll_y);
        } else if vsb_resp.clicked() {
            if let Some(p) = vsb_resp.interact_pointer_pos() {
                let f = ((p.y - vsb_track.min.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                ui_state.timeline_scroll_y = f * stack.max_scroll_y;
            }
        }
        let vsb_pressed = vsb_resp.dragged() || vsb_resp.is_pointer_button_down_on();
        let vsb_active_now = vsb_resp.hovered() || vsb_pressed || vscroll_moved_by_input;
        let needs_repaint = step_timeline_vscroll_opacity(
            &mut ui_state.timeline_vscroll_opacity,
            &mut ui_state.timeline_vscroll_active_prev,
            &mut ui_state.timeline_vscroll_inactive_since,
            vsb_active_now,
            now,
        );
        if needs_repaint || vscroll_moved_by_input {
            ui.ctx().request_repaint();
        }
        if ui_state.timeline_vscroll_opacity > 0.005 {
            let alpha = (ui_state.timeline_vscroll_opacity * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            let vsb_col = if vsb_pressed {
                Color32::from_rgba_unmultiplied(0x80, 0x80, 0x80, alpha)
            } else {
                Color32::from_rgba_unmultiplied(0xA0, 0xA0, 0xA0, alpha)
            };
            ui.painter()
                .rect_filled(thumb_rect, CornerRadius::same(3), vsb_col);
        }
    } else {
        ui_state.timeline_vscroll_opacity = 0.0;
        ui_state.timeline_vscroll_active_prev = false;
        ui_state.timeline_vscroll_inactive_since = None;
    }

    (over_any_clip, header_tip, hovered_clip_band)
}


/// Paints one Timeline video clip block (`MainTimeLineSegmentVideo.qml`): `#004D52` `18px` title bar
/// with `#1A5F64` filename + `HH:MM:SS:FF` timecode pills, tiled filmstrip, `#004D52` audio waveform strip
/// with `#00777E` / `#F08A34` / `#EA3223` peak-colored bars, and `SegmentKeyFrameAudioLine`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_timeline_clip(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    px_per_sec: f32,
    waveform_size: AudioWaveformSize,
    track_muted: bool,
    vol_line_active: bool,
    selected: bool,
    ui_state: &EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    // CapCut `10.2.0.4372` `MainTimeLineSegmentSticker.qml` + `MainTimeLineSegmentShape.qml`:
    // compact `22px` warm amber `#D69329` (`Track_Stickers`) bar with `14×14` icon at `leftMargin: 4`
    // (Shapes show `fundamentalShapeIcon` + `#E3B165` `"Shapes"` / `#B09667` `"Custom shape"` pill).
    if clip.is_sticker_clip() {
        const STICKER_CLIP_BG: Color32 = Color32::from_rgb(0xD6, 0x93, 0x29);
        const SHAPE_DRAWING_CLIP_BG: Color32 = Color32::from_rgb(0x91, 0x69, 0x2A);
        let clip_bg = if clip
            .shape_spec()
            .is_some_and(::timeline::ClipShapeSpec::is_awaiting_custom_draw)
        {
            SHAPE_DRAWING_CLIP_BG
        } else {
            STICKER_CLIP_BG
        };
        let full_radius = if selected {
            CornerRadius::ZERO
        } else {
            CornerRadius::same(4)
        };
        ui.painter().rect_filled(rect, full_radius, clip_bg);

        let vis_clip = rect.intersect(ui.clip_rect());
        if vis_clip.is_positive() && rect.width() >= 12.0 {
            let icon_size = 14.0_f32.min((rect.height() - 4.0).max(8.0));
            let icon_x = (rect.min.x.max(vis_clip.min.x) + 4.0)
                .min((rect.max.x - icon_size - 2.0).max(rect.min.x + 2.0))
                .round();
            let icon_y = (rect.center().y - icon_size * 0.5).round();
            let icon_r = Rect::from_min_size(Pos2::new(icon_x, icon_y), Vec2::splat(icon_size));
            let icon_clip = icon_r.intersect(vis_clip);
            if icon_clip.is_positive() {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                let painter = ui.painter().with_clip_rect(vis_clip);
                let mut badge_x = icon_r.max.x + 3.0;

                if let Some(shape) = clip.shape_spec() {
                    // Exact `MainTimeLineSegmentShape.qml:91-135`: `14×14` `Alpha10W` geometric
                    // shape glyph + `#E3B165` (`Track_Shape_icon`) `"Shapes"` / `#B09667` `"Custom shape"` pill.
                    painter.rect_filled(
                        icon_r,
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 28),
                    );
                    let ic = icon_r.center();
                    painter.rect_stroke(
                        Rect::from_center_size(Pos2::new(ic.x - 1.6, ic.y - 1.6), Vec2::splat(5.8)),
                        CornerRadius::same(1),
                        Stroke::new(1.0, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                    painter.circle_stroke(
                        Pos2::new(ic.x + 2.0, ic.y + 2.0),
                        2.8,
                        Stroke::new(1.0, Color32::WHITE),
                    );

                    let tag_lbl = shape.timeline_tag_label();
                    let tag_bg = if shape.is_awaiting_custom_draw() {
                        Color32::from_rgb(0xB0, 0x96, 0x67) // LVColor.Track_Shapedrawing_icon
                    } else {
                        Color32::from_rgb(0xE3, 0xB1, 0x65) // LVColor.Track_Shape_icon
                    };
                    let tw = cleartype_text.measure_width(
                        ui,
                        tag_lbl,
                        9.5,
                        CtWeight::Regular,
                        Color32::WHITE,
                        tag_bg,
                    );
                    let pr = Rect::from_min_size(
                        Pos2::new(badge_x.round(), (rect.center().y - 7.0).round()),
                        Vec2::new((tw + 6.0).min((rect.max.x - badge_x - 2.0).max(0.0)), 14.0),
                    );
                    if pr.width() >= 18.0 {
                        painter.rect_filled(pr, CornerRadius::same(2), tag_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(pr.min.x + 3.0, pr.center().y.round()),
                            tag_lbl,
                            9.5,
                            CtWeight::Regular,
                            Color32::WHITE,
                            tag_bg,
                        );
                        badge_x = pr.max.x + 3.0;
                    }
                } else {
                    let thumb_tex = ui_state
                        .media_textures
                        .get(&asset.id)
                        .map(|t| {
                            let s = t.resolution();
                            (t.clone(), [s[0], s[1]])
                        })
                        .or_else(|| {
                            let sm = clip.meta.sticker_meta.as_ref()?;
                            let tp = sm.thumb_source_path.as_deref()?;
                            super::sticker_catalog_win::with_sticker_texture_cache(ui.ctx(), |c| {
                                c.get_or_request_thumb(
                                    ui.ctx(),
                                    &sm.effect_id,
                                    std::path::Path::new(tp),
                                )
                            })
                        });
                    if let Some((tex, [tw, th])) = thumb_tex {
                        let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
                        let (dw, dh) = if aspect >= 1.0 {
                            (icon_size, (icon_size / aspect).max(1.0))
                        } else {
                            ((icon_size * aspect).max(1.0), icon_size)
                        };
                        let dst = Rect::from_center_size(icon_r.center(), Vec2::new(dw, dh));
                        painter.image(tex.id(), dst, uv, Color32::WHITE);
                    } else {
                        painter.rect_filled(
                            icon_r,
                            CornerRadius::same(2),
                            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 38),
                        );
                        painter.circle_stroke(
                            icon_r.center(),
                            icon_size * 0.34,
                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 210)),
                        );
                    }
                }

                // CapCut `MainTimeLineSegmentSticker.qml:206-290`: inline `[Track]` and `[Group]`
                // pill badges right after the `14×14` icon when active.
                let pill_bg = Color32::from_rgb(0xB8, 0x7A, 0x1E);
                if clip.meta.basic_fx.camera_tracking_applied && badge_x + 34.0 < rect.max.x - 2.0 {
                    let lbl = "Tracking";
                    let tw = cleartype_text.measure_width(
                        ui,
                        lbl,
                        9.0,
                        CtWeight::Regular,
                        Color32::WHITE,
                        pill_bg,
                    );
                    let pr = Rect::from_min_size(
                        Pos2::new(badge_x.round(), (rect.center().y - 7.0).round()),
                        Vec2::new((tw + 8.0).min((rect.max.x - badge_x - 2.0).max(0.0)), 14.0),
                    );
                    if pr.width() >= 18.0 {
                        painter.rect_filled(pr, CornerRadius::same(2), pill_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(pr.min.x + 4.0, pr.center().y.round()),
                            lbl,
                            9.0,
                            CtWeight::Regular,
                            Color32::WHITE,
                            pill_bg,
                        );
                        badge_x = pr.max.x + 3.0;
                    }
                }
                if let Some(gid) = clip.meta.group_id
                    && badge_x + 28.0 < rect.max.x - 2.0
                {
                    let lbl = format!("Combo {gid}");
                    let tw = cleartype_text.measure_width(
                        ui,
                        &lbl,
                        9.0,
                        CtWeight::Regular,
                        Color32::WHITE,
                        pill_bg,
                    );
                    let pr = Rect::from_min_size(
                        Pos2::new(badge_x.round(), (rect.center().y - 7.0).round()),
                        Vec2::new((tw + 8.0).min((rect.max.x - badge_x - 2.0).max(0.0)), 14.0),
                    );
                    if pr.width() >= 18.0 {
                        painter.rect_filled(pr, CornerRadius::same(2), pill_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(pr.min.x + 4.0, pr.center().y.round()),
                            &lbl,
                            9.0,
                            CtWeight::Regular,
                            Color32::WHITE,
                            pill_bg,
                        );
                    }
                }

                // CapCut `MainTimeLineSegmentSticker.qml:543-675`: bottom `1px` white animation
                // duration lines (`inAnimationLoader` right arrow, `outAnimationLoader` left arrow,
                // and `loopAnimationLoader` hollow circle-ended bar).
                if let Some(ref sm) = clip.meta.sticker_meta
                    && sm.has_animation()
                    && rect.width() >= 14.0
                {
                    let dur = clip.duration_secs().max(0.05) as f32;
                    let bar_y = (rect.max.y - 3.0).round();
                    let white = Color32::WHITE;
                    let mut in_w = 0.0_f32;
                    let mut out_w = 0.0_f32;
                    if sm.in_anim_id.is_some() {
                        let frac = (sm.animation_duration(::timeline::TextAnimationKind::In) / dur)
                            .clamp(0.05, 0.95);
                        in_w = (frac * rect.width()).clamp(6.0, rect.width() - 4.0);
                        let x0 = rect.min.x;
                        let x1 = (rect.min.x + in_w).round();
                        painter.line_segment([Pos2::new(x0, bar_y), Pos2::new(x1 - 3.0, bar_y)], Stroke::new(1.0, white));
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(x1, bar_y),
                                Pos2::new(x1 - 4.0, bar_y - 2.5),
                                Pos2::new(x1 - 4.0, bar_y + 2.5),
                            ],
                            white,
                            Stroke::NONE,
                        ));
                    }
                    if sm.out_anim_id.is_some() {
                        let frac = (sm.animation_duration(::timeline::TextAnimationKind::Out) / dur)
                            .clamp(0.05, 0.95);
                        out_w = (frac * rect.width()).clamp(6.0, rect.width() - 4.0);
                        let x0 = (rect.max.x - out_w).round();
                        let x1 = rect.max.x;
                        painter.line_segment([Pos2::new(x0 + 3.0, bar_y), Pos2::new(x1, bar_y)], Stroke::new(1.0, white));
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(x0, bar_y),
                                Pos2::new(x0 + 4.0, bar_y - 2.5),
                                Pos2::new(x0 + 4.0, bar_y + 2.5),
                            ],
                            white,
                            Stroke::NONE,
                        ));
                    }
                    if sm.loop_anim_id.is_some() {
                        let lx = (rect.min.x + in_w + 3.0).min(rect.max.x - 4.0);
                        let rx = (rect.max.x - out_w - 3.0).max(lx + 4.0);
                        if rx - lx >= 6.0 {
                            painter.line_segment(
                                [Pos2::new(lx + 2.0, bar_y), Pos2::new(rx - 2.0, bar_y)],
                                Stroke::new(1.0, white),
                            );
                            painter.circle_stroke(Pos2::new(lx, bar_y), 2.0, Stroke::new(1.0, white));
                            painter.circle_stroke(Pos2::new(rx, bar_y), 2.0, Stroke::new(1.0, white));
                        }
                    }
                }
            }
        }

        if clip.disabled && vis_clip.is_positive() {
            ui.painter().rect_filled(
                vis_clip,
                full_radius,
                Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1C, 155),
            );
        }
        return;
    }

    let minimal_mode = TrackHeightMode::is_minimal_clip_height(rect.height());
    let is_audio_only =
        clip.quick_tools.is_extracted_audio || asset.kind == MediaAssetKind::Audio;
    let head_h = if is_audio_only {
        AUDIO_CLIP_HEAD_H.min(rect.height())
    } else {
        TIMELINE_CLIP_HEAD_H.min(rect.height())
    };
    let has_audio_wave = !minimal_mode
        && !clip.quick_tools.audio_extracted
        && !clip.is_frozen()
        && asset.kind != MediaAssetKind::Photo;
    let bottom_band_h = if minimal_mode {
        0.0
    } else if is_audio_only {
        (rect.height() - head_h).max(0.0)
    } else {
        // CapCut 10.0 `MainTimeLineSegmentVideoViewModel::updateHeightLayout`
        // (`VECreator.dll` `0x182834960..0x182834a25`): EVERY Main/Overlay video, photo, and
        // audio-extracted clip applies the track's `Audio waveform size` (`30% / 60% / 100%`)
        // height split between `frameContent` and the `#004D52` bottom band (`Default`: `40/16`,
        // `19/37`, `0/56`; `Tall`: `66/27`, `31/62`, `0/93`). Photo & audio-extracted clips keep
        // `has_audio_wave = false` so no waveform bars, volume line, or fade anchors paint there.
        waveform_size.waveform_height_for_track_px(
            rect.height(),
            head_h,
            clip.track_index == 0,
        )
    };
    let strip_h = if minimal_mode || is_audio_only {
        0.0
    } else {
        (rect.height() - head_h - bottom_band_h).max(0.0)
    };
    let head_bg = if is_audio_only {
        WAVE_STRIP_AUDIO_BG
    } else {
        WAVE_STRIP_BG
    };
    let pill_bg = if is_audio_only {
        AUDIO_CLIP_PILL_BG
    } else {
        Color32::from_rgb(0x23, 0x5B, 0x60)
    };
    let wave_bg = head_bg;
    let head = Rect::from_min_size(rect.min, Vec2::new(rect.width(), head_h));
    let strip = Rect::from_min_size(Pos2::new(rect.min.x, head.max.y), Vec2::new(rect.width(), strip_h));
    let wave = Rect::from_min_max(Pos2::new(rect.min.x, strip.max.y), rect.max);

    // `MainTimeLineSegmentVideo.qml` L2676 (`radius: viewModel.selected ? 0 : 4`): square corners
    // when selected so `L-L`/`R-L` outer 3px caps and 1px top/bottom bars meet with zero dark gap.
    let full_radius = if selected { CornerRadius::ZERO } else { CornerRadius::same(4) };
    let head_radius = if selected {
        CornerRadius::ZERO
    } else {
        CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }
    };
    let wave_radius = if selected {
        CornerRadius::ZERO
    } else {
        CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }
    };
    if minimal_mode {
        // `Short` (`22px`) CapCut `minimalMode`: single rounded bar containing title pills only;
        // filmstrip, waveform, volume line, and fade handles are hidden (`MainTimeLineSegmentVideo.qml:1456, 1462`).
        ui.painter().rect_filled(rect, full_radius, head_bg);
    } else {
        ui.painter().rect_filled(head, head_radius, head_bg);
        if strip_h > 0.5 {
            // Fill full strip band in `shadowBkg` teal (`#004D52`) so `frameContent`'s `1px` left/right
            // side margins (`MainTimeLineSegmentVideo.qml` L1453-1454) frame every seam crisply.
            let strip_r = if bottom_band_h <= 0.5 { wave_radius } else { CornerRadius::ZERO };
            ui.painter().rect_filled(strip, strip_r, head_bg);
        }
        if bottom_band_h > 0.5 {
            ui.painter().rect_filled(wave, wave_radius, wave_bg);
        }
    }

    // Title pills: `[filename]` (plus `[HH:MM:SS:FF]` for Video/Photo; Audio clips show filename only
    // matching `MainTimeLineSegmentAudio.qml` & `f_126`) strictly clipped inside `head`.
    let vis_clip = rect.intersect(ui.clip_rect());
    let vis_head = compute_timeline_clip_head_clip_rect(head, ui.clip_rect());
    if vis_head.is_positive() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(vis_head), |ui| {
            ui.set_clip_rect(vis_head);
            let fg = Color32::from_rgb(0xF0, 0xF0, 0xF0);
            let tc = ImportedMediaAsset::format_timecode(clip.duration_secs(), asset.fps);
            let base_name = clip.meta.custom_label.as_deref().unwrap_or(&asset.file_name);
            let display_name = if clip.meta.group_id.is_some() {
                format!("[G] {base_name}")
            } else {
                base_name.to_owned()
            };
            let name_w =
                cleartype_text.measure_width(ui, &display_name, 10.0, CtWeight::Regular, fg, pill_bg);
            let tc_w = cleartype_text.measure_width(ui, &tc, 10.0, CtWeight::Regular, fg, pill_bg);
            let pill_y = (head.min.y + 2.0).round();
            let pill_h = 14.0;
            let mut cursor_x = (rect.min.x.max(vis_clip.min.x) + 4.0)
                .min((rect.max.x - name_w - 10.0).max(rect.min.x + 4.0))
                .round();
            let enh_voice_pct = ui_state.enhance_voice_progress.get(&clip.id).copied();
            let norm_loud_active = ui_state
                .normalize_loudness_progress
                .get(&clip.id)
                .is_some_and(|&p| p < 100);
            let iso_voice_pct = ui_state.isolate_voice_progress.get(&clip.id).copied();
            let audio_trans_active = ui_state.audio_translator_progress.contains_key(&clip.id);
            let active_audio_tasks = usize::from(enh_voice_pct.is_some())
                + usize::from(norm_loud_active)
                + usize::from(iso_voice_pct.is_some())
                + usize::from(audio_trans_active);

            // CapCut `10.1.0.4336` `MainTimeLineSegmentVideo.qml:835-883` exact pill order:
            // 1. Completed effect pills (`Enhance quality`, `Stabilize`, etc., suppressed while active)
            // 2. Active `algorithmInfo` progress pill (`Applying 2 features...` across both video
            //    and audio background jobs, or single-task pill) right before `fileName`
            if !is_audio_only {
                let stab_pct = ui_state.stabilize_progress_pct.get(&clip.id).copied();
                let stab_processing = stab_pct.is_some();
                let stab_queued = ui_state.stabilize_queued_clips.contains(&clip.id);
                let enh_phase = ui_state.enhance_quality_progress.get(&clip.id).copied();
                let rmbg_phase = ui_state.auto_removal_progress.get(&clip.id).copied();
                let rmbg_processing = rmbg_phase.is_some();
                let custom_rmbg_processing =
                    ui_state.custom_removal_progress.contains_key(&clip.id);
                let active_feature_tasks = usize::from(stab_processing)
                    + usize::from(enh_phase.is_some())
                    + usize::from(rmbg_processing || custom_rmbg_processing)
                    + active_audio_tasks;

                for badge in clip.active_effect_badges() {
                    if (stab_processing && badge == "Stabilize")
                        || (enh_phase.is_some() && badge == "Enhance quality")
                        || (rmbg_processing && badge == "Auto removal")
                    {
                        continue;
                    }
                    if cursor_x >= vis_head.max.x {
                        break;
                    }
                    let bw = cleartype_text.measure_width(
                        ui,
                        badge,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                    let b_rect = Rect::from_min_size(
                        Pos2::new(cursor_x, pill_y),
                        Vec2::new((bw + 8.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(b_rect, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(b_rect.min.x + 4.0, b_rect.center().y.round()),
                        badge,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                    cursor_x = (b_rect.max.x + 4.0).round();
                }

                if active_feature_tasks >= 2 {
                    // Exact CapCut `10.1.0.4336` `pc_queue_mission_processing` multi-feature
                    // clip badge (`Applying 2 features...`) when 2+ background tasks are active/queued.
                    let multi_txt = format!("Applying {active_feature_tasks} features...");
                    let mw = cleartype_text.measure_width(
                        ui,
                        &multi_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                    if cursor_x < vis_head.max.x {
                        let m_rect = Rect::from_min_size(
                            Pos2::new(cursor_x, pill_y),
                            Vec2::new((mw + 8.0).round(), pill_h),
                        );
                        ui.painter().rect_filled(m_rect, CornerRadius::same(2), pill_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(m_rect.min.x + 4.0, m_rect.center().y.round()),
                            &multi_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        cursor_x = (m_rect.max.x + 4.0).round();
                    }
                } else {
                    if rmbg_processing || custom_rmbg_processing {
                        let rmbg_txt_owned;
                        let rmbg_txt: &str = if custom_rmbg_processing {
                            ::timeline::CUSTOM_REMOVAL_CLIP_BANNER
                        } else if let Some(phase) = rmbg_phase {
                            rmbg_txt_owned = ::timeline::format_auto_removal_clip_pill(
                                phase,
                                ui_state.auto_removal_progress_exact.get(&clip.id).copied(),
                            );
                            &rmbg_txt_owned
                        } else {
                            ::timeline::AUTO_REMOVAL_CLIP_BANNER
                        };
                        let rw = cleartype_text.measure_width(
                            ui,
                            rmbg_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let r_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((rw + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(r_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(r_rect.min.x + 4.0, r_rect.center().y.round()),
                                rmbg_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (r_rect.max.x + 4.0).round();
                        }
                    }
                    if let Some(pct) = stab_pct {
                        let applying_txt =
                            ::timeline::format_stabilize_timeline_pill(pct, stab_queued);
                        let aw = cleartype_text.measure_width(
                            ui,
                            &applying_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let a_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((aw + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(a_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(a_rect.min.x + 4.0, a_rect.center().y.round()),
                                &applying_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (a_rect.max.x + 4.0).round();
                        }
                    }
                    if let Some(phase) = enh_phase {
                        let enh_txt = ::timeline::format_enhance_quality_timeline_pill(phase);
                        let ew = cleartype_text.measure_width(
                            ui,
                            enh_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let e_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((ew + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(e_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(e_rect.min.x + 4.0, e_rect.center().y.round()),
                                enh_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (e_rect.max.x + 4.0).round();
                        }
                    } else if audio_trans_active {
                        let at_txt = "Applying Audio translator...";
                        let aw = cleartype_text.measure_width(
                            ui,
                            at_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let a_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((aw + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(a_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(a_rect.min.x + 4.0, a_rect.center().y.round()),
                                at_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (a_rect.max.x + 4.0).round();
                        }
                    } else if let Some(iso_pct) = iso_voice_pct {
                        let iso_txt = format!("Isolating voice... {:.1}%", iso_pct.clamp(0.0, 99.9));
                        let iw = cleartype_text.measure_width(
                            ui,
                            &iso_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let i_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((iw + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(i_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(i_rect.min.x + 4.0, i_rect.center().y.round()),
                                &iso_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (i_rect.max.x + 4.0).round();
                        }
                    } else if let Some(ev_pct) = enh_voice_pct {
                        let enh_txt = format!("Enhancing voice... {:.1}%", ev_pct.clamp(0.0, 99.9));
                        let ew = cleartype_text.measure_width(
                            ui,
                            &enh_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let e_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((ew + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(e_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(e_rect.min.x + 4.0, e_rect.center().y.round()),
                                &enh_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (e_rect.max.x + 4.0).round();
                        }
                    } else if norm_loud_active {
                        let norm_txt = "Applying Loudness normalization...";
                        let nw = cleartype_text.measure_width(
                            ui,
                            norm_txt,
                            10.0,
                            CtWeight::Regular,
                            fg,
                            pill_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let n_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((nw + 8.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(n_rect, CornerRadius::same(2), pill_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(n_rect.min.x + 4.0, n_rect.center().y.round()),
                                norm_txt,
                                10.0,
                                CtWeight::Regular,
                                fg,
                                pill_bg,
                            );
                            cursor_x = (n_rect.max.x + 4.0).round();
                        }
                    } else if !stab_processing
                        && let Some((label, pct)) = ui_state.video_fx_progress.get(&clip.id)
                    {
                        let prog_txt = format!("{label} {pct}%");
                        let prog_bg = Color32::from_rgb(0x00, 0x6D, 0x75);
                        let pw = cleartype_text.measure_width(
                            ui,
                            &prog_txt,
                            10.0,
                            CtWeight::Medium,
                            fg,
                            prog_bg,
                        );
                        if cursor_x < vis_head.max.x {
                            let p_rect = Rect::from_min_size(
                                Pos2::new(cursor_x, pill_y),
                                Vec2::new((pw + 6.0).round(), pill_h),
                            );
                            ui.painter().rect_filled(p_rect, CornerRadius::same(2), prog_bg);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new(p_rect.min.x + 3.0, p_rect.center().y.round()),
                                &prog_txt,
                                10.0,
                                CtWeight::Medium,
                                fg,
                                prog_bg,
                            );
                            cursor_x = (p_rect.max.x + 4.0).round();
                        }
                    }
                }
                if let Some(tr) = &clip.meta.in_transition {
                    if cursor_x < vis_head.max.x {
                        let tr_txt = format!("{} {:.1}s", tr.title, tr.duration_secs);
                        let tr_bg = Color32::from_rgb(0x00, 0x5E, 0x66);
                        let tw = cleartype_text.measure_width(
                            ui,
                            &tr_txt,
                            10.0,
                            CtWeight::Medium,
                            fg,
                            tr_bg,
                        );
                        let t_rect = Rect::from_min_size(
                            Pos2::new(cursor_x, pill_y),
                            Vec2::new((tw + 6.0).round(), pill_h),
                        );
                        ui.painter().rect_filled(t_rect, CornerRadius::same(2), tr_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(t_rect.min.x + 3.0, t_rect.center().y.round()),
                            &tr_txt,
                            10.0,
                            CtWeight::Medium,
                            fg,
                            tr_bg,
                        );
                        cursor_x = (t_rect.max.x + 4.0).round();
                    }
                }
            }
            // CapCut 10.0 `VECreator.dll` (`0x9478c5e`, `f_115.png`): when `Audio translator`
            // has completed on this clip, render target language pill (e.g. `"Arabic"`) directly
            // BEFORE (left of) the clip filename pill.
            if let Some(lang_lbl) = clip.audio_translator_applied_target_label() {
                if cursor_x < vis_head.max.x {
                    let lw = cleartype_text.measure_width(ui, lang_lbl, 10.0, CtWeight::Regular, fg, pill_bg);
                    let lang_pill = Rect::from_min_size(
                        Pos2::new(cursor_x, pill_y),
                        Vec2::new((lw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(lang_pill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(lang_pill.min.x + 2.0, lang_pill.center().y.round()),
                        lang_lbl,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                    cursor_x = (lang_pill.max.x + 4.0).round();
                }
            }
            if cursor_x < vis_head.max.x {
                // `MainTimeLineSegmentIconLabel.qml` L26, L80 (`spacing: 2`, `width: implicitWidth + 4`).
                let name_pill = Rect::from_min_size(
                    Pos2::new(cursor_x, pill_y),
                    Vec2::new((name_w + 4.0).round(), pill_h),
                );
                ui.painter().rect_filled(name_pill, CornerRadius::same(2), pill_bg);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(name_pill.min.x + 2.0, name_pill.center().y.round()),
                    &display_name,
                    10.0,
                    CtWeight::Regular,
                    fg,
                    pill_bg,
                );
                let tc_x = (name_pill.max.x + 4.0).round();
                if is_audio_only && active_audio_tasks >= 2 && tc_x < vis_head.max.x {
                    // CapCut `10.1.0.4336` `MainTimeLineSegmentAudio.qml` multi-feature badge
                    // (`Applying 2 features...`) rendered right of the audio clip filename.
                    let multi_txt = format!("Applying {active_audio_tasks} features...");
                    let mw = cleartype_text.measure_width(ui, &multi_txt, 10.0, CtWeight::Regular, fg, pill_bg);
                    let mpill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((mw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(mpill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(mpill.min.x + 2.0, mpill.center().y.round()),
                        &multi_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if is_audio_only && audio_trans_active && tc_x < vis_head.max.x {
                    // CapCut 10.0 `MainTimeLineSegmentAudio.qml` `algorithmInfo` pill (`f_100.png`):
                    // `"Applying Audio translator..."` rendered immediately right of the clip filename.
                    let at_txt = "Applying Audio translator...";
                    let aw = cleartype_text.measure_width(ui, at_txt, 10.0, CtWeight::Regular, fg, pill_bg);
                    let apill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((aw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(apill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(apill.min.x + 2.0, apill.center().y.round()),
                        at_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if let Some(iso_pct) = iso_voice_pct.filter(|_| is_audio_only && tc_x < vis_head.max.x)
                {
                    // CapCut 10.0 `MainTimeLineSegmentAudio.qml` `algorithmInfo` pill (`f_058.png`):
                    // `"Isolating voice... 11.7%"` rendered immediately right of the clip filename.
                    let iso_txt = format!("Isolating voice... {:.1}%", iso_pct.clamp(0.0, 99.9));
                    let iw = cleartype_text.measure_width(ui, &iso_txt, 10.0, CtWeight::Regular, fg, pill_bg);
                    let ipill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((iw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(ipill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(ipill.min.x + 2.0, ipill.center().y.round()),
                        &iso_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if let Some(enh_pct) = enh_voice_pct.filter(|_| is_audio_only && tc_x < vis_head.max.x)
                {
                    // CapCut 10.0 `MainTimeLineSegmentAudio.qml` `algorithmInfo` pill (`f_028.png`, `f_030.png`):
                    // `"Enhancing voice... 7.8%"` rendered immediately right of the clip filename.
                    let enh_txt = format!("Enhancing voice... {:.1}%", enh_pct.clamp(0.0, 99.9));
                    let ew = cleartype_text.measure_width(ui, &enh_txt, 10.0, CtWeight::Regular, fg, pill_bg);
                    let epill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((ew + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(epill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(epill.min.x + 2.0, epill.center().y.round()),
                        &enh_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if is_audio_only && norm_loud_active && tc_x < vis_head.max.x {
                    // CapCut 10.0 `MainTimeLineSegmentAudio.qml` `algorithmInfo` pill (`m_08.png`..`m_10.png`):
                    // `"Applying Loudness normalization..."` rendered immediately right of the clip filename.
                    let norm_txt = "Applying Loudness normalization...";
                    let nw = cleartype_text.measure_width(ui, norm_txt, 10.0, CtWeight::Regular, fg, pill_bg);
                    let npill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((nw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(npill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(npill.min.x + 2.0, npill.center().y.round()),
                        norm_txt,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if let Some(vc_badge) = clip
                    .active_voice_changer_badge_label()
                    .filter(|_| tc_x < vis_head.max.x)
                {
                    // CapCut 10.0 `MainTimeLineSegmentAudio.qml:350` `needVoiceChangeSoundBadge`:
                    // `"Voice filters <Title>"` / `"Voice characters <Title>"` / `"Speech to song <Title>"`.
                    let vw = cleartype_text.measure_width(ui, &vc_badge, 10.0, CtWeight::Regular, fg, pill_bg);
                    let vpill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((vw + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(vpill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(vpill.min.x + 2.0, vpill.center().y.round()),
                        &vc_badge,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                } else if !is_audio_only && tc_x + 24.0 < rect.max.x && tc_x < vis_head.max.x {
                    let tc_pill = Rect::from_min_size(
                        Pos2::new(tc_x, pill_y),
                        Vec2::new((tc_w + 4.0).round(), pill_h),
                    );
                    ui.painter().rect_filled(tc_pill, CornerRadius::same(2), pill_bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tc_pill.min.x + 2.0, tc_pill.center().y.round()),
                        &tc,
                        10.0,
                        CtWeight::Regular,
                        fg,
                        pill_bg,
                    );
                }
            }
        });
    }

    // Filmstrip tiles sampled at their timeline position, inset `1px` on left & right (`frameContent`
    // `anchors.{left,right}Margin: 1` in `MainTimeLineSegmentVideo.qml` L1453-1454) and culled to visible bounds.
    let dur_src = asset.duration_secs.max(0.1);
    if strip_h > 1.0 && strip.width() > TIMELINE_CLIP_FRAME_SIDE_MARGIN * 2.0 {
        let strip_inner = Rect::from_min_max(
            Pos2::new(strip.min.x + TIMELINE_CLIP_FRAME_SIDE_MARGIN, strip.min.y),
            Pos2::new(strip.max.x - TIMELINE_CLIP_FRAME_SIDE_MARGIN, strip.max.y),
        );
        let vis_strip = strip_inner.intersect(ui.clip_rect());
        if vis_strip.is_positive() {
            let painter = ui.painter().with_clip_rect(vis_strip);
            painter.rect_filled(vis_strip, CornerRadius::ZERO, Color32::from_rgb(0x0E, 0x3C, 0x40));
            let tile_w = TIMELINE_FRAME_TILE_W;
            let source_anchored = !clip.is_frozen() && !clip.quick_tools.reversed;
            let tile_origin_x = if source_anchored {
                compute_source_anchored_filmstrip_origin_x(strip_inner.min.x, clip, px_per_sec)
            } else {
                strip_inner.min.x
            };
            if let Some(atlas) = ui_state.media_timeline_atlases.get(&asset.id) {
                let ts = atlas.resolution_vec2();
                let cols = ::media::VIDEO_TIMELINE_ATLAS_COLS;
                let rows = ::media::VIDEO_TIMELINE_ATLAS_ROWS;
                let tiles = ::media::VIDEO_TIMELINE_ATLAS_TILES;
                let src_aspect = (ts.x / (cols as f32)) / (ts.y / (rows as f32)).max(1.0);
                let mut k = ((vis_strip.min.x - tile_origin_x) / tile_w).floor().max(0.0);
                while tile_origin_x + k * tile_w < vis_strip.max.x {
                    let x = (tile_origin_x + k * tile_w).round();
                    let t = if source_anchored {
                        compute_source_anchored_filmstrip_tile_secs(
                            clip,
                            k,
                            tile_w,
                            px_per_sec,
                            dur_src,
                        )
                    } else {
                        compute_timeline_tile_source_secs(
                            clip,
                            k,
                            tile_w,
                            strip_inner.width(),
                            px_per_sec,
                        )
                    };
                    let frac = (t / dur_src).clamp(0.0, 0.999) as f32;
                    let idx = (frac * (tiles as f32)).floor() as usize;
                    let tile_uv = compute_timeline_atlas_tile_cover_uv(
                        src_aspect,
                        tile_w,
                        strip_h,
                        idx,
                        cols,
                        rows,
                    );
                    painter.image(
                        atlas.id(),
                        Rect::from_min_size(Pos2::new(x, strip_inner.min.y), Vec2::new(tile_w, strip_h)),
                        tile_uv,
                        Color32::WHITE,
                    );
                    k += 1.0;
                }
            } else if let Some(tex) = ui_state.media_filmstrips.get(&asset.id) {
                let ts = tex.resolution_vec2();
                let tiles = ::media::VIDEO_FILMSTRIP_TILE_COUNT;
                let src_aspect = (ts.x / (tiles as f32)) / ts.y.max(1.0);
                let mut k = ((vis_strip.min.x - tile_origin_x) / tile_w).floor().max(0.0);
                while tile_origin_x + k * tile_w < vis_strip.max.x {
                    let x = (tile_origin_x + k * tile_w).round();
                    let t = if source_anchored {
                        compute_source_anchored_filmstrip_tile_secs(
                            clip,
                            k,
                            tile_w,
                            px_per_sec,
                            dur_src,
                        )
                    } else {
                        compute_timeline_tile_source_secs(
                            clip,
                            k,
                            tile_w,
                            strip_inner.width(),
                            px_per_sec,
                        )
                    };
                    let frac = (t / dur_src).clamp(0.0, 0.999) as f32;
                    let idx = (frac * (tiles as f32)).floor() as usize;
                    let tile_uv = compute_timeline_tile_cover_uv(src_aspect, tile_w, strip_h, idx, tiles);
                    painter.image(
                        tex.id(),
                        Rect::from_min_size(Pos2::new(x, strip_inner.min.y), Vec2::new(tile_w, strip_h)),
                        tile_uv,
                        Color32::WHITE,
                    );
                    k += 1.0;
                }
            } else if let Some(tex) = ui_state.media_textures.get(&asset.id) {
                let ts = tex.resolution_vec2();
                let src_aspect = ts.x / ts.y.max(1.0);
                let tile_uv = compute_timeline_tile_cover_uv(src_aspect, tile_w, strip_h, 0, 1);
                let first_k = ((vis_strip.min.x - strip_inner.min.x) / tile_w).floor().max(0.0);
                let mut x = strip_inner.min.x + first_k * tile_w;
                while x < vis_strip.max.x {
                    painter.image(
                        tex.id(),
                        Rect::from_min_size(Pos2::new(x.round(), strip_inner.min.y), Vec2::new(tile_w, strip_h)),
                        tile_uv,
                        Color32::WHITE,
                    );
                    x += tile_w;
                }
            }
        }
    }

    // Real PCM peak waveform bars scaled dynamically by `clip.volume_linear_gain()` using CapCut 10.0
    // `SoundWaveRenderer` dBFS curve + `#00777E` (Video teal) / `#0E81B3` (Audio `Track_SteelV` blue) /
    // `#F08A34` (amber-orange) / `#EA3223` (clip red) peak zones, plus `SegmentKeyFrameAudioLine`.
    if has_audio_wave && bottom_band_h > 2.0 && wave.height() > 2.0 {
        let vis_wave = wave.intersect(ui.clip_rect());
        if vis_wave.is_positive() {
            let wpainter = ui.painter().with_clip_rect(vis_wave);
            let ab = &clip.meta.audio_basic;
            // CapCut 10.0 `SoundWaveRenderer` draws un-faded waveform bars modulated by
            // `Volume` / `KFTypeVolume` + `Basic` enable state + `Normalize loudness` (`-23 LUFS`),
            // then overlays the curved black `QEasingCurve::OutQuad` (`0.80` alpha) fade mask on top.
            let dynamic_vol_kf = ab.basic_enabled && !ab.volume_keyframes.is_empty();
            let constant_gain = clip.effective_waveform_gain_at(clip.start_secs);
            let processed_peaks = clip
                .audio_translator_signature(&asset.path)
                .and_then(|at_sig| {
                    ui_state
                        .audio_translator_waveforms
                        .get(&at_sig)
                        .filter(|p| !p.is_empty())
                })
                .or_else(|| {
                    clip.isolate_voice_signature(&asset.path).and_then(|iso_sig| {
                        ui_state
                            .isolate_voice_waveforms
                            .get(&iso_sig)
                            .filter(|p| !p.is_empty())
                    })
                })
                .or_else(|| {
                    if clip.quick_tools.reduce_noise {
                        let rn_sig = clip.reduce_noise_signature(&asset.path);
                        ui_state
                            .reduce_noise_waveforms
                            .get(&rn_sig)
                            .filter(|p| !p.is_empty())
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if clip.quick_tools.enhance_voice && clip.active_enhance_voice_filter().is_some() {
                        let sig = clip.enhance_voice_signature(&asset.path);
                        ui_state
                            .enhance_voice_waveforms
                            .get(&sig)
                            .filter(|p| !p.is_empty())
                    } else {
                        None
                    }
                });
            let peaks_source = processed_peaks
                .map(|p| (p, true))
                .or_else(|| {
                    ui_state
                        .media_waveforms
                        .get(&asset.id)
                        .filter(|p| !p.is_empty())
                        .map(|p| (p, false))
                });
            if let Some((peaks, peaks_are_clip_trimmed)) = peaks_source {
                let speed_scale = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
                let wave_span_secs = if peaks_are_clip_trimmed {
                    clip.source_span_secs()
                } else {
                    dur_src
                };
                let wave_start_secs = if peaks_are_clip_trimmed {
                    0.0
                } else {
                    clip.trim_in_secs
                };
                let bar_alpha = if track_muted { 77 } else { 255 };
                let normal_base = if is_audio_only {
                    WAVE_BAR_AUDIO_BLUE
                } else {
                    WAVE_BAR_TEAL
                };
                let teal_col = Color32::from_rgba_unmultiplied(
                    normal_base.r(),
                    normal_base.g(),
                    normal_base.b(),
                    bar_alpha,
                );
                let warn_col = Color32::from_rgba_unmultiplied(
                    WAVE_BAR_WARN_ORANGE.r(),
                    WAVE_BAR_WARN_ORANGE.g(),
                    WAVE_BAR_WARN_ORANGE.b(),
                    bar_alpha,
                );
                let clip_col = Color32::from_rgba_unmultiplied(
                    WAVE_BAR_CLIP_RED.r(),
                    WAVE_BAR_CLIP_RED.g(),
                    WAVE_BAR_CLIP_RED.b(),
                    bar_alpha,
                );
                let base_y = wave.max.y.round();
                let strip_h = (base_y - wave.min.y.round()).max(1.0);
                let start_step = (((vis_wave.min.x - wave.min.x - 1.0) / 2.0).floor().max(0.0)) as u32;
                let mut dx = 1.0 + (start_step as f32) * 2.0;
                let dx_end = (vis_wave.max.x - wave.min.x).min(wave.width() - 1.0);
                let safe_pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
                let mut wave_mesh = egui::Mesh::default();
                while dx < dx_end {
                    let off0 = f64::from(dx / safe_pps) * speed_scale;
                    let off1 = f64::from((dx + 2.0) / safe_pps) * speed_scale;
                    let (t0, t1) = if clip.quick_tools.reversed {
                        let wave_end_secs = if peaks_are_clip_trimmed {
                            wave_span_secs
                        } else {
                            clip.trim_out_secs
                        };
                        let lo = (wave_end_secs - off1).max(0.0);
                        let hi = (wave_end_secs - off0).max(lo);
                        (lo, hi)
                    } else {
                        (wave_start_secs + off0, wave_start_secs + off1)
                    };
                    let f0 = (t0 / wave_span_secs).clamp(0.0, 0.999999);
                    let f1 = (t1 / wave_span_secs).clamp(f0, 1.0);
                    let pi0 = ((f0 * peaks.len() as f64).floor() as usize).min(peaks.len() - 1);
                    let pi_end = ((f1 * peaks.len() as f64).floor() as usize)
                        .max(pi0 + 1)
                        .min(peaks.len());
                    let mut raw_peak = peaks[pi0];
                    for &p in &peaks[(pi0 + 1)..pi_end] {
                        if p > raw_peak {
                            raw_peak = p;
                        }
                    }
                    let bar_gain = if dynamic_vol_kf {
                        let bar_tl_secs = clip.start_secs + f64::from((dx + 0.5) / safe_pps);
                        clip.effective_waveform_gain_at(bar_tl_secs)
                    } else {
                        constant_gain
                    };
                    let (teal_h, orange_h, red_h) = compute_waveform_bar_zones(raw_peak * bar_gain, strip_h);
                    let x = (wave.min.x + dx).round();
                    if teal_h >= 1.0 {
                        let y_top = base_y - teal_h;
                        push_crisp_quad(
                            &mut wave_mesh,
                            Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, base_y)),
                            teal_col,
                        );
                    }
                    if orange_h >= 1.0 {
                        let y_bot = base_y - teal_h;
                        let y_top = y_bot - orange_h;
                        push_crisp_quad(
                            &mut wave_mesh,
                            Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, y_bot)),
                            warn_col,
                        );
                    }
                    if red_h >= 1.0 {
                        let y_bot = base_y - teal_h - orange_h;
                        let y_top = y_bot - red_h;
                        push_crisp_quad(
                            &mut wave_mesh,
                            Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, y_bot)),
                            clip_col,
                        );
                    }
                    dx += 2.0;
                }
                if !wave_mesh.is_empty() {
                    wpainter.add(egui::Shape::mesh(wave_mesh));
                }
            }
            if asset.kind != MediaAssetKind::Photo {
                // CapCut 10.0 `SoundWaveRenderer` (`VECreator.dll` `0x181ed7f0e` / `0x181ed8069`):
                // smooth `QEasingCurve::OutQuad` (`1 - (1 - t)^2`, clamped at `0.95` -> `t_end ≈ 0.7764`)
                // pure black `rgba(0, 0, 0, 204)` (`80%` black, `30%` when track muted) shade mesh
                // rendered strictly ABOVE the curve with ZERO white diagonal border stroke.
                if ab.basic_enabled {
                    let max_fade = clip.max_fade_duration_secs();
                    let fin_w = (ab.fade_in_secs.clamp(0.0, max_fade) * px_per_sec)
                        .clamp(0.0, wave.width());
                    let fout_w = (ab.fade_out_secs.clamp(0.0, max_fade) * px_per_sec)
                        .clamp(0.0, wave.width());
                    let shade_alpha = if track_muted { 61 } else { 204 };
                    let shade_col = Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, shade_alpha);
                    // `1.0 - sqrt(1.0 - 0.95)` = progress where `OutQuad(t)` reaches `0.95` clamp.
                    const OUT_QUAD_CLAMP: f32 = 0.95;
                    const T_END: f32 = 0.776_393_2;
                    let curve_y = |t: f32| -> f32 {
                        let tc = t.clamp(0.0, 1.0);
                        let out_quad = 1.0 - (1.0 - tc) * (1.0 - tc);
                        let norm = (out_quad / OUT_QUAD_CLAMP).clamp(0.0, 1.0);
                        wave.max.y - wave.height() * norm
                    };
                    let mut fade_mesh = egui::Mesh::default();
                    let push_strip_quad = |mesh: &mut egui::Mesh,
                                           x0: f32,
                                           y0_bot: f32,
                                           x1: f32,
                                           y1_bot: f32| {
                        let base = mesh.vertices.len() as u32;
                        let uv0 = egui::epaint::WHITE_UV;
                        mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(x0, wave.min.y), uv: uv0, color: shade_col });
                        mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(x1, wave.min.y), uv: uv0, color: shade_col });
                        mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(x1, y1_bot), uv: uv0, color: shade_col });
                        mesh.vertices.push(egui::epaint::Vertex { pos: Pos2::new(x0, y0_bot), uv: uv0, color: shade_col });
                        mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    };
                    if fin_w >= 1.0 {
                        let steps = ((fin_w * T_END).ceil() as usize).clamp(8, 40);
                        for i in 0..steps {
                            let t0 = (i as f32 / steps as f32) * T_END;
                            let t1 = ((i + 1) as f32 / steps as f32) * T_END;
                            let x0 = wave.min.x + t0 * fin_w;
                            let x1 = wave.min.x + t1 * fin_w;
                            push_strip_quad(&mut fade_mesh, x0, curve_y(t0), x1, curve_y(t1));
                        }
                    }
                    if fout_w >= 1.0 {
                        let steps = ((fout_w * T_END).ceil() as usize).clamp(8, 40);
                        for i in 0..steps {
                            let t0 = (i as f32 / steps as f32) * T_END;
                            let t1 = ((i + 1) as f32 / steps as f32) * T_END;
                            // Mirror horizontally from right edge inward (`x_left < x_right`).
                            let x_right = wave.max.x - t0 * fout_w;
                            let x_left = wave.max.x - t1 * fout_w;
                            push_strip_quad(&mut fade_mesh, x_left, curve_y(t1), x_right, curve_y(t0));
                        }
                    }
                    if !fade_mesh.is_empty() {
                        wpainter.add(egui::Shape::mesh(fade_mesh));
                    }
                }
                // `SegmentKeyFrameAudioLine`: 1px white horizontal line (`opacity: 0.3` idle, `1.0` hover/drag),
                // painted ON TOP of the fade shade (verified in CapCut screenshot RGB `(78, 83, 89)`).
                // switching to a piecewise polyline whenever `>= 2` Volume keyframes are active.
                let line_alpha = if vol_line_active { 255 } else { 77 };
                let line_col = Color32::from_rgba_unmultiplied(255, 255, 255, line_alpha);
                if ab.basic_enabled && ab.volume_keyframes.len() >= 2 {
                    let y_for_db = |db: f32| {
                        (wave.min.y + volume_db_to_y(db, wave.height()))
                            .clamp(wave.min.y + 0.5, wave.max.y - 0.5)
                    };
                    let mut pts = Vec::with_capacity(ab.volume_keyframes.len() + 2);
                    let first_y = y_for_db(ab.volume_keyframes[0].value);
                    pts.push(Pos2::new(wave.min.x, first_y));
                    for kf in &ab.volume_keyframes {
                        let x = (wave.min.x + (kf.offset_secs as f32) * px_per_sec)
                            .clamp(wave.min.x, wave.max.x);
                        pts.push(Pos2::new(x, y_for_db(kf.value)));
                    }
                    let last_y = y_for_db(ab.volume_keyframes[ab.volume_keyframes.len() - 1].value);
                    pts.push(Pos2::new(wave.max.x, last_y));
                    wpainter.add(egui::Shape::line(pts, Stroke::new(1.0, line_col)));
                } else {
                    let eff_db = clip.effective_volume_db_at(clip.start_secs);
                    let line_y = (wave.min.y + volume_db_to_y(eff_db, wave.height()))
                        .clamp(wave.min.y + 0.5, wave.max.y - 0.5);
                    wpainter.hline(vis_wave.min.x..=vis_wave.max.x, line_y, Stroke::new(1.0, line_col));
                }
            }
        }
    }

    // Deactivated clip (`V`: `Activate/Deactivate clip`) dim overlay matching CapCut's muted dark veil.
    if clip.disabled {
        let dim_rect = rect.intersect(ui.clip_rect());
        if dim_rect.is_positive() {
            let dim_radius = if selected { CornerRadius::ZERO } else { CornerRadius::same(4) };
            ui.painter().rect_filled(
                dim_rect,
                dim_radius,
                Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1C, 155),
            );
        }
    }

    // CapCut 10.0 cut-boundary transition bowtie glyph at the left edge of the incoming clip.
    if clip.meta.in_transition.is_some() {
        let marker_center = Pos2::new(rect.min.x, rect.center().y.round());
        if ui.clip_rect().expand(8.0).contains(marker_center) {
            super::transitions_panel_ui::paint_timeline_transition_bowtie(
                ui.painter(),
                marker_center,
            );
        }
    }
}

/// CapCut 10.0 expanded track header `...` (`Track settings`) popup (`TimeLineTrackHeader.qml`
/// + `VECreator.dll` `0x182770382..0x182770393`):
/// - Video tracks (`Main` & `Overlay`): `Track height >` (`Short / Default / Tall`) &
///   `Audio waveform size >` (`30% / 60% / 100%`), `148×62`.
/// - Dedicated Audio tracks: `Track height >` ONLY (`Short` 24px / `Default` 50px / `Tall` 74px),
///   compact `108×35` popup (verified across all 8 CapCut 10.0 screenshots).
pub(super) fn show_track_more_menu_popup(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let target_track = ui_state.track_more_target_track;
    let is_audio = is_audio_track_index(target_track);
    let rows: &[&str] = if is_audio {
        &["Track height"]
    } else {
        &["Track height", "Audio waveform size"]
    };
    if is_audio && ui_state.track_more_submenu.is_some_and(|s| s >= rows.len()) {
        ui_state.track_more_submenu = None;
    }

    let bounds = ui.ctx().content_rect();
    let popup_size = if is_audio {
        Vec2::new(108.0, 35.0)
    } else {
        Vec2::new(148.0, 62.0)
    };
    let popup_pos = Pos2::new(
        ui_state.track_more_anchor.x.clamp(bounds.min.x + 4.0, (bounds.max.x - popup_size.x - 4.0).max(4.0)).round(),
        ui_state.track_more_anchor.y.clamp(bounds.min.y + 4.0, (bounds.max.y - popup_size.y - 4.0).max(4.0)).round(),
    );
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let hover_bg = Color32::from_rgb(0x40, 0x40, 0x40);
    let mut close = false;
    let mut sub_rect: Option<Rect> = None;

    egui::Area::new(egui::Id::NULL.with("ed_tl_track_more_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            paint_lv_menu_surface(ui.painter(), rect, 8);
            for (idx, &label) in rows.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0 + (idx as f32) * 27.0),
                    Vec2::new(rect.width() - 8.0, 27.0),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_th_more_row", idx)), Sense::click());
                let is_hovered = resp.hovered() || pointer_pos.is_some_and(|p| row.contains(p));
                let active = is_hovered || ui_state.track_more_submenu == Some(idx);
                if is_hovered || resp.clicked() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui_state.track_more_submenu = Some(idx);
                }
                let rbg = if active {
                    ui.painter().rect_filled(row, CornerRadius::same(4), hover_bg);
                    hover_bg
                } else {
                    menu_bg
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row.min.x + 8.0).round(), row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    rbg,
                );
                ui.painter().image(
                    editor_icons.menu_sub_arrow.id(),
                    Rect::from_center_size(Pos2::new((row.max.x - 10.0).round(), row.center().y.round()), Vec2::new(6.0, 10.0)),
                    uv,
                    Color32::WHITE,
                );
            }
        });

    if let Some(sub_idx) = ui_state.track_more_submenu {
        let sub_size = Vec2::new(102.0, 89.0);
        let raw_y = popup_rect.min.y + (sub_idx as f32) * 27.0;
        let sub_pos = Pos2::new(
            (popup_rect.max.x + 2.0).min(bounds.max.x - sub_size.x - 4.0).round(),
            raw_y.clamp(bounds.min.y + 4.0, (bounds.max.y - sub_size.y - 4.0).max(4.0)).round(),
        );
        let srect = Rect::from_min_size(sub_pos, sub_size);
        sub_rect = Some(srect);

        let cur_height_mode = state.track_height_mode(target_track);
        let cur_waveform_size = state.track_waveform_size(target_track);

        egui::Area::new(egui::Id::NULL.with("ed_tl_track_more_sub"))
            .order(egui::Order::Foreground)
            .fixed_pos(sub_pos)
            .constrain(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(sub_size, Sense::hover());
                paint_lv_menu_surface(ui.painter(), rect, 8);
                let primary_released = ui.input(|i| i.pointer.primary_released());
                if sub_idx == 0 {
                    for (i, mode) in TrackHeightMode::ALL.into_iter().enumerate() {
                        let row = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0 + (i as f32) * 27.0),
                            Vec2::new(rect.width() - 8.0, 27.0),
                        );
                        let resp = ui.interact(row, egui::Id::NULL.with(("ed_th_height_opt", i)), Sense::click());
                        let is_hovered = resp.hovered() || pointer_pos.is_some_and(|p| row.contains(p));
                        let rbg = if is_hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), hover_bg);
                            hover_bg
                        } else {
                            menu_bg
                        };
                        if cur_height_mode == mode {
                            ui.painter().image(
                                editor_icons.menu_check_cyan.id(),
                                Rect::from_center_size(Pos2::new(row.min.x + 13.0, row.center().y.round()), Vec2::splat(16.0)),
                                uv,
                                Color32::WHITE,
                            );
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row.min.x + 26.0).round(), row.center().y.round()),
                            mode.label(),
                            11.5,
                            CtWeight::Regular,
                            rgb(EditorPalette::TEXT_PRIMARY),
                            rbg,
                        );
                        if resp.clicked() || (primary_released && pointer_pos.is_some_and(|p| row.contains(p))) {
                            state.set_track_height_mode(target_track, mode);
                            ui.ctx().request_repaint();
                            close = true;
                        }
                    }
                } else {
                    for (i, sz) in AudioWaveformSize::ALL.into_iter().enumerate() {
                        let row = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0 + (i as f32) * 27.0),
                            Vec2::new(rect.width() - 8.0, 27.0),
                        );
                        let resp = ui.interact(row, egui::Id::NULL.with(("ed_th_wave_opt", i)), Sense::click());
                        let is_hovered = resp.hovered() || pointer_pos.is_some_and(|p| row.contains(p));
                        let rbg = if is_hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), hover_bg);
                            hover_bg
                        } else {
                            menu_bg
                        };
                        if cur_waveform_size == sz {
                            ui.painter().image(
                                editor_icons.menu_check_cyan.id(),
                                Rect::from_center_size(Pos2::new(row.min.x + 13.0, row.center().y.round()), Vec2::splat(16.0)),
                                uv,
                                Color32::WHITE,
                            );
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row.min.x + 26.0).round(), row.center().y.round()),
                            sz.label(),
                            11.5,
                            CtWeight::Regular,
                            rgb(EditorPalette::TEXT_PRIMARY),
                            rbg,
                        );
                        if resp.clicked() || (primary_released && pointer_pos.is_some_and(|p| row.contains(p))) {
                            state.set_track_waveform_size(target_track, sz);
                            ui.ctx().request_repaint();
                            close = true;
                        }
                    }
                }
            });
    }

    let in_any = |p: Pos2| popup_rect.contains(p) || sub_rect.is_some_and(|r| r.contains(p));
    if ui.input(|i| i.pointer.interact_pos().is_some_and(in_any)) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
            && i.pointer.interact_pos().is_some_and(|p| !in_any(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.track_more_menu_open = false;
        ui_state.track_more_submenu = None;
    }
}

/// CapCut 10.0 folded populated track header `...` popup (`TimeLineTrackHeader.qml` L123-148):
/// `Lock track`, `Hide track` (video tracks only), `Mute track` (`frame_036.png`).
pub(super) fn show_track_fold_menu_popup(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let target_track = ui_state.track_fold_target_track;
    let is_audio = is_audio_track_index(target_track);
    let locked = state.is_track_locked(target_track);
    let hidden = state.is_track_hidden(target_track);
    let muted = state.is_track_muted(target_track);

    let mut rows: Vec<(u8, &'static str)> = Vec::with_capacity(3);
    rows.push((1, if locked { "Unlock track" } else { "Lock track" }));
    if !is_audio {
        rows.push((2, if hidden { "Show track" } else { "Hide track" }));
    }
    rows.push((3, if muted { "Unmute track" } else { "Mute track" }));

    let bounds = ui.ctx().content_rect();
    let popup_size = Vec2::new(176.0, 8.0 + (rows.len() as f32) * 27.0);
    let popup_pos = Pos2::new(
        ui_state.track_fold_anchor.x.clamp(bounds.min.x + 4.0, (bounds.max.x - popup_size.x - 4.0).max(4.0)).round(),
        ui_state.track_fold_anchor.y.clamp(bounds.min.y + 4.0, (bounds.max.y - popup_size.y - 4.0).max(4.0)).round(),
    );
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let hover_bg = Color32::from_rgb(0x48, 0x48, 0x4A);
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_track_fold_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            paint_lv_menu_surface(ui.painter(), rect, 8);
            for (idx, (code, label)) in rows.into_iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0 + (idx as f32) * 27.0),
                    Vec2::new(rect.width() - 8.0, 27.0),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_th_fold_row", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(row, CornerRadius::same(4), hover_bg);
                    hover_bg
                } else {
                    menu_bg
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row.min.x + 12.0).round(), row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    rbg,
                );
                if resp.clicked() {
                    handle_track_header_toggle(state, ui_state, target_track, code, ui.ctx());
                    close = true;
                }
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
            && i.pointer.interact_pos().is_some_and(|p| !popup_rect.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.track_fold_menu_open = false;
    }
}

/// Computes the vertical lane bounds `(lane_top, lane_bottom, bar_top, bar_h)` for a caption lane
/// positioned directly above `video_top_y` (`MainTimeLineTrackBase.qml` + `VECreator.dll` REA:
/// `24px` lane = `22px` bar + `1px` top/bottom `TIMELINE_SEGMENT_V_GAP`, separated from the
/// topmost video track and sibling caption lanes by `TIMELINE_TRACK_GAP = 2px` -> `26px` pitch).
#[must_use]
pub(super) fn compute_caption_lane_y(video_top_y: f32, lane_index: usize) -> (f32, f32, f32, f32) {
    let pitch = TIMELINE_CAPTION_LANE_H + TIMELINE_TRACK_GAP;
    let lane_bottom = (video_top_y - TIMELINE_TRACK_GAP - (lane_index as f32) * pitch).round();
    let lane_top = (lane_bottom - TIMELINE_CAPTION_LANE_H).round();
    let bar_top = (lane_top + TIMELINE_SEGMENT_V_GAP).round();
    (lane_top, lane_bottom, bar_top, TIMELINE_CAPTION_BAR_H)
}

/// Computes the exact pixel `Rect` of a caption bar matching CapCut 10.0 (`media_1797351516677_3e540011.png`):
/// preserves a crisp `1.5px` dark gap to the adjacent clip so narrow short cues never overlap neighbors.
#[must_use]
pub(super) fn compute_caption_clip_rect(
    origin_x: f32,
    start_secs: f64,
    end_secs: f64,
    next_start_secs: Option<f64>,
    px_per_sec: f32,
    video_top_y: f32,
    lane_index: usize,
) -> Rect {
    let (_, _, bar_top, bar_h) = compute_caption_lane_y(video_top_y, lane_index);
    let x0 = (origin_x + (start_secs as f32) * px_per_sec).round();
    let raw_x1 = ((origin_x + (end_secs as f32) * px_per_sec) - 1.5).round();
    let max_x1 = next_start_secs
        .map(|ns| ((origin_x + (ns as f32) * px_per_sec) - 1.5).round())
        .unwrap_or(f32::INFINITY);
    let x1 = raw_x1.min(max_x1).max(x0 + 4.0);
    Rect::from_min_max(Pos2::new(x0, bar_top), Pos2::new(x1, bar_top + bar_h))
}

/// Collects visible `(caption_clip_id, clipped_rect)` entries for marquee box hit-testing using
/// the exact same non-overlapping geometry used when painting caption tracks.
#[must_use]
pub(super) fn collect_visible_caption_clip_rects(
    caption_clips: &[::timeline::CaptionClip],
    origin_x: f32,
    px_per_sec: f32,
    video_top_y: f32,
    canvas_clip: Rect,
) -> Vec<(u64, Rect)> {
    let max_lane = caption_clips.iter().map(|c| c.lane_index).max().unwrap_or(0);
    let mut out = Vec::with_capacity(caption_clips.len());
    for lane in 0..=max_lane {
        let mut lane_clips: Vec<&::timeline::CaptionClip> = caption_clips
            .iter()
            .filter(|c| c.lane_index == lane)
            .collect();
        lane_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then_with(|| a.id.cmp(&b.id)));
        for (idx, clip) in lane_clips.iter().enumerate() {
            let next_start = lane_clips.get(idx + 1).map(|n| n.start_secs);
            let bar_r = compute_caption_clip_rect(
                origin_x,
                clip.start_secs,
                clip.end_secs,
                next_start,
                px_per_sec,
                video_top_y,
                lane,
            );
            let vis = bar_r.intersect(canvas_clip);
            if vis.is_positive() {
                out.push((clip.id, vis));
            }
        }
    }
    out
}

/// Output returned by [`render_timeline_caption_tracks`] for unified Timeline interaction dispatch.
struct CaptionTrackPassOutput {
    over_caption: bool,
    any_edge_hovered: bool,
    header_icon_interacted: bool,
    header_tip: Option<(Pos2, &'static str)>,
    selected_count: usize,
    trim_delta: Option<(u64, bool, f64, bool, bool)>,
    started_drag: Option<TimelineCaptionDragState>,
}

/// Level-of-detail caption lane render item so zoomed-out multi-hour tracks with thousands of
/// sub-pixel captions stay 60 FPS and visually crisp (no solid-white overlapping border smear).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum CaptionLaneRenderItem {
    /// Normal distinguishable caption pill (`true_w >= 4.0px`, actively trimmed, or singleton).
    Individual { clip_idx: usize, bar_r: Rect },
    /// Coalesced contiguous run of `>= 2` dense sub-pixel captions on the same lane.
    DenseRun {
        first_lane_pos: usize,
        last_lane_pos: usize,
        first_clip_id: u64,
        hidden: bool,
        bar_r: Rect,
        selected_rects: Vec<Rect>,
    },
}

/// Builds visible render items for a single sorted caption lane (`lane_indices` referencing
/// `caption_clips`), culling off-screen clips and coalescing adjacent sub-pixel dense runs (`< 4px`)
/// in strictly `O(K)` time with zero `CaptionClip` clones.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_caption_lane_render_items(
    caption_clips: &[::timeline::CaptionClip],
    lane_indices: &[usize],
    selected_set: &std::collections::HashSet<u64>,
    dragged_set: &std::collections::HashSet<u64>,
    trimming_clip_id: Option<u64>,
    track_hidden: bool,
    origin_x: f32,
    px_per_sec: f32,
    video_top_y: f32,
    lane: usize,
    canvas_clip: Rect,
) -> Vec<CaptionLaneRenderItem> {
    struct PendingDense {
        first_lane_pos: usize,
        last_lane_pos: usize,
        first_clip_idx: usize,
        first_clip_id: u64,
        first_bar_r: Rect,
        hidden: bool,
        min_x: f32,
        max_x: f32,
        selected_spans: Vec<(f32, f32)>,
    }

    let (_, _, bar_top, bar_h) = compute_caption_lane_y(video_top_y, lane);
    let bar_bottom = bar_top + bar_h;
    let mut items: Vec<CaptionLaneRenderItem> = Vec::new();
    let mut pending: Option<PendingDense> = None;

    let flush_pending = |pending: &mut Option<PendingDense>, items: &mut Vec<CaptionLaneRenderItem>| {
        let Some(p) = pending.take() else {
            return;
        };
        if p.first_lane_pos == p.last_lane_pos {
            items.push(CaptionLaneRenderItem::Individual {
                clip_idx: p.first_clip_idx,
                bar_r: p.first_bar_r,
            });
            return;
        }
        let bar_x0 = p.min_x.round();
        let bar_x1 = p.max_x.round().max(bar_x0 + 4.0);
        let bar_r = Rect::from_min_max(Pos2::new(bar_x0, bar_top), Pos2::new(bar_x1, bar_bottom));
        let selected_rects: Vec<Rect> = p
            .selected_spans
            .into_iter()
            .map(|(sx0, sx1)| {
                let x0 = sx0.round().clamp(bar_x0, (bar_x1 - 4.0).max(bar_x0));
                let x1 = sx1.round().max(x0 + 4.0).min(bar_x1);
                Rect::from_min_max(Pos2::new(x0, bar_top), Pos2::new(x1, bar_bottom))
            })
            .collect();
        items.push(CaptionLaneRenderItem::DenseRun {
            first_lane_pos: p.first_lane_pos,
            last_lane_pos: p.last_lane_pos,
            first_clip_id: p.first_clip_id,
            hidden: p.hidden,
            bar_r,
            selected_rects,
        });
    };

    for (lane_pos, &clip_idx) in lane_indices.iter().enumerate() {
        let clip = &caption_clips[clip_idx];
        if dragged_set.contains(&clip.id) {
            flush_pending(&mut pending, &mut items);
            continue;
        }
        let raw_x0 = origin_x + (clip.start_secs as f32) * px_per_sec;
        if raw_x0 > canvas_clip.max.x + 12.0 {
            break;
        }
        let raw_x1 = origin_x + (clip.end_secs as f32) * px_per_sec;
        if raw_x1.max(raw_x0 + 4.0) < canvas_clip.min.x - 12.0 {
            continue;
        }

        let next_start = lane_indices.get(lane_pos + 1).map(|&ni| caption_clips[ni].start_secs);
        let true_w = raw_x1 - raw_x0;
        let next_x0 = next_start.map_or(f32::INFINITY, |ns| origin_x + (ns as f32) * px_per_sec);
        let is_trimming = trimming_clip_id == Some(clip.id);
        let is_dense = !is_trimming && (true_w < 4.0 || (next_x0 - raw_x0) < 4.5);

        if is_dense {
            let is_hidden = track_hidden || clip.hidden;
            let is_sel = selected_set.contains(&clip.id);
            let span_x0 = raw_x0;
            let span_x1 = raw_x1.max(raw_x0 + 1.0);
            let can_extend = pending.as_ref().is_some_and(|p| {
                p.hidden == is_hidden && span_x0 <= p.max_x + 2.5
            });
            if can_extend {
                if let Some(p) = pending.as_mut() {
                    p.last_lane_pos = lane_pos;
                    p.max_x = p.max_x.max(span_x1);
                    if is_sel {
                        if let Some(last_sel) = p.selected_spans.last_mut() {
                            if span_x0 <= last_sel.1 + 2.5 {
                                last_sel.1 = last_sel.1.max(span_x1);
                            } else {
                                p.selected_spans.push((span_x0, span_x1));
                            }
                        } else {
                            p.selected_spans.push((span_x0, span_x1));
                        }
                    }
                }
            } else {
                flush_pending(&mut pending, &mut items);
                let first_bar_r = compute_caption_clip_rect(
                    origin_x,
                    clip.start_secs,
                    clip.end_secs,
                    next_start,
                    px_per_sec,
                    video_top_y,
                    lane,
                );
                let mut selected_spans = Vec::new();
                if is_sel {
                    selected_spans.push((span_x0, span_x1));
                }
                pending = Some(PendingDense {
                    first_lane_pos: lane_pos,
                    last_lane_pos: lane_pos,
                    first_clip_idx: clip_idx,
                    first_clip_id: clip.id,
                    first_bar_r,
                    hidden: is_hidden,
                    min_x: span_x0,
                    max_x: span_x1,
                    selected_spans,
                });
            }
        } else {
            flush_pending(&mut pending, &mut items);
            let bar_r = compute_caption_clip_rect(
                origin_x,
                clip.start_secs,
                clip.end_secs,
                next_start,
                px_per_sec,
                video_top_y,
                lane,
            );
            items.push(CaptionLaneRenderItem::Individual { clip_idx, bar_r });
        }
    }
    flush_pending(&mut pending, &mut items);
    items
}

/// Resolves the exact caption clip inside a sorted dense run at screen `pointer_x` in `O(log K)`.
#[must_use]
fn resolve_dense_caption_clip_at_x(
    caption_clips: &[::timeline::CaptionClip],
    run_lane_indices: &[usize],
    origin_x: f32,
    px_per_sec: f32,
    pointer_x: f32,
) -> Option<usize> {
    if run_lane_indices.is_empty() {
        return None;
    }
    let t = f64::from((pointer_x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC)).max(0.0);
    let pos = run_lane_indices.partition_point(|&ci| caption_clips[ci].start_secs <= t);
    let idx = pos.saturating_sub(1).min(run_lane_indices.len() - 1);
    Some(run_lane_indices[idx])
}

/// Snaps a caption trim edge (`start_secs` or `end_secs`) within `6px` to `0.0s`, playhead,
/// video/audio clip edges, and non-trimmed caption edges when `Auto snapping` (`magnet_snap`) is ON.
fn snap_caption_edge_secs(
    clip_id: u64,
    raw_edge: f64,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
) -> (f64, Option<f32>) {
    let raw = raw_edge.max(0.0);
    if !state.timeline.auto_snapping {
        return (raw, None);
    }
    let raw_x = origin_x + (raw as f32) * px_per_sec;
    let mut best_dist = 6.0_f32;
    let mut best: Option<(f64, f32)> = None;
    let mut consider = |t: f64| {
        let tx = (origin_x + (t.max(0.0) as f32) * px_per_sec).round();
        let d = (raw_x - tx).abs();
        if d <= best_dist {
            best_dist = d;
            best = Some((t.max(0.0), tx));
        }
    };
    consider(0.0);
    consider(state.timeline_playhead_secs);
    for c in &state.timeline_clips {
        consider(c.start_secs);
        consider(c.end_secs());
    }
    for c in &state.caption_clips {
        if c.id != clip_id {
            consider(c.start_secs);
            consider(c.end_secs);
        }
    }
    best.map_or((raw, None), |(t, sx)| (t, Some(sx)))
}

/// Snaps a dragged caption (or multi-selected caption group) horizontally within `6px` across
/// both left & right edges against `0.0s`, playhead, video/audio edges, and stationary captions
/// in `O((N + K) log N)` time via sorted binary search.
fn snap_caption_drag_delta_secs(
    raw_delta: f64,
    dragged_ids: &[u64],
    min_start: f64,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
) -> (Option<f64>, Option<f32>) {
    if !state.timeline.auto_snapping {
        return (None, None);
    }
    let dragged_set: std::collections::HashSet<u64> = dragged_ids.iter().copied().collect();
    let mut anchors: Vec<f64> = Vec::with_capacity(
        2 + state.timeline_clips.len() * 2 + state.caption_clips.len() * 2,
    );
    anchors.push(0.0);
    anchors.push(state.timeline_playhead_secs.max(0.0));
    for c in &state.timeline_clips {
        anchors.push(c.start_secs.max(0.0));
        anchors.push(c.end_secs().max(0.0));
    }
    for c in &state.caption_clips {
        if !dragged_set.contains(&c.id) {
            anchors.push(c.start_secs.max(0.0));
            anchors.push(c.end_secs.max(0.0));
        }
    }
    anchors.sort_by(f64::total_cmp);
    anchors.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    if anchors.is_empty() {
        return (None, None);
    }

    let mut best_dist = 6.0_f32;
    let mut best: Option<(f64, f32)> = None;
    let mut consider_edge = |edge: f64| {
        let shifted = (edge + raw_delta).max(0.0);
        let shifted_x = origin_x + (shifted as f32) * px_per_sec;
        let pos = anchors.partition_point(|&a| a < shifted);
        let lo = pos.saturating_sub(1);
        let hi = (pos + 1).min(anchors.len());
        for &anchor in &anchors[lo..hi] {
            let ax = (origin_x + (anchor as f32) * px_per_sec).round();
            let d = (shifted_x - ax).abs();
            if d <= best_dist {
                let cand_delta = anchor - edge;
                if min_start + cand_delta >= -1e-4 {
                    best_dist = d;
                    best = Some((cand_delta.max(-min_start), ax));
                }
            }
        }
    };

    if dragged_set.len() > 128 {
        let mut max_end = 0.0_f64;
        for c in &state.caption_clips {
            if dragged_set.contains(&c.id) {
                max_end = max_end.max(c.end_secs);
            }
        }
        consider_edge(min_start);
        consider_edge(max_end);
    } else {
        for c in &state.caption_clips {
            if !dragged_set.contains(&c.id) {
                continue;
            }
            consider_edge(c.start_secs);
            consider_edge(c.end_secs);
        }
    }
    best.map_or((None, None), |(dt, sx)| (Some(dt), Some(sx)))
}

/// Computes CapCut 10.0 2D caption drag floating offset `(float_dx, float_dy)`, snapped commit delta,
/// and vertical lane target (`ExistingLane` vs `InsertLane` above/between stacked caption tracks).
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_caption_drag_target(
    pointer: Pos2,
    press_pos: Pos2,
    orig_lane: usize,
    _orig_start_secs: f64,
    dragged_ids: &[u64],
    origin_x: f32,
    px_per_sec: f32,
    video_top_y: f32,
    lane_count: usize,
    state: &EditorWorkspaceState,
) -> (f32, f32, f64, TimelineCaptionDragTarget) {
    let dragged_set: std::collections::HashSet<u64> = dragged_ids.iter().copied().collect();
    let min_start = state
        .caption_clips
        .iter()
        .filter(|c| dragged_set.contains(&c.id))
        .map(|c| c.start_secs)
        .fold(f64::INFINITY, f64::min);
    let group_min_start = if min_start.is_finite() { min_start } else { 0.0 };

    let raw_dx_px = pointer.x - press_pos.x;
    let raw_dy_px = pointer.y - press_pos.y;
    let raw_delta_secs = f64::from(raw_dx_px / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
    let (snapped_delta, snap_line_x) = snap_caption_drag_delta_secs(
        raw_delta_secs,
        dragged_ids,
        group_min_start,
        origin_x,
        px_per_sec,
        state,
    );
    let (float_dx_px, commit_delta_secs) = if let Some(sd) = snapped_delta {
        ((sd as f32) * px_per_sec, sd.max(-group_min_start))
    } else {
        (raw_dx_px, raw_delta_secs.max(-group_min_start))
    };

    let (_, _, orig_bar_top, orig_bar_h) = compute_caption_lane_y(video_top_y, orig_lane);
    let cur_cy = orig_bar_top + orig_bar_h * 0.5 + raw_dy_px;
    let lanes = lane_count.max(1);
    let (top_lane_top, _, _, _) = compute_caption_lane_y(video_top_y, lanes - 1);

    let target = if cur_cy <= top_lane_top + 4.0 {
        // Dragged above the topmost caption lane: insert a brand-new stacked caption track on top!
        TimelineCaptionDragTarget::InsertLane {
            insert_lane: lanes,
            insert_line_y: (top_lane_top - TIMELINE_TRACK_GAP * 0.5).round(),
            snap_line_x,
        }
    } else {
        // Check gap seams between stacked caption lanes for mid-stack insertion (`1.5px #00C1CD`).
        let mut inserted: Option<TimelineCaptionDragTarget> = None;
        for lane in 1..lanes {
            let (below_top, _, _, _) = compute_caption_lane_y(video_top_y, lane - 1);
            let seam_y = (below_top - TIMELINE_TRACK_GAP * 0.5).round();
            if (cur_cy - seam_y).abs() <= 4.0 {
                inserted = Some(TimelineCaptionDragTarget::InsertLane {
                    insert_lane: lane,
                    insert_line_y: seam_y,
                    snap_line_x,
                });
                break;
            }
        }
        if let Some(ins) = inserted {
            ins
        } else {
            let mut best_lane = 0usize;
            let mut best_dist = f32::INFINITY;
            for lane in 0..lanes {
                let (lt, lb, _, _) = compute_caption_lane_y(video_top_y, lane);
                let d = (cur_cy - (lt + lb) * 0.5).abs();
                if d < best_dist {
                    best_dist = d;
                    best_lane = lane;
                }
            }
            TimelineCaptionDragTarget::ExistingLane {
                lane: best_lane,
                snap_line_x,
            }
        }
    };

    (float_dx_px, raw_dy_px, commit_delta_secs, target)
}

/// Paints a single CapCut 10.0 terracotta-brown caption bar (`LVColor.Track_Brown` `#9C4937`, `r=4`,
/// `A≡` icon, optional yellow filler dot, and clipped caption text).
fn paint_caption_clip_bar(
    ui: &mut egui::Ui,
    bar_r: Rect,
    clip: &::timeline::CaptionClip,
    fill: Color32,
    canvas_clip: Rect,
    cleartype_text: &mut ClearTypeTextCache,
) {
    ui.painter().rect_filled(bar_r, CornerRadius::same(4), fill);
    // Match CapCut 10.0 (`media_1797351516677_3e540011.png`): hide `A≡` badge completely on
    // ultra-narrow bars (`< 14px`), and clip `A≡` + caption text strictly inside wider bars.
    // Freeform `Text` clips (`Default text`) render the label directly without an `A≡` icon.
    if bar_r.width() >= 14.0 {
        let text_clip = bar_r.shrink2(Vec2::new(3.5, 2.0)).intersect(canvas_clip);
        if text_clip.width() >= 6.0 {
            ui.scope_builder(egui::UiBuilder::new().max_rect(text_clip), |ui| {
                ui.set_clip_rect(text_clip);
                let cy = bar_r.center().y.round();
                if clip.is_text_overlay() {
                    // CapCut 10.0 `MainTimeLineSegmentText`: single-line text (`OverlineRegular10`,
                    // `#E0E0E0`) seated inside a subtle `14px`-tall `radius: 2` `Alpha10W_White_01`
                    // highlight pill (`#A65C4B` over `#9C4937`, `leftMargin: 5`).
                    let single_line: String = clip
                        .text
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let label = if single_line.is_empty() {
                        clip.text.as_str()
                    } else {
                        single_line.as_str()
                    };
                    let pill_alpha = 26.0_f32 / 255.0; // LVColor.Alpha10W_White_01 (exact #A65C4B over #9C4937)
                    let blend = |c: u8| -> u8 {
                        (f32::from(c) * (1.0 - pill_alpha) + 255.0 * pill_alpha).round() as u8
                    };
                    let pill_bg = Color32::from_rgb(blend(fill.r()), blend(fill.g()), blend(fill.b()));
                    let text_col = Color32::from_rgb(0xE0, 0xE0, 0xE0);
                    let text_w = cleartype_text.measure_width(
                        ui,
                        label,
                        10.0,
                        CtWeight::Regular,
                        text_col,
                        pill_bg,
                    );
                    let pill_x = (bar_r.min.x + 5.0).round();
                    let pill_max_w = (text_clip.max.x - pill_x).max(0.0);
                    if pill_max_w >= 4.0 {
                        let pill_w = (text_w + 6.0).min(pill_max_w).round();
                        let pill_r = Rect::from_min_size(
                            Pos2::new(pill_x, (cy - 7.0).round()),
                            Vec2::new(pill_w, 14.0),
                        );
                        ui.painter().rect_filled(pill_r, CornerRadius::same(2), pill_bg);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(pill_x + 3.0, cy),
                            label,
                            10.0,
                            CtWeight::Regular,
                            text_col,
                            pill_bg,
                        );
                    }
                    return;
                }
                let ax = text_clip.min.x + 1.0;
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(ax, cy),
                    "A",
                    9.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    fill,
                );
                let lx = ax + 7.5;
                let lst = Stroke::new(1.0, Color32::WHITE);
                ui.painter().line_segment(
                    [Pos2::new(lx, cy - 2.5), Pos2::new(lx + 4.0, cy - 2.5)],
                    lst,
                );
                ui.painter()
                    .line_segment([Pos2::new(lx, cy), Pos2::new(lx + 4.0, cy)], lst);
                ui.painter().line_segment(
                    [Pos2::new(lx, cy + 2.5), Pos2::new(lx + 3.0, cy + 2.5)],
                    lst,
                );

                let mut text_x = lx + 6.5;
                if !clip.filler_words.is_empty() && text_x + 6.0 < text_clip.max.x {
                    ui.painter().circle_filled(
                        Pos2::new(text_x + 2.5, cy),
                        2.5,
                        Color32::from_rgb(0xFF, 0xC8, 0x3D),
                    );
                    text_x += 7.5;
                }
                if text_x < text_clip.max.x - 4.0 {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(text_x, cy),
                        &clip.text,
                        10.0,
                        CtWeight::Medium,
                        Color32::WHITE,
                        fill,
                    );
                }
            });
        }
    }
}

/// CapCut 10.0 `MainTimeLineSegment.qml:44` (`needShowOriBorder`) + `MainTimeLine.qml:1309`
/// (`SelectBoxDrawItem`): returns `true` when a selected caption pill should render thick `3px`
/// outer white trim handles (`paint_timeline_selection_border`) instead of a crisp `1.25px`
/// rounded white outline.
#[must_use]
pub(super) const fn caption_selection_uses_trim_handles(
    selected_count: usize,
    is_hovered_or_trimmed: bool,
    marquee_active: bool,
) -> bool {
    if marquee_active {
        false
    } else if selected_count <= 1 {
        true
    } else {
        is_hovered_or_trimmed
    }
}

/// CapCut 10.0 `LVColor.Track_Brown` (`FusionUI.dll` `0x18002252b`: `#9C4937`) caption/subtitle
/// track lanes rendered directly above the highest video track (`frame_032.png`, `frame_038.png`),
/// with full 2D drag-to-move / multi-lane stacking (`media_1797385984829_6ce7008e.png`) and
/// left/right edge trim handles (`media_1797386031896_5e1c1611.png`).
#[allow(clippy::too_many_arguments)]
fn render_timeline_caption_tracks(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    canvas_clip: Rect,
    header_clip: Rect,
    origin_x: f32,
    px_per_sec: f32,
    video_top_y: f32,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    pointer: Option<Pos2>,
    primary_down: bool,
    ctrl_held: bool,
    split_mode: bool,
    marquee_active: bool,
    released_caption_click: Option<u64>,
    just_finished_caption_drag: bool,
    selected_caption_borders: &mut Vec<(Rect, bool)>,
) -> CaptionTrackPassOutput {
    let max_lane = state
        .caption_clips
        .iter()
        .map(|c| c.lane_index)
        .max()
        .unwrap_or(0);
    // Pre-compute O(1) selection & drag lookup sets ONCE per frame (eliminates O(N^3) per-frame
    // freeze on multi-hour timelines with thousands of generated captions).
    let selected_cap_set = state.selected_caption_clip_id_set();
    let selected_cap_count = selected_cap_set.len();
    let multi_cap_sel = selected_cap_count > 1;
    let active_cap_drag = ui_state
        .dragging_timeline_caption
        .as_ref()
        .filter(|d| d.active);
    let dragged_cap_set: std::collections::HashSet<u64> = active_cap_drag
        .map(|d| d.clip_ids.iter().copied().collect())
        .unwrap_or_default();
    let highlighted_lane = active_cap_drag.and_then(|d| match d.target {
        Some(TimelineCaptionDragTarget::ExistingLane { lane, .. }) => Some(lane),
        _ => None,
    });
    let any_active_cap_drag = active_cap_drag.is_some();
    let any_active_clip_drag = ui_state
        .dragging_timeline_clip
        .as_ref()
        .is_some_and(|d| d.active);
    let trimming_clip_id = ui_state.trimming_caption.map(|(id, _)| id);

    // Group clip indices by lane once without cloning any `CaptionClip` strings.
    let mut lane_buckets: Vec<Vec<usize>> = vec![Vec::new(); max_lane + 1];
    let mut lane_has_selected: Vec<bool> = vec![false; max_lane + 1];
    for (idx, clip) in state.caption_clips.iter().enumerate() {
        let l = clip.lane_index.min(max_lane);
        lane_buckets[l].push(idx);
        if !lane_has_selected[l] && selected_cap_set.contains(&clip.id) {
            lane_has_selected[l] = true;
        }
    }
    for bucket in &mut lane_buckets {
        let is_sorted = bucket.windows(2).all(|w| {
            let a = &state.caption_clips[w[0]];
            let b = &state.caption_clips[w[1]];
            a.start_secs
                .total_cmp(&b.start_secs)
                .then_with(|| a.id.cmp(&b.id))
                .is_le()
        });
        if !is_sorted {
            bucket.sort_by(|&a, &b| {
                let ca = &state.caption_clips[a];
                let cb = &state.caption_clips[b];
                ca.start_secs
                    .total_cmp(&cb.start_secs)
                    .then_with(|| ca.id.cmp(&cb.id))
            });
        }
    }

    let mut out = CaptionTrackPassOutput {
        over_caption: false,
        any_edge_hovered: false,
        header_icon_interacted: false,
        header_tip: None,
        selected_count: selected_cap_count,
        trim_delta: None,
        started_drag: None,
    };
    let mut clicked_caption: Option<(u64, f64, bool)> = None;
    let track_brown = Color32::from_rgb(0x9C, 0x49, 0x37);
    let track_brown_hover = Color32::from_rgb(0xAE, 0x55, 0x41);
    let track_brown_hidden = Color32::from_rgb(0x55, 0x34, 0x2D);

    for (lane, lane_indices) in lane_buckets.iter().enumerate() {
        let (lane_top, lane_bottom, _, _) = compute_caption_lane_y(video_top_y, lane);
        let lane_rect = Rect::from_min_max(
            Pos2::new(canvas_clip.min.x, lane_top),
            Pos2::new(canvas_clip.max.x, lane_bottom),
        );
        let vis_lane = compute_track_lane_canvas_rect(origin_x, lane_rect, canvas_clip);
        if vis_lane.is_positive() {
            let lane_highlighted = highlighted_lane == Some(lane) || lane_has_selected[lane];
            let lane_bg = if lane_highlighted {
                Color32::from_rgb(0x2E, 0x2E, 0x2E)
            } else {
                Color32::from_rgb(0x28, 0x28, 0x28)
            };
            ui.painter()
                .rect_filled(vis_lane, CornerRadius::ZERO, lane_bg);
            if lane_highlighted {
                let line_col = Color32::from_rgb(0x33, 0x33, 0x33);
                if lane_top >= canvas_clip.min.y {
                    ui.painter().rect_filled(
                        Rect::from_min_size(vis_lane.min, Vec2::new(vis_lane.width(), 1.0)),
                        CornerRadius::ZERO,
                        line_col,
                    );
                }
                if lane_bottom <= canvas_clip.max.y {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(vis_lane.min.x, lane_bottom - 1.0),
                            Vec2::new(vis_lane.width(), 1.0),
                        ),
                        CornerRadius::ZERO,
                        line_col,
                    );
                }
            }
        }

        // Left track header matching CapCut 10.0 `TimeLineTrackHeader.qml` (`24px` column grid
        // aligned 1:1 with Main Track: `+15` `TrackHeader/text.svg` `#808080`, `+39` `lockOff.svg`
        // `#FAFAFA`, `+63` `hideOff.svg` `#FAFAFA`, `16×16` icons, hover mask & tooltips).
        let hdr_band = Rect::from_min_max(
            Pos2::new(panel_rect.min.x, lane_top),
            Pos2::new(canvas.header_divider.min.x, lane_bottom),
        )
        .intersect(header_clip);
        if hdr_band.is_positive() {
            let hdr_bg = Color32::from_rgb(0x2A, 0x2A, 0x2A);
            ui.painter().rect_filled(hdr_band, CornerRadius::ZERO, hdr_bg);
            let cy = hdr_band.center().y.round();
            let icon_sz = Vec2::splat(16.0);
            if !ui_state.timeline_header_folded {
                ui.scope_builder(egui::UiBuilder::new().max_rect(header_clip), |ui| {
                    ui.set_clip_rect(header_clip);
                    let text_r = Rect::from_center_size(
                        Pos2::new((panel_rect.min.x + 15.0).round(), cy),
                        icon_sz,
                    );
                    ui.painter()
                        .image(editor_icons.th_text.id(), text_r, uv, Color32::WHITE);

                    let lock_r = Rect::from_center_size(
                        Pos2::new((panel_rect.min.x + 39.0).round(), cy),
                        icon_sz,
                    );
                    let lock_hit = lock_r.expand(1.0).intersect(header_clip);
                    if lock_hit.is_positive() {
                        let lock_resp = ui.interact(
                            lock_hit,
                            egui::Id::NULL.with(("ed_tl_cap_lock", lane)),
                            Sense::click(),
                        );
                        let lock_pressed = lock_resp.is_pointer_button_down_on();
                        if lock_resp.hovered() || lock_pressed {
                            out.header_icon_interacted = true;
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            paint_track_header_button_mask(
                                ui.painter(),
                                lock_r,
                                lock_resp.hovered(),
                                lock_pressed,
                            );
                            if lock_resp.hovered() {
                                out.header_tip = Some((
                                    Pos2::new(
                                        lock_r.center().x,
                                        lock_r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                    ),
                                    if state.caption_track_locked {
                                        "Unlock track"
                                    } else {
                                        "Lock track"
                                    },
                                ));
                            }
                        }
                        if lock_resp.clicked() {
                            out.header_icon_interacted = true;
                            state.caption_track_locked = !state.caption_track_locked;
                            if state.caption_track_locked {
                                state.clear_caption_selection();
                            }
                        }
                    }
                    let lock_tex = if state.caption_track_locked {
                        &editor_icons.th_lock_on
                    } else {
                        &editor_icons.th_lock_off
                    };
                    ui.painter()
                        .image(lock_tex.id(), lock_r, uv, Color32::WHITE);

                    let hide_r = Rect::from_center_size(
                        Pos2::new((panel_rect.min.x + 63.0).round(), cy),
                        icon_sz,
                    );
                    let hide_hit = hide_r.expand(1.0).intersect(header_clip);
                    if hide_hit.is_positive() {
                        let hide_resp = ui.interact(
                            hide_hit,
                            egui::Id::NULL.with(("ed_tl_cap_hide", lane)),
                            Sense::click(),
                        );
                        let hide_pressed = hide_resp.is_pointer_button_down_on();
                        if hide_resp.hovered() || hide_pressed {
                            out.header_icon_interacted = true;
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            paint_track_header_button_mask(
                                ui.painter(),
                                hide_r,
                                hide_resp.hovered(),
                                hide_pressed,
                            );
                            if hide_resp.hovered() {
                                out.header_tip = Some((
                                    Pos2::new(
                                        hide_r.center().x,
                                        hide_r.max.y + TRACK_HEADER_TIP_ANCHOR_Y_OFFSET,
                                    ),
                                    if state.caption_track_hidden {
                                        "Show track"
                                    } else {
                                        "Hide track"
                                    },
                                ));
                            }
                        }
                        if hide_resp.clicked() {
                            out.header_icon_interacted = true;
                            state.caption_track_hidden = !state.caption_track_hidden;
                        }
                    }
                    let hide_tex = if state.caption_track_hidden {
                        &editor_icons.th_hide_on
                    } else {
                        &editor_icons.th_hide_off
                    };
                    ui.painter()
                        .image(hide_tex.id(), hide_r, uv, Color32::WHITE);
                });
            } else {
                let folded_r = Rect::from_center_size(
                    Pos2::new((panel_rect.min.x + 14.0).round(), cy),
                    icon_sz,
                );
                ui.painter()
                    .image(editor_icons.th_text.id(), folded_r, uv, Color32::WHITE);
            }
        }

        // Paint visible caption segments on this lane (`LVColor.Track_Brown` `#9C4937`, `r=4`,
        // `A≡` badge), coalescing zoomed-out sub-pixel runs so multi-hour tracks render in <0.2ms.
        let render_items = build_caption_lane_render_items(
            &state.caption_clips,
            lane_indices,
            &selected_cap_set,
            &dragged_cap_set,
            trimming_clip_id,
            state.caption_track_hidden,
            origin_x,
            px_per_sec,
            video_top_y,
            lane,
            canvas_clip,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_clip), |ui| {
            ui.set_clip_rect(canvas_clip);
            for item in render_items {
                match item {
                    CaptionLaneRenderItem::Individual { clip_idx, bar_r } => {
                        let clip = &state.caption_clips[clip_idx];
                        let hit = bar_r.intersect(canvas_clip);
                        let is_sel = selected_cap_set.contains(&clip.id);
                        let trimming_this_cap = trimming_clip_id == Some(clip.id);

                        // Left / right caption edge trim hot-zones (`MainTimeLineSegment.qml` +
                        // `media_1797386031896_5e1c1611.png`): active whenever unlocked & not in Split/marquee.
                        let single_sel_trim = (is_sel && !multi_cap_sel) || trimming_this_cap;
                        let mut edge_hovered = false;
                        if !split_mode
                            && !state.caption_track_locked
                            && !marquee_active
                            && (single_sel_trim || bar_r.width() >= 14.0)
                            && !any_active_cap_drag
                            && !any_active_clip_drag
                        {
                            for is_left in [true, false] {
                                let trimming_this_edge =
                                    ui_state.trimming_caption == Some((clip.id, is_left));
                                let inner_trim = (bar_r.width() * 0.22).clamp(1.0, 4.0);
                                let edge_rect = if single_sel_trim {
                                    if is_left {
                                        Rect::from_min_size(
                                            Pos2::new(bar_r.min.x - TIMELINE_RANGE_SLIDER_W - 1.0, bar_r.min.y),
                                            Vec2::new(TIMELINE_RANGE_SLIDER_W + 1.0 + inner_trim, bar_r.height()),
                                        )
                                    } else {
                                        Rect::from_min_size(
                                            Pos2::new(bar_r.max.x - inner_trim, bar_r.min.y),
                                            Vec2::new(inner_trim + TIMELINE_RANGE_SLIDER_W + 1.0, bar_r.height()),
                                        )
                                    }
                                } else if is_left {
                                    Rect::from_min_size(bar_r.min, Vec2::new(inner_trim.max(3.5), bar_r.height()))
                                } else {
                                    let w = inner_trim.max(3.5);
                                    Rect::from_min_size(
                                        Pos2::new(bar_r.max.x - w, bar_r.min.y),
                                        Vec2::new(w, bar_r.height()),
                                    )
                                };
                                let raw_edge_vis = edge_rect.intersect(canvas_clip);
                                let edge_vis = if raw_edge_vis.is_positive() {
                                    raw_edge_vis
                                } else if trimming_this_edge && canvas_clip.is_positive() {
                                    let cx = edge_rect.center().x.clamp(
                                        canvas_clip.min.x,
                                        (canvas_clip.max.x - 1.0).max(canvas_clip.min.x),
                                    );
                                    let cy = edge_rect.center().y.clamp(
                                        canvas_clip.min.y,
                                        (canvas_clip.max.y - 1.0).max(canvas_clip.min.y),
                                    );
                                    Rect::from_min_size(Pos2::new(cx, cy), Vec2::splat(1.0))
                                } else {
                                    continue;
                                };
                                let eresp = ui.interact(
                                    edge_vis,
                                    egui::Id::NULL.with(("ed_tl_cap_trim", clip.id, is_left)),
                                    Sense::click_and_drag(),
                                );
                                if eresp.clicked() && !marquee_active {
                                    clicked_caption = Some((clip.id, clip.start_secs, false));
                                }
                                if eresp.hovered()
                                    || eresp.dragged()
                                    || eresp.is_pointer_button_down_on()
                                    || (trimming_this_edge && primary_down)
                                {
                                    edge_hovered = true;
                                    out.over_caption = true;
                                    out.any_edge_hovered = true;
                                    let cur = if is_left {
                                        &editor_icons.cursor_cut_left
                                    } else {
                                        &editor_icons.cursor_cut_right
                                    };
                                    ui.ctx().set_cursor_image(Some(cur.clone()));
                                }
                                if eresp.drag_started() || eresp.dragged() || eresp.drag_stopped() {
                                    let dx_secs = f64::from(
                                        eresp.drag_delta().x / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC),
                                    );
                                    out.trim_delta = Some((
                                        clip.id,
                                        is_left,
                                        dx_secs,
                                        eresp.drag_started(),
                                        eresp.drag_stopped(),
                                    ));
                                }
                            }
                        }

                        if !hit.is_positive() {
                            continue;
                        }
                        if !state.caption_track_locked && pointer.is_some_and(|p| hit.contains(p)) {
                            out.over_caption = true;
                        }
                        let sense = if state.caption_track_locked
                            || marquee_active
                            || edge_hovered
                            || ui_state.trimming_caption.is_some()
                            || ui_state.media_click_over_popup
                        {
                            Sense::hover()
                        } else {
                            Sense::click_and_drag()
                        };
                        let resp =
                            ui.interact(hit, egui::Id::NULL.with(("ed_tl_cap_clip", clip.id)), sense);
                        if !state.caption_track_locked
                            && !marquee_active
                            && !edge_hovered
                            && !ui_state.media_click_over_popup
                            && ui_state.trimming_caption.is_none()
                            && resp.hovered()
                        {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if !state.caption_track_locked
                            && !marquee_active
                            && !edge_hovered
                            && !ui_state.media_click_over_popup
                            && ui_state.trimming_caption.is_none()
                        {
                            if resp.double_clicked() {
                                clicked_caption = Some((clip.id, clip.start_secs, true));
                            } else if resp.is_pointer_button_down_on()
                                && ui.input(|i| i.pointer.primary_pressed())
                                && !split_mode
                            {
                                if let Some(p) = resp.interact_pointer_pos().or(pointer) {
                                    let drag_ids = if is_sel {
                                        state.selected_caption_clip_ids_effective()
                                    } else {
                                        vec![clip.id]
                                    };
                                    out.started_drag = Some(TimelineCaptionDragState {
                                        clip_id: clip.id,
                                        clip_ids: drag_ids,
                                        orig_lane: clip.lane_index,
                                        orig_start_secs: clip.start_secs,
                                        press_pos: p,
                                        active: false,
                                        float_dx_px: 0.0,
                                        float_dy_px: 0.0,
                                        commit_delta_secs: 0.0,
                                        target: None,
                                    });
                                }
                            } else if resp.clicked() && !just_finished_caption_drag {
                                clicked_caption = Some((clip.id, clip.start_secs, false));
                            }
                        }

                        let fill = if state.caption_track_hidden || clip.hidden {
                            track_brown_hidden
                        } else if resp.hovered() && !marquee_active && !state.caption_track_locked {
                            track_brown_hover
                        } else {
                            track_brown
                        };
                        paint_caption_clip_bar(ui, bar_r, clip, fill, canvas_clip, cleartype_text);
                        // CapCut 10.0 Text color keyframe diamond markers on the `#9C4937` bar.
                        let cap_kfs = &clip.effective_style(&state.caption_style).color_keyframes;
                        if !cap_kfs.is_empty() && bar_r.width() >= 14.0 {
                            let kf_y = bar_r.center().y.round();
                            let local_ph = (state.timeline_playhead_secs - clip.start_secs).max(0.0);
                            let ph_in_clip = state.timeline_playhead_secs >= clip.start_secs - 1e-4
                                && state.timeline_playhead_secs <= clip.end_secs + 1e-4;
                            for kf in cap_kfs {
                                let kx = (bar_r.min.x + (kf.time_secs as f32) * px_per_sec)
                                    .clamp(bar_r.min.x + 4.0, bar_r.max.x - 4.0)
                                    .round();
                                if kx < canvas_clip.min.x - 4.0 || kx > canvas_clip.max.x + 4.0 {
                                    continue;
                                }
                                let active = ph_in_clip
                                    && (kf.time_secs - local_ph).abs()
                                        <= ::timeline::TEXT_COLOR_KF_TIME_EPS_SECS;
                                let d = 3.6_f32;
                                let pts = vec![
                                    Pos2::new(kx, kf_y - d),
                                    Pos2::new(kx + d, kf_y),
                                    Pos2::new(kx, kf_y + d),
                                    Pos2::new(kx - d, kf_y),
                                ];
                                let kfill = if active {
                                    rgb(EditorPalette::BRAND_CYAN)
                                } else {
                                    Color32::WHITE
                                };
                                ui.painter().add(egui::Shape::convex_polygon(
                                    pts,
                                    kfill,
                                    Stroke::new(1.0, Color32::from_rgb(0x14, 0x14, 0x18)),
                                ));
                            }
                        }
                        if is_sel {
                            let is_hovered_or_trimmed = !state.caption_track_locked
                                && !marquee_active
                                && (resp.hovered() || edge_hovered || trimming_this_cap);
                            selected_caption_borders.push((bar_r, is_hovered_or_trimmed));
                        }
                    }
                    CaptionLaneRenderItem::DenseRun {
                        first_lane_pos,
                        last_lane_pos,
                        first_clip_id,
                        hidden,
                        bar_r,
                        selected_rects,
                    } => {
                        let hit = bar_r.intersect(canvas_clip);
                        if !hit.is_positive() {
                            continue;
                        }
                        if !state.caption_track_locked && pointer.is_some_and(|p| hit.contains(p)) {
                            out.over_caption = true;
                        }
                        let sense = if state.caption_track_locked
                            || marquee_active
                            || ui_state.trimming_caption.is_some()
                            || ui_state.media_click_over_popup
                        {
                            Sense::hover()
                        } else {
                            Sense::click_and_drag()
                        };
                        let resp = ui.interact(
                            hit,
                            egui::Id::NULL.with(("ed_tl_cap_dense", lane, first_clip_id)),
                            sense,
                        );
                        if !state.caption_track_locked
                            && !marquee_active
                            && !ui_state.media_click_over_popup
                            && ui_state.trimming_caption.is_none()
                            && resp.hovered()
                        {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if !state.caption_track_locked
                            && !marquee_active
                            && !ui_state.media_click_over_popup
                            && ui_state.trimming_caption.is_none()
                        {
                            let run_slice = &lane_indices[first_lane_pos..=last_lane_pos];
                            if let Some(p) = resp.interact_pointer_pos().or(pointer)
                                && let Some(target_idx) = resolve_dense_caption_clip_at_x(
                                    &state.caption_clips,
                                    run_slice,
                                    origin_x,
                                    px_per_sec,
                                    p.x,
                                )
                            {
                                    let clip = &state.caption_clips[target_idx];
                                    if resp.double_clicked() {
                                        clicked_caption = Some((clip.id, clip.start_secs, true));
                                    } else if resp.is_pointer_button_down_on()
                                        && ui.input(|i| i.pointer.primary_pressed())
                                        && !split_mode
                                    {
                                        let is_sel = selected_cap_set.contains(&clip.id);
                                        let drag_ids = if is_sel {
                                            state.selected_caption_clip_ids_effective()
                                        } else {
                                            vec![clip.id]
                                        };
                                        out.started_drag = Some(TimelineCaptionDragState {
                                            clip_id: clip.id,
                                            clip_ids: drag_ids,
                                            orig_lane: clip.lane_index,
                                            orig_start_secs: clip.start_secs,
                                            press_pos: p,
                                            active: false,
                                            float_dx_px: 0.0,
                                            float_dy_px: 0.0,
                                            commit_delta_secs: 0.0,
                                            target: None,
                                        });
                                    } else if resp.clicked() && !just_finished_caption_drag {
                                        clicked_caption = Some((clip.id, clip.start_secs, false));
                                    }
                            }
                        }

                        let fill = if hidden {
                            track_brown_hidden
                        } else if resp.hovered() && !marquee_active && !state.caption_track_locked {
                            track_brown_hover
                        } else {
                            track_brown
                        };
                        ui.painter().rect_filled(bar_r, CornerRadius::same(4), fill);
                        for sel_r in selected_rects {
                            selected_caption_borders.push((sel_r, false));
                        }
                    }
                }
            }
        });
    }

    if let Some((cid, start_t, open_edit)) = clicked_caption.or_else(|| {
        released_caption_click
            .filter(|_| !just_finished_caption_drag)
            .and_then(|cid| {
                state
                    .caption_clips
                    .iter()
                    .find(|c| c.id == cid)
                    .map(|c| (cid, c.start_secs, false))
            })
    }) {
        if ctrl_held {
            state.toggle_caption_clip_selected(cid);
        } else {
            state.select_single_caption_clip(cid);
            state.timeline_playhead_secs = start_t;
            ui_state.timeline_seek_dirty = true;
        }
        if open_edit && !state.caption_track_locked {
            if let Some(clip) = state.caption_clips.iter().find(|c| c.id == cid) {
                ui_state.editing_caption_clip = Some((
                    clip.id,
                    clip.text.clone(),
                    clip.bilingual_text.clone().unwrap_or_default(),
                ));
            }
        }
    }

    out
}
