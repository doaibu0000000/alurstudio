use super::*;

/// Advances CapCut 10.0 `AudioIndicatorIcon` (`500ms` linear decline = `2.0/s`),
/// `AudioIndicatorPanel` (`200ms` linear decline = `5.0/s`), and `AudioPeakLine`
/// (`VECreator.dll` `0x1824650f4`: `4.0s` peak hold + `400ms` linear decline = `2.5/s`).
/// Returns `true` if any meter bar or peak line is still decaying and needs another repaint.
pub(super) fn update_audio_indicator_meters(
    ui_state: &mut EditorUiState,
    raw_levels: [f32; 2],
    dt: f64,
    now: f64,
    playing: bool,
) -> bool {
    const ICON_DECLINE_PER_SEC: f32 = 2.0; // `AudioIndicatorIcon.qml:43`: `duration: 500` ms
    const PANEL_DECLINE_PER_SEC: f32 = 5.0; // `AudioIndicatorPanel.qml:60,97`: `duration: 200` ms
    const PEAK_DECLINE_PER_SEC: f32 = 2.5; // `AudioIndicatorPanel.qml:103`: `duration * 2 = 400` ms
    const PEAK_HOLD_SECS: f64 = 4.0; // `VECreator.dll` `0x1824650f4`: `0x3d0900` us = 4.0 s

    let dt_f = dt.clamp(0.0, 0.25) as f32;
    let mut animating = false;
    for ch in 0..2 {
        let target = if playing {
            raw_levels[ch].clamp(0.0, 1.0)
        } else {
            0.0
        };
        if target >= ui_state.audio_levels[ch] {
            ui_state.audio_levels[ch] = target;
        } else {
            ui_state.audio_levels[ch] =
                (ui_state.audio_levels[ch] - dt_f * ICON_DECLINE_PER_SEC).max(target);
            if ui_state.audio_levels[ch] > target + 0.0005 {
                animating = true;
            }
        }
        if target >= ui_state.audio_panel_levels[ch] {
            ui_state.audio_panel_levels[ch] = target;
        } else {
            ui_state.audio_panel_levels[ch] =
                (ui_state.audio_panel_levels[ch] - dt_f * PANEL_DECLINE_PER_SEC).max(target);
            if ui_state.audio_panel_levels[ch] > target + 0.0005 {
                animating = true;
            }
        }
        if playing && target >= ui_state.audio_peak_hold_ratios[ch] && target > 0.001 {
            ui_state.audio_peak_hold_ratios[ch] = target;
            ui_state.audio_peak_hold_times[ch] = now;
        } else if !playing || (now - ui_state.audio_peak_hold_times[ch]) >= PEAK_HOLD_SECS {
            if ui_state.audio_peak_hold_ratios[ch] > target + 0.0005 {
                ui_state.audio_peak_hold_ratios[ch] =
                    (ui_state.audio_peak_hold_ratios[ch] - dt_f * PEAK_DECLINE_PER_SEC).max(target);
                animating = true;
            } else {
                ui_state.audio_peak_hold_ratios[ch] = target;
            }
        }
    }
    animating
}

/// Polls background media imports (from `GetOpenFileNameW` or OS drag-and-drop), uploads decoded
/// preview frames as GPU textures, and advances the preview playhead when playing.
/// Applies CapCut 10.0 post-import selection (`VECreator.dll` `0x182d890db`): single-file import
/// selects and previews the one item; multi-file batch import selects all items in the batch.
pub(super) fn record_import_batch_selection(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    batch_id: u64,
    batch_total: usize,
    asset_id: u64,
    saved_hms: String,
) {
    ui_state.media_preview_ended_by_hover = false;
    if batch_total <= 1 {
        ui_state.active_import_batch = None;
        state.select_imported_media_batch(vec![asset_id], saved_hms);
        return;
    }
    let collected = match ui_state.active_import_batch.take() {
        Some((prev_batch, _, mut ids)) if prev_batch == batch_id => {
            if !ids.contains(&asset_id) {
                ids.push(asset_id);
            }
            ids
        }
        _ => vec![asset_id],
    };
    state.select_imported_media_batch(collected.clone(), saved_hms);
    if collected.len() < batch_total {
        ui_state.active_import_batch = Some((batch_id, batch_total, collected));
    }
}

pub(super) fn poll_media_imports_and_playback(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let mut events = Vec::new();
    if let Some(ref rx) = ui_state.media_import_rx {
        while let Ok(ev) = rx.try_recv() {
            events.push(ev);
        }
    }

    // Drain non-blocking background photo decodes (WIC / FFmpeg fallback) so the Player UI thread
    // never spawns `ffmpeg.exe` synchronously while painting.
    if let Some(ref rx) = ui_state.media_photo_image_rx {
        while let Ok((asset_id, img_opt)) = rx.try_recv() {
            ui_state.media_photo_image_in_flight.remove(&asset_id);
            if let Some(ci) = img_opt {
                ui_state.media_photo_images.insert(asset_id, Arc::new(ci));
            } else {
                ui_state.media_photo_image_failed.insert(asset_id);
            }
        }
    }

    // Drain non-blocking background `.trf` stabilize trajectory hydrations for reopened projects.
    if let Some(ref rx) = ui_state.stabilize_trf_rx {
        while let Ok((motion_sig, traj_opt)) = rx.try_recv() {
            if let Some(traj) = traj_opt {
                ui_state.stabilize_trajectories.insert(motion_sig, traj);
                ui_state.timeline_still_key = None;
                ui_state.timeline_seek_dirty = true;
            }
        }
    }

    for ev in events {
        match ev {
            MediaImportEvent::Added(item) => {
                let batch_id = item.batch_id;
                let batch_total = item.batch_total;
                let job_id = item.job_id;
                let saved_hms = item.saved_hms.clone();
                let prev_selected = state.selected_media_id;
                let (id, is_new) = state.upsert_imported_media(
                    item.path,
                    item.file_name,
                    item.kind,
                    item.duration_secs,
                    item.width,
                    item.height,
                    item.fps,
                    item.saved_hms,
                );
                if is_new {
                    ui_state.media_import_jobs.insert(job_id, id);
                    if let Some(img) = item.preview_image {
                        let tex = ui.ctx().load_texture(
                            format!("ed_media_thumb_{id}"),
                            img,
                            egui::TextureOptions::LINEAR,
                        );
                        ui_state.media_textures.insert(id, tex);
                    }
                    ui_state.reset_player_cache();
                } else if prev_selected != Some(id) && batch_total <= 1 {
                    ui_state.reset_player_cache();
                }
                state.active_media_tab = MediaMainTab::Media;
                state.selected_tree_child = MediaTreeChild::Media;
                record_import_batch_selection(state, ui_state, batch_id, batch_total, id, saved_hms);
            }
            MediaImportEvent::AlreadyImported {
                batch_id,
                batch_total,
                path,
                saved_hms,
            } => {
                if let Some(existing_id) = state.find_imported_media_by_path(&path) {
                    let prev_selected = state.selected_media_id;
                    state.active_media_tab = MediaMainTab::Media;
                    state.selected_tree_child = MediaTreeChild::Media;
                    record_import_batch_selection(
                        state,
                        ui_state,
                        batch_id,
                        batch_total,
                        existing_id,
                        saved_hms,
                    );
                    if batch_total <= 1 && prev_selected != Some(existing_id) {
                        ui_state.reset_player_cache();
                    }
                }
            }
            MediaImportEvent::Metadata {
                job_id,
                duration_secs,
                width,
                height,
                fps,
            } => {
                if let Some(&id) = ui_state.media_import_jobs.get(&job_id) {
                    state.update_imported_media_metadata(id, duration_secs, width, height, fps);
                    if state.selected_media_id == Some(id) {
                        ui_state.player_still_req_key = None;
                    }
                }
            }
            MediaImportEvent::PreviewFrame { job_id, image } => {
                if let Some(&id) = ui_state.media_import_jobs.get(&job_id) {
                    let tex = ui.ctx().load_texture(
                        format!("ed_media_thumb_{id}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    ui_state.media_textures.insert(id, tex);
                }
            }
            MediaImportEvent::Filmstrip { job_id, image } => {
                if let Some(&id) = ui_state.media_import_jobs.get(&job_id) {
                    let tex = ui.ctx().load_texture(
                        format!("ed_media_strip_{id}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    ui_state.media_filmstrips.insert(id, tex);
                }
            }
            MediaImportEvent::TimelineAtlas { job_id, image } => {
                if let Some(&id) = ui_state.media_import_jobs.get(&job_id) {
                    let tex = ui.ctx().load_texture(
                        format!("ed_media_tl_atlas_{id}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    ui_state.media_timeline_atlases.insert(id, tex);
                }
            }
            MediaImportEvent::Waveform { job_id, peaks } => {
                if let Some(&id) = ui_state.media_import_jobs.get(&job_id) {
                    ui_state.media_waveforms.insert(id, peaks);
                }
            }
        }
    }

    // Also support dragging media or timeline files (XML/FCPXML/AAF) straight onto the Editor window.
    let dropped_paths: Vec<std::path::PathBuf> = ui.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect()
    });
    if !dropped_paths.is_empty() {
        let mut timeline_paths = Vec::new();
        let mut media_paths = Vec::new();
        for p in dropped_paths {
            if super::media_import_timeline_ui::is_external_timeline_path(&p) {
                timeline_paths.push(p);
            } else {
                media_paths.push(p);
            }
        }
        if !timeline_paths.is_empty() {
            let now = ui.ctx().input(|i| i.time);
            super::media_import_timeline_ui::ingest_dropped_timeline_paths(
                ui.ctx(),
                &timeline_paths,
                state,
                ui_state,
                now,
            );
        }
        if !media_paths.is_empty() {
            if state.active_media_tab == MediaMainTab::Audio
                && state.selected_audio_nav == capcut_core::editor::AudioTreeSelection::Import
            {
                // CapCut `NewSoundInspector.qml` `DropArea` lines 710-731: dropping videos or
                // audio files while in `Audio > Import` extracts their audio directly here.
                let mut extract_paths = Vec::new();
                let mut other_media = Vec::new();
                for p in media_paths {
                    if media_import::is_extractable_video_or_audio_path(&p) {
                        extract_paths.push(p);
                    } else {
                        other_media.push(p);
                    }
                }
                if !extract_paths.is_empty() {
                    super::audio_extract_worker::enqueue_audio_extract_paths(
                        ui.ctx(),
                        extract_paths,
                    );
                }
                if !other_media.is_empty() {
                    let tx = ui_state.media_import_sender();
                    let existing_keys = state.imported_media_path_keys();
                    media_import::load_media_paths_async(
                        other_media,
                        existing_keys,
                        tx,
                        ui.ctx().clone(),
                    );
                }
            } else {
                let tx = ui_state.media_import_sender();
                let existing_keys = state.imported_media_path_keys();
                media_import::load_media_paths_async(
                    media_paths,
                    existing_keys,
                    tx,
                    ui.ctx().clone(),
                );
            }
        }
    }

    // Dynamic live shortcut dispatch reading `ui_state.shortcuts_state` (CapCut `EditorShortCut.qml`
    // + `CommandMgr.onShortCut`), so every shortcut and user rebinding across `Shortcut 1..5` works live.
    if !ui_state.editing_title
        && !ui_state.modify_dialog_open
        && !ui_state.shortcuts_dialog_open
        && !ui_state.linkage_dialog_open
        && !ui_state.empty_export_alert_open
        && !ui_state.export_dialog.open
        && !ui_state.share_dialog_open
        && !ui_state.media_ctx_menu.open
        && !ui_state.media_rename_dialog.open
        && !ui_state.media_delete_confirm.open
        && !ui_state.timeline_tabs.is_modal_open()
        && !ui_state.cover_editor.is_modal_open()
        && !crate::project_inspector::is_project_inspector_modal_open(ui.ctx())
        && !ui_state.voiceover_dialog.open
        && !ui_state.screen_recorder.blocks_editor_interaction()
        && !ui.ctx().egui_wants_keyboard_input()
    {
        dispatch_editor_shortcuts(ui, state, ui_state);
    }

    // Poll coalesced per-slot seek decodes (CapCut `SeekTime` / `FlushSeekCmd`), supporting
    // both Media bin single-asset preview (`slot_key == 0`) and simultaneous multi-track Timeline
    // Video layers (`slot_key == clip.id`).
    let polled_seeks = ui_state.seek_worker.poll_results();
    if !polled_seeks.is_empty() && !state.is_playing {
        let trim_sample = resolve_trim_preview_timestamps_with_origin(
            state,
            ui_state.trimming_clip,
            ui_state.trimming_orig_start_secs,
            ui_state.trimming_orig_trim_in_secs,
        )
        .map(|(_, sample)| sample);
        let active_tl_secs = trim_sample
            .or(ui_state.preview_axis_hover_secs)
            .unwrap_or(state.timeline_playhead_secs);
        let active_tl_layers: Vec<(u64, u64, MediaAssetKind)> = state
            .active_unoccluded_video_clips_at(active_tl_secs)
            .into_iter()
            .map(|(c, a)| (c.id, a.id, a.kind))
            .collect();
        let topmost_video_clip_id = active_tl_layers
            .iter()
            .rev()
            .find(|(_, _, k)| *k == MediaAssetKind::Video)
            .map(|(cid, _, _)| *cid);
        let timeline_preview_active = ui_state.media_preview_axis_hover.is_none()
            && (state.selected_media_id.is_none() || ui_state.media_preview_ended_by_hover);

        for res in polled_seeks {
            if res.slot_key == 0 {
                let accept_media = state.selected_media_id == Some(res.asset_id)
                    || ui_state
                        .media_preview_axis_hover
                        .is_some_and(|(id, _)| id == res.asset_id);
                if accept_media {
                    let stale_fast_after_release = ui_state.media_preview_axis_hover.is_none()
                        && !ui_state.player_fullscreen_seeking
                        && res.mode == SeekMode::FastScrub
                        && ui_state.media_preview_still_key.is_some();
                    if !stale_fast_after_release {
                        ui_state.upload_player_frame(ui.ctx(), res.asset_id, res.image);
                        ui_state.player_live_frame_secs = Some((res.asset_id, res.time_secs));
                        if res.mode == SeekMode::Exact {
                            ui_state.last_scrub_frame_key = None;
                        }
                    }
                }
            } else if timeline_preview_active {
                let clip_active = active_tl_layers
                    .iter()
                    .any(|(cid, aid, _)| *cid == res.slot_key && *aid == res.asset_id);
                if clip_active {
                    let stale_fast_after_release = !ui_state.playhead_scrubbing
                        && !ui_state.player_fullscreen_seeking
                        && ui_state.preview_axis_hover_secs.is_none()
                        && ui_state.trimming_clip.is_none()
                        && res.mode == SeekMode::FastScrub
                        && ui_state.timeline_clip_still_keys.contains_key(&res.slot_key);
                    if !stale_fast_after_release {
                        let mirror_primary = topmost_video_clip_id == Some(res.slot_key);
                        let keep_cpu_img = clip_needs_cpu_frame_image(state, res.slot_key);
                        ui_state.upload_timeline_clip_frame(
                            ui.ctx(),
                            res.slot_key,
                            res.asset_id,
                            res.image,
                            mirror_primary,
                            keep_cpu_img,
                        );
                        ui_state
                            .timeline_clip_live_frame_secs
                            .insert(res.slot_key, (res.asset_id, res.time_secs));
                        if mirror_primary {
                            ui_state.player_live_frame_secs = Some((res.asset_id, res.time_secs));
                        }
                        if res.mode == SeekMode::Exact {
                            ui_state.timeline_clip_scrub_keys.remove(&res.slot_key);
                            if mirror_primary {
                                ui_state.last_scrub_frame_key = None;
                            }
                        }
                    }
                }
            }
        }
    }

    // Drive real-time ffmpeg video + Win32 waveOut audio playback.
    ui_state.scrub_cache.set_playback_active(state.is_playing);
    let now = ui.input(|i| i.time);
    let dt = ui_state
        .last_preview_tick
        .map_or(0.016, |prev| (now - prev).clamp(0.0, 0.25));
    ui_state.last_preview_tick = Some(now);

    if state.is_playing {
        if let Some(asset) = state.selected_media().cloned() {
            let (in_r, out_r) = ui_state
                .media_trim_ranges
                .get(&asset.id)
                .copied()
                .unwrap_or((0.0, 1.0));
            let in_secs = (in_r as f64) * asset.duration_secs;
            let out_secs = (out_r as f64) * asset.duration_secs;
            if asset.kind == MediaAssetKind::Photo {
                ui_state.stop_playback();
                state.preview_time_secs += dt;
                if state.preview_time_secs >= out_secs {
                    state.preview_time_secs = in_secs;
                    state.is_playing = false;
                } else {
                    ui.ctx().request_repaint();
                }
            } else {
                let desired_phys = media_playback::compute_viewport_playback_dimensions(
                    asset.width,
                    asset.height,
                    ui_state.player_target_phys_size.0,
                    ui_state.player_target_phys_size.1,
                );
                let needs_start = ui_state.playback_clip_id.is_some()
                    || ui_state.playback.as_ref().is_none_or(|e| {
                        e.asset_id != asset.id
                            || (e.target_w as i32 - desired_phys.0 as i32).abs() > 16
                            || (e.target_h as i32 - desired_phys.1 as i32).abs() > 16
                    });
                if needs_start {
                    ui_state.seek_worker.flush_and_cancel();
                    ui_state.stop_playback();
                    if state.preview_time_secs < in_secs
                        || state.preview_time_secs >= (out_secs - 0.05).max(in_secs)
                    {
                        state.preview_time_secs = in_secs;
                    }
                    ui_state.playback = Some(VideoPlaybackEngine::start(
                        &asset,
                        state.preview_time_secs,
                        desired_phys,
                        ui.ctx().clone(),
                    ));
                }
                if let Some(upd) = ui_state.playback.as_ref().map(VideoPlaybackEngine::poll) {
                    state.preview_time_secs =
                        upd.current_time_secs.clamp(0.0, asset.duration_secs);
                    update_audio_indicator_meters(ui_state, upd.audio_levels, dt, now, true);
                    if let Some(frame_img) = upd.frame {
                        ui_state.upload_player_frame(ui.ctx(), asset.id, frame_img);
                        ui_state.last_scrub_frame_key = None;
                    } else if upd.using_bridge {
                        let _ = ui_state.apply_cached_scrub_frame(
                            ui.ctx(),
                            asset.id,
                            state.preview_time_secs,
                            0.35,
                        );
                    }
                    if upd.finished || state.preview_time_secs >= out_secs {
                        let ptr = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
                        ui_state.stop_playback();
                        state.is_playing = false;
                        state.preview_time_secs = in_secs;
                        ui_state.player_live_texture = None;
                        ui_state.player_still_req_key = None;
                        ui_state.media_preview_still_key = None;
                        ui_state.media_preview_axis_hover = None;
                        ui_state.media_preview_axis_suppressed = true;
                        ui_state.media_preview_axis_last_pos = ptr;
                        ui_state.last_scrub_frame_key = None;
                        ui_state.audio_levels = [0.0, 0.0];
                        ui_state.audio_panel_levels = [0.0, 0.0];
                        ui_state.audio_peak_hold_ratios = [0.0, 0.0];
                    } else {
                        ui.ctx().request_repaint();
                    }
                }
            }
        } else if state.has_any_timeline_content() {
            drive_timeline_playback(ui, state, ui_state, dt);
        } else {
            state.is_playing = false;
            ui_state.stop_playback();
        }
    } else if ui_state.shuttle_speed.abs() > 0.01 && state.has_any_timeline_content() {
        if ui_state.playback.is_some() || ui_state.timeline_playback.is_some() {
            ui_state.stop_playback();
        }
        let total = state.timeline_duration_secs();
        let next = state.timeline_playhead_secs + dt * f64::from(ui_state.shuttle_speed);
        if next <= 0.0 {
            state.timeline_playhead_secs = 0.0;
            ui_state.shuttle_speed = 0.0;
        } else if next >= total {
            state.timeline_playhead_secs = total;
            ui_state.shuttle_speed = 0.0;
        } else {
            state.timeline_playhead_secs = next;
        }
        ui_state.timeline_seek_dirty = true;
        let shuttle_layers: Vec<(u64, u64, f64, MediaAssetKind)> = state
            .active_unoccluded_video_clips_at(state.timeline_playhead_secs)
            .into_iter()
            .map(|(clip, asset)| {
                let src_t = timeline_clip_effective_source_secs(clip, state.timeline_playhead_secs);
                (clip.id, asset.id, src_t, asset.kind)
            })
            .collect();
        let topmost_vid = shuttle_layers
            .iter()
            .rev()
            .find(|(_, _, _, k)| *k == MediaAssetKind::Video)
            .map(|(cid, _, _, _)| *cid);
        for (cid, aid, src_t, kind) in shuttle_layers {
            if kind == MediaAssetKind::Video {
                let keep_cpu_img = clip_needs_cpu_frame_image(state, cid);
                let _ = ui_state.apply_cached_scrub_frame_for_clip(
                    ui.ctx(),
                    cid,
                    aid,
                    src_t,
                    0.5,
                    topmost_vid == Some(cid),
                    keep_cpu_img,
                );
            }
        }
        ui.ctx().request_repaint();
    } else {
        if ui_state.playback.is_some() || ui_state.timeline_playback.is_some() {
            ui_state.stop_playback();
        }
        // Smoothly decay stereo meter bars & peak lines to zero when paused (`500ms` / `200ms` / `400ms`).
        if update_audio_indicator_meters(ui_state, [0.0, 0.0], dt, now, false) {
            ui.ctx().request_repaint();
        }
    }
}

/// Toggles Media-bin preview playback (`FlushSeekCmd` on start, instant child-kill on pause).
pub(super) fn toggle_media_preview_playback(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    if state.is_playing {
        state.is_playing = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
        ctx.request_repaint();
        return;
    }
    let Some(asset) = state.selected_media().cloned() else {
        return;
    };
    ui_state.seek_worker.flush_and_cancel();
    state.is_playing = true;
    ui_state.scrub_cache.set_playback_active(true);
    if asset.kind != MediaAssetKind::Photo {
        let (in_r, out_r) = ui_state
            .media_trim_ranges
            .get(&asset.id)
            .copied()
            .unwrap_or((0.0, 1.0));
        let in_secs = (in_r as f64) * asset.duration_secs;
        let out_secs = (out_r as f64) * asset.duration_secs;
        if state.preview_time_secs < in_secs
            || state.preview_time_secs >= (out_secs - 0.05).max(in_secs)
        {
            state.preview_time_secs = in_secs;
        }
        let desired_phys = media_playback::compute_viewport_playback_dimensions(
            asset.width,
            asset.height,
            ui_state.player_target_phys_size.0,
            ui_state.player_target_phys_size.1,
        );
        ui_state.stop_playback();
        ui_state.playback = Some(VideoPlaybackEngine::start(
            &asset,
            state.preview_time_secs,
            desired_phys,
            ctx.clone(),
        ));
    }
    ctx.request_repaint();
}

/// Builds audio stream specs for all audio-bearing clips across all Timeline tracks (Main + Overlays),
/// substituting cached `Enhance voice` studio-enhanced PCM WAVs whenever active and ready.
pub(super) fn build_timeline_audio_specs_with_ui(
    state: &EditorWorkspaceState,
    ui_state: Option<&EditorUiState>,
) -> Vec<TimelineAudioClipSpec> {
    let mut specs: Vec<TimelineAudioClipSpec> = state
        .timeline_clips
        .iter()
        .filter_map(|clip| {
            let asset = state.media_by_id(clip.media_id)?;
            if !matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Audio)
                || clip.is_frozen()
            {
                return None;
            }
            let extracted_video_muted =
                clip.quick_tools.audio_extracted && !clip.quick_tools.is_extracted_audio;
            let gain = if clip.disabled
                || clip.is_frozen()
                || extracted_video_muted
                || state.is_track_audio_silenced(clip.track_index)
            {
                0.0
            } else {
                clip.effective_audio_gain_at(state.timeline_playhead_secs)
            };
            let mut vocal_isolation = clip
                .quick_tools
                .vocal_isolation
                .then_some(clip.quick_tools.vocal_isolation_keep);
            let processed_wav: Option<std::path::PathBuf> =
                if let Some(at_sig) = clip.audio_translator_signature(&asset.path) {
                    let at_wav = ui_state
                        .and_then(|ui| {
                            ui.audio_translator_cache
                                .get(&at_sig)
                                .filter(|p| p.is_file())
                                .cloned()
                        })
                        .or_else(|| {
                            let disk =
                                super::audio_translator_worker::audio_translator_cache_path(at_sig);
                            disk.is_file().then_some(disk)
                        });
                    if at_wav.is_some() {
                        vocal_isolation = None;
                    }
                    at_wav
                } else if let Some(iso_sig) = clip.isolate_voice_signature(&asset.path) {
                    let iso_wav = ui_state
                        .and_then(|ui| {
                            ui.isolate_voice_cache
                                .get(&iso_sig)
                                .filter(|p| p.is_file())
                                .cloned()
                        })
                        .or_else(|| {
                            let stem_sig = clip.isolate_voice_stem_signature(&asset.path);
                            let disk = super::isolate_voice_worker::isolate_voice_mode_cache_path(
                                stem_sig,
                                clip.quick_tools.vocal_isolation_keep,
                            );
                            disk.is_file().then_some(disk)
                        });
                    if iso_wav.is_some() {
                        // Cached neural `Kim_Vocal_2.onnx` stem is already cleanly separated;
                        // bypass the legacy mid/side fallback filter to avoid double processing.
                        vocal_isolation = None;
                    }
                    iso_wav
                } else {
                    ui_state.and_then(|ui| {
                        if clip.quick_tools.reduce_noise {
                            let rn_sig = clip.reduce_noise_signature(&asset.path);
                            if let Some(p) = ui.reduce_noise_cache.get(&rn_sig).filter(|p| p.is_file()) {
                                return Some(p.clone());
                            }
                        }
                        if clip.quick_tools.enhance_voice && clip.active_enhance_voice_filter().is_some() {
                            let sig = clip.enhance_voice_signature(&asset.path);
                            if let Some(p) = ui.enhance_voice_cache.get(&sig).filter(|p| p.is_file()) {
                                return Some(p.clone());
                            }
                        }
                        None
                    })
                };
            let (path, trim_in_secs, trim_out_secs) = if let Some(wav_path) = processed_wav {
                (
                    wav_path.to_string_lossy().into_owned(),
                    0.0,
                    clip.source_span_secs(),
                )
            } else if let Some((rev_wav, rev_in, rev_out)) =
                super::reverse_worker::resolve_cached_reverse_audio(clip, &asset.path, ui_state)
            {
                (rev_wav.to_string_lossy().into_owned(), rev_in, rev_out)
            } else {
                (asset.path.clone(), clip.trim_in_secs, clip.trim_out_secs)
            };
            Some(TimelineAudioClipSpec {
                clip_id: clip.id,
                path,
                start_secs: clip.start_secs,
                end_secs: clip.end_secs(),
                trim_in_secs,
                trim_out_secs,
                gain,
                vocal_isolation,
                fill_channel: clip.effective_fill_channel_mode(),
                speed_rate: clip.meta.speed_rate,
                change_audio_pitch: clip.meta.audio_basic.change_audio_pitch,
                voice_filter_af: clip.active_voice_changer_ffmpeg(44_100),
            })
        })
        .collect();
    specs.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then_with(|| a.clip_id.cmp(&b.clip_id)));
    specs
}

/// Builds audio stream specs for all audio-bearing clips across all Timeline tracks (Main + Overlays).
#[cfg(test)]
pub(super) fn build_timeline_audio_specs(state: &EditorWorkspaceState) -> Vec<TimelineAudioClipSpec> {
    build_timeline_audio_specs_with_ui(state, None)
}

/// Collects live `(clip_id, linear_gain)` pairs at `playhead_secs`, respecting per-track
/// mute/hide, `Audio > Basic` enable state, interpolated Volume keyframes, and Fade in/out ramps.
pub(super) fn build_timeline_live_gains_at(
    state: &EditorWorkspaceState,
    playhead_secs: f64,
) -> Vec<(u64, f32)> {
    state
        .timeline_clips
        .iter()
        .map(|clip| {
            let extracted_video_muted =
                clip.quick_tools.audio_extracted && !clip.quick_tools.is_extracted_audio;
            let gain = if clip.disabled
                || clip.is_frozen()
                || extracted_video_muted
                || state.is_track_audio_silenced(clip.track_index)
            {
                0.0
            } else {
                clip.effective_audio_gain_at(playhead_secs)
            };
            (clip.id, gain)
        })
        .collect()
}

/// Collects live `(clip_id, linear_gain)` pairs at `state.timeline_playhead_secs`.
pub(super) fn build_timeline_live_gains(state: &EditorWorkspaceState) -> Vec<(u64, f32)> {
    build_timeline_live_gains_at(state, state.timeline_playhead_secs)
}

/// Builds a 1:1 physical-pixel Lanczos-3 video stream spec for a `Video` Timeline clip,
/// substituting the processed `Video > Basic` FFmpeg cache `.mp4` whenever ready.
pub(super) fn build_timeline_video_spec(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    target_phys: (u32, u32),
    ui_state: &EditorUiState,
) -> Option<TimelineVideoClipSpec> {
    if asset.kind != MediaAssetKind::Video {
        return None;
    }
    let (target_w, target_h) = media_playback::compute_viewport_playback_dimensions(
        asset.width,
        asset.height,
        target_phys.0,
        target_phys.1,
    );
    let path = resolve_clip_effective_video_path(clip, asset, ui_state);
    Some(TimelineVideoClipSpec {
        clip_id: clip.id,
        asset_id: asset.id,
        path,
        start_secs: clip.start_secs,
        end_secs: clip.end_secs(),
        trim_in_secs: clip.trim_in_secs,
        trim_out_secs: clip.trim_out_secs,
        fps: asset.fps,
        target_w,
        target_h,
        frozen_frame_secs: clip.quick_tools.frozen_frame_secs,
        speed_rate: clip.meta.speed_rate,
        reversed: clip.quick_tools.reversed && !clip.is_frozen(),
    })
}

/// Starts a fresh multi-track `TimelinePlaybackEngine` at `state.timeline_playhead_secs`.
pub(super) fn start_timeline_playback_engine(
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    let start_secs = state.timeline_playhead_secs;
    let total = state.timeline_duration_secs();
    let mut audio_clips = build_timeline_audio_specs_with_ui(state, Some(ui_state));
    if ui_state.voiceover_dialog.should_mute_project_audio() {
        for spec in &mut audio_clips {
            spec.gain = 0.0;
        }
    }
    let active_layers = state.active_unoccluded_video_clips_at(start_secs);
    let initial_videos: Vec<TimelineVideoClipSpec> = active_layers
        .iter()
        .filter_map(|(c, a)| {
            build_timeline_video_spec(c, a, ui_state.player_target_phys_size, ui_state)
        })
        .collect();
    let upcoming_videos: Vec<(f64, TimelineVideoClipSpec)> = state
        .upcoming_unoccluded_video_clips_after(start_secs, media_playback::TIMELINE_PREWARM_SECS)
        .into_iter()
        .filter_map(|(t, c, a)| {
            build_timeline_video_spec(c, a, ui_state.player_target_phys_size, ui_state)
                .map(|spec| (t, spec))
        })
        .collect();
    let top_clip_id = active_layers.last().map(|(c, _)| c.id);

    ui_state.stop_playback();
    ui_state.timeline_playback = Some(TimelinePlaybackEngine::start(
        start_secs,
        total,
        audio_clips,
        initial_videos,
        upcoming_videos,
        ctx.clone(),
    ));
    ui_state.playback_clip_id = top_clip_id;
}

/// Toggles Timeline playback (`Player-Timeline 01`); flushes pending scrub seeks immediately
/// (`FlushSeekCmd`), restarts from `00:00` when parked at the end, and starts the multi-track
/// playback engine on the exact press/click frame for zero-stall Play-after-scrub.
pub(super) fn toggle_timeline_playback(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    if state.is_playing {
        state.is_playing = false;
        ui_state.timeline_follow_suppressed = false;
        ui_state.stop_playback();
        ui_state.scrub_cache.set_playback_active(false);
        ctx.request_repaint();
        return;
    }
    ui_state.timeline_follow_suppressed = false;
    ui_state.playhead_scrubbing = false;
    ui_state.playhead_scrub_last_x = None;
    ui_state.timeline_seek_dirty = false;
    ui_state.seek_worker.flush_and_cancel();
    let total = state.timeline_duration_secs();
    if state.timeline_playhead_secs >= total - 0.05 {
        state.timeline_playhead_secs = 0.0;
        ui_state.reset_player_cache();
    }
    state.is_playing = total > 0.0;
    if state.is_playing {
        ui_state.scrub_cache.set_playback_active(true);
        start_timeline_playback_engine(state, ui_state, ctx);
        ctx.request_repaint();
    }
}

/// Maps a Timeline playhead onto the active clip's source timestamp.
#[cfg(test)]
pub(super) fn timeline_clip_source_secs(clip_start: f64, trim_in: f64, trim_out: f64, playhead: f64) -> f64 {
    (trim_in + (playhead - clip_start).max(0.0)).clamp(trim_in, (trim_out - 0.001).max(trim_in))
}

/// Maps a Timeline playhead onto a clip's effective source timestamp, honoring CapCut `10.1`
/// `Freeze` (`frozen_frame_secs`), `Reverse` (`reversed`), and `Speed` (`speed_rate`).
pub(super) fn timeline_clip_effective_source_secs(clip: &TimelineClip, playhead: f64) -> f64 {
    if let Some(frozen) = clip.quick_tools.frozen_frame_secs {
        return frozen.max(0.0);
    }
    let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
    let rel = (playhead - clip.start_secs).max(0.0) * speed;
    let max_t = (clip.trim_out_secs - 0.001).max(clip.trim_in_secs);
    if clip.quick_tools.reversed {
        (clip.trim_out_secs - rel).clamp(clip.trim_in_secs, max_t)
    } else {
        (clip.trim_in_secs + rel).clamp(clip.trim_in_secs, max_t)
    }
}

/// Drives real-time multi-track Timeline playback: master monotonic Timeline clock, real-time
/// multi-track stereo audio mixing over one persistent `waveOut` bus, and 0ms pre-warmed video
/// switching across overlays, photos, hidden tracks, and empty gaps.
pub(super) fn drive_timeline_playback(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    dt: f64,
) {
    let total = state.timeline_duration_secs();
    if total <= 0.0 {
        state.is_playing = false;
        ui_state.stop_playback();
        return;
    }

    if ui_state.timeline_playback.is_none() {
        ui_state.seek_worker.flush_and_cancel();
        start_timeline_playback_engine(state, ui_state, ui.ctx());
    }

    let clock_secs = ui_state
        .timeline_playback
        .as_ref()
        .map_or(state.timeline_playhead_secs, TimelinePlaybackEngine::current_time_secs);

    let active_layers: Vec<(TimelineClip, ImportedMediaAsset)> = state
        .active_unoccluded_video_clips_at(clock_secs)
        .into_iter()
        .map(|(c, a)| (c.clone(), a.clone()))
        .collect();
    let active_video_specs: Vec<TimelineVideoClipSpec> = active_layers
        .iter()
        .filter_map(|(c, a)| {
            build_timeline_video_spec(c, a, ui_state.player_target_phys_size, ui_state)
        })
        .collect();
    let upcoming_video_specs: Vec<(f64, TimelineVideoClipSpec)> = state
        .upcoming_unoccluded_video_clips_after(clock_secs, media_playback::TIMELINE_PREWARM_SECS)
        .into_iter()
        .filter_map(|(t, c, a)| {
            build_timeline_video_spec(c, a, ui_state.player_target_phys_size, ui_state)
                .map(|spec| (t, spec))
        })
        .collect();
    let mut live_gains = build_timeline_live_gains_at(state, clock_secs);
    if ui_state.voiceover_dialog.should_mute_project_audio() {
        for (_, gain) in &mut live_gains {
            *gain = 0.0;
        }
    }

    let upd = ui_state.timeline_playback.as_mut().map(|engine| {
        engine.sync_and_poll(active_video_specs, upcoming_video_specs, &live_gains, ui.ctx())
    });

    if let Some(upd) = upd {
        state.timeline_playhead_secs = upd.current_time_secs.clamp(0.0, total);
        ui_state.playback_clip_id = active_layers.last().map(|(c, _)| c.id);

        let now = ui.input(|i| i.time);
        update_audio_indicator_meters(ui_state, upd.audio_levels, dt, now, true);

        let topmost_vid_id = active_layers
            .iter()
            .rev()
            .find(|(_, a)| a.kind == MediaAssetKind::Video)
            .map(|(c, _)| c.id);
        for vf in upd.video_frames {
            let mirror_primary = topmost_vid_id == Some(vf.clip_id);
            let keep_cpu_img = clip_needs_cpu_frame_image(state, vf.clip_id);
            if let Some(frame_img) = vf.frame {
                ui_state.upload_timeline_clip_frame(
                    ui.ctx(),
                    vf.clip_id,
                    vf.asset_id,
                    frame_img,
                    mirror_primary,
                    keep_cpu_img,
                );
                if let Some((clip, _)) = active_layers.iter().find(|(c, _)| c.id == vf.clip_id) {
                    let src = timeline_clip_effective_source_secs(clip, state.timeline_playhead_secs);
                    ui_state
                        .timeline_clip_live_frame_secs
                        .insert(vf.clip_id, (vf.asset_id, src));
                    if mirror_primary {
                        ui_state.player_live_frame_secs = Some((vf.asset_id, src));
                    }
                }
                ui_state.timeline_clip_scrub_keys.remove(&vf.clip_id);
                if mirror_primary {
                    ui_state.last_scrub_frame_key = None;
                }
            } else if vf.using_bridge {
                if let Some((clip, asset)) = active_layers.iter().find(|(c, _)| c.id == vf.clip_id) {
                    let src = timeline_clip_effective_source_secs(clip, state.timeline_playhead_secs);
                    let _ = ui_state.apply_cached_scrub_frame_for_clip(
                        ui.ctx(),
                        clip.id,
                        asset.id,
                        src,
                        0.35,
                        mirror_primary,
                        keep_cpu_img,
                    );
                }
            }
        }

        if upd.finished || state.timeline_playhead_secs >= total - 0.005 {
            let ptr = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
            state.timeline_playhead_secs = total;
            state.is_playing = false;
            ui_state.stop_playback();
            ui_state.scrub_cache.set_playback_active(false);
            ui_state.clear_timeline_still_keys();
            ui_state.preview_axis_hover_secs = None;
            ui_state.timeline_preview_axis_suppressed = true;
            ui_state.timeline_preview_axis_last_pos = ptr;
        } else {
            ui.ctx().request_repaint();
        }
    }
}

/// Exact CapCut `PlayerControlModelImpl::playOrPauseClicked(bool isShortcut)` (`VECreator.dll`
/// `0x1823341c0..0x182334363`):
/// - When `is_shortcut == true` (`Space`) and currently paused with an active yellow preview axis
///   (on either the selected Media bin card OR the Timeline), commits the white playLine / playhead
///   to the yellow axis timestamp before starting playback.
/// - When `is_shortcut == false` (Player Play/Pause button click), exits any preview axis hover
///   back to the committed white playhead and toggles playback normally.
/// - On every play OR pause transition, hides the yellow preview axis and suppresses it at
///   `pointer_pos` until the pointer actually moves (`>= 1px`), matching `t34_04`, `t34_06`, `frame_049`.
pub(super) fn handle_play_pause_action(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    is_shortcut: bool,
    pointer_pos: Option<Pos2>,
) {
    ui_state.shuttle_speed = 0.0;
    let hovered_media = ui_state.media_preview_axis_hover.take();
    // If the user presses `Space` while hover-previewing an unselected Media card with the yellow
    // preview axis active, select that card at the hovered timestamp and play it immediately.
    if is_shortcut && !state.is_playing {
        if let Some((hover_id, hover_secs)) = hovered_media {
            if let Some(asset) = state.media_by_id(hover_id).cloned() {
                if state.selected_media_id != Some(hover_id) {
                    state.select_single_media(hover_id);
                    state.clear_timeline_selection();
                }
                let clamped = hover_secs.clamp(0.0, asset.duration_secs.max(0.0));
                let (in_r, out_r) = ui_state
                    .media_trim_ranges
                    .get(&asset.id)
                    .copied()
                    .unwrap_or((0.0, 1.0));
                let in_secs = f64::from(in_r) * asset.duration_secs;
                let out_secs = f64::from(out_r) * asset.duration_secs;
                if (in_r > 0.0 || out_r < 1.0) && (clamped < in_secs || clamped > out_secs) {
                    ui_state.media_trim_ranges.insert(asset.id, (0.0, 1.0));
                }
                state.preview_time_secs = clamped;
                ui_state.media_preview_ended_by_hover = false;
                ui_state.media_preview_still_key = None;
                ui_state.player_still_req_key = None;
                ui_state.media_preview_axis_suppressed = true;
                ui_state.media_preview_axis_last_pos = pointer_pos;
                toggle_media_preview_playback(state, ui_state, ctx);
                return;
            }
        }
    }
    let media_active_in_player = state.selected_media().is_some()
        && (!ui_state.media_preview_ended_by_hover || state.is_playing);
    if media_active_in_player {
        ui_state.media_preview_ended_by_hover = false;
        ui_state.media_preview_still_key = None;
        ui_state.player_still_req_key = None;
        ui_state.media_preview_axis_suppressed = true;
        ui_state.media_preview_axis_last_pos = pointer_pos;
        toggle_media_preview_playback(state, ui_state, ctx);
    } else if state.has_any_timeline_content() {
        let hovered = ui_state.preview_axis_hover_secs.take();
        ui_state.preview_axis_last_audio_secs = None;
        ui_state.audio_scrub_worker.clear();
        if is_shortcut && !state.is_playing {
            if let Some(hover_secs) = hovered {
                let total = state.timeline_duration_secs();
                state.timeline_playhead_secs = hover_secs.clamp(0.0, total);
                ui_state.clear_timeline_still_keys();
            }
        }
        ui_state.timeline_preview_axis_suppressed = true;
        ui_state.timeline_preview_axis_last_pos = pointer_pos;
        toggle_timeline_playback(state, ui_state, ctx);
    }
}

/// Live Editor keyboard shortcut dispatcher reading `ui_state.shortcuts_state` dynamically
/// (matching CapCut 10.0 `EditorShortCut.qml` / `CommandMgr.onShortCut`).
pub(super) fn dispatch_editor_shortcuts(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let now = ui.input(|i| i.time);
    let sc = ui_state.shortcuts_state.clone();
    let pressed = |id: &str| ui.input(|i| sc.matches_pressed(i, id));

    // --- Built-in Screen Recorder (`tl_record_screen` / `Shift+Ctrl+R`) ---
    let shift_ctrl_r = ui.input(|i| {
        i.modifiers.ctrl && i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::R)
    });
    if pressed("tl_record_screen") || shift_ctrl_r {
        ui_state.screen_recorder.open_region_selector(ui.ctx());
        return;
    }

    // --- Play / Pause & J/K/L Shuttle ---
    if pressed("pl_play_pause") {
        let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
        handle_play_pause_action(state, ui_state, ui.ctx(), true, pointer_pos);
        return;
    }
    if pressed("tl_shuttle_stop") {
        ui_state.shuttle_speed = 0.0;
        if state.is_playing {
            let ptr = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
            state.is_playing = false;
            ui_state.stop_playback();
            ui_state.preview_axis_hover_secs = None;
            ui_state.media_preview_axis_hover = None;
            ui_state.timeline_preview_axis_suppressed = true;
            ui_state.timeline_preview_axis_last_pos = ptr;
            ui_state.media_preview_axis_suppressed = true;
            ui_state.media_preview_axis_last_pos = ptr;
        }
        return;
    }
    if pressed("tl_shuttle_right") && state.has_any_timeline_content() {
        state.clear_media_selection();
        let next_speed: f32 = if state.is_playing && ui_state.shuttle_speed == 0.0 {
            2.0
        } else if ui_state.shuttle_speed <= 0.0 {
            1.0
        } else if ui_state.shuttle_speed < 2.0 {
            2.0
        } else {
            4.0
        };
        if (next_speed - 1.0).abs() < 0.01 {
            ui_state.shuttle_speed = 0.0;
            if !state.is_playing {
                toggle_timeline_playback(state, ui_state, ui.ctx());
            }
        } else {
            if state.is_playing {
                state.is_playing = false;
                ui_state.stop_playback();
            }
            ui_state.shuttle_speed = next_speed;
            ui_state.show_toast(format!("Shuttle {next_speed:.0}x"), now);
            ui.ctx().request_repaint();
        }
        return;
    }
    if pressed("tl_shuttle_left") && state.has_any_timeline_content() {
        state.clear_media_selection();
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
        let next_speed = if ui_state.shuttle_speed >= 0.0 {
            -1.0
        } else if ui_state.shuttle_speed > -2.0 {
            -2.0
        } else {
            -4.0
        };
        ui_state.shuttle_speed = next_speed;
        ui_state.show_toast(format!("Shuttle {next_speed:.0}x"), now);
        ui.ctx().request_repaint();
        return;
    }

    // --- Timeline Select Modes (`A`, `B`, `[`, `]`) ---
    if pressed("tl_select_mode") {
        set_timeline_select_tool(state, TimelineSelectTool::Select);
    } else if pressed("tl_split_mode") {
        set_timeline_select_tool(state, TimelineSelectTool::Split);
    } else if pressed("tl_select_leftward") {
        set_timeline_select_tool(state, TimelineSelectTool::SelectLeftward);
    } else if pressed("tl_select_rightward") {
        set_timeline_select_tool(state, TimelineSelectTool::SelectRightward);
    }

    // --- Timeline Toolbar Switches (`P`, `N`, `~`, `S`) ---
    if pressed("tl_main_magnet") {
        handle_toggle_main_track_magnet(state, ui_state, now);
    }
    if pressed("tl_auto_snapping") {
        state.timeline.auto_snapping = !state.timeline.auto_snapping;
    }
    if pressed("tl_linkage") {
        state.timeline.linkage = !state.timeline.linkage;
    }
    if pressed("tl_preview_axis") {
        handle_toggle_preview_axis(state, ui_state, now);
    }

    // --- Fullscreen & Basic App Actions (`Ctrl+I`, `Ctrl+E`, `Tab`, `Ctrl+Shift+F`, `Ctrl+F`, `Esc`) ---
    if pressed("ba_export") {
        trigger_open_export_dialog(state, ui_state, now);
        return;
    }
    if pressed("ba_import_media") {
        let tx = ui_state.media_import_sender();
        let existing_keys = state.imported_media_path_keys();
        media_import::open_media_file_dialog_async(tx, ui.ctx().clone(), existing_keys);
        return;
    }
    if pressed("ba_switch_panel") {
        let cur_idx = MediaMainTab::VISIBLE
            .iter()
            .position(|&t| t == state.active_media_tab)
            .unwrap_or(0);
        state.active_media_tab =
            MediaMainTab::VISIBLE[(cur_idx + 1) % MediaMainTab::VISIBLE.len()];
        return;
    }
    if pressed("pl_fullscreen") {
        if ui_state.player_fullscreen_active {
            exit_player_fullscreen(ui, ui_state);
        } else if state.selected_media().is_some() || state.has_any_timeline_content() {
            enter_player_fullscreen(ui, ui_state);
        }
        return;
    }
    if pressed("ba_full_screen") {
        if ui_state.player_fullscreen_active {
            exit_player_fullscreen(ui, ui_state);
        } else {
            ui_state.fullscreen_active = !ui_state.fullscreen_active;
            ui.send_viewport_cmd(ViewportCommand::Fullscreen(ui_state.fullscreen_active));
        }
        return;
    }
    if pressed("pl_zoom_in") {
        ui_state.player_zoom.step(PlayerZoomPct::BUTTON_STEP);
        ui_state.show_toast(format!("Zoom {:.0}%", ui_state.player_zoom.get()), now);
        return;
    }
    if pressed("pl_zoom_out") {
        ui_state.player_zoom.step(-PlayerZoomPct::BUTTON_STEP);
        if ui_state.player_zoom.factor() <= 1.0 {
            ui_state.player_pan_norm = Vec2::ZERO;
        }
        ui_state.show_toast(format!("Zoom {:.0}%", ui_state.player_zoom.get()), now);
        return;
    }
    if pressed("pl_zoom_fit") {
        ui_state.player_zoom.reset();
        ui_state.player_pan_norm = Vec2::ZERO;
        ui_state.show_toast("Zoom 100%", now);
        return;
    }
    if pressed("ba_exit_full_screen") {
        if ui_state.player_fullscreen_active {
            exit_player_fullscreen(ui, ui_state);
            return;
        }
        if ui_state.fullscreen_active {
            ui_state.fullscreen_active = false;
            ui.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            return;
        }
    }

    // --- Timeline Frame / Cut / Marker Navigation & Selection ---
    let fps = f64::from(active_timeline_fps(state)).max(1.0);
    let total = state.timeline_duration_secs();
    let mut jump_to: Option<f64> = None;
    if state.has_any_timeline_content() {
        if pressed("tl_prev_frame") {
            jump_to = Some((state.timeline_playhead_secs - 1.0 / fps).max(0.0));
        } else if pressed("tl_next_frame") {
            jump_to = Some((state.timeline_playhead_secs + 1.0 / fps).min(total));
        } else if pressed("tl_step_fwd_many") {
            jump_to = Some((state.timeline_playhead_secs - 5.0 / fps).max(0.0));
        } else if pressed("tl_step_back_many") {
            jump_to = Some((state.timeline_playhead_secs + 5.0 / fps).min(total));
        } else if pressed("tl_first_frame") {
            jump_to = Some(0.0);
            ui_state.timeline_scroll_x = 0.0;
        } else if pressed("tl_last_frame") {
            jump_to = Some(total);
        } else if pressed("tl_last_cut") {
            if let Some(t) = state.prev_cut_point_before(state.timeline_playhead_secs) {
                jump_to = Some(t);
            }
        } else if pressed("tl_next_cut") {
            if let Some(t) = state.next_cut_point_after(state.timeline_playhead_secs) {
                jump_to = Some(t);
            }
        } else if pressed("tl_next_marker") {
            if let Some(t) = state.next_marker_after(state.timeline_playhead_secs) {
                jump_to = Some(t);
            }
        } else if pressed("tl_prev_marker") {
            if let Some(t) = state.prev_marker_before(state.timeline_playhead_secs) {
                jump_to = Some(t);
            }
        }
    }
    if let Some(t) = jump_to {
        state.clear_media_selection();
        ui_state.shuttle_speed = 0.0;
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
        state.timeline_playhead_secs = t.clamp(0.0, total);
        ui_state.timeline_seek_dirty = true;
        ui.ctx().request_repaint();
    }

    if pressed("tl_add_marker_color") {
        state.add_timeline_marker(true);
        ui.ctx().request_repaint();
    } else if pressed("tl_add_marker") {
        let _ = state.toggle_timeline_marker_at_playhead();
        ui.ctx().request_repaint();
    }

    let active_bindings = &sc.active_map().bindings;
    let has_ctrl_a_binding = active_bindings
        .iter()
        .any(|(_, ks)| ks.len() == 2 && ks[0] == "Ctrl" && ks[1] == "A");
    // CapCut 10.0 built-in `VEShortcut.selectAll` (`Ctrl+A`, `VEKeymap` `0x181c3b974`/`0x181c3fcfd`,
    // `autoRepeat: false` -> `MainTimeLineCanvasModelImpl::selectAllSegments` `0x18273ed20`).
    let ctrl_a_pressed = !has_ctrl_a_binding
        && !ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active)
        && ui_state.trimming_clip.is_none()
        && ui.input(|i| {
            i.events.iter().any(|ev| {
                matches!(
                    ev,
                    egui::Event::Key {
                        key: egui::Key::A,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if (modifiers.ctrl || modifiers.command) && !modifiers.alt && !modifiers.shift
                )
            })
        });
    if ctrl_a_pressed {
        let was_media_selected = state.selected_media_id.is_some();
        if state.select_all_timeline_clips() {
            if was_media_selected {
                ui_state.media_preview_axis_hover = None;
                ui_state.media_preview_ended_by_hover = false;
                if state.is_playing {
                    state.is_playing = false;
                    ui_state.stop_playback();
                }
            }
            ui.ctx().request_repaint();
        }
    } else if pressed("tl_in_point") {
        state.set_timeline_range_in(state.timeline_playhead_secs);
        ui_state.show_timeline_toast("In point set", now);
    } else if pressed("tl_out_point") {
        state.set_timeline_range_out(state.timeline_playhead_secs);
        ui_state.show_timeline_toast("Out point set", now);
    } else if pressed("tl_select_by_clip") {
        if state.select_timeline_range_by_selected_clips() {
            ui_state.show_timeline_toast("Range selected by clip", now);
        } else {
            state.select_clips_at_playhead();
        }
    } else if pressed("tl_deselect") {
        if state.clear_timeline_range() {
            ui_state.show_timeline_toast("Range deselected", now);
        } else {
            state.clear_timeline_selection();
            state.clear_media_selection();
        }
    }

    if pressed("tl_curve_speed") {
        if let Some(cid) = state.selected_timeline_clip_id {
            let currently_on = state
                .selected_timeline_clip()
                .is_some_and(TimelineClip::has_variable_speed);
            if state.set_selected_clip_variable_speed(!currently_on) {
                if !currently_on && !ui_state.expanded_speed_curve_clips.contains(&cid) {
                    ui_state.expanded_speed_curve_clips.push(cid);
                }
                state.video_inspector_tab = VideoInspectorTab::Speed;
                ui_state.show_timeline_toast(
                    if !currently_on {
                        "Variable speed curve enabled"
                    } else {
                        "Variable speed curve disabled"
                    },
                    now,
                );
            }
        }
    } else if pressed("tl_speed_panel") && state.selected_timeline_clip().is_some() {
        state.video_inspector_tab = VideoInspectorTab::Speed;
    }

    // --- Copy / Paste Attributes (`Ctrl+Shift+C`, `Ctrl+Shift+V`) ---
    if pressed("ba_copy_attr") {
        if let Some(attrs) = state.copy_selected_clip_attributes() {
            ui_state.copied_clip_attributes = Some(attrs);
            ui_state.show_timeline_toast("Attributes copied", now);
        }
    } else if pressed("ba_paste_attr") && ui_state.copied_clip_attributes.is_some() {
        ui_state.paste_attrs_modal = PasteAttributesModalState {
            open: true,
            selection: ::timeline::PasteAttributesSelection::default(),
        };
    }

    // --- Extract/Restore Audio (`Ctrl+Shift+S`), Compound (`Alt+G` / `Alt+Shift+G`), Group/Ungroup (`Ctrl+G` / `Ctrl+Shift+G`) ---
    if pressed("tl_extract_audio") {
        if let Some(extracted) = state.extract_or_restore_audio_selected_clip() {
            sync_track_live_audio(state, ui_state);
            ui_state.reset_player_cache();
            ui_state.show_timeline_toast(
                if extracted { "Audio extracted" } else { "Audio restored" },
                now,
            );
        }
    } else if pressed("tl_undo_compound") {
        let restored = state.undo_compound_clip_selected();
        if !restored.is_empty() {
            ui_state.reset_player_cache();
            ui_state.show_timeline_toast("Compound clip dissolved", now);
        }
    } else if pressed("tl_create_compound") {
        if state.create_compound_clip_from_selection().is_some() {
            ui_state.reset_player_cache();
            ui_state.show_timeline_toast("Compound clip created", now);
        }
    } else if pressed("tl_ungroup") {
        if state.ungroup_selected_timeline_clips() {
            ui_state.show_timeline_toast("Clips ungrouped", now);
        }
    } else if pressed("tl_group") && state.group_selected_timeline_clips().is_some() {
        ui_state.show_timeline_toast("Clips grouped", now);
    }

    // --- Optional bindable clip-menu shortcuts from CapCut 10.1 `SHORTCUT_CATALOG` ---
    if pressed("tl_voiceover") {
        if ui_state.voiceover_dialog.open {
            ui_state.voiceover_dialog.close();
        } else {
            ui_state.voiceover_dialog.open_and_scan();
        }
    } else if pressed("tl_freeze") {
        let _ = super::reverse_worker::trigger_freeze_action(state, ui_state, now);
    } else if pressed("tl_reverse") {
        let _ = super::reverse_worker::trigger_reverse_action(
            state,
            ui_state,
            ui.ctx().clone(),
            now,
        );
    } else if (pressed("tl_mirror") && state.mirror_selected_timeline_clip())
        || (pressed("tl_rotate") && state.rotate_selected_timeline_clip_90())
        || (pressed("tl_live_photo") && state.apply_live_photo_motion_selected_clip())
    {
        ui_state.reset_player_cache();
    } else if pressed("tl_crop") {
        if let Some(c) = state.selected_timeline_clip().cloned()
            && matches!(
                state.effective_clip_kind(&c),
                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
            )
        {
            ui_state.crop_clip_modal =
                CropClipModalState::open_for_clip(&c, state.timeline_playhead_secs);
        }
    } else if pressed("tl_trim") {
        if let Some(c) = state.selected_timeline_clip().cloned()
            && state.can_trim_clip_dialog(c.id)
        {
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
    } else if (pressed("tl_dont_isolate") && state.set_selected_clips_vocal_isolation_mode(None) > 0)
        || (pressed("tl_keep_vocal") && state.set_selected_clips_vocal_isolation_mode(Some(true)) > 0)
        || (pressed("tl_remove_vocal") && state.set_selected_clips_vocal_isolation_mode(Some(false)) > 0)
    {
        sync_track_live_audio(state, ui_state);
        if state.is_playing {
            start_timeline_playback_engine(state, ui_state, ui.ctx());
        }
    } else if pressed("tl_export_clips") {
        let sel = state.selected_timeline_clip_ids_effective();
        if !sel.is_empty() {
            ui_state.export_dialog.open_for_selected_clips(state, &sel);
        }
    } else if pressed("tl_save_preset") {
        if let Some(cid) = state.selected_timeline_clip_id {
            ensure_clip_presets_loaded(ui_state);
            ui_state.save_preset_modal = SavePresetModalState {
                open: true,
                clip_id: cid,
                name: format!("Preset {}", ui_state.saved_clip_presets.len() + 1),
                include_transform: true,
                include_blend: true,
                include_effects: true,
                include_audio: true,
            };
        }
    } else if pressed("tl_open_file") {
        if let Some(c) = state.selected_timeline_clip()
            && let Some(a) = state.media_by_id(c.media_id)
        {
            let _ = open_file_location_in_os(&a.path);
        }
    } else if pressed("tl_multicam") && state.create_multicam_clip_from_selection().is_some() {
        ui_state.reset_player_cache();
        ui_state.show_timeline_toast("Multi-camera clip created", now);
    } else if pressed("tl_transcript") {
        let sel = state.selected_timeline_clip_ids_effective();
        let _ = launch_transcript_for_selected_clips(state, ui_state, &sel, ui.ctx().clone(), now);
    } else if pressed("tl_replace_clip") {
        if let Some(cid) = state.selected_timeline_clip_id {
            let tx = ensure_tl_ctx_async_sender(ui_state);
            spawn_replace_clip_picker_worker(cid, tx, ui.ctx().clone());
        }
    } else if pressed("tl_split_scenes")
        && let Some(c) = state.selected_timeline_clip()
    {
        let _ = split_scenes::start_timeline_clip_split_scenes(
            state,
            ui_state,
            c.id,
            ui.ctx().clone(),
            now,
        );
    }

    // --- Clipboard (`Ctrl+C`, `Ctrl+X`, `Ctrl+V`) ---
    let tr_exclusive = ui_state.transcript_ui.wants_exclusive_word_shortcuts();
    if pressed("ba_copy") {
        if tr_exclusive {
            let sel_words = ui_state.transcript_ui.selected_word_ids.clone();
            match state.transcript_copy_words(&sel_words) {
                Ok(n) if n > 0 => ui_state.show_timeline_toast("Copied", now),
                Err(msg) => ui_state.show_timeline_toast(msg, now),
                _ => {}
            }
        } else {
            let sel = state.selected_timeline_clip_ids_effective();
            if !sel.is_empty() {
                ui_state.clipboard_clips = state
                    .timeline_clips
                    .iter()
                    .filter(|c| sel.contains(&c.id))
                    .cloned()
                    .collect();
                ui_state.show_toast(
                    if ui_state.clipboard_clips.len() == 1 {
                        "Clip copied"
                    } else {
                        "Clips copied"
                    },
                    now,
                );
            }
        }
    }

    // --- Undoable Timeline Edits (`C`, `Ctrl+Shift+B`, `Q`, `W`, `V`, `Ctrl+.`/`Ctrl+,`, `D`/`Del`, `Ctrl+Z`, `Ctrl+Shift+Z`, `Ctrl+X`, `Ctrl+V`) ---
    let mut edited = false;
    let mut audio_gain_changed = false;

    if pressed("ba_cut") {
        if tr_exclusive {
            let sel_words = ui_state.transcript_ui.selected_word_ids.clone();
            match state.transcript_cut_words(&sel_words) {
                Ok(n) if n > 0 => {
                    ui_state.transcript_ui.selected_word_ids.clear();
                    ui_state.transcript_ui.floating_bar_anchor = None;
                    edited = true;
                }
                Err(msg) => ui_state.show_timeline_toast(msg, now),
                _ => {}
            }
        } else {
            let sel = state.selected_timeline_clip_ids_effective();
            let unlocked: Vec<TimelineClip> = state
                .timeline_clips
                .iter()
                .filter(|c| sel.contains(&c.id) && !state.is_track_locked(c.track_index))
                .cloned()
                .collect();
            if !unlocked.is_empty() {
                ui_state.clipboard_clips = unlocked;
                edited |= state.delete_selected_timeline_clip();
            }
        }
    } else if pressed("ba_paste") {
        if tr_exclusive
            && state
                .transcript_doc
                .as_ref()
                .is_some_and(|d| !d.clipboard.is_empty())
        {
            let anchor = ui_state.transcript_ui.selected_word_ids.last().copied();
            edited |= state.transcript_paste_after_word(anchor) > 0;
        } else if !ui_state.clipboard_clips.is_empty() {
            let pasted = state.paste_timeline_clips_at_playhead(&ui_state.clipboard_clips);
            edited |= !pasted.is_empty();
        }
    }

    if pressed("tl_split_all") {
        edited |= state.split_all_timeline_at_playhead();
    } else if pressed("tl_split") {
        edited |= state.split_timeline_at_playhead();
    }

    if pressed("tl_delete_left") {
        edited |= state.delete_left_of_playhead();
    } else if pressed("tl_delete_right") {
        edited |= state.delete_right_of_playhead();
    }

    if pressed("tl_activate_clip") && state.toggle_activate_selected_clips() {
        edited = true;
        audio_gain_changed = true;
    }

    if pressed("tl_vol_up") && state.adjust_selected_clips_volume_db(0.1) {
        audio_gain_changed = true;
        if let Some(c) = state.selected_timeline_clip() {
            ui_state.show_toast(format!("Volume {:+.1} dB", c.volume_db), now);
        }
    } else if pressed("tl_vol_down") && state.adjust_selected_clips_volume_db(-0.1) {
        audio_gain_changed = true;
        if let Some(c) = state.selected_timeline_clip() {
            ui_state.show_toast(format!("Volume {:+.1} dB", c.volume_db), now);
        }
    }

    let has_del_binding = active_bindings
        .iter()
        .any(|(_, ks)| ks.len() == 1 && ks[0] == "Del");
    let has_bs_binding = active_bindings
        .iter()
        .any(|(_, ks)| ks.len() == 1 && ks[0] == "Backspace");
    let std_del_fallback = !sc.binding_for("ba_delete").is_empty()
        && ui.input(|i| {
            i.events.iter().any(|ev| {
                matches!(
                    ev,
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if !modifiers.any()
                        && ((!has_del_binding && *key == egui::Key::Delete)
                            || (!has_bs_binding && *key == egui::Key::Backspace))
                )
            })
        });
    let non_repeat_key_press = ui.input(|i| {
        i.events.iter().any(|ev| {
            matches!(
                ev,
                egui::Event::Key {
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        })
    });
    if (pressed("ba_delete") && non_repeat_key_press) || std_del_fallback {
        if tr_exclusive {
            let sel_words = ui_state.transcript_ui.selected_word_ids.clone();
            if state.transcript_delete_words(&sel_words) > 0 {
                ui_state.transcript_ui.selected_word_ids.clear();
                ui_state.transcript_ui.floating_bar_anchor = None;
                edited = true;
            }
        } else {
        // CapCut 10.0 `NewMediaInspector.qml:1018-1034` (`ExclusiveEditorShortcut` `VEShortcut.del`
        // -> `ShortcutDeleteManager::execute()` `VECreator.dll` `0x181903010`): when `Import -> Media`
        // is visible and 1+ Media cards are selected, `D` / `Del` / `Backspace` exclusively deletes
        // ALL selected Media items (immediately if unused on the Timeline, or via CapCut's
        // `"Delete selected material?"` modal if any are currently used on the Timeline).
        // Otherwise it deletes ALL selected unlocked Timeline clips AND Caption clips immediately.
        let media_targets = if state.active_media_tab == MediaMainTab::Media
            && state.selected_tree_child == MediaTreeChild::Media
            && !ui_state.media_marquee.as_ref().is_some_and(|m| m.active)
        {
            state.selected_media_ids_effective()
        } else {
            Vec::new()
        };
        let has_timeline_sel = state.has_selected_timeline_clips()
            || state.has_selected_caption_clips();
        if !media_targets.is_empty() {
            if request_delete_media_items(state, ui_state, media_targets) {
                ui_state.shuttle_speed = 0.0;
                ui.ctx().request_repaint();
            }
        } else if has_timeline_sel && state.delete_selected_timeline_clip() {
            edited = true;
            ui_state.player_caption_edit_drag = None;
            ui_state.editing_caption_clip = None;
        }
        }
    }

    if pressed("ba_reset") {
        edited |= state.redo_timeline();
    } else if pressed("ba_undo") {
        edited |= state.undo_timeline();
    }

    if audio_gain_changed {
        sync_track_live_audio(state, ui_state);
    }
    if edited {
        ui_state.shuttle_speed = 0.0;
        ui_state.reset_player_cache();
    }
}
