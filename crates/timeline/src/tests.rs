use capcut_core::editor::*;
use crate::*;

#[test]
fn new_project_defaults_match_capcut_editor_state() {
    let state = EditorWorkspaceState::new_project(
        "1211",
        "C:/Users/agung/AppData/Local/AlurStudio/User Data/Projects/com.alurstudio.draft",
    );
    assert_eq!(state.layout_mode, EditorLayoutMode::Vertical);
    assert_eq!(EditorLayoutMode::ALL.len(), 5);
    assert_eq!(EditorLayoutMode::TOP_GROUP.len(), 4);
    assert_eq!(state.active_media_tab, MediaMainTab::Media);
    assert_eq!(state.selected_tree_child, MediaTreeChild::Media);
    assert!(state.is_group_expanded(MediaTreeGroup::Import));
    assert!(!state.is_group_expanded(MediaTreeGroup::Yours));
    assert!(!state.is_group_expanded(MediaTreeGroup::Generate));
    assert!(MediaTreeGroup::Generate.has_ai_badge());
    assert_eq!(state.details.name, "1211");
    assert!(state.details.full_path().ends_with("/1211"));
    assert_eq!(state.details.imported_media, "Stay in original location");
    assert_eq!(state.details.arrange_layers_label(), "Turned on");
    assert_eq!(state.details.proxy_label(), "Turned off");
    assert_eq!(state.details.aspect_ratio, "Original");
    assert_eq!(state.details.resolution, "Adapted");
    assert_eq!(state.credits_balance, 500);
    assert_eq!(state.player_title, "Player-Timeline 01");
    assert!(state.timeline.main_track_magnet);
    assert!(state.timeline.auto_snapping);
    assert!(state.timeline.linkage);
    assert!(state.timeline.preview_axis);
    assert_eq!(
        TimelineSelectTool::ALL.map(TimelineSelectTool::shortcut),
        ["A", "B", "[", "]"]
    );
}

#[test]
fn rename_project_sanitizes_invalid_filename_chars() {
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    assert!(state.rename_project("..My/Video:Edit*01"));
    assert_eq!(state.details.name, "MyVideoEdit01");
    assert_eq!(state.details.full_path(), "C:/Drafts/MyVideoEdit01");
    assert!(!state.rename_project("///..."));
    assert_eq!(state.details.name, "MyVideoEdit01");
}

#[test]
fn toggle_group_and_zoom_clamp_cleanly() {
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    assert!(!state.is_group_expanded(MediaTreeGroup::Generate));
    state.toggle_group(MediaTreeGroup::Generate);
    assert!(state.is_group_expanded(MediaTreeGroup::Generate));

    for _ in 0..20 {
        state.timeline.zoom_in();
    }
    assert!((state.timeline.zoom_level - 1.0).abs() < 1e-5);
    for _ in 0..20 {
        state.timeline.zoom_out();
    }
    assert!((state.timeline.zoom_level - 0.0).abs() < 1e-5);
    state.timeline.zoom_fit();
    assert!((state.timeline.zoom_level - 0.35).abs() < 1e-5);
}

#[test]
fn editor_window_size_matches_main_window_qml_rule() {
    // 1920x1032 work area -> exact CapCut minimum initial editor footprint 1268x650
    assert_eq!(
        EditorLayoutMetrics::window_size_for_work_area(1920.0, 1032.0),
        (1268.0, 650.0)
    );
    // Compact 1366x728 work area -> still fits 1268x650 cleanly
    assert_eq!(
        EditorLayoutMetrics::window_size_for_work_area(1366.0, 728.0),
        (1268.0, 650.0)
    );
    // Smaller display -> clamps gracefully inside work area
    assert_eq!(
        EditorLayoutMetrics::window_size_for_work_area(1200.0, 640.0),
        (1176.0, 616.0)
    );
}

#[test]
fn imported_media_formats_duration_and_timecode_cleanly() {
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    let id = state.add_imported_media(
        "C:/Downloads/demo.mp4".to_owned(),
        "demo.mp4".to_owned(),
        MediaAssetKind::Video,
        13.78,
        1080,
        1920,
        30.0,
        "21:12:17".to_owned(),
    );
    let item = state.selected_media().expect("selected media exists");
    assert_eq!(item.id, id);
    assert_eq!(item.format_card_duration(), "00:14");
    assert_eq!(ImportedMediaAsset::format_timecode(item.duration_secs, item.fps), "00:00:13:23");
    assert_eq!(item.kind.preview_header_label(), "Previewing — video");
    assert_eq!(state.auto_saved_time.as_deref(), Some("21:12:17"));
}

#[test]
fn adding_splitting_deleting_and_undoing_timeline_clips_works() {
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    let media_id = state.add_imported_media(
        "C:/Downloads/demo.mp4".to_owned(),
        "demo.mp4".to_owned(),
        MediaAssetKind::Video,
        14.0,
        1080,
        1920,
        30.0,
        "23:04:43".to_owned(),
    );
    assert!(!state.is_media_added_to_timeline(media_id));

    let clip_id = state
        .add_media_to_timeline(media_id, 0.0, 1.0, "23:05:03".to_owned())
        .expect("clip dropped onto timeline");
    assert!(state.is_media_added_to_timeline(media_id));
    assert_eq!(state.selected_media_id, None);
    assert_eq!(state.selected_timeline_clip_id, Some(clip_id));
    assert!((state.timeline_duration_secs() - 14.0).abs() < 1e-6);

    // Mutate transform & verify reset restores identity.
    {
        let clip = state.selected_timeline_clip_mut().unwrap();
        clip.transform.scale_x = 150.0;
        clip.transform.pos_x = 42.0;
        clip.transform.rotate_deg = 15.0;
        clip.transform.reset();
        assert_eq!(clip.transform, VideoTransform::default());
    }

    // Split at 5.0s -> 2 clips totaling 14.0s.
    state.timeline_playhead_secs = 5.0;
    assert!(state.split_selected_timeline_clip());
    assert_eq!(state.timeline_clips.len(), 2);
    assert!((state.timeline_duration_secs() - 14.0).abs() < 1e-6);

    // Delete right half, then undo & redo cleanly.
    assert!(state.delete_selected_timeline_clip());
    assert_eq!(state.timeline_clips.len(), 1);
    assert!(state.undo_timeline());
    assert_eq!(state.timeline_clips.len(), 2);
    assert!(state.redo_timeline());
    assert_eq!(state.timeline_clips.len(), 1);

    // Track height / waveform presets & edge trimming clamp cleanly within source bounds.
    assert_eq!(TrackHeightMode::Short.track_height_px(), 24.0);
    assert_eq!(TrackHeightMode::Default.track_height_px(), 76.0);
    assert_eq!(TrackHeightMode::Tall.track_height_px(), 113.0);
    assert_eq!(TrackHeightMode::Short.clip_height_px(), 22.0);
    assert_eq!(TrackHeightMode::Default.clip_height_px(), 74.0);
    assert_eq!(TrackHeightMode::Tall.clip_height_px(), 111.0);
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(74.0, 18.0), 16.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(74.0, 18.0), 37.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(74.0, 18.0), 56.0);
    let rem_id = state.timeline_clips[0].id;
    let orig_dur = state.timeline_clips[0].duration_secs();
    assert!(state.trim_timeline_clip(rem_id, false, -2.0));
    assert!((state.timeline_clips[0].duration_secs() - (orig_dur - 2.0)).abs() < 1e-4);
}

#[test]
fn overlay_video_tracks_stack_composite_and_prune_cleanly() {
    let mut state = EditorWorkspaceState::new_project("1212", "C:/Drafts");
    let m1 = state.add_imported_media(
        "C:/Downloads/base.mp4".to_owned(),
        "base.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1920,
        1080,
        30.0,
        "21:00:00".to_owned(),
    );
    let m2 = state.add_imported_media(
        "C:/Downloads/overlay.mp4".to_owned(),
        "overlay.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "21:00:01".to_owned(),
    );
    let base_id = state
        .add_media_to_timeline(m1, 0.0, 1.0, "21:00:02".to_owned())
        .unwrap();
    assert_eq!(state.overlay_track_count(), 0);

    // Drop overlay above main track at 2.0s -> creates overlay track 1.
    let ov_id = state
        .add_media_to_timeline_on_track(m2, 0.0, 1.0, 1, 2.0, true, "21:00:03".to_owned())
        .unwrap();
    assert_eq!(state.overlay_track_count(), 1);
    assert_eq!(state.selected_timeline_clip_id, Some(ov_id));
    assert!((state.main_track_duration_secs() - 20.0).abs() < 1e-6);
    assert!((state.timeline_duration_secs() - 20.0).abs() < 1e-6);

    // Topmost visible track wins at 5.0s; hiding overlay track falls back to main track.
    assert_eq!(state.active_timeline_clip_at(5.0).unwrap().0.id, ov_id);
    state.toggle_track_hidden(1);
    assert_eq!(state.active_timeline_clip_at(5.0).unwrap().0.id, base_id);
    state.toggle_track_hidden(1);

    // Deleting the only overlay clip prunes the empty overlay track without moving base clip.
    state.selected_timeline_clip_id = Some(ov_id);
    assert!(state.delete_selected_timeline_clip());
    assert_eq!(state.overlay_track_count(), 0);
    assert_eq!(state.timeline_clips.len(), 1);
    assert_eq!(state.timeline_clips[0].id, base_id);
    assert!((state.timeline_clips[0].start_secs - 0.0).abs() < 1e-6);

    // Undo restores the overlay track cleanly.
    assert!(state.undo_timeline());
    assert_eq!(state.overlay_track_count(), 1);
    assert_eq!(state.timeline_clips.len(), 2);

    // Moving an existing overlay clip horizontally updates its start_secs cleanly without shifting main track.
    assert!(state.move_timeline_clip(ov_id, 1, 13.0, false));
    let moved = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap();
    assert_eq!(moved.track_index, 1);
    assert!((moved.start_secs - 13.0).abs() < 1e-6);
    assert!((state.timeline_duration_secs() - 23.0).abs() < 1e-6);
    assert!((state.main_track_duration_secs() - 20.0).abs() < 1e-6);

    // Dragging it back to 0.0s works cleanly.
    assert!(state.move_timeline_clip(ov_id, 1, 0.0, false));
    state.finish_clip_move_cleanup();
    let back = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap();
    assert!((back.start_secs - 0.0).abs() < 1e-6);
    assert_eq!(state.overlay_track_count(), 1);

    // Dragging sole overlay clip down onto Main Track (`00:20..00:30`) collapses empty Track 1.
    assert!(state.move_timeline_clip(ov_id, 0, 20.0, false));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 0);
    let on_main = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap();
    assert_eq!(on_main.track_index, 0);
    assert!((on_main.start_secs - 20.0).abs() < 1e-6);
    assert!((state.main_track_duration_secs() - 30.0).abs() < 1e-6);

    // Dragging 2nd Main Track clip back up above Main Track creates Overlay Track 1 and compacts Main Track.
    assert!(state.move_timeline_clip(ov_id, 1, 5.0, true));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 1);
    assert!((state.main_track_duration_secs() - 20.0).abs() < 1e-6);

    // Adding a 3rd clip on Track 1 (`20..30`), then dragging it onto a new Track 2 (`6..16`) stacks cleanly.
    let ov2_id = state
        .add_media_to_timeline_on_track(m2, 0.0, 1.0, 1, 20.0, false, "21:00:05".to_owned())
        .unwrap();
    assert!(state.move_timeline_clip(ov2_id, 2, 6.0, true));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 2);
    // Dragging Track 2 clip back down into free Track 1 slot (`20..30`) collapses Track 2.
    assert!(state.move_timeline_clip(ov2_id, 1, 20.0, false));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 1);
}

#[test]
fn multitrack_audio_and_video_transition_lookahead_match_capcut() {
    let mut state = EditorWorkspaceState::new_project("MultiTrack", "C:/Projects");
    let m_main = state.add_imported_media(
        "C:/Downloads/main.mp4".to_owned(),
        "main.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1080,
        1920,
        30.0,
        "06:00:00".to_owned(),
    );
    let m_over = state.add_imported_media(
        "C:/Downloads/over.mp4".to_owned(),
        "over.mp4".to_owned(),
        MediaAssetKind::Video,
        6.0,
        1920,
        1080,
        30.0,
        "06:00:01".to_owned(),
    );
    let main_id = state
        .add_media_to_timeline(m_main, 0.0, 1.0, "06:00:02".to_owned())
        .unwrap();
    let over_id = state
        .add_media_to_timeline_on_track(m_over, 0.0, 1.0, 1, 1.4, true, "06:00:03".to_owned())
        .unwrap();

    // Canvas stays anchored to Main Track's 9:16 dimensions even with a 16:9 overlay.
    assert_eq!(state.timeline_canvas_dimensions(), Some((1080, 1920)));
    // Selecting an explicit CapCut aspect ratio overrides the composition canvas dimensions,
    // and returning to `"Original"` restores the Main Track's native dimensions.
    state.details.aspect_ratio = "16:9".to_owned();
    assert_eq!(state.timeline_canvas_dimensions(), Some((1920, 1080)));
    state.details.aspect_ratio = "1:1".to_owned();
    assert_eq!(state.timeline_canvas_dimensions(), Some((1080, 1080)));
    state.details.aspect_ratio = "5.8-inch".to_owned();
    assert_eq!(state.timeline_canvas_dimensions(), Some((1124, 2436)));
    state.details.resolution = "Custom".to_owned();
    state.details.aspect_ratio = "Custom".to_owned();
    state.details.custom_width = 1200;
    state.details.custom_height = 800;
    assert_eq!(state.timeline_canvas_dimensions(), Some((1200, 800)));
    assert_eq!(state.details.resolution_display_label(), "1200x800");
    state.details.resolution = "Adapted".to_owned();
    state.details.aspect_ratio = "Original".to_owned();
    assert_eq!(state.timeline_canvas_dimensions(), Some((1080, 1920)));

    // Before overlay starts (`t = 0.9s`): only Main Track audio is active, and lookahead
    // detects the upcoming entry into Overlay Track 1 at `t = 1.4s`.
    let audio_before: Vec<u64> = state
        .active_audio_clips_at(0.9)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(audio_before, vec![main_id]);
    let (tr_t, tr_clip, _) = state
        .next_visible_video_transition_after(0.9, 0.65)
        .expect("should look ahead to overlay start");
    assert!((tr_t - 1.4).abs() < 1e-6);
    assert_eq!(tr_clip.id, over_id);

    // During overlap (`t = 3.0s`): BOTH Main Track and Overlay Track 1 audio are active;
    // hiding Overlay Track 1 (eye icon) disables BOTH its video and audio (`videoeditor.dll`
    // `0x181718625`) while keeping `is_track_muted(1)` independent (`false`).
    let audio_overlap: Vec<u64> = state
        .active_audio_clips_at(3.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(audio_overlap, vec![main_id, over_id]);
    state.toggle_track_hidden(1);
    assert_eq!(state.active_visible_video_clip_at(3.0).unwrap().0.id, main_id);
    assert!(state.is_track_audio_silenced(1));
    assert!(!state.is_track_muted(1));
    let audio_while_hidden: Vec<u64> = state
        .active_audio_clips_at(3.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(audio_while_hidden, vec![main_id]);
    state.toggle_track_hidden(1);
    assert!(!state.is_track_audio_silenced(1));

    // Right before Overlay Track 1 ends (`t = 7.0s`, overlay ends at `7.4s`), lookahead
    // detects returning to Main Track at `t = 7.4s`.
    let (back_t, back_clip, _) = state
        .next_visible_video_transition_after(7.0, 0.65)
        .expect("should look ahead to overlay end");
    assert!((back_t - 7.4).abs() < 1e-6);
    assert_eq!(back_clip.id, main_id);
}

#[test]
fn multiselect_clips_toggle_track_highlight_and_batch_delete_cleanly() {
    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let mid = state.add_imported_media(
        "C:/Downloads/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "08:44:00".to_owned(),
    );
    let c0 = state.add_media_to_timeline(mid, 0.0, 1.0, "08:44:01".to_owned()).unwrap();
    let c1 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 1, 10.5, true, "08:44:02".to_owned())
        .unwrap();
    let c2 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 2, 13.5, true, "08:44:03".to_owned())
        .unwrap();

    state.set_timeline_clip_selection(vec![c1, c2, c1]);
    assert_eq!(state.selected_timeline_clip_ids_effective(), vec![c1, c2]);
    assert!(!state.is_timeline_clip_selected(c0));
    assert!(state.is_timeline_clip_selected(c1));
    assert!(state.is_timeline_clip_selected(c2));
    assert!(!state.is_track_selected(0));
    assert!(state.is_track_selected(1));
    assert!(state.is_track_selected(2));

    // Ctrl+Click toggles Main Track clip in, then toggles Track 1 clip out.
    state.toggle_timeline_clip_selected(c0);
    assert!(state.is_timeline_clip_selected(c0));
    state.toggle_timeline_clip_selected(c1);
    assert!(!state.is_timeline_clip_selected(c1));
    assert_eq!(state.selected_timeline_clip_ids_effective(), vec![c2, c0]);

    // Batch-deleting Track 1 + Track 2 clips in one undoable edit prunes both overlay tracks.
    state.set_timeline_clip_selection(vec![c1, c2]);
    assert!(state.delete_selected_timeline_clip());
    assert_eq!(state.timeline_clips.len(), 1);
    assert_eq!(state.timeline_clips[0].id, c0);
    assert_eq!(state.overlay_track_count(), 0);
    assert!(state.selected_timeline_clip_ids_effective().is_empty());

    assert!(state.undo_timeline());
    assert_eq!(state.timeline_clips.len(), 3);
    assert_eq!(state.overlay_track_count(), 2);
}

#[test]
fn click_add_to_track_inserts_at_playhead_and_keeps_overlays_pinned_matching_capcut_rea() {
    // Mirrors exact CapCut 10.0 `MainTimeLineCanvasUtilsModelImpl::clickResourcesAdd`
    // (`VECreator.dll` `0x1827a063b..0x1827a09ad`) + `lvve::DraftUpdate::insert_segment`
    // (`videoeditor.dll` `0x1810e1110`) + `adjust_track_target_start_time` (`0x181110220`):
    // Main Track clips ripple-insert around the playhead midpoint, while overlay tracks stay
    // pinned at their timestamps even when `linkage` is ON.
    let mut state = EditorWorkspaceState::new_project("1213 (1)", "C:/Drafts");
    let mid = state.add_imported_media(
        "C:/Videos/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "09:24:59".to_owned(),
    );

    // 1. Empty timeline -> `+` places C1 at `0..20.2`, selected, playhead stays `0.0`.
    let c1 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:25:13".to_owned()).unwrap();
    assert_eq!(state.selected_timeline_clip_id, Some(c1));
    assert!((state.timeline_playhead_secs - 0.0).abs() < 1e-6);

    // 2. Playhead still at `0.0` -> `+` inserts C2 BEFORE C1 (`0..20.2`), shifts C1 to `20.2..40.4`,
    //    selects newly inserted C2, playhead stays `0.0`.
    let c2 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:25:16".to_owned()).unwrap();
    assert_eq!(state.selected_timeline_clip_id, Some(c2));
    assert!((state.timeline_playhead_secs - 0.0).abs() < 1e-6);
    let main_order = |s: &EditorWorkspaceState| -> Vec<(u64, f64)> {
        let mut v: Vec<(u64, f64)> = s
            .timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(|c| (c.id, (c.start_secs * 10.0).round() / 10.0))
            .collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    };
    assert_eq!(main_order(&state), vec![(c2, 0.0), (c1, 20.2)]);

    // 3. Overlay at `0.0` with `linkage = true`: clicking `+` at `playhead = 0.0` TWICE
    //    ripple-shifts Main Track right, while Track 1 overlay stays pinned at `0.0`!
    assert!(state.timeline.linkage);
    let ov_zero = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 1, 0.0, true, "09:48:10".to_owned())
        .unwrap();
    state.timeline_playhead_secs = 0.0;
    let c_head1 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:48:12".to_owned()).unwrap();
    let c_head2 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:48:14".to_owned()).unwrap();
    assert_eq!(state.selected_timeline_clip_id, Some(c_head2));
    assert_eq!(
        main_order(&state),
        vec![(c_head2, 0.0), (c_head1, 20.2), (c2, 40.4), (c1, 60.6)]
    );
    let ov_zero_clip = state.timeline_clips.iter().find(|c| c.id == ov_zero).unwrap();
    assert!(
        (ov_zero_clip.start_secs - 0.0).abs() < 1e-4,
        "Track 1 overlay at 0.0 must stay pinned when `+` inserts on Main Track even with linkage ON"
    );

    // 4. Move playhead to `80.8` (end) -> `+` appends C3 at `80.8..101.0`, selects C3, playhead stays `80.8`.
    state.timeline_playhead_secs = 80.8;
    let c3 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:25:21".to_owned()).unwrap();
    assert_eq!(state.selected_timeline_clip_id, Some(c3));
    assert!((state.timeline_playhead_secs - 80.8).abs() < 1e-6);
    assert_eq!(
        main_order(&state),
        vec![(c_head2, 0.0), (c_head1, 20.2), (c2, 40.4), (c1, 60.6), (c3, 80.8)]
    );

    // 5. Seam & midpoint insertion (`0x1810e1110`): playhead at `20.2` inserts at index 1 (`20.2`),
    //    playhead at `15.0` (`> 10.1` midpoint of clip 0) also inserts AFTER clip 0 (at index 1),
    //    while overlays stay pinned at their exact start times.
    let ov_mid = state
        .add_media_to_timeline_on_track(mid, 0.0, 0.5, 1, 25.0, false, "09:25:26".to_owned())
        .unwrap();
    state.timeline_playhead_secs = 15.0;
    let c5 = state.add_media_to_timeline(mid, 0.0, 1.0, "09:25:29".to_owned()).unwrap();
    assert_eq!(state.selected_timeline_clip_id, Some(c5));
    assert_eq!(
        main_order(&state),
        vec![
            (c_head2, 0.0),
            (c5, 20.2),
            (c_head1, 40.4),
            (c2, 60.6),
            (c1, 80.8),
            (c3, 101.0),
        ]
    );
    let ov_mid_clip = state.timeline_clips.iter().find(|c| c.id == ov_mid).unwrap();
    assert!((ov_mid_clip.start_secs - 25.0).abs() < 1e-4, "overlay must stay pinned on addVideo");

    // 6. Free-layer mode (`main_track_magnet = false`): `+` places at playhead on lowest free track.
    state.timeline.main_track_magnet = false;
    state.timeline_playhead_secs = 2.0;
    let free_clip = state.add_media_to_timeline(mid, 0.0, 0.25, "09:25:40".to_owned()).unwrap();
    let fc = state.timeline_clips.iter().find(|c| c.id == free_clip).unwrap();
    assert_eq!(fc.track_index, 2, "Main Track & Track 1 both occupied at 2.0s -> creates Track 2");
    assert!((fc.start_secs - 2.0).abs() < 1e-4);
}

#[test]
fn media_multiselect_and_batch_drop_to_timeline_match_capcut_rea() {
    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let m1 = state.add_imported_media(
        "C:/Videos/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "11:19:38".to_owned(),
    );
    let m2 = state.add_imported_media(
        "C:/Videos/kalo_kamu.mp4".to_owned(),
        "kalo_kamu.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "11:19:38".to_owned(),
    );

    // 1. Marquee box-select selects both items while keeping `selected_media_id == None`
    //    so Player remains on `"Player-Timeline 01"` (matching CapCut 10.0 REA).
    state.set_media_box_selection(vec![m1, m2]);
    assert_eq!(state.selected_media_id, None);
    assert_eq!(state.selected_media_count(), 2);
    assert!(state.is_media_selected(m1));
    assert!(state.is_media_selected(m2));
    assert_eq!(state.selected_media_ids_effective(), vec![m1, m2]);

    // 2. Ctrl+Click toggle removes one item and promotes the remaining item, then toggles back.
    state.toggle_media_selected(m2);
    assert_eq!(state.selected_media_count(), 1);
    assert_eq!(state.selected_media_id, Some(m1));
    state.toggle_media_selected(m2);
    assert_eq!(state.selected_media_count(), 2);
    assert_eq!(state.selected_media_id, None);

    // 3. Multi-media drag-and-drop onto empty Timeline places both clips back-to-back at 0.0,
    //    marks both `Added`, multi-selects BOTH new clips, and records a single Undo snapshot.
    let added = state.add_media_batch_to_timeline_on_track(
        &[(m1, 0.0, 1.0), (m2, 0.0, 1.0)],
        0,
        0.0,
        false,
        "11:19:50".to_owned(),
    );
    assert_eq!(added.len(), 2);
    assert!(!state.has_media_selection());
    assert!(state.is_media_added_to_timeline(m1));
    assert!(state.is_media_added_to_timeline(m2));
    assert_eq!(state.selected_timeline_clip_ids_effective(), added);
    assert_eq!(state.timeline_clips.len(), 2);
    assert!((state.timeline_clips[0].start_secs - 0.0).abs() < 1e-6);
    assert!((state.timeline_clips[1].start_secs - 20.2).abs() < 1e-4);
    assert!((state.timeline_duration_secs() - 40.4).abs() < 1e-4);
    assert_eq!(state.timeline_undo_stack.len(), 1);

    // Single Undo reverts BOTH dropped clips cleanly.
    assert!(state.undo_timeline());
    assert!(state.timeline_clips.is_empty());
}

#[test]
fn locking_track_deselects_clips_on_that_track_only() {
    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let m1 = state.add_imported_media(
        "C:/Videos/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    let c_main = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 0, 0.0, false, "12:00:01".to_owned())
        .expect("main clip");
    let c_ov = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 1, 2.0, true, "12:00:02".to_owned())
        .expect("overlay clip");

    state.set_timeline_clip_selection(vec![c_main, c_ov]);
    assert!(state.is_timeline_clip_selected(c_main));
    assert!(state.is_timeline_clip_selected(c_ov));

    // Locking Main Track deselects only `c_main`, keeping `c_ov` selected.
    state.toggle_track_locked(0);
    assert!(state.is_track_locked(0));
    assert!(!state.is_timeline_clip_selected(c_main));
    assert!(state.is_timeline_clip_selected(c_ov));
    assert_eq!(state.selected_timeline_clip_id, Some(c_ov));

    // Locking Overlay Track 1 deselects `c_ov` as well.
    state.toggle_track_locked(1);
    assert!(state.is_track_locked(1));
    assert!(state.selected_timeline_clip_ids_effective().is_empty());
    assert_eq!(state.selected_timeline_clip_id, None);
}

#[test]
fn duplicate_media_import_deduplicates_silently_matching_capcut_10_rea() {
    assert_eq!(
        normalize_media_path_key(r"C:\Users\agung\Downloads\\1212_jernih_hd_1080p.mp4"),
        "c:/users/agung/downloads/1212_jernih_hd_1080p.mp4"
    );
    assert_eq!(
        normalize_media_path_key("c:/Users/agung/Downloads/1212_jernih_hd_1080p.mp4/"),
        "c:/users/agung/downloads/1212_jernih_hd_1080p.mp4"
    );

    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let (id1, is_new1) = state.upsert_imported_media(
        "C:/Users/agung/Downloads/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "12:48:27".to_owned(),
    );
    assert!(is_new1);
    assert_eq!(state.imported_media.len(), 1);
    assert_eq!(state.selected_media_id, Some(id1));
    assert_eq!(state.auto_saved_time.as_deref(), Some("12:48:27"));

    // Re-importing the exact same file (even with Windows backslashes & different casing)
    // must NOT create a duplicate card, keeps the existing card selected, and refreshes Auto saved.
    state.preview_time_secs = 4.5;
    let (id_dup, is_new_dup) = state.upsert_imported_media(
        r"c:\users\agung\downloads\1212_JERNIH_HD_1080P.MP4".to_owned(),
        "1212_JERNIH_HD_1080P.MP4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "12:48:33".to_owned(),
    );
    assert!(!is_new_dup);
    assert_eq!(id_dup, id1);
    assert_eq!(state.imported_media.len(), 1);
    assert_eq!(state.selected_media_id, Some(id1));
    assert!((state.preview_time_secs - 4.5).abs() < 1e-6);
    assert_eq!(state.auto_saved_time.as_deref(), Some("12:48:33"));

    // Importing a second distinct file adds card 2; re-importing card 1 re-selects card 1 without duplicating.
    let (id2, is_new2) = state.upsert_imported_media(
        "C:/Users/agung/Downloads/kalo_kamu.mp4".to_owned(),
        "kalo_kamu.mp4".to_owned(),
        MediaAssetKind::Video,
        15.0,
        1080,
        1920,
        30.0,
        "12:48:40".to_owned(),
    );
    assert!(is_new2);
    assert_ne!(id2, id1);
    assert_eq!(state.imported_media.len(), 2);
    assert_eq!(state.selected_media_id, Some(id2));

    let (id1_again, is_new_again) = state.upsert_imported_media(
        "C:/Users/agung/Downloads/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "12:48:45".to_owned(),
    );
    assert!(!is_new_again);
    assert_eq!(id1_again, id1);
    assert_eq!(state.imported_media.len(), 2);
    assert_eq!(state.selected_media_id, Some(id1));

    // Multi-file batch selection (`VECreator.dll` `0x182d890db`) selects all items in the batch.
    state.select_imported_media_batch(vec![id1, id2], "12:48:50".to_owned());
    assert_eq!(state.selected_media_count(), 2);
    assert_eq!(state.selected_media_ids_effective(), vec![id1, id2]);
}

#[test]
fn shortcut_domain_actions_split_delete_sides_deactivate_volume_cuts_paste_and_markers() {
    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let mid = state.add_imported_media(
        "C:/Videos/demo.mp4".to_owned(),
        "demo.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1080,
        1920,
        30.0,
        "13:00:00".to_owned(),
    );
    let c_main = state
        .add_media_to_timeline(mid, 0.0, 1.0, "13:00:01".to_owned())
        .unwrap();
    let c_ov = state
        .add_media_to_timeline_on_track(mid, 0.0, 0.5, 1, 4.0, true, "13:00:02".to_owned())
        .unwrap();

    // Split all (`Ctrl+Shift+B`) at 6.0s splits both Main Track (`0..20`) and Overlay (`4..14`) in 1 undo step.
    state.timeline_playhead_secs = 6.0;
    let undo_before = state.timeline_undo_stack.len();
    assert!(state.split_all_timeline_at_playhead());
    assert_eq!(state.timeline_clips.len(), 4);
    assert_eq!(state.timeline_undo_stack.len(), undo_before + 1);
    assert!(state.undo_timeline());
    assert_eq!(state.timeline_clips.len(), 2);

    // Split (`C`) without selection falls back to topmost unlocked clip under playhead (`c_ov`).
    state.clear_timeline_selection();
    state.timeline_playhead_secs = 6.0;
    assert!(state.split_timeline_at_playhead());
    assert_eq!(state.timeline_clips.len(), 3);
    assert!(state.undo_timeline());

    // Delete left (`Q`) on Main Track clip at 5.0s trims 5s and compacts Main Track to 0..15.
    state.select_single_timeline_clip(c_main);
    state.timeline_playhead_secs = 5.0;
    assert!(state.delete_left_of_playhead());
    let main_after_q = state.timeline_clips.iter().find(|c| c.id == c_main).unwrap();
    assert!((main_after_q.start_secs - 0.0).abs() < 1e-4);
    assert!((main_after_q.duration_secs() - 15.0).abs() < 1e-4);
    assert!((state.timeline_playhead_secs - 0.0).abs() < 1e-4);

    // Delete right (`W`) on Main Track clip at 10.0s trims right side to 0..10.
    state.timeline_playhead_secs = 10.0;
    assert!(state.delete_right_of_playhead());
    let main_after_w = state.timeline_clips.iter().find(|c| c.id == c_main).unwrap();
    assert!((main_after_w.duration_secs() - 10.0).abs() < 1e-4);

    // Activate/Deactivate clip (`V`) hides clip from both video and audio output cleanly.
    state.select_single_timeline_clip(c_ov);
    assert!(state.toggle_activate_selected_clips());
    assert!(state.timeline_clips.iter().find(|c| c.id == c_ov).unwrap().disabled);
    assert_eq!(state.active_visible_video_clip_at(6.0).unwrap().0.id, c_main);
    assert_eq!(state.active_audio_clips_at(6.0).len(), 1);
    assert!(state.toggle_activate_selected_clips());
    assert!(!state.timeline_clips.iter().find(|c| c.id == c_ov).unwrap().disabled);
    assert_eq!(state.active_visible_video_clip_at(6.0).unwrap().0.id, c_ov);
    assert_eq!(state.active_audio_clips_at(6.0).len(), 2);

    // Volume ±0.1dB (`Ctrl+.` / `Ctrl+,`) adjusts cleanly without floating drift.
    assert!(state.adjust_selected_clips_volume_db(0.1));
    assert!((state.timeline_clips.iter().find(|c| c.id == c_ov).unwrap().volume_db - 0.1).abs() < 1e-4);
    assert!(state.adjust_selected_clips_volume_db(-0.1));
    assert!(state.timeline_clips.iter().find(|c| c.id == c_ov).unwrap().volume_db.abs() < 1e-4);

    // Cut-point navigation (`↑` / `↓`) jumps between 0.0, 4.0, 10.0, 14.0.
    assert_eq!(state.next_cut_point_after(0.0), Some(4.0));
    assert_eq!(state.next_cut_point_after(4.0), Some(10.0));
    assert_eq!(state.prev_cut_point_before(10.0), Some(4.0));
    assert_eq!(state.prev_cut_point_before(4.0), Some(0.0));

    // Select by clip (`Shift+X`) selects both Main Track and Overlay covering 6.0s.
    state.clear_timeline_selection();
    state.timeline_playhead_secs = 6.0;
    assert!(state.select_clips_at_playhead());
    assert_eq!(state.selected_timeline_clip_ids_effective().len(), 2);

    // Copy & Paste (`Ctrl+C` / `Ctrl+V`) duplicates clip onto timeline at playhead.
    let copied = vec![state.timeline_clips.iter().find(|c| c.id == c_ov).unwrap().clone()];
    state.timeline_playhead_secs = 15.0;
    let pasted = state.paste_timeline_clips_at_playhead(&copied);
    assert_eq!(pasted.len(), 1);
    assert_eq!(state.timeline_clips.len(), 3);

    // Markers (`M`, `Alt+M`, `Shift+M`, `Alt+Shift+M`).
    state.timeline_playhead_secs = 2.0;
    state.add_timeline_marker(false);
    state.timeline_playhead_secs = 8.0;
    state.add_timeline_marker(true);
    assert_eq!(state.timeline_markers.len(), 2);
    assert_eq!(state.timeline_markers[0].color_idx, 0);
    assert_eq!(state.timeline_markers[1].color_idx, 1);
    assert_eq!(state.next_marker_after(0.0), Some(2.0));
    assert_eq!(state.next_marker_after(2.0), Some(8.0));
    assert_eq!(state.prev_marker_before(8.0), Some(2.0));
}

#[test]
fn main_track_linkage_settings_defaults_select_all_and_overlay_behavior_match_capcut_rea() {
    // 1. Exact CapCut 10.0 `GlobalLinkageSettingDialog.qml` defaults: 7/9 checked
    // (`Overlay` and `Audio` unchecked by default -> indeterminate `Select all`).
    let mut settings = MainTrackLinkageSettings::default();
    assert_eq!(settings.selected_count(), 7);
    assert!(!settings.all_selected());
    assert!(!settings.none_selected());
    assert!(settings.get(LinkageItemKind::Text));
    assert!(settings.get(LinkageItemKind::Effects));
    assert!(settings.get(LinkageItemKind::Stickers));
    assert!(settings.get(LinkageItemKind::Filters));
    assert!(settings.get(LinkageItemKind::Adjust));
    assert!(!settings.get(LinkageItemKind::Overlay));
    assert!(!settings.get(LinkageItemKind::Audio));
    assert!(settings.get(LinkageItemKind::SoundEffects));
    assert!(settings.get(LinkageItemKind::TextToSpeech));

    // Tri-state `Select all` cycle: partial (7/9) -> all (9/9) -> none (0/9) -> all (9/9).
    settings.toggle_select_all();
    assert!(settings.all_selected());
    settings.toggle_select_all();
    assert!(settings.none_selected());
    settings.toggle_select_all();
    assert!(settings.all_selected());

    // 2. Functional overlay linkage on move & delete when `linkage && linkage_settings.overlay`.
    let mut state = EditorWorkspaceState::new_project("LinkTest", "C:/Drafts");
    let mid = state.add_imported_media(
        "C:/Videos/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "17:20:00".to_owned(),
    );
    let m1 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 0, 0.0, false, "17:20:01".to_owned())
        .unwrap();
    let m2 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 0, 10.0, false, "17:20:02".to_owned())
        .unwrap();
    let ov1 = state
        .add_media_to_timeline_on_track(mid, 0.0, 0.4, 1, 2.0, true, "17:20:03".to_owned())
        .unwrap();
    let ov2 = state
        .add_media_to_timeline_on_track(mid, 0.0, 0.4, 1, 13.0, false, "17:20:04".to_owned())
        .unwrap();

    // With default `overlay = false`, reordering m1 after m2 leaves ov1 & ov2 stationary.
    assert!(!state.timeline.linkage_settings.overlay);
    assert!(state.move_timeline_clip(m1, 0, 18.0, false));
    assert!((state.timeline_clips.iter().find(|c| c.id == ov1).unwrap().start_secs - 2.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov2).unwrap().start_secs - 13.0).abs() < 1e-4);
    // Move m1 back to start (`0..10`), m2 to `10..20`.
    assert!(state.move_timeline_clip(m1, 0, 0.0, false));

    // Turn on `Overlay` linkage: moving m1 after m2 shifts ov1 (+10s -> 12.0) and ov2 (-10s -> 3.0)!
    state.timeline.linkage = true;
    state.timeline.linkage_settings.overlay = true;
    assert!(state.move_timeline_clip(m1, 0, 18.0, false));
    assert!((state.timeline_clips.iter().find(|c| c.id == ov1).unwrap().start_secs - 12.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov2).unwrap().start_secs - 3.0).abs() < 1e-4);

    // Deleting m2 (now at `0..10`) deletes linked ov2 (at `3.0`) AND ripples m1 (`10->0`) + ov1 (`12->2`)!
    state.select_single_timeline_clip(m2);
    assert!(state.delete_selected_timeline_clip());
    assert!(state.timeline_clips.iter().all(|c| c.id != m2 && c.id != ov2));
    assert!((state.timeline_clips.iter().find(|c| c.id == m1).unwrap().start_secs - 0.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov1).unwrap().start_secs - 2.0).abs() < 1e-4);
}

#[test]
fn right_toolbar_magnet_lock_gap_close_trim_linkage_zoom_fit_and_voiceover_work() {
    let mut state = EditorWorkspaceState::new_project("RightTbAudit", "C:/Projects");
    let mid = state.add_imported_media(
        "C:/Videos/sample.mp4".to_owned(),
        "sample.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "18:10:00".to_owned(),
    );
    let m1 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 0, 0.0, false, "18:10:01".to_owned())
        .unwrap();
    let m2 = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 0, 10.0, false, "18:10:02".to_owned())
        .unwrap();
    let ov2 = state
        .add_media_to_timeline_on_track(mid, 0.0, 0.3, 1, 12.0, true, "18:10:03".to_owned())
        .unwrap();

    // 1. Locked Main Track blocks toggling Main track magnet with exact CapCut 10.0 toast message.
    state.toggle_track_locked(0);
    assert_eq!(
        state.toggle_main_track_magnet(),
        Err("Main track is locked. Couldn't turn off main track magnet.")
    );
    assert!(state.timeline.main_track_magnet);
    state.toggle_track_locked(0);

    // 2. Turning magnet OFF -> moving m2 to leave a 5s gap -> turning magnet back ON closes gap
    //    AND shifts linked overlay ov2 by the exact -5s delta!
    assert_eq!(state.toggle_main_track_magnet(), Ok(false));
    assert!(state.move_timeline_clip(m2, 0, 15.0, false));
    assert!((state.timeline_clips.iter().find(|c| c.id == m2).unwrap().start_secs - 15.0).abs() < 1e-4);
    state.timeline_clips.iter_mut().find(|c| c.id == ov2).unwrap().start_secs = 17.0;
    state.timeline.linkage = true;
    state.timeline.linkage_settings.overlay = true;
    assert_eq!(state.toggle_main_track_magnet(), Ok(true));
    assert!((state.timeline_clips.iter().find(|c| c.id == m2).unwrap().start_secs - 10.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov2).unwrap().start_secs - 12.0).abs() < 1e-4);

    // 3. Trimming m1's right edge shorter by 4s compacts m2 (`10 -> 6`) and linked ov2 (`12 -> 8`).
    assert!(state.trim_timeline_clip(m1, false, -4.0));
    assert!((state.timeline_clips.iter().find(|c| c.id == m2).unwrap().start_secs - 6.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov2).unwrap().start_secs - 8.0).abs() < 1e-4);

    // 4. Delete right (W) inside m1 ripples m2 and linked ov2 cleanly.
    state.timeline_playhead_secs = 3.0;
    state.select_single_timeline_clip(m1);
    assert!(state.delete_right_of_playhead());
    assert!((state.timeline_clips.iter().find(|c| c.id == m2).unwrap().start_secs - 3.0).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == ov2).unwrap().start_secs - 5.0).abs() < 1e-4);

    // 5. Dynamic `zoom_fit_to_viewport` computes lower zoom for long timelines and higher for short ones.
    let z_short = TimelineToolState::compute_zoom_fit_level(5.0, 900.0, 14.0);
    let z_long = TimelineToolState::compute_zoom_fit_level(180.0, 900.0, 14.0);
    assert!(z_short > z_long);
    state.zoom_fit_to_viewport(900.0, 14.0);
    let expected_z = TimelineToolState::compute_zoom_fit_level(state.timeline_duration_secs(), 900.0, 14.0);
    assert!((state.timeline.zoom_level - expected_z).abs() < 1e-5);

    // 6. Recorded Voiceover `.wav` lands cleanly on a non-overlapping track as `MediaAssetKind::Audio`.
    let (vo_mid, vo_cid) = state
        .add_recorded_voiceover(
            "C:/Projects/voiceover_001.wav".to_owned(),
            "voiceover_001.wav".to_owned(),
            4.5,
            5.0,
            "18:10:10".to_owned(),
        )
        .expect("voiceover added");
    let vo_asset = state.media_by_id(vo_mid).unwrap();
    assert_eq!(vo_asset.kind, MediaAssetKind::Audio);
    let vo_clip = state.timeline_clips.iter().find(|c| c.id == vo_cid).unwrap();
    assert!(is_audio_track_index(vo_clip.track_index));
    assert!((vo_clip.start_secs - 5.0).abs() < 1e-4);
    // Dedicated Audio track below Main Track (`AUDIO_TRACK_INDEX_BASE + 0`), independent of video overlays!
    assert_eq!(vo_clip.track_index, audio_track_index(0));
    assert_eq!(state.audio_track_count(), 1);
}

#[test]
fn left_toolbar_quick_actions_and_marker_toggle_match_capcut_10_rea() {
    let mut state = EditorWorkspaceState::new_project("LeftTb10", "C:/Projects");
    let vid = state.add_imported_media(
        "C:/Videos/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        9.0,
        1920,
        1080,
        30.0,
        "19:00:00".to_owned(),
    );
    let c1 = state
        .add_media_to_timeline(vid, 0.0, 1.0, "19:00:01".to_owned())
        .expect("video clip placed");
    assert_eq!(state.selected_timeline_clip_kind(), Some(MediaAssetKind::Video));

    // 1. Marker toggle adds at playhead and deletes when playhead sits on marker (`marker_delete.svg`).
    state.timeline_playhead_secs = 2.0;
    assert!(!state.has_timeline_marker_at_playhead());
    assert!(state.toggle_timeline_marker_at_playhead());
    assert!(state.has_timeline_marker_at_playhead());
    assert_eq!(state.timeline_markers.len(), 1);
    assert!(!state.toggle_timeline_marker_at_playhead());
    assert!(!state.has_timeline_marker_at_playhead());
    assert!(state.timeline_markers.is_empty());

    // 2. Mirror & Rotate +90° (undoable, exact CapCut 10.1 `VECreator.dll` `0x18290779f`:
    // accumulates `0 -> 90 -> 180 -> 270 -> 360` without `-180..180` wrap).
    assert!(state.mirror_selected_timeline_clip());
    assert!(state.selected_timeline_clip().unwrap().quick_tools.mirror_h);
    assert!(state.rotate_selected_timeline_clip_90());
    assert!((state.selected_timeline_clip().unwrap().transform.rotate_deg - 90.0).abs() < 1e-4);
    assert!(state.rotate_selected_timeline_clip_90());
    assert!((state.selected_timeline_clip().unwrap().transform.rotate_deg - 180.0).abs() < 1e-4);
    assert!(state.rotate_selected_timeline_clip_90());
    assert!((state.selected_timeline_clip().unwrap().transform.rotate_deg - 270.0).abs() < 1e-4);
    assert!(state.undo_timeline());
    assert!((state.selected_timeline_clip().unwrap().transform.rotate_deg - 180.0).abs() < 1e-4);

    // 3. Reverse toggle.
    assert!(state.toggle_reverse_selected_timeline_clip());
    assert!(state.selected_timeline_clip().unwrap().quick_tools.reversed);

    // 4. Extract audio detaches audio onto dedicated Audio track below Main Track, silences source video audio, and classifies detached clip as Audio.
    assert_eq!(state.extract_or_restore_audio_selected_clip(), Some(true));
    let src_clip = state.timeline_clips.iter().find(|c| c.id == c1).unwrap().clone();
    assert!(src_clip.quick_tools.audio_extracted);
    let audio_id = src_clip
        .quick_tools
        .extracted_audio_clip_id
        .expect("detached audio clip id");
    let audio_clip = state.timeline_clips.iter().find(|c| c.id == audio_id).unwrap();
    assert_eq!(state.effective_clip_kind(audio_clip), Some(MediaAssetKind::Audio));
    assert_eq!(audio_clip.track_index, audio_track_index(0));
    // Active audio at t=1.0 should come ONLY from the extracted audio clip (not doubled with source video).
    let audible = state.active_audio_clips_at(1.0);
    assert_eq!(audible.len(), 1);
    assert_eq!(audible[0].0.id, audio_id);
    // Visual output at t=1.0 still comes from the video clip (extracted audio never steals video!).
    assert_eq!(state.active_visible_video_clip_at(1.0).unwrap().0.id, c1);
    // Restoring audio removes companion clip and un-extracts video clip.
    state.select_single_timeline_clip(c1);
    assert_eq!(state.extract_or_restore_audio_selected_clip(), Some(false));
    assert_eq!(state.timeline_clips.len(), 1);
    assert!(!state.timeline_clips[0].quick_tools.audio_extracted);

    // 5. Freeze inserts a 3.0s frozen segment in the middle of the clip and compacts Main Track.
    state.timeline_playhead_secs = 3.0;
    state.select_single_timeline_clip(c1);
    assert!(state.freeze_selected_timeline_clip_at_playhead());
    assert_eq!(state.timeline_clips.len(), 3);
    assert!((state.timeline_duration_secs() - 12.0).abs() < 1e-4);
    let frozen = state.selected_timeline_clip().unwrap();
    assert!(frozen.quick_tools.frozen_frame_secs.is_some());
    assert!((frozen.duration_secs() - 3.0).abs() < 1e-4);
}

#[test]
fn capcut_10_split_at_cursor_time_and_directional_select_match_rea() {
    let mut state = EditorWorkspaceState::new_project("SelectSplitRea", "C:/Projects");
    let vid = state.add_imported_media(
        "C:/Videos/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1920,
        1080,
        30.0,
        "19:10:00".to_owned(),
    );
    let c1 = state
        .add_media_to_timeline(vid, 0.0, 1.0, "19:10:01".to_owned())
        .expect("main clip");
    // Clear selection & place playhead at 1.25s (matching CapCut frame_10 -> frame_12).
    state.clear_timeline_selection();
    state.timeline_playhead_secs = 1.25;

    // 1. Click-split at cursor time 4.0s keeps playhead stationary at 1.25s and preserves empty selection.
    assert!(state.split_timeline_clip_at_time(c1, 4.0));
    assert_eq!(state.timeline_clips.len(), 2);
    assert!((state.timeline_playhead_secs - 1.25).abs() < 1e-6);
    assert!(state.selected_timeline_clip_ids_effective().is_empty());
    let right_id = state.timeline_clips[1].id;
    assert!((state.timeline_clips[0].end_secs() - 4.0).abs() < 1e-6);
    assert!((state.timeline_clips[1].start_secs - 4.0).abs() < 1e-6);

    // 2. Splitting an unselected left clip while right clip is selected preserves right clip selection!
    state.select_single_timeline_clip(right_id);
    state.timeline_playhead_secs = 8.6;
    assert!(state.split_timeline_clip_at_time(c1, 2.0));
    assert_eq!(state.timeline_clips.len(), 3);
    assert!((state.timeline_playhead_secs - 8.6).abs() < 1e-6);
    assert_eq!(state.selected_timeline_clip_ids_effective(), vec![right_id]);
    let mid_id = state.timeline_clips[1].id;

    // 3. Rejects too-close-to-edge splits and locked-track splits.
    assert!(!state.split_timeline_clip_at_time(c1, 0.02));
    state.toggle_track_locked(0);
    assert!(!state.split_timeline_clip_at_time(c1, 1.0));
    state.toggle_track_locked(0);

    // Add an overlay clip on track 1 spanning [3.0 .. 10.0] to verify multi-track directional select.
    let ov_id = state
        .add_media_to_timeline_on_track(vid, 0.0, 0.35, 1, 3.0, false, "19:10:02".to_owned())
        .expect("overlay clip");

    // 4. `Select leftward` (`[`, `selectForwardSegments`): `start_secs < cursor_time` across all unlocked tracks.
    // At t = 3.5s: c1 [0..2], mid [2..4], ov [3..10] all have start < 3.5; right [4..20] does not.
    let left_hits = state.select_timeline_clips_leftward(3.5);
    assert_eq!(left_hits, vec![c1, mid_id, ov_id]);
    assert_eq!(state.selected_timeline_clip_ids_effective(), vec![c1, mid_id, ov_id]);

    // At t = 1.5s: only c1 [0..2] has start < 1.5.
    let left_one = state.select_timeline_clips_leftward(1.5);
    assert_eq!(left_one, vec![c1]);

    // 5. `Select rightward` (`]`, `selectBackwardSegments`): `end_secs() > cursor_time` across all unlocked tracks.
    // At t = 3.5s: mid [2..4], right [4..20], ov [3..10] all have end > 3.5; c1 [0..2] does not.
    let right_hits = state.select_timeline_clips_rightward(3.5);
    assert_eq!(right_hits, vec![mid_id, right_id, ov_id]);

    // Locked overlay track is excluded from both leftward and rightward selection.
    state.toggle_track_locked(1);
    assert_eq!(state.select_timeline_clips_rightward(3.5), vec![mid_id, right_id]);
    assert_eq!(state.select_timeline_clips_leftward(3.5), vec![c1, mid_id]);
    state.toggle_track_locked(1);

    // 6. Group horizontal shift moves rightward selection cleanly without overlapping c1 [0..2].
    assert!(state.shift_timeline_clips_horizontally(&[mid_id, right_id, ov_id], 1.5));
    let mid_after = state.timeline_clips.iter().find(|c| c.id == mid_id).unwrap();
    let right_after = state.timeline_clips.iter().find(|c| c.id == right_id).unwrap();
    assert!((mid_after.start_secs - 3.5).abs() < 1e-6);
    assert!((right_after.start_secs - 5.5).abs() < 1e-6);
    // Shifting left by -5.0 clamps cleanly at c1's end (2.0s) so mid never overlaps c1!
    assert!(state.shift_timeline_clips_horizontally(&[mid_id, right_id, ov_id], -5.0));
    let mid_clamped = state.timeline_clips.iter().find(|c| c.id == mid_id).unwrap();
    assert!((mid_clamped.start_secs - 2.0).abs() < 1e-6);

    // 7. CapCut 10.0 multi-clip group drag with Main Track Magnet ON (`hi_05 -> hi_08`):
    //    dragging trailing `[mid_id, right_id]` rightward shows compacted dark-gray placeholders
    //    right after `c1` (`2.0..4.0` and `4.0..20.0`), and dropping snaps back with ZERO gap!
    state.timeline.main_track_magnet = true;
    let ph = state.preview_group_drag_placeholders(&[mid_id, right_id], 5.0);
    assert_eq!(ph.len(), 2);
    assert_eq!(ph[0].0, 0);
    assert!((ph[0].1 - 2.0).abs() < 1e-6);
    assert!((ph[0].2 - 4.0).abs() < 1e-6);
    assert!((ph[1].1 - 4.0).abs() < 1e-6);
    assert!((ph[1].2 - 20.0).abs() < 1e-6);
    // Dropping past end with magnet ON produces no gap & no redundant undo entry.
    assert!(!state.commit_group_drag_horizontally(&[mid_id, right_id], 5.0));
    // Dragging `[mid_id, right_id]` left past `c1`'s midpoint (`1.0s`) reorders them BEFORE `c1` with 0 gap!
    assert!(state.commit_group_drag_horizontally(&[mid_id, right_id], -2.0));
    assert_eq!(state.timeline_clips[0].id, mid_id);
    assert!((state.timeline_clips[0].start_secs - 0.0).abs() < 1e-6);
    assert_eq!(state.timeline_clips[1].id, right_id);
    assert!((state.timeline_clips[1].start_secs - 2.0).abs() < 1e-6);
    assert_eq!(state.timeline_clips[2].id, c1);
    assert!((state.timeline_clips[2].start_secs - 18.0).abs() < 1e-6);

    // 8. Multi-clip trim (`multi_cutRight.svg`) trims all selected unlocked clips together.
    state.set_timeline_clip_selection(vec![mid_id, c1]);
    let mid_dur_before = state.timeline_clips[0].duration_secs();
    let c1_dur_before = state.timeline_clips[2].duration_secs();
    assert!(state.trim_selected_timeline_clips(mid_id, false, -0.5));
    assert!((state.timeline_clips.iter().find(|c| c.id == mid_id).unwrap().duration_secs() - (mid_dur_before - 0.5)).abs() < 1e-4);
    assert!((state.timeline_clips.iter().find(|c| c.id == c1).unwrap().duration_secs() - (c1_dur_before - 0.5)).abs() < 1e-4);

    // 9. CapCut 10.0 `Split (B)` on a SELECTED overlay clip advances selection to its right piece
    //    (`media_1797166246972_188006fc.mp4` `split_10_12.png`), while splitting an unselected clip
    //    leaves selection untouched (`frame_20..22`).
    state.select_single_timeline_clip(ov_id);
    let ov_start = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap().start_secs;
    assert!(state.split_timeline_clip_at_time(ov_id, ov_start + 2.5));
    let ov_right_id = state.selected_timeline_clip_id.expect("right piece selected");
    assert_ne!(ov_right_id, ov_id);
    assert_eq!(state.selected_timeline_clip_ids_effective(), vec![ov_right_id]);
    // Split again to get 3 overlay clips on Track 1 (`[ov_id, ov_right_id, ov_third_id]`).
    assert!(state.split_timeline_clip_at_time(ov_right_id, ov_start + 4.5));
    let ov_third_id = state.selected_timeline_clip_id.expect("third piece selected");

    // 10. 2D multi-clip group move on Overlay Track (`media_1797166246972_188006fc.mp4` `sheet_seg3`):
    //     - Shifting all 3 overlay clips right by +3.5s on Track 1 moves all 3 rigidly.
    let group3 = vec![ov_id, ov_right_id, ov_third_id];
    state.set_timeline_clip_selection(group3.clone());
    assert!(state.move_timeline_clips_group(&group3, ov_third_id, 1, 3.5, false));
    state.finish_clip_move_cleanup();
    let g0 = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap();
    let g1 = state.timeline_clips.iter().find(|c| c.id == ov_right_id).unwrap();
    let g2 = state.timeline_clips.iter().find(|c| c.id == ov_third_id).unwrap();
    assert_eq!((g0.track_index, g1.track_index, g2.track_index), (1, 1, 1));
    assert!((g0.start_secs - (ov_start + 3.5)).abs() < 1e-4);
    assert!((g1.start_secs - (ov_start + 6.0)).abs() < 1e-4);
    assert!((g2.start_secs - (ov_start + 8.0)).abs() < 1e-4);
    //     - Dragging all 3 left past `00:00` and releasing above Track 1 (`insert_new_track=true`)
    //       clamps leftmost clip cleanly to `0.0` and prunes the emptied Track 1 cleanly (`left_seg3`).
    assert!(state.move_timeline_clips_group(&group3, ov_third_id, 2, -20.0, true));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 1);
    let g0 = state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap();
    let g1 = state.timeline_clips.iter().find(|c| c.id == ov_right_id).unwrap();
    let g2 = state.timeline_clips.iter().find(|c| c.id == ov_third_id).unwrap();
    assert_eq!((g0.track_index, g1.track_index, g2.track_index), (1, 1, 1));
    assert!(g0.start_secs.abs() < 1e-4);
    assert!((g1.start_secs - 2.5).abs() < 1e-4);
    assert!((g2.start_secs - 4.5).abs() < 1e-4);
    //     - Moving a 2-clip subset `[ov_right_id, ov_third_id]` UP onto a newly inserted Track 2
    //       keeps `ov_id` on Track 1 and places both moved clips cleanly on Track 2!
    let group2 = vec![ov_right_id, ov_third_id];
    assert!(state.move_timeline_clips_group(&group2, ov_third_id, 2, 1.0, true));
    state.finish_clip_move_cleanup();
    assert_eq!(state.overlay_track_count(), 2);
    assert_eq!(state.timeline_clips.iter().find(|c| c.id == ov_id).unwrap().track_index, 1);
    assert_eq!(state.timeline_clips.iter().find(|c| c.id == ov_right_id).unwrap().track_index, 2);
    assert_eq!(state.timeline_clips.iter().find(|c| c.id == ov_third_id).unwrap().track_index, 2);
}

#[test]
fn text_tab_tree_defaults_and_navigation_match_capcut_10() {
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");

    // CapCut 10.0 `NewTextInspector.qml`: 6 visible top-level rows (`Generate AI font` hidden
    // per user preference), `Add text` active by default, and `Yours` shows only `Favorites`.
    let labels: Vec<&str> = TextTreeGroup::VISIBLE.iter().map(|g| g.label()).collect();
    assert_eq!(
        labels,
        vec![
            "Add text",
            "Yours",
            "Text effects",
            "Text template",
            "Auto captions",
            "Local captions",
        ]
    );
    assert!(!TextTreeGroup::AddText.has_children());
    assert!(TextTreeGroup::Yours.has_children());
    let yours_labels: Vec<&str> = TextTreeGroup::Yours
        .children()
        .iter()
        .map(|c| c.label())
        .collect();
    assert_eq!(yours_labels, vec!["Favorites"]);
    assert!(TextTreeGroup::TextEffects.has_children());
    assert!(TextTreeGroup::TextTemplate.has_children());
    assert!(!TextTreeGroup::AutoCaptions.has_children());
    assert!(!TextTreeGroup::LocalCaptions.has_children());
    assert!(!TextTreeGroup::GenerateAiFont.has_children());

    assert_eq!(state.selected_text_nav, TextTreeSelection::AddText);
    assert!(state.is_text_group_active(TextTreeGroup::AddText));
    for g in TextTreeGroup::ALL {
        assert!(!state.is_text_group_expanded(g));
    }

    // Clicking expandable group `Yours` expands it and activates its first child (`Favorites`).
    state.click_text_group(TextTreeGroup::Yours);
    assert!(state.is_text_group_expanded(TextTreeGroup::Yours));
    assert_eq!(
        state.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites)
    );
    assert!(state.is_text_group_active(TextTreeGroup::Yours));

    // Removed `Yours` children (`Presets`, `AI fonts`) are ignored; selecting a visible child updates active selection.
    state.select_text_child(TextTreeGroup::Yours, TextTreeChild::MyPresets);
    assert_eq!(
        state.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites)
    );
    state.select_text_child(TextTreeGroup::TextEffects, TextTreeChild::EffectsBasic);
    assert_eq!(
        state.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::TextEffects, TextTreeChild::EffectsBasic)
    );

    // Clicking leaf items `Auto captions` / `Local captions` / `Add text` switches directly without expanding.
    state.click_text_group(TextTreeGroup::AutoCaptions);
    assert_eq!(state.selected_text_nav, TextTreeSelection::AutoCaptions);
    assert!(!state.is_text_group_expanded(TextTreeGroup::AutoCaptions));

    state.click_text_group(TextTreeGroup::LocalCaptions);
    assert_eq!(state.selected_text_nav, TextTreeSelection::LocalCaptions);

    state.click_text_group(TextTreeGroup::GenerateAiFont);
    assert_eq!(state.selected_text_nav, TextTreeSelection::GenerateAiFont);
    assert!(!state.is_text_group_expanded(TextTreeGroup::GenerateAiFont));

    state.click_text_group(TextTreeGroup::AddText);
    assert_eq!(state.selected_text_nav, TextTreeSelection::AddText);
}

#[test]
fn caption_clips_apply_delete_current_srt_roundtrip_and_parsers_work() {
    use crate::{format_captions_as_srt, format_captions_as_txt, parse_subtitle_file_content, CaptionClip};

    let mut state = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let first = vec![CaptionClip {
        id: 0,
        lane_index: 0,
        start_secs: 0.5,
        end_secs: 2.0,
        text: "Hello world".to_owned(),
        bilingual_text: Some("Halo dunia".to_owned()),
        filler_words: vec![],
        filler_word_indices: vec![],
        spoken_language: "English".to_owned(),
        hidden: false,
        ..CaptionClip::default()
    }];
    assert_eq!(state.apply_generated_captions(first, false), 1);
    assert_eq!(state.active_captions_at(1.0).len(), 1);
    // CapCut end-of-timeline hold: exact end `t == total == 2.0s` keeps the final caption visible,
    // while timestamps strictly past the end (`2.5s`) return empty.
    assert_eq!(state.active_captions_at(2.0).len(), 1);
    assert_eq!(state.active_captions_at(2.5).len(), 0);
    assert!((state.timeline_duration_secs() - 2.0).abs() < 1e-6);

    // Non-clearing regeneration stacks overlapping captions on lane 1; clearing replaces lane 0.
    let second = vec![CaptionClip {
        id: 0,
        lane_index: 0,
        start_secs: 0.8,
        end_secs: 2.5,
        text: "Second pass".to_owned(),
        bilingual_text: None,
        filler_words: vec!["um".to_owned()],
        filler_word_indices: vec![],
        spoken_language: "Auto detect".to_owned(),
        hidden: false,
        ..CaptionClip::default()
    }];
    assert_eq!(state.apply_generated_captions(second.clone(), false), 1);
    assert_eq!(state.caption_clips.len(), 2);
    assert_eq!(state.caption_clips[1].lane_index, 1);

    assert_eq!(state.apply_generated_captions(second, true), 1);
    assert_eq!(state.caption_clips.len(), 1);
    assert_eq!(state.caption_clips[0].lane_index, 0);

    // SRT / LRC / ASS parsing and SRT/TXT formatting round-trip.
    let srt = format_captions_as_srt(&state.caption_clips);
    assert!(srt.contains("00:00:00,800 --> 00:00:02,500"));
    assert!(srt.contains("Second pass"));
    assert_eq!(format_captions_as_txt(&state.caption_clips), "Second pass\n");

    let parsed_srt = parse_subtitle_file_content("srt", &srt);
    assert_eq!(parsed_srt.len(), 1);
    assert_eq!(parsed_srt[0].text, "Second pass");

    let parsed_lrc = parse_subtitle_file_content("lrc", "[00:01.50]First line\n[00:03.20]Second line\n");
    assert_eq!(parsed_lrc.len(), 2);
    assert_eq!(parsed_lrc[0].text, "First line");

    let parsed_ass = parse_subtitle_file_content(
        "ass",
        "Dialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,{\\i1}Styled caption\\NLine two\n",
    );
    assert_eq!(parsed_ass.len(), 1);
    assert_eq!(parsed_ass[0].text, "Styled caption");
    assert_eq!(parsed_ass[0].bilingual_text.as_deref(), Some("Line two"));
}

#[test]
fn transform_single_and_multi_clip_alignment_and_distribution_match_capcut_rea() {
    use capcut_core::editor::SegmentAlignment;

    let mut state = EditorWorkspaceState::new_project("1214", "C:/Drafts");
    // 1920x1080 landscape canvas (`Original` uses first clip's 1920x1080 dims).
    let m1 = state.add_imported_media(
        "C:/Videos/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "08:00:00".to_owned(),
    );
    let c1 = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 0, 0.0, false, "08:00:01".to_owned())
        .expect("c1");

    // 1. Single clip scaled to 50% (960x540 on 1920x1080 canvas):
    //    Align Left -> pos_x = -960 + 480 = -480; Align Right -> +480;
    //    Align Top (Y-up!) -> +540 - 270 = +270; Align Bottom -> -270;
    //    Align Center / Middle -> 0.
    assert!(state.apply_transform_scale(TransformScaleAxis::ScaleOrWidth, 50.0, true));
    assert!(state.apply_segment_alignment(SegmentAlignment::Left));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_x - (-480.0)).abs() < 1e-3);
    assert!(state.apply_segment_alignment(SegmentAlignment::Right));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_x - 480.0).abs() < 1e-3);
    assert!(state.apply_segment_alignment(SegmentAlignment::Top));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_y - 270.0).abs() < 1e-3);
    assert!(state.apply_segment_alignment(SegmentAlignment::Bottom));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_y - (-270.0)).abs() < 1e-3);
    assert!(state.apply_segment_alignment(SegmentAlignment::HorizontalCenter));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_x - 0.0).abs() < 1e-3);
    assert!(state.apply_segment_alignment(SegmentAlignment::VerticalCenter));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_y - 0.0).abs() < 1e-3);

    // Rotated 90°: 960x540 becomes 540x960 AABB -> Align Left puts center at -960 + 270 = -690;
    // Align Top puts center at +540 - 480 = +60!
    assert!(state.apply_transform_rotate(90.0, true));
    assert!(state.apply_segment_alignment(SegmentAlignment::Left));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_x - (-690.0)).abs() < 1e-2);
    assert!(state.apply_segment_alignment(SegmentAlignment::Top));
    assert!((state.selected_timeline_clip().unwrap().transform.pos_y - 60.0).abs() < 1e-2);

    // Distribute H/V requires >= 3 clips (`0x1835def27`).
    assert!(!state.apply_segment_alignment(SegmentAlignment::DistributeHorizontally));
    assert!(!state.apply_segment_alignment(SegmentAlignment::DistributeVertically));

    // 2. Multi-clip (3 clips of 20% scale => 384x216 each):
    //    Place at x = -500, -100, +500; y = -300, -100, +300 -> Distribute H/V centers middle clip at 0!
    assert!(state.reset_transform_all());
    let c2 = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 1, 0.0, true, "08:00:02".to_owned())
        .expect("c2");
    let c3 = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 2, 0.0, true, "08:00:03".to_owned())
        .expect("c3");
    state.set_timeline_clip_selection(vec![c1, c2, c3]);
    assert!(state.apply_transform_scale(TransformScaleAxis::ScaleOrWidth, 20.0, true));
    for (id, px, py) in [(c1, -500.0, -300.0), (c2, -100.0, -100.0), (c3, 500.0, 300.0)] {
        let clip = state.timeline_clips.iter_mut().find(|c| c.id == id).unwrap();
        clip.transform.pos_x = px;
        clip.transform.pos_y = py;
    }
    let summary = state.transform_inspector_summary().expect("summary");
    assert!(summary.multi_select);
    assert!(summary.can_distribute);
    assert!(summary.pos_x.is_mix);
    assert!(summary.pos_y.is_mix);
    assert!(!summary.scale_x.is_mix);

    assert!(state.apply_segment_alignment(SegmentAlignment::DistributeHorizontally));
    let x1 = state.timeline_clips.iter().find(|c| c.id == c1).unwrap().transform.pos_x;
    let x2 = state.timeline_clips.iter().find(|c| c.id == c2).unwrap().transform.pos_x;
    let x3 = state.timeline_clips.iter().find(|c| c.id == c3).unwrap().transform.pos_x;
    assert!((x1 - (-500.0)).abs() < 1e-2);
    assert!((x2 - 0.0).abs() < 1e-2);
    assert!((x3 - 500.0).abs() < 1e-2);

    assert!(state.apply_segment_alignment(SegmentAlignment::DistributeVertically));
    let y1 = state.timeline_clips.iter().find(|c| c.id == c1).unwrap().transform.pos_y;
    let y2 = state.timeline_clips.iter().find(|c| c.id == c2).unwrap().transform.pos_y;
    let y3 = state.timeline_clips.iter().find(|c| c.id == c3).unwrap().transform.pos_y;
    assert!((y1 - (-300.0)).abs() < 1e-2);
    assert!((y2 - 0.0).abs() < 1e-2);
    assert!((y3 - 300.0).abs() < 1e-2);

    // Multi-clip Align Left aligns all 3 clips to the leftmost clip's left edge (all centers -> -500).
    assert!(state.apply_segment_alignment(SegmentAlignment::Left));
    for id in [c1, c2, c3] {
        let px = state.timeline_clips.iter().find(|c| c.id == id).unwrap().transform.pos_x;
        assert!((px - (-500.0)).abs() < 1e-2);
    }

    // Undo restores the pre-align positions cleanly.
    assert!(state.undo_timeline());
    let x3_after_undo = state.timeline_clips.iter().find(|c| c.id == c3).unwrap().transform.pos_x;
    assert!((x3_after_undo - 500.0).abs() < 1e-2);
}

#[test]
fn transform_keyframes_interpolation_jump_auto_keyframe_split_and_reset() {
    use capcut_core::editor::TransformKeyframeGroup;

    let mut state = EditorWorkspaceState::new_project("1214", "C:/Drafts");
    let m1 = state.add_imported_media(
        "C:/Videos/kf.mp4".to_owned(),
        "kf.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "08:05:00".to_owned(),
    );
    let c1 = state
        .add_media_to_timeline_on_track(m1, 0.0, 1.0, 0, 0.0, false, "08:05:01".to_owned())
        .expect("c1");
    state.select_single_timeline_clip(c1);

    // Add Scale keyframe at t=1.0s (100%) and edit Scale at t=5.0s -> auto-keyframes 200%!
    state.timeline_playhead_secs = 1.0;
    assert_eq!(
        state.toggle_transform_keyframe(TransformKeyframeGroup::ScaleUniform),
        Some(true)
    );
    state.timeline_playhead_secs = 5.0;
    assert!(state.apply_transform_scale(TransformScaleAxis::ScaleOrWidth, 200.0, true));

    // Midpoint t=3.0s interpolates linearly to 150%!
    state.timeline_playhead_secs = 3.0;
    let mid = state.transform_inspector_summary().expect("mid summary");
    assert!((mid.scale_x.value - 150.0).abs() < 1e-2);
    assert!(!mid.kf_scale_x.at_keyframe);
    assert!(mid.kf_scale_x.has_prev);
    assert!(mid.kf_scale_x.has_next);

    // Jump `<` to 1.0s, then `>` to 5.0s.
    assert!((state.jump_to_transform_keyframe(TransformKeyframeGroup::ScaleUniform, false).unwrap() - 1.0).abs() < 1e-4);
    assert!(state.transform_inspector_summary().unwrap().kf_scale_x.at_keyframe);
    assert!((state.jump_to_transform_keyframe(TransformKeyframeGroup::ScaleUniform, true).unwrap() - 5.0).abs() < 1e-4);
    assert!((state.transform_inspector_summary().unwrap().scale_x.value - 200.0).abs() < 1e-2);

    // Double-click Scale reset sets value at t=5.0s back to 100%, keeping t=1.0s keyframe intact.
    assert!(state.reset_transform_scale(TransformScaleAxis::ScaleOrWidth));
    assert!((state.transform_inspector_summary().unwrap().scale_x.value - 100.0).abs() < 1e-2);
    assert!(state.undo_timeline());
    assert!((state.transform_inspector_summary().unwrap().scale_x.value - 200.0).abs() < 1e-2);

    // Splitting clip at t=3.0s preserves 1.0s keyframe on left clip and shifts 5.0s keyframe -> 2.0s on right clip!
    state.timeline_playhead_secs = 3.0;
    assert!(state.split_selected_timeline_clip());
    assert_eq!(state.timeline_clips.len(), 2);
    assert_eq!(state.timeline_clips[0].transform_keyframes.scale_x.len(), 1);
    assert!((state.timeline_clips[0].transform_keyframes.scale_x[0].offset_secs - 1.0).abs() < 1e-4);
    assert_eq!(state.timeline_clips[1].transform_keyframes.scale_x.len(), 1);
    assert!((state.timeline_clips[1].transform_keyframes.scale_x[0].offset_secs - 2.0).abs() < 1e-4);

    // Header Reset clears values AND removes keyframes on the selected clip.
    assert!(state.reset_transform_all());
    assert!(state.selected_timeline_clip().unwrap().transform_keyframes.is_empty());

    // Multi-clip mixed Uniform scale produces `PartiallyChecked`.
    state.timeline_clips[0].transform.uniform_scale = true;
    state.timeline_clips[1].transform.uniform_scale = false;
    state.set_timeline_clip_selection(vec![state.timeline_clips[0].id, state.timeline_clips[1].id]);
    assert_eq!(
        state.transform_inspector_summary().unwrap().uniform_state,
        UniformScaleCheckState::PartiallyChecked
    );
    assert!(state.set_transform_uniform_scale(true));
    assert_eq!(
        state.transform_inspector_summary().unwrap().uniform_state,
        UniformScaleCheckState::Checked
    );
}

#[test]
fn media_context_rename_delete_relink_new_timeline_and_multicam_match_capcut_10_rea() {
    assert_eq!(
        split_media_file_stem_and_ext("1212_jernih_hd_1080p.mp4"),
        ("1212_jernih_hd_1080p", ".mp4")
    );
    assert_eq!(split_media_file_stem_and_ext("no_ext"), ("no_ext", ""));
    assert_eq!(
        sanitize_media_rename_input(r#"clip\/:*?"<>|name"#),
        "clipname"
    );

    let mut st = EditorWorkspaceState::new_project("MediaCtx", "C:/Projects");
    let m1 = st.add_imported_media(
        "C:/Videos/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        21.0,
        1080,
        1920,
        30.0,
        "10:33:27".to_owned(),
    );
    let m2 = st.add_imported_media(
        "C:/Videos/broll.mp4".to_owned(),
        "broll.mp4".to_owned(),
        MediaAssetKind::Video,
        8.0,
        1080,
        1920,
        30.0,
        "10:33:28".to_owned(),
    );

    // Rename strips forbidden chars and preserves `.mp4` extension.
    let renamed = st
        .rename_imported_media(m1, r#"intro:final*cut?"#, "10:33:40".to_owned())
        .expect("renamed");
    assert_eq!(renamed, "introfinalcut.mp4");
    assert_eq!(st.media_by_id(m1).unwrap().file_name, "introfinalcut.mp4");
    assert_eq!(st.auto_saved_time.as_deref(), Some("10:33:40"));
    assert!(st.rename_imported_media(m1, r#"\/:*?"<>|"#, "10:33:41".to_owned()).is_none());

    // New timeline with selected items replaces timeline sequentially from 0.0s and records Undo.
    let added = st.create_new_timeline_with_media(&[m1, m2], &[], "10:33:50".to_owned());
    assert_eq!(added, 2);
    assert_eq!(st.timeline_clips.len(), 2);
    assert!((st.timeline_clips[0].start_secs - 0.0).abs() < 1e-6);
    assert!((st.timeline_clips[1].start_secs - 21.0).abs() < 1e-6);
    assert!(st.selected_media_id.is_none());

    // Multi-camera stacks 2+ clips aligned at 0.0s across separate tracks.
    let stacked = st.create_multicam_on_timeline(&[m1, m2], "10:34:00".to_owned());
    assert_eq!(stacked, 2);
    assert!(st.overlay_track_count() >= 2);

    // Relink updates source path and filename.
    assert!(st.relink_imported_media(
        m2,
        "D:/Archive/broll_v2.mp4".to_owned(),
        "broll_v2.mp4".to_owned(),
        "10:34:10".to_owned(),
    ));
    assert_eq!(st.media_by_id(m2).unwrap().path, "D:/Archive/broll_v2.mp4");
    assert_eq!(st.media_by_id(m2).unwrap().file_name, "broll_v2.mp4");

    // Delete with `remove_timeline_clips = true` purges both Media bin asset and referencing clips.
    assert_eq!(st.remove_imported_media(&[m1], true, "10:34:20".to_owned()), 1);
    assert!(st.media_by_id(m1).is_none());
    assert!(st.timeline_clips.iter().all(|c| c.media_id != m1));
    assert_eq!(st.auto_saved_time.as_deref(), Some("10:34:20"));
}

#[test]
fn track_height_and_audio_waveform_size_match_capcut_rea() {
    // CapCut 9.9 VECreator.dll exact track/clip heights (`kSegmentVerticalGap = 1.0`):
    // Short = 24px lane / 22px clip (`minimalMode`), Default = 76px / 74px, Tall = 113px / 111px.
    assert_eq!(TrackHeightMode::Short.track_height_px(), 24.0);
    assert_eq!(TrackHeightMode::Short.clip_height_px(), 22.0);
    assert!(TrackHeightMode::Short.is_minimal_mode());
    assert!(TrackHeightMode::is_minimal_clip_height(22.0));
    assert!(TrackHeightMode::is_minimal_clip_height(32.0));
    assert!(!TrackHeightMode::is_minimal_clip_height(33.0));

    assert_eq!(TrackHeightMode::Default.track_height_px(), 76.0);
    assert_eq!(TrackHeightMode::Default.clip_height_px(), 74.0);
    assert!(!TrackHeightMode::Default.is_minimal_mode());

    assert_eq!(TrackHeightMode::Tall.track_height_px(), 113.0);
    assert_eq!(TrackHeightMode::Tall.clip_height_px(), 111.0);
    assert!(!TrackHeightMode::Tall.is_minimal_mode());

    let head = 18.0;
    // Short (`minimalMode`): waveform hidden across all 3 presets.
    for sz in AudioWaveformSize::ALL {
        assert_eq!(sz.waveform_height_px(22.0, head), 0.0);
    }

    // Default (`body = 56px`): main-track `38/54` (`30%`), `18/54` (`60%`), `0` (`100%`).
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(74.0, head), 16.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(74.0, head), 37.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(74.0, head), 56.0);

    // Tall (`body = 93px`): exact match to live CapCut recording (`film=66/wave=27`, `31/62`, `0/93`).
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(111.0, head), 27.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(111.0, head), 62.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(111.0, head), 93.0);

    // Overlay track (`50px` clip -> `body = 32px`): `24/40` (`30%`), `14/40` (`60%`), `0` (`100%`).
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_for_track_px(50.0, head, false), 12.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_for_track_px(50.0, head, false), 20.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_for_track_px(50.0, head, false), 32.0);
}

#[test]
fn media_filter_switch_prunes_selection_matching_capcut_rea() {
    let mut st = EditorWorkspaceState::new_project("filter_prune_rea", "C:/Drafts");
    let a_id = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        54.0,
        0,
        0,
        30.0,
        "16:28:10".to_owned(),
    );
    let p_id = st.add_imported_media(
        "C:/Media/274813927_n.webp.jpg".to_owned(),
        "274813927_n.webp.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "16:28:10".to_owned(),
    );
    let v_id = st.add_imported_media(
        "C:/Media/ClipDown_video.mp4".to_owned(),
        "ClipDown_video.mp4".to_owned(),
        MediaAssetKind::Video,
        54.0,
        1080,
        1920,
        30.0,
        "16:28:10".to_owned(),
    );

    // 1. Batch import selects all 3 (`"3 items selected"`, `selected_media_id == None`).
    st.select_imported_media_batch(vec![a_id, p_id, v_id], "16:28:10".to_owned());
    assert_eq!(st.selected_media_count(), 3);
    assert_eq!(st.selected_media_id, None);

    // 2. Switch Filter `All -> Video`: retains only `v_id` (`"1 items selected"`), Player stays on Timeline.
    assert!(!st.prune_media_selection_by_kind(Some(MediaAssetKind::Video)));
    assert_eq!(st.selected_media_ids_effective(), vec![v_id]);
    assert_eq!(st.selected_media_count(), 1);
    assert_eq!(st.selected_media_id, None);

    // 3. Switch Filter `Video -> Audio`: prunes `v_id`, leaving 0 selected (`"Select media to get started"`).
    assert!(!st.prune_media_selection_by_kind(Some(MediaAssetKind::Audio)));
    assert_eq!(st.selected_media_count(), 0);

    // 4. Switching `Audio -> Image -> All` keeps 0 selected.
    assert!(!st.prune_media_selection_by_kind(Some(MediaAssetKind::Photo)));
    assert!(!st.prune_media_selection_by_kind(None));
    assert_eq!(st.selected_media_count(), 0);

    // 5. Single previewing Audio switched to `Video` clears preview playback & returns `true`.
    st.select_single_media(a_id);
    st.is_playing = true;
    st.preview_time_secs = 12.5;
    assert!(st.prune_media_selection_by_kind(Some(MediaAssetKind::Video)));
    assert_eq!(st.selected_media_id, None);
    assert_eq!(st.selected_media_count(), 0);
    assert!(!st.is_playing);
    assert_eq!(st.preview_time_secs, 0.0);
}

#[test]
fn dedicated_audio_tracks_empty_project_auto_zoom_and_domain_isolation_match_capcut_10_rea() {
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Drafts");
    let a_id = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        53.6,
        0,
        0,
        30.0,
        "19:09:41".to_owned(),
    );
    let p_id = st.add_imported_media(
        "C:/Media/274813927.jpg".to_owned(),
        "274813927.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "19:09:28".to_owned(),
    );
    let v_id = st.add_imported_media(
        "C:/Media/ClipDown.mp4".to_owned(),
        "ClipDown.mp4".to_owned(),
        MediaAssetKind::Video,
        53.5,
        1080,
        1920,
        30.0,
        "19:09:05".to_owned(),
    );

    // 1. Adding Audio into an empty Timeline lands on dedicated Audio track `audio_track_index(0)`
    //    below Main Track, keeping Main Track empty (`has_main_track_clips() == false`) and providing
    //    CapCut's default `16:9` (`1920×1080`) black canvas with Audio Inspector defaulting to `Basic`.
    let a_clip = st
        .add_media_to_timeline(a_id, 0.0, 1.0, "19:09:42".to_owned())
        .expect("Audio asset must add to dedicated audio track");
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, audio_track_index(0));
    assert!(is_audio_track_index(st.timeline_clips[0].track_index));
    assert!(!st.has_main_track_clips());
    assert_eq!(st.overlay_track_count(), 0);
    assert_eq!(st.audio_track_count(), 1);
    assert_eq!(st.timeline_canvas_dimensions(), Some((1920, 1080)));
    assert!(st.active_visible_video_clip_at(10.0).is_none());
    assert_eq!(st.active_audio_clips_at(10.0).len(), 1);
    assert_eq!(st.selected_timeline_clip_kind(), Some(MediaAssetKind::Audio));
    assert_eq!(st.audio_inspector_tab, AudioInspectorTab::Basic);

    // 2. Empty-project initial auto-zoom (`VECreator.dll` `kWidthRatioForEmptyProject = 0.33`):
    //    at `1268×650` (`vp_w = 722`, `left_margin = 50` -> scrollable `672px`), 33% = `221.76px`
    //    for both 53.6s Audio/Video (`~4.14 px/s` -> 1m ruler) and 5.0s Photo (`~44.35 px/s` -> 5s ruler).
    st.zoom_for_first_clip_in_empty_timeline(722.0, 50.0);
    let audio_pps = 16.0 * 2.0_f32.powf((st.timeline.zoom_level - 0.35) * 10.0);
    let audio_w_px = audio_pps * 53.6;
    assert!(
        (audio_w_px - 221.76).abs() < 1.5,
        "Expected ~222px initial Audio clip width at 0.33 ratio, got {audio_w_px}"
    );
    let photo_zoom = TimelineToolState::compute_empty_project_zoom_level(5.0, 722.0, 50.0);
    let photo_pps = 16.0 * 2.0_f32.powf((photo_zoom - 0.35) * 10.0);
    let photo_w_px = photo_pps * 5.0;
    assert!(
        (photo_w_px - 221.76).abs() < 1.5,
        "Expected ~222px initial Photo clip width at 0.33 ratio, got {photo_w_px}"
    );

    // 3. Domain isolation: attempting to move an Audio clip onto Main Track `0` keeps it on an Audio track.
    let _ = st.move_timeline_clip(a_clip, 0, 4.0, false);
    let moved_a = st.timeline_clips.iter().find(|c| c.id == a_clip).unwrap();
    assert!(
        is_audio_track_index(moved_a.track_index),
        "Audio clip must never move onto Main Video Track 0"
    );

    // 4. Deleting the sole Audio clip returns Timeline cleanly to empty.
    st.select_single_timeline_clip(a_clip);
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    assert_eq!(st.audio_track_count(), 0);
    assert_eq!(st.timeline_canvas_dimensions(), None);

    // 5. Mixed batch (`[Audio, Photo, Video]`) splits cleanly: Photo+Video on Main Track `0`, Audio on `10_000`.
    let added = st.add_media_batch_to_timeline(
        &[(a_id, 0.0, 1.0), (p_id, 0.0, 1.0), (v_id, 0.0, 1.0)],
        "19:10:00".to_owned(),
    );
    assert_eq!(added.len(), 3);
    assert!(st.has_main_track_clips());
    assert_eq!(st.audio_track_count(), 1);
    let main_clips: Vec<&TimelineClip> = st.timeline_clips.iter().filter(|c| c.track_index == 0).collect();
    let audio_clips: Vec<&TimelineClip> = st
        .timeline_clips
        .iter()
        .filter(|c| is_audio_track_index(c.track_index))
        .collect();
    assert_eq!(main_clips.len(), 2);
    assert_eq!(audio_clips.len(), 1);

    // 6. Visual tracks ALWAYS outrank Audio tracks (`10_000+`) in `active_timeline_clip_at`.
    let (_, active_asset) = st.active_timeline_clip_at(1.0).unwrap();
    assert_eq!(
        active_asset.kind,
        MediaAssetKind::Photo,
        "Visual track clip at t=1.0s must outrank overlapping dedicated Audio track clip"
    );

    // 7. Exact CapCut 10.0 `VECreator.dll` `0x1827730ee..0x182773170` per-track height presets
    //    (`Short = 24`, `Tall = Default * 1.5 - 1`) & independent per-track height/waveform state.
    assert_eq!(TrackHeightMode::Short.overlay_track_height_px(), 24.0);
    assert_eq!(TrackHeightMode::Default.overlay_track_height_px(), 52.0);
    assert_eq!(TrackHeightMode::Tall.overlay_track_height_px(), 77.0);
    assert_eq!(TrackHeightMode::Short.audio_track_height_px(), 24.0);
    assert_eq!(TrackHeightMode::Default.audio_track_height_px(), 50.0);
    assert_eq!(TrackHeightMode::Tall.audio_track_height_px(), 74.0);
    assert_eq!(TrackHeightMode::Short.audio_clip_height_px(), 22.0);
    assert_eq!(TrackHeightMode::Default.audio_clip_height_px(), 48.0);
    assert_eq!(TrackHeightMode::Tall.audio_clip_height_px(), 72.0);

    st.set_track_height_mode(audio_track_index(0), TrackHeightMode::Short);
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Short);
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    st.set_track_height_mode(audio_track_index(0), TrackHeightMode::Tall);
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Tall);
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    st.set_track_height_mode(1, TrackHeightMode::Tall);
    st.set_track_waveform_size(1, AudioWaveformSize::Pct60);
    assert_eq!(st.track_height_mode(1), TrackHeightMode::Tall);
    assert_eq!(st.track_waveform_size(1), AudioWaveformSize::Pct60);
    assert_eq!(st.track_waveform_size(0), AudioWaveformSize::Pct30);
}

#[test]
fn deleting_last_clip_resets_emptied_track_height_and_waveform_settings_matching_capcut_10_rea() {
    let mut st = EditorWorkspaceState::new_project("EmptyTrackResetREA", "20:51:00");
    let (p_id, _) = st.upsert_imported_media(
        "C:\\media\\photo.jpg".to_owned(),
        "photo.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        950,
        1000,
        30.0,
        "20:51:00".to_owned(),
    );
    let (a_id, _) = st.upsert_imported_media(
        "C:\\media\\bgm.mp3".to_owned(),
        "bgm.mp3".to_owned(),
        MediaAssetKind::Audio,
        12.0,
        0,
        0,
        30.0,
        "20:51:00".to_owned(),
    );

    // 1. Place Photo on Main Track, set Tall + 100%, delete clip -> resets to Default + 30%,
    //    and re-inserting Photo starts clean at Default (76px) + 30% (`VECreator.dll` `0x18276fa40`).
    let c1 = st.add_media_to_timeline(p_id, 0.0, 1.0, "20:51:01".to_owned()).unwrap();
    st.set_track_height_mode(0, TrackHeightMode::Tall);
    st.set_track_waveform_size(0, AudioWaveformSize::Pct100);
    st.toggle_track_muted(0);
    st.select_single_timeline_clip(c1);
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    assert_eq!(st.track_waveform_size(0), AudioWaveformSize::Pct30);
    assert!(!st.is_track_muted(0));

    let c2 = st.add_media_to_timeline(p_id, 0.0, 1.0, "20:51:02".to_owned()).unwrap();
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    assert_eq!(st.track_waveform_size(0), AudioWaveformSize::Pct30);

    // 2. Keep an Audio track in `Short` while deleting the last clip on Main Track:
    //    Main Track resets to `Default` + `30%`, while the populated Audio track stays `Short`!
    let ca = st.add_media_to_timeline(a_id, 0.0, 1.0, "20:51:03".to_owned()).unwrap();
    st.set_track_height_mode(0, TrackHeightMode::Tall);
    st.set_track_waveform_size(0, AudioWaveformSize::Pct100);
    st.set_track_height_mode(audio_track_index(0), TrackHeightMode::Short);
    st.select_single_timeline_clip(c2);
    assert!(st.delete_selected_timeline_clip());
    assert!(!st.has_main_track_clips());
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    assert_eq!(st.track_waveform_size(0), AudioWaveformSize::Pct30);
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Short);

    // 3. Deleting the Audio clip empties the Audio track; re-adding Audio starts fresh at Default (50px).
    st.select_single_timeline_clip(ca);
    assert!(st.delete_selected_timeline_clip());
    let _ = st.add_media_to_timeline(a_id, 0.0, 1.0, "20:51:04".to_owned()).unwrap();
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Default);

    // 4. Deleting media from Media bin that removes the last Main Track clip also resets Main Track.
    let _ = st.add_media_to_timeline(p_id, 0.0, 1.0, "20:51:05".to_owned()).unwrap();
    st.set_track_height_mode(0, TrackHeightMode::Tall);
    st.set_track_waveform_size(0, AudioWaveformSize::Pct100);
    assert_eq!(st.remove_imported_media(&[p_id], true, "20:51:06".to_owned()), 1);
    assert_eq!(st.track_height_mode(0), TrackHeightMode::Default);
    assert_eq!(st.track_waveform_size(0), AudioWaveformSize::Pct30);
}

#[test]
fn trim_clip_bounds_video_audio_clamped_photo_extends_to_3h_rea() {
    // CapCut 10.0 REA (`videoeditor.dll` `0x181098280` `GetMaterialPhotoMaxDuration` = `10_800s`):
    // Video & Audio are strictly clamped to native source duration `[0, asset.duration_secs]`,
    // whereas Photo clips extend freely past their `5.0s` default up to `3.0 hours` (`10_800.0s`)
    // and shrink down to `0.1s` without overlapping neighbors on overlay tracks.
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let vid_mid = st.add_imported_media(
        "C:/Media/car.mp4".to_owned(),
        "car.mp4".to_owned(),
        MediaAssetKind::Video,
        53.533,
        1080,
        1920,
        30.0,
        "07:37:00".to_owned(),
    );
    let aud_mid = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        53.600,
        0,
        0,
        30.0,
        "07:37:01".to_owned(),
    );
    let img_mid = st.add_imported_media(
        "C:/Media/grid.jpg".to_owned(),
        "grid.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "07:37:02".to_owned(),
    );

    // 1. Video clip (`53.533s`): cannot extend past native duration on either edge; can trim shorter & restore.
    let vid_cid = st.add_media_to_timeline(vid_mid, 0.0, 1.0, "07:37:03".to_owned()).unwrap();
    assert!(!st.trim_timeline_clip(vid_cid, false, 20.0), "Video right edge must not extend past native duration");
    assert!(!st.trim_timeline_clip(vid_cid, true, -5.0), "Video left edge must not extend before 0.0");
    assert!(st.trim_timeline_clip(vid_cid, false, -10.0));
    assert!((st.timeline_clips[0].duration_secs() - 43.533).abs() < 1e-3);
    assert!(st.trim_timeline_clip(vid_cid, false, 25.0));
    assert!((st.timeline_clips[0].duration_secs() - 53.533).abs() < 1e-3);

    // 2. Audio clip (`53.600s`): strictly clamped to native source duration.
    let aud_cid = st.add_media_to_timeline(aud_mid, 0.0, 1.0, "07:37:04".to_owned()).unwrap();
    assert!(!st.trim_timeline_clip(aud_cid, false, 20.0), "Audio right edge must not extend past native duration");
    assert!(st.trim_timeline_clip(aud_cid, false, -15.0));
    let aud_dur = st.timeline_clips.iter().find(|c| c.id == aud_cid).unwrap().duration_secs();
    assert!((aud_dur - 38.600).abs() < 1e-3);
    assert!(st.trim_timeline_clip(aud_cid, false, 30.0));
    let aud_dur_restored = st.timeline_clips.iter().find(|c| c.id == aud_cid).unwrap().duration_secs();
    assert!((aud_dur_restored - 53.600).abs() < 1e-3);

    // 3. Photo clip (`5.0s` default): extends freely past `5.0s` (`9.87s -> 3.0s -> 13.4s -> 10_800.0s` cap)
    //    and shrinks down to `0.1s` (`TIMELINE_MIN_CLIP_DURATION_SECS`).
    st.timeline_clips.clear();
    let img_cid = st.add_media_to_timeline(img_mid, 0.0, 1.0, "07:37:05".to_owned()).unwrap();
    assert!((st.timeline_clips[0].duration_secs() - 5.0).abs() < 1e-4);
    assert!(st.trim_timeline_clip(img_cid, false, 4.867));
    assert!((st.timeline_clips[0].duration_secs() - 9.867).abs() < 1e-3);
    assert!(st.trim_timeline_clip(img_cid, false, -6.867));
    assert!((st.timeline_clips[0].duration_secs() - 3.0).abs() < 1e-3);
    assert!(st.trim_timeline_clip(img_cid, false, 10.4));
    assert!((st.timeline_clips[0].duration_secs() - 13.4).abs() < 1e-3);
    assert!(st.trim_timeline_clip(img_cid, false, 20_000.0));
    assert!((st.timeline_clips[0].duration_secs() - PHOTO_MAX_DURATION_SECS).abs() < 1e-3);
    assert!(!st.trim_timeline_clip(img_cid, false, 10.0), "Photo must clamp cleanly at 3h (10_800s)");
    assert!(st.trim_timeline_clip(img_cid, false, -20_000.0));
    assert!((st.timeline_clips[0].duration_secs() - TIMELINE_MIN_CLIP_DURATION_SECS).abs() < 1e-4);

    // 4. Overlay Photo left & right edge extensions stop flush against same-track neighbors (zero overlap).
    st.timeline_clips.clear();
    let _base = st.add_media_to_timeline(vid_mid, 0.0, 1.0, "07:37:06".to_owned()).unwrap();
    let ov_left = st.add_media_to_timeline_on_track(img_mid, 0.0, 1.0, 1, 0.0, false, "07:37:07".to_owned()).unwrap();
    assert!(st.trim_timeline_clip(ov_left, false, -3.0)); // [0.0 .. 2.0]
    let ov_mid = st.add_media_to_timeline_on_track(img_mid, 0.0, 1.0, 1, 5.0, false, "07:37:08".to_owned()).unwrap();
    let _ov_right = st.add_media_to_timeline_on_track(img_mid, 0.0, 1.0, 1, 15.0, false, "07:37:09".to_owned()).unwrap();
    assert!(st.trim_timeline_clip(ov_mid, true, -10.0));
    let mid_c = st.timeline_clips.iter().find(|c| c.id == ov_mid).unwrap();
    assert!((mid_c.start_secs - 2.0).abs() < 1e-4);
    assert!((mid_c.end_secs() - 10.0).abs() < 1e-4);
    assert!(st.trim_timeline_clip(ov_mid, false, 10.0));
    let mid_c = st.timeline_clips.iter().find(|c| c.id == ov_mid).unwrap();
    assert!((mid_c.start_secs - 2.0).abs() < 1e-4);
    assert!((mid_c.end_secs() - 15.0).abs() < 1e-4);

    // 5. Overlay Video left-edge extension stops at `0.0s` without shifting `end_secs()`.
    let ov_vid = st.add_media_to_timeline_on_track(vid_mid, 0.0, 1.0, 2, 2.0, false, "07:37:10".to_owned()).unwrap();
    {
        let c = st.timeline_clips.iter_mut().find(|c| c.id == ov_vid).unwrap();
        c.trim_in_secs = 3.0;
        c.trim_out_secs = 8.0; // [2.0 .. 7.0]
    }
    assert!(st.trim_timeline_clip(ov_vid, true, -5.0));
    let ov_v = st.timeline_clips.iter().find(|c| c.id == ov_vid).unwrap();
    assert!((ov_v.start_secs - 0.0).abs() < 1e-4);
    assert!((ov_v.trim_in_secs - 1.0).abs() < 1e-4);
    assert!((ov_v.end_secs() - 7.0).abs() < 1e-4);
}

#[test]
fn select_all_timeline_clips_matches_capcut_10_rea() {
    // CapCut 10.0 `MainTimeLineCanvasModelImpl::selectAllSegments` (`VECreator.dll` `0x18273ed20`):
    // selects every clip across all unlocked tracks (Main, Overlay, Audio — including hidden, muted,
    // and deactivated clips), skips locked tracks (`0x1827df6b0`), keeps playhead stationary, and
    // clears any active Media bin selection.
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let img_mid = st.add_imported_media(
        "C:/Media/photo.jpg".to_owned(),
        "photo.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "08:00:00".to_owned(),
    );
    let vid_mid = st.add_imported_media(
        "C:/Media/car.mp4".to_owned(),
        "car.mp4".to_owned(),
        MediaAssetKind::Video,
        53.533,
        1080,
        1920,
        30.0,
        "08:00:01".to_owned(),
    );
    let aud_mid = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        53.600,
        0,
        0,
        30.0,
        "08:00:02".to_owned(),
    );

    // 1. Empty timeline: clean no-op preserving Media bin selection.
    st.select_single_media(vid_mid);
    assert!(!st.select_all_timeline_clips());
    assert_eq!(st.selected_media_id, Some(vid_mid));

    // 2. Populated multi-track timeline (Photo [0..5s] + Video [5..58.5s] on Main, Overlay on Track 1, Audio on Track 1000).
    let c_photo = st.add_media_to_timeline(img_mid, 0.0, 1.0, "08:00:03".to_owned()).unwrap();
    st.timeline_playhead_secs = 5.0;
    let c_video = st.add_media_to_timeline(vid_mid, 0.0, 1.0, "08:00:04".to_owned()).unwrap();
    let c_ov = st
        .add_media_to_timeline_on_track(img_mid, 0.0, 1.0, 1, 10.0, false, "08:00:05".to_owned())
        .unwrap();
    st.timeline_playhead_secs = 0.0;
    let c_audio = st.add_media_to_timeline(aud_mid, 0.0, 1.0, "08:00:06".to_owned()).unwrap();
    st.timeline_playhead_secs = 48.0;
    st.select_single_media(img_mid);
    st.clear_timeline_selection();
    // Hidden/muted tracks and deactivated clips on unlocked tracks remain selectable (`0x18273ed20`).
    st.toggle_track_hidden(1);
    st.toggle_track_muted(audio_track_index(0));
    st.timeline_clips.iter_mut().find(|c| c.id == c_photo).unwrap().disabled = true;

    assert!(st.select_all_timeline_clips());
    assert_eq!(
        st.selected_timeline_clip_ids_effective(),
        vec![c_photo, c_video, c_ov, c_audio]
    );
    assert!(st.selected_media_id.is_none());
    assert!((st.timeline_playhead_secs - 48.0).abs() < 1e-6);

    // 3. Locking Audio track excludes its clips while selecting all unlocked tracks.
    st.toggle_track_locked(audio_track_index(0));
    st.clear_timeline_selection();
    assert!(st.select_all_timeline_clips());
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c_photo, c_video, c_ov]);

    // 4. Locking every track returns `false` and clears stale selection.
    st.toggle_track_locked(0);
    st.toggle_track_locked(1);
    assert!(!st.select_all_timeline_clips());
    assert!(st.selected_timeline_clip_ids_effective().is_empty());
}

#[test]
fn active_visible_video_clips_at_orders_bottom_to_top_and_handles_hide_disable_end_hold() {
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let founders_id = st.add_imported_media(
        "C:/Media/founders.jpg".to_owned(),
        "founders.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1000,
        1000,
        30.0,
        "08:57:00".to_owned(),
    );
    let night_vid_id = st.add_imported_media(
        "C:/Media/night_road.mp4".to_owned(),
        "night_road.mp4".to_owned(),
        MediaAssetKind::Video,
        53.533,
        540,
        960,
        30.0,
        "08:57:01".to_owned(),
    );
    let pixel_boy_id = st.add_imported_media(
        "C:/Media/download_5.jpg".to_owned(),
        "download_5.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1000,
        880,
        30.0,
        "08:57:02".to_owned(),
    );
    let audio_id = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        53.6,
        0,
        0,
        30.0,
        "08:57:03".to_owned(),
    );

    // Track 0 (Main): 0.0..5.0; Track 1 (Overlay 1): 0.2..53.733; Track 2 (Overlay 2): 2.0..7.0; Audio: 0.0..53.6.
    let c0 = st
        .add_media_to_timeline(founders_id, 0.0, 1.0, "08:57:04".to_owned())
        .unwrap();
    let c1 = st
        .add_media_to_timeline_on_track(night_vid_id, 0.0, 1.0, 1, 0.2, false, "08:57:05".to_owned())
        .unwrap();
    let c2 = st
        .add_media_to_timeline_on_track(pixel_boy_id, 0.0, 1.0, 2, 2.0, false, "08:57:06".to_owned())
        .unwrap();
    let _ca = st
        .add_media_to_timeline(audio_id, 0.0, 1.0, "08:57:07".to_owned())
        .unwrap();

    let ids_at = |state: &EditorWorkspaceState, t: f64| -> Vec<u64> {
        state
            .active_visible_video_clips_at(t)
            .into_iter()
            .map(|(c, _)| c.id)
            .collect()
    };

    // 00:00:00:00 -> only Track 0 (`founders.jpg`).
    assert_eq!(ids_at(&st, 0.0), vec![c0]);
    // 00:00:01:01 -> Track 0 underneath Track 1 (`founders` -> `night_road`), excluding Audio track.
    assert_eq!(ids_at(&st, 1.033), vec![c0, c1]);
    // 00:00:02:29 -> all 3 visual layers bottom-to-top (`Track 0 -> Track 1 -> Track 2`).
    assert_eq!(ids_at(&st, 2.967), vec![c0, c1, c2]);
    // 00:00:06:00 -> Track 0 ended; Track 1 underneath Track 2.
    assert_eq!(ids_at(&st, 6.0), vec![c1, c2]);
    // Topmost single helper stays strictly consistent with last element of stack.
    assert_eq!(
        st.active_visible_video_clip_at(2.967).map(|(c, _)| c.id),
        Some(c2)
    );

    // Upcoming video prewarm lookahead finds Track 1 Video (not Photo clips) before t=0.2.
    let upcoming: Vec<u64> = st
        .upcoming_visible_video_clips_after(0.0, 0.65)
        .into_iter()
        .map(|(_, c, _)| c.id)
        .collect();
    assert_eq!(upcoming, vec![c1]);

    // Hiding Track 1 exposes Track 0 beneath Track 2 without hiding sibling tracks.
    st.toggle_track_hidden(1);
    assert_eq!(ids_at(&st, 2.967), vec![c0, c2]);

    // Disabling Track 2 leaves only Track 0 visible at t=2.967.
    st.timeline_clips.iter_mut().find(|c| c.id == c2).unwrap().disabled = true;
    assert_eq!(ids_at(&st, 2.967), vec![c0]);

    // End-of-timeline hold preserves all ending visual tracks bottom-to-top.
    let mut end_st = EditorWorkspaceState::new_project("EndHold", "C:/Drafts");
    let p1 = end_st.add_imported_media(
        "C:/Media/a.jpg".to_owned(),
        "a.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1000,
        1000,
        30.0,
        "08:57:10".to_owned(),
    );
    let p2 = end_st.add_imported_media(
        "C:/Media/b.jpg".to_owned(),
        "b.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        800,
        600,
        30.0,
        "08:57:11".to_owned(),
    );
    let e0 = end_st
        .add_media_to_timeline(p1, 0.0, 1.0, "08:57:12".to_owned())
        .unwrap();
    let e1 = end_st
        .add_media_to_timeline_on_track(p2, 0.0, 1.0, 1, 0.0, false, "08:57:13".to_owned())
        .unwrap();
    assert_eq!(ids_at(&end_st, 5.0), vec![e0, e1]);
}

#[test]
fn caption_selection_style_case_modes_and_inspector_defaults_match_capcut_10_recording() {
    let mut st = EditorWorkspaceState::new_project("CapRec10", "C:/Drafts");
    assert!(st.caption_style.apply_to_all);
    assert_eq!(st.caption_style.font_family, "System");
    assert!((st.caption_style.font_size - 10.0).abs() < 1e-6);
    assert_eq!(st.caption_inspector_tab, 1); // `Text`
    assert_eq!(st.caption_text_subtab, 0); // `Basic`

    // `CaptionStyle::transform_text` respects `Original`, `Upper`, `Lower`, `Title`.
    st.caption_style.case_mode = CaptionCaseMode::Original;
    assert_eq!(st.caption_style.transform_text("halo Dunia 123"), "halo Dunia 123");
    st.caption_style.case_mode = CaptionCaseMode::Upper;
    assert_eq!(st.caption_style.transform_text("halo Dunia"), "HALO DUNIA");
    st.caption_style.case_mode = CaptionCaseMode::Lower;
    assert_eq!(st.caption_style.transform_text("HALO Dunia"), "halo dunia");
    st.caption_style.case_mode = CaptionCaseMode::Title;
    assert_eq!(st.caption_style.transform_text("halo dunia satu"), "Halo Dunia Satu");

    // Generating captions selects ALL new clips & focuses Panel 2 on `Text > Basic`.
    st.caption_inspector_tab = 0;
    let added = st.apply_generated_captions(
        vec![
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 0.2,
                end_secs: 1.8,
                text: "kalimat pertama".to_owned(),
                bilingual_text: None,
                filler_words: Vec::new(),
                filler_word_indices: Vec::new(),
                spoken_language: "Indonesian".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 2.0,
                end_secs: 3.6,
                text: "kalimat kedua".to_owned(),
                bilingual_text: None,
                filler_words: Vec::new(),
                filler_word_indices: Vec::new(),
                spoken_language: "Indonesian".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
        ],
        false,
    );
    assert_eq!(added, 2);
    assert_eq!(st.selected_caption_clip_ids.len(), 2);
    let id1 = st.caption_clips[0].id;
    let id2 = st.caption_clips[1].id;
    assert!(st.is_caption_clip_selected(id1));
    assert!(st.is_caption_clip_selected(id2));
    assert_eq!(st.caption_inspector_tab, 1);
    assert_eq!(st.caption_text_subtab, 0);

    // Single selection narrows to one clip; Ctrl+Click toggle adds/removes cleanly.
    st.select_single_caption_clip(id1);
    assert!(st.is_caption_clip_selected(id1));
    assert!(!st.is_caption_clip_selected(id2));
    st.toggle_caption_clip_selected(id2);
    assert!(st.is_caption_clip_selected(id1));
    assert!(st.is_caption_clip_selected(id2));

    // Clicking empty timeline canvas (`clear_timeline_selection`) clears caption selection too.
    st.clear_timeline_selection();
    assert!(st.selected_caption_clip_id.is_none());
    assert!(st.selected_caption_clip_ids.is_empty());

    // Selecting both and deleting removes both clips at once.
    st.select_single_caption_clip(id1);
    st.toggle_caption_clip_selected(id2);
    assert!(st.delete_selected_caption_clip());
    assert!(st.caption_clips.is_empty());

    // Mixed selection (video + captions via marquee / Ctrl+A / Ctrl+Click) deletes BOTH together
    // and `shift_caption_clips` moves selected captions together without crossing `< 0.0s`.
    let mid = st.add_imported_media(
        "C:/Videos/short.mp4".to_owned(),
        "short.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "23:20:00".to_owned(),
    );
    let vid_id = st.add_media_to_timeline(mid, 0.0, 1.0, "23:20:01".to_owned()).unwrap();
    st.apply_generated_captions(
        vec![
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 0.5,
                end_secs: 2.0,
                text: "baris satu".to_owned(),
                bilingual_text: None,
                filler_words: Vec::new(),
                filler_word_indices: Vec::new(),
                spoken_language: "Indonesian".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 2.0,
                end_secs: 3.5,
                text: "baris dua".to_owned(),
                bilingual_text: None,
                filler_words: Vec::new(),
                filler_word_indices: Vec::new(),
                spoken_language: "Indonesian".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
        ],
        false,
    );
    let c1 = st.caption_clips[0].id;
    let c2 = st.caption_clips[1].id;
    st.clear_timeline_selection();

    // `Ctrl+A` selects unlocked video + unlocked captions simultaneously.
    assert!(st.select_all_timeline_clips());
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![vid_id]);
    assert_eq!(st.selected_caption_clip_ids_effective(), vec![c1, c2]);

    // Locked caption track skips captions on `Ctrl+A`.
    st.caption_track_locked = true;
    st.clear_timeline_selection();
    assert!(st.select_all_timeline_clips());
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![vid_id]);
    assert!(st.selected_caption_clip_ids_effective().is_empty());
    st.caption_track_locked = false;

    // Horizontal shift moves both caption clips together cleanly.
    assert!(st.shift_caption_clips(&[c1, c2], 1.5));
    assert!((st.caption_clips[0].start_secs - 2.0).abs() < 1e-6);
    assert!((st.caption_clips[1].start_secs - 3.5).abs() < 1e-6);

    // Mixed selection delete removes BOTH selected video clip AND selected caption clips.
    st.set_timeline_clip_selection(vec![vid_id]);
    st.set_caption_clip_selection(vec![c1, c2]);
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    assert!(st.caption_clips.is_empty());
}

#[test]
fn caption_filler_word_toggle_and_one_click_removal_match_capcut_10() {
    use crate::CaptionClip;

    let mut st = EditorWorkspaceState::new_project("1216", "C:/Drafts");
    assert!(!st.caption_filter_words_mode);

    st.apply_generated_captions(
        vec![
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 0.0,
                end_secs: 2.0,
                text: "Um, hello actually world".to_owned(),
                bilingual_text: None,
                filler_words: vec!["um".to_owned(), "actually".to_owned()],
                filler_word_indices: vec![0, 2],
                spoken_language: "Auto detect".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
            CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: 2.0,
                end_secs: 3.0,
                text: "uh umm".to_owned(),
                bilingual_text: None,
                filler_words: vec!["uh".to_owned(), "umm".to_owned()],
                filler_word_indices: vec![0, 1],
                spoken_language: "Auto detect".to_owned(),
                hidden: false,
                ..CaptionClip::default()
            },
        ],
        true,
    );
    let id1 = st.caption_clips[0].id;
    let id2 = st.caption_clips[1].id;
    assert_eq!(st.total_marked_filler_words(), 4);

    // Clicking an unmarked word marks it; clicking a marked word unmarks it (`FilterWordsView.qml`).
    assert!(st.toggle_caption_filler_word(id1, 1)); // mark "hello"
    assert_eq!(st.total_marked_filler_words(), 5);
    assert!(st.toggle_caption_filler_word(id1, 1)); // unmark "hello"
    assert_eq!(st.total_marked_filler_words(), 4);

    // Locked caption track blocks both toggling and removal.
    st.caption_track_locked = true;
    assert!(!st.toggle_caption_filler_word(id1, 0));
    assert_eq!(st.remove_marked_caption_filler_words(), 0);
    st.caption_track_locked = false;

    // One-click `Remove` strips marked filler words and drops clips whose words were all fillers.
    st.select_single_caption_clip(id2);
    let removed = st.remove_marked_caption_filler_words();
    assert_eq!(removed, 4);
    assert_eq!(st.caption_clips.len(), 1);
    assert_eq!(st.caption_clips[0].id, id1);
    assert_eq!(st.caption_clips[0].text, "hello world");
    assert!(st.caption_clips[0].filler_word_indices.is_empty());
    assert_eq!(st.total_marked_filler_words(), 0);
    // Selection automatically falls back to surviving clip so Panel 2 stays open.
    assert_eq!(st.selected_caption_clip_id, Some(id1));
}

#[test]
fn caption_remove_filler_words_cuts_video_ripples_and_undoes_match_capcut_10() {
    use crate::{caption_word_time_span, CaptionClip};

    let mut st = EditorWorkspaceState::new_project("1216", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Videos/talk.mp4".to_owned(),
        "talk.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "10:00:00".to_owned(),
    );
    st.add_media_to_timeline(mid, 0.0, 1.0, "10:00:01".to_owned()).unwrap();
    assert_eq!(st.timeline_clips.len(), 1);
    assert!((st.timeline_duration_secs() - 10.0).abs() < 1e-4);

    st.apply_generated_captions(
        vec![
            CaptionClip {
                start_secs: 0.0,
                end_secs: 4.0,
                text: "Um hello umm world".to_owned(),
                filler_words: vec!["um".to_owned(), "umm".to_owned()],
                filler_word_indices: vec![0, 2],
                spoken_language: "Auto detect".to_owned(),
                ..CaptionClip::default()
            },
            CaptionClip {
                start_secs: 4.0,
                end_secs: 6.0,
                text: "uh er".to_owned(),
                filler_words: vec!["uh".to_owned(), "er".to_owned()],
                filler_word_indices: vec![0, 1],
                spoken_language: "Auto detect".to_owned(),
                ..CaptionClip::default()
            },
            CaptionClip {
                start_secs: 6.0,
                end_secs: 10.0,
                text: "keep this ending".to_owned(),
                spoken_language: "Auto detect".to_owned(),
                ..CaptionClip::default()
            },
        ],
        true,
    );

    // Proportional word timing helper covers the full clip seamlessly.
    let (w0s, w0e) = caption_word_time_span(&st.caption_clips[0], 0).unwrap();
    let (w2s, w2e) = caption_word_time_span(&st.caption_clips[0], 2).unwrap();
    assert!((w0s - 0.0).abs() < 1e-6);
    assert!(w0e > 0.2 && w2s > w0e && w2e < 4.0);
    let expected_removed_secs = (w0e - w0s) + (w2e - w2s) + 2.0; // Clip 1 fillers + entire Clip 2 (4..6)

    // One-click `Remove` executes CapCut 10.0 `deleteWordsVideos` / `cutTrackFragment`:
    // splits & ripple-deletes matching video segments, closes gaps, syncs captions, and pushes Undo.
    let removed = st.remove_marked_caption_filler_words();
    assert_eq!(removed, 4);
    assert_eq!(st.caption_clips.len(), 2);
    assert_eq!(st.caption_clips[0].text, "hello world");
    assert_eq!(st.caption_clips[1].text, "keep this ending");
    // Main-track video was split around the 3 removed filler intervals (0..w0e, w2s..w2e, 4..6)
    // leaving 3 contiguous surviving video pieces with zero gaps!
    assert_eq!(st.timeline_clips.len(), 3);
    assert!((st.timeline_clips[0].start_secs - 0.0).abs() < 1e-4);
    assert!((st.timeline_clips[0].trim_in_secs - w0e).abs() < 1e-3);
    assert!((st.timeline_clips[1].start_secs - st.timeline_clips[0].end_secs()).abs() < 1e-4);
    assert!((st.timeline_clips[1].trim_in_secs - w2e).abs() < 1e-3);
    assert!((st.timeline_clips[2].start_secs - st.timeline_clips[1].end_secs()).abs() < 1e-4);
    assert!((st.timeline_clips[2].trim_in_secs - 6.0).abs() < 1e-3);
    let expected_total = 10.0 - expected_removed_secs;
    assert!((st.timeline_duration_secs() - expected_total).abs() < 1e-2);
    // Surviving last caption rippled left by exact removed duration to stay lip-synced with video!
    assert!((st.caption_clips[1].start_secs - (6.0 - expected_removed_secs)).abs() < 1e-2);
    assert!((st.caption_clips[1].end_secs - expected_total).abs() < 1e-2);

    // Single `Ctrl+Z` restores BOTH the uncut 10s video clip AND all 3 original captions atomically!
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 1);
    assert!((st.timeline_duration_secs() - 10.0).abs() < 1e-4);
    assert_eq!(st.caption_clips.len(), 3);
    assert_eq!(st.caption_clips[0].text, "Um hello umm world");
    assert_eq!(st.caption_clips[0].filler_word_indices, vec![0, 2]);
    assert_eq!(st.caption_clips[1].text, "uh er");
    assert_eq!(st.total_marked_filler_words(), 4);

    // Single `Ctrl+Shift+Z` re-applies BOTH the video cuts and caption removal!
    assert!(st.redo_timeline());
    assert_eq!(st.timeline_clips.len(), 3);
    assert_eq!(st.caption_clips.len(), 2);
    assert_eq!(st.caption_clips[0].text, "hello world");

    // Locked main video track: strips caption filler words WITHOUT altering locked video or drifting captions!
    assert!(st.undo_timeline());
    st.main_track.locked = true;
    let removed_locked = st.remove_marked_caption_filler_words();
    assert_eq!(removed_locked, 4);
    assert_eq!(st.timeline_clips.len(), 1);
    assert!((st.timeline_duration_secs() - 10.0).abs() < 1e-4);
    assert_eq!(st.caption_clips.len(), 2);
    assert_eq!(st.caption_clips[0].text, "hello world");
    assert!((st.caption_clips[1].start_secs - 6.0).abs() < 1e-4);
}

#[test]
fn caption_multitrack_move_insert_compact_trim_past_video_and_player_transform_match_capcut_10() {
    use crate::CaptionClip;

    let mut st = EditorWorkspaceState::new_project("1216", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Videos/short.mp4".to_owned(),
        "short.mp4".to_owned(),
        MediaAssetKind::Video,
        28.0,
        1080,
        1920,
        30.0,
        "08:50:00".to_owned(),
    );
    st.add_media_to_timeline(mid, 0.0, 1.0, "08:50:01".to_owned()).unwrap();
    st.apply_generated_captions(
        vec![
            CaptionClip {
                start_secs: 0.5,
                end_secs: 3.0,
                text: "kalimat pertama".to_owned(),
                ..CaptionClip::default()
            },
            CaptionClip {
                start_secs: 3.5,
                end_secs: 7.0,
                text: "kalimat kedua".to_owned(),
                ..CaptionClip::default()
            },
            CaptionClip {
                start_secs: 25.0,
                end_secs: 28.0,
                text: "dan follow gua buat ngerjain tentang AI".to_owned(),
                ..CaptionClip::default()
            },
        ],
        true,
    );
    assert_eq!(st.caption_lane_count(), 1);
    let c1 = st.caption_clips[0].id;
    let c2 = st.caption_clips[1].id;
    let c3 = st.caption_clips[2].id;

    // 1. Drag c1 upward above lane 0 -> inserts lane 1 (`media_1797385984829_6ce7008e.png`).
    assert!(st.move_caption_clips_group(&[c1], c1, 1, -0.5, true));
    assert_eq!(st.caption_lane_count(), 2);
    let mc1 = st.caption_clips.iter().find(|c| c.id == c1).unwrap();
    assert_eq!(mc1.lane_index, 1);
    assert!((mc1.start_secs - 0.0).abs() < 1e-6);

    // 2. Drag c2 upward above lane 1 -> inserts lane 2 (`media_1797386001344_a43a2a03.png`, 3 lanes).
    assert!(st.move_caption_clips_group(&[c2], c2, 2, 2.5, true));
    assert_eq!(st.caption_lane_count(), 3);
    let mc2 = st.caption_clips.iter().find(|c| c.id == c2).unwrap();
    assert_eq!(mc2.lane_index, 2);
    assert!((mc2.start_secs - 6.0).abs() < 1e-6);

    // 3. Extend c3 rightward past the 28s video clip end (`media_1797386031896_5e1c1611.png`).
    assert!(st.trim_caption_clip(c3, false, 30.0));
    let mc3 = st.caption_clips.iter().find(|c| c.id == c3).unwrap();
    assert!((mc3.end_secs - 58.0).abs() < 1e-6);
    assert!((st.timeline_duration_secs() - 58.0).abs() < 1e-6);

    // 4. Shrinking caption clamps cleanly at `0.1s` minimum duration.
    assert!(st.trim_caption_clip(c3, false, -100.0));
    let mc3 = st.caption_clips.iter().find(|c| c.id == c3).unwrap();
    assert!((mc3.duration_secs() - 0.1).abs() < 1e-6);

    // 5. Moving c2 back down to lane 0 collapses the now-empty lane 2 cleanly (`compact_caption_lanes`).
    assert!(st.move_caption_clips_group(&[c2], c2, 0, -2.0, false));
    assert_eq!(st.caption_lane_count(), 2);

    // 6. Player transform (`Apply to all = true` updates shared style; `false` updates only target clip).
    st.caption_style.apply_to_all = true;
    assert!(st.apply_caption_player_transform(
        c3,
        Some([-0.15, -0.08]),
        Some(1.35),
        Some(Some(0.72)),
        Some(15.0),
    ));
    assert!((st.caption_style.pos_offset_norm[0] - (-0.15)).abs() < 1e-5);
    assert!((st.caption_style.scale - 1.35).abs() < 1e-5);
    assert!((st.caption_style.fixed_width_norm.unwrap() - 0.72).abs() < 1e-5);
    assert!((st.caption_style.rotation_deg - 15.0).abs() < 1e-5);

    st.caption_style.apply_to_all = false;
    assert!(st.apply_caption_player_transform(
        c1,
        Some([0.20, -0.25]),
        Some(0.85),
        Some(Some(0.45)),
        Some(-10.0),
    ));
    let fc1 = st.caption_clips.iter().find(|c| c.id == c1).unwrap();
    let fc3 = st.caption_clips.iter().find(|c| c.id == c3).unwrap();
    assert!((fc1.effective_scale(&st.caption_style) - 0.85).abs() < 1e-5);
    assert!((fc3.effective_scale(&st.caption_style) - 1.35).abs() < 1e-5);
    assert!((fc1.effective_fixed_width_norm(&st.caption_style).unwrap() - 0.45).abs() < 1e-5);
    assert!((fc3.effective_fixed_width_norm(&st.caption_style).unwrap() - 0.72).abs() < 1e-5);
}

#[test]
fn capcut_10_timeline_clip_menu_domain_ops_all_work_with_undo() {
    let mut st = EditorWorkspaceState::new_project("MenuTest", "C:/Drafts");
    let v1 = st.add_imported_media(
        "C:/Media/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let v2 = st.add_imported_media(
        "C:/Media/clip2.mp4".to_owned(),
        "clip2.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "12:00:01".to_owned(),
    );
    let p1 = st.add_imported_media(
        "C:/Media/photo.png".to_owned(),
        "photo.png".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "12:00:02".to_owned(),
    );
    let c1 = st.add_media_to_timeline(v1, 0.0, 1.0, "12:00:03".to_owned()).unwrap();
    st.timeline_playhead_secs = 20.0;
    let c2 = st.add_media_to_timeline(v2, 0.0, 1.0, "12:00:04".to_owned()).unwrap();

    // 1. Copy attributes + selective Paste attributes (Maintain vs StretchToFit) + Undo
    st.select_single_timeline_clip(c1);
    {
        let clip1 = st.selected_timeline_clip_mut().unwrap();
        clip1.transform.scale_x = 140.0;
        clip1.transform.scale_y = 140.0;
        clip1.transform.rotate_deg = 15.0;
        clip1.blend.opacity = 75.0;
        clip1.volume_db = -6.0;
        clip1.quick_tools.auto_adjust = true;
        clip1.meta.restore_lut = Some("CineTeal".to_owned());
        clip1.transform_keyframes.scale_x = vec![
            capcut_core::editor::ScalarKeyframe { offset_secs: 0.0, value: 100.0 },
            capcut_core::editor::ScalarKeyframe { offset_secs: 10.0, value: 150.0 },
        ];
    }
    let attrs = st.copy_selected_clip_attributes().expect("copy attrs");
    assert!(attrs.has_keyframes());
    st.select_single_timeline_clip(c2);
    let sel = PasteAttributesSelection {
        transform: true,
        blend: true,
        crop: false,
        visual_effects: true,
        restore_lut: true,
        audio: false,
        speed: false,
        keyframe_timing: KeyframeTimingMode::StretchToFit,
    };
    assert_eq!(st.paste_attributes_to_selected_clips(&attrs, sel), 1);
    let pasted = st.selected_timeline_clip().unwrap();
    assert!((pasted.transform.scale_x - 140.0).abs() < 1e-4);
    assert!((pasted.blend.opacity - 75.0).abs() < 1e-4);
    assert!((pasted.volume_db - 0.0).abs() < 1e-4, "audio unchecked must stay untouched");
    assert_eq!(pasted.meta.restore_lut.as_deref(), Some("CineTeal"));
    // StretchToFit scales keyframe at 10.0s (half of 20s) to 5.0s (half of 10s)!
    assert_eq!(pasted.transform_keyframes.scale_x.len(), 2);
    assert!((pasted.transform_keyframes.scale_x[1].offset_secs - 5.0).abs() < 1e-3);
    assert!(st.undo_timeline());
    assert!((st.timeline_clips.iter().find(|c| c.id == c2).unwrap().transform.scale_x - 100.0).abs() < 1e-4);

    // 2. Group (`Ctrl+G`) & Ungroup (`Ctrl+Shift+G`) + automatic group-wide selection + Undo
    st.select_single_timeline_clip(c1);
    assert!(!st.can_group_selected_clips());
    assert!(!st.can_ungroup_selected_clips());
    st.set_timeline_clip_selection(vec![c1, c2]);
    assert!(st.can_group_selected_clips());
    let gid = st.group_selected_timeline_clips().expect("group clips");
    assert!(!st.can_group_selected_clips(), "already in same group");
    assert!(st.can_ungroup_selected_clips());
    // Selecting just c1 automatically pulls in c2!
    st.select_single_timeline_clip(c1);
    let sel_after = st.selected_timeline_clip_ids_effective();
    assert!(sel_after.contains(&c1) && sel_after.contains(&c2));
    assert_eq!(st.timeline_clips.iter().find(|c| c.id == c2).unwrap().meta.group_id, Some(gid));
    assert!(st.ungroup_selected_timeline_clips());
    assert!(!st.can_ungroup_selected_clips());
    assert!(st.undo_timeline());
    assert!(st.can_ungroup_selected_clips());
    assert!(st.ungroup_selected_timeline_clips());

    // 3. Create compound clip (`Alt+G`) -> move -> Undo compound clip (`Alt+Shift+G`)
    st.set_timeline_clip_selection(vec![c1, c2]);
    let comp_id = st.create_compound_clip_from_selection().expect("create compound");
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.can_undo_compound_selection());
    assert!(st.timeline_clips[0].is_compound());
    st.timeline_clips[0].start_secs = 4.0;
    let restored = st.undo_compound_clip_selected();
    assert_eq!(restored.len(), 2);
    assert!(!st.can_undo_compound_selection());
    let min_start = st.timeline_clips.iter().map(|c| c.start_secs).fold(f64::INFINITY, f64::min);
    assert!((min_start - 4.0).abs() < 1e-4, "dissolved children must inherit compound clip start");
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips[0].id, comp_id);
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 2);

    // 4. Create multi-camera clip -> switch angle -> flatten
    let ids_now: Vec<u64> = st.timeline_clips.iter().map(|c| c.id).collect();
    st.set_timeline_clip_selection(ids_now);
    let mc_id = st.create_multicam_clip_from_selection().expect("create multicam");
    assert!(st.timeline_clips[0].is_multicam());
    assert_eq!(st.timeline_clips[0].media_id, v1);
    assert!(st.switch_multicam_angle(mc_id, 1));
    assert_eq!(st.timeline_clips[0].media_id, v2);
    assert!(st.flatten_multicam_clip(mc_id));
    assert!(!st.timeline_clips[0].is_multicam());
    assert!(st.undo_timeline());
    assert!(st.undo_timeline());
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 2);

    // 5. Split scenes at real source cut times + atomic Undo
    let main_cid = st.timeline_clips[0].id;
    let parts = st.split_timeline_clip_at_source_times(main_cid, &[5.0, 5.05, 12.0, 19.99]);
    assert_eq!(parts, 3, "5.05 deduplicated and 19.99 too close to end");
    assert_eq!(st.timeline_clips.len(), 4);
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 2);

    // 6. Crop + Trim clip window + Replace clip + Vocal isolation + Restore LUT + Variable speed curve
    st.select_single_timeline_clip(main_cid);
    assert!(!st.can_trim_clip_dialog(main_cid), "full untrimmed clip without Range must disable Trim clip");
    let crop_1_1 = ClipCropRect::centered_for_aspect(16.0 / 9.0, 1.0);
    assert!(!crop_1_1.is_full());
    assert!(st.apply_crop_to_selected_clip(crop_1_1));
    assert!(st.selected_timeline_clip().unwrap().has_active_effects());

    assert!(st.set_clip_source_trim_window(main_cid, 2.0, 14.0));
    assert!(st.can_trim_clip_dialog(main_cid), "trimmed clip with handles must enable Trim clip");
    assert!((st.selected_timeline_clip().unwrap().duration_secs() - 12.0).abs() < 1e-4);

    assert!(st.replace_timeline_clip_media(main_cid, v2));
    assert_eq!(st.selected_timeline_clip().unwrap().media_id, v2);
    assert!((st.selected_timeline_clip().unwrap().duration_secs() - 10.0).abs() < 1e-4, "clamped to v2 duration");

    assert_eq!(st.set_selected_clips_vocal_isolation_mode(Some(false)), 1);
    assert!(st.selected_timeline_clip().unwrap().quick_tools.vocal_isolation);
    assert!(!st.selected_timeline_clip().unwrap().quick_tools.vocal_isolation_keep);
    assert_eq!(st.set_selected_clips_vocal_isolation_mode(Some(true)), 1);
    assert!(st.selected_timeline_clip().unwrap().quick_tools.vocal_isolation_keep);
    assert_eq!(st.set_selected_clips_vocal_isolation_mode(None), 1);
    assert!(!st.selected_timeline_clip().unwrap().quick_tools.vocal_isolation);

    assert_eq!(st.apply_selected_clips_restore_lut(Some("Rec709".to_owned())), 1);
    assert_eq!(st.selected_timeline_clip().unwrap().meta.restore_lut.as_deref(), Some("Rec709"));

    assert!(!st.selected_timeline_clip().unwrap().has_variable_speed());
    assert!(st.set_selected_clip_variable_speed(true));
    assert!(st.selected_timeline_clip().unwrap().has_variable_speed());
    assert!(st.update_clip_speed_curve_point(main_cid, 2, 3.5));
    assert!((st.selected_timeline_clip().unwrap().effective_speed_at(0.5) - 3.5).abs() < 1e-3);

    // 7. Range (`I`, `O`, `Shift+X`, `Alt+X`) + Pre-render range merging
    st.set_timeline_range_in(1.5);
    st.set_timeline_range_out(6.5);
    assert_eq!(st.effective_timeline_range(), Some((1.5, 6.5)));
    assert!(st.select_timeline_range_by_selected_clips());
    assert!(st.clear_timeline_range());
    assert_eq!(st.effective_timeline_range(), None);

    st.add_prerendered_range(0.0, 5.0);
    st.add_prerendered_range(4.98, 9.0);
    st.add_prerendered_range(12.0, 15.0);
    assert_eq!(st.prerendered_ranges.len(), 2);
    assert!((st.prerendered_ranges[0].1 - 9.0).abs() < 1e-4);

    // 8. Edit > Apply as a LIVE photo (Photo only!)
    assert!(!st.apply_live_photo_motion_selected_clip(), "must reject Video clip");
    let photo_cid = st.add_media_to_timeline(p1, 0.0, 1.0, "12:00:10".to_owned()).unwrap();
    st.select_single_timeline_clip(photo_cid);
    assert!(st.apply_live_photo_motion_selected_clip());
    assert_eq!(st.selected_timeline_clip().unwrap().transform_keyframes.scale_x.len(), 2);

    // 9. Pure-Rust audio cross-correlation (`Sync video and audio`) recovers exact lag
    let mut ref_env = vec![0.02_f32; 400]; // 4.0s at 100 Hz
    let mut sec_env = vec![0.02_f32; 300]; // 3.0s at 100 Hz
    for i in 0..40 {
        let pulse = ((i as f32) * 0.25).sin().abs() * 0.9;
        ref_env[125 + i] = pulse; // peak starts at 1.25s in reference
        sec_env[i] = pulse;       // peak starts at 0.00s in secondary -> lag = +1.25s
    }
    let (lag, conf) = estimate_audio_sync_lag_secs(&ref_env, &sec_env, 100.0, 3.0)
        .expect("must detect synthetic audio sync peak");
    assert!((lag - 1.25).abs() <= 0.02, "expected lag ~1.25s, got {lag}");
    assert!(conf > 0.9, "expected strong correlation, got {conf}");
    assert!(st.apply_audio_sync_position(photo_cid, 2.25));
    assert!(!st.timeline.main_track_magnet, "syncing main track clip disables main track magnet");

    // 10. SavedClipPreset JSON round-trip & apply
    let lead = st.timeline_clips.iter().find(|c| c.id == main_cid).unwrap();
    let preset = SavedClipPreset::from_clip("My \"Cine\" Look".to_owned(), lead, true, true, true, true);
    let json = serialize_clip_presets_json(std::slice::from_ref(&preset));
    let parsed = parse_clip_presets_json(&json);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "My \"Cine\" Look");
    assert_eq!(parsed[0].restore_lut.as_deref(), Some("Rec709"));
    st.select_single_timeline_clip(photo_cid);
    assert_eq!(st.apply_saved_preset_to_selected_clips(&parsed[0]), 1);
    assert_eq!(st.selected_timeline_clip().unwrap().meta.restore_lut.as_deref(), Some("Rec709"));
}

#[test]
fn video_basic_inspector_all_18_sections_domain_undo_cv_and_relight_keyframes() {
    let mut st = EditorWorkspaceState::new_project("VideoBasicAll18", "C:/Drafts");
    // CapCut 10.0 default: Blend starts collapsed (`VideoBlendGroupView { collapsed: true }`).
    assert!(!st.blend_expanded);

    let m1 = st.add_imported_media(
        "C:/Videos/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "16:00:00".to_owned(),
    );
    let m2 = st.add_imported_media(
        "C:/Videos/b.mp4".to_owned(),
        "b.mp4".to_owned(),
        MediaAssetKind::Video,
        8.0,
        1920,
        1080,
        30.0,
        "16:00:01".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "16:00:02".to_owned()).unwrap();
    let c2 = st.add_media_to_timeline(m2, 0.0, 1.0, "16:00:03".to_owned()).unwrap();

    // 1. Per-clip isolation + atomic Undo/Redo + active effect pills (`active_effect_badges`).
    st.select_single_timeline_clip(c1);
    assert!(st.mutate_selected_clip_quick_tools(true, |q| q.enhance_quality = true));
    assert!(st.mutate_selected_basic_fx(true, |fx| {
        fx.eye_contact_enabled = true;
        fx.remove_flickers_enabled = true;
        fx.motion_blur_enabled = true;
    }));
    let clip1 = st.timeline_clips.iter().find(|c| c.id == c1).unwrap();
    let clip2 = st.timeline_clips.iter().find(|c| c.id == c2).unwrap();
    let badges1 = clip1.active_effect_badges();
    assert!(badges1.contains(&"Enhance quality"));
    assert!(badges1.contains(&"Eye contact"));
    assert!(badges1.contains(&"Remove flickers"));
    assert!(badges1.contains(&"Motion blur"));
    assert!(clip2.active_effect_badges().is_empty(), "clip 2 must stay isolated");
    assert!(clip1.video_fx_processing_signature("C:/Videos/a.mp4").is_some());
    assert!(clip2.video_fx_processing_signature("C:/Videos/b.mp4").is_none());

    // Undo reverts basic_fx cleanly while keeping clip 1's enhance_quality until next Undo.
    assert!(st.undo_timeline());
    assert!(!st.selected_basic_fx().unwrap().eye_contact_enabled);
    assert!(st.undo_timeline());
    assert!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().active_effect_badges().is_empty());

    // 2. Relight multi-light keyframes (`< ◇ >` toggle, interpolate, jump) + JSON preset round-trip.
    st.select_single_timeline_clip(c1);
    let c1_start = st.timeline_clips.iter().find(|c| c.id == c1).unwrap().start_secs;
    st.timeline_playhead_secs = c1_start + 1.0;
    assert!(st.mutate_selected_basic_fx(true, |fx| {
        fx.relight_enabled = true;
        fx.relight_light_idx = 0;
        fx.relight_lights[0].intensity = 20.0;
    }));
    assert!(st.toggle_relight_keyframe_at_playhead(RelightKeyframeField::Intensity));
    st.timeline_playhead_secs = c1_start + 5.0;
    assert!(st.set_selected_relight_value(RelightKeyframeField::Intensity, 80.0, None, true));
    let nav_at_5 = st.relight_keyframe_nav_state(RelightKeyframeField::Intensity);
    assert!(nav_at_5.enabled && nav_at_5.at_keyframe && nav_at_5.has_prev && !nav_at_5.has_next);
    // Midpoint t=c1_start+3.0s interpolates linearly halfway between 20.0 and 80.0 -> 50.0.
    let eval_mid = effective_relight_lights_at(
        st.timeline_clips.iter().find(|c| c.id == c1).unwrap(),
        c1_start + 3.0,
    );
    assert_eq!(eval_mid.len(), 2);
    assert!((eval_mid[0].intensity - 50.0).abs() < 1e-3);
    // Jump previous keyframe returns playhead to c1_start + 1.0s.
    assert!(st.jump_relight_keyframe(RelightKeyframeField::Intensity, false));
    assert!((st.timeline_playhead_secs - (c1_start + 1.0)).abs() < 1e-4);

    let rec = RelightPresetRecord::from_light(
        "Studio \"Warm\"".to_owned(),
        &st.selected_basic_fx().unwrap().relight_lights[0],
    );
    let json = serialize_relight_presets_json(std::slice::from_ref(&rec));
    let parsed = parse_relight_presets_json(&json);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "Studio \"Warm\"");
    assert_eq!(parsed[0].color_rgb, rec.color_rgb);

    // 3. AI movement procedural curves (`Dynamic`, `Zoom`, `Shake`, `Soft`) produce non-trivial motion.
    for preset in 1..=4 {
        assert!(st.mutate_selected_basic_fx(false, |fx| {
            fx.ai_movement_enabled = true;
            fx.ai_movement_preset_idx = preset;
            fx.ai_movement_scale = 50.0;
            fx.ai_movement_rotation = 30.0;
            fx.ai_movement_distance = 60.0;
        }));
        let clip_now = st.timeline_clips.iter().find(|c| c.id == c1).unwrap();
        let mv = effective_ai_movement_offset(clip_now, c1_start + 1.37);
        assert_ne!(mv, AiMovementOffset::default(), "AI movement preset {preset} must animate");
    }

    // 4. Canvas `Apply to all` copies to all unlocked visual clips and respects locked tracks!
    assert!(st.mutate_selected_basic_fx(true, |fx| {
        fx.canvas_enabled = true;
        fx.canvas_mode_idx = 2; // Color
        fx.canvas_color_rgb = [0x12, 0x34, 0x56];
    }));
    assert!(st.apply_canvas_to_all());
    let c2_fx = &st.timeline_clips.iter().find(|c| c.id == c2).unwrap().meta.basic_fx;
    assert!(c2_fx.canvas_enabled);
    assert_eq!(c2_fx.canvas_mode_idx, 2);
    assert_eq!(c2_fx.canvas_color_rgb, [0x12, 0x34, 0x56]);

    // 5. Pure-Rust CV `Camera tracking` template tracker tracks a moving bright block accurately.
    const W: usize = 64;
    const H: usize = 48;
    let mut frames = Vec::new();
    for f in 0..6 {
        let mut buf = vec![20u8; W * H];
        let bx = 14 + f * 5;
        let by = 16 + f * 2;
        for y in by..(by + 10) {
            for x in bx..(bx + 10) {
                buf[y * W + x] = 235;
            }
        }
        frames.push(buf);
    }
    let init_roi = [
        (14.0 + 5.0) / (W as f32),
        (16.0 + 5.0) / (H as f32),
        10.0 / (W as f32),
        10.0 / (H as f32),
    ];
    let tracked = track_template_sequence_luma(&frames, W, H, init_roi);
    assert_eq!(tracked.len(), 6);
    let expected_end_x = (14.0 + 25.0 + 5.0) / (W as f32);
    assert!(
        (tracked[5].0 - expected_end_x).abs() < 0.06,
        "tracker must follow moving target (expected ~{expected_end_x:.3}, got {:.3})",
        tracked[5].0
    );

    // 6. Pure-Rust CV `Auto reframe` saliency tracker pulls center toward bright moving subject.
    let sal = analyze_saliency_centers_luma(&frames, W, H, 1, 1);
    assert_eq!(sal.len(), 6);
    assert!(sal[5].0 > sal[0].0, "saliency center must shift right with moving subject");
    assert!(st.apply_auto_reframe_result(c1, 135.0, vec![(0.0, 0.0, 0.0), (5.0, -120.0, 0.0)], Some("9:16")));
    assert_eq!(st.details.aspect_ratio, "9:16");
    assert_eq!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().transform_keyframes.pos_x.len(), 2);

    // 7. Local AI remix style keyword detector.
    assert_eq!(detect_local_ai_remix_style("Make this cinematic noir"), Some("cinematic"));
    assert_eq!(detect_local_ai_remix_style("black and white film"), Some("bw"));
    assert_eq!(detect_local_ai_remix_style("replace background dog with dragon"), None);
}

#[test]
fn apply_generated_captions_delete_current_and_multi_hour_zoom_work_end_to_end() {
    let mut st = EditorWorkspaceState::new_project("AutoCap7h", "C:/Drafts");

    // 1. `apply_generated_captions` supports atomic `Ctrl+Z` / `Ctrl+Shift+Z` for both
    //    additive stacking (`delete_current = false`) and replacing (`delete_current = true`).
    let pass1 = vec![CaptionClip {
        id: 0,
        lane_index: 0,
        start_secs: 0.0,
        end_secs: 2.0,
        text: "First caption".to_owned(),
        ..CaptionClip::default()
    }];
    assert_eq!(st.apply_generated_captions(pass1, false), 1);
    assert_eq!(st.caption_clips.len(), 1);
    assert_eq!(st.caption_clips[0].text, "First caption");

    let pass2 = vec![CaptionClip {
        id: 0,
        lane_index: 0,
        start_secs: 0.5,
        end_secs: 2.5,
        text: "Replaced caption".to_owned(),
        ..CaptionClip::default()
    }];
    assert_eq!(st.apply_generated_captions(pass2, true), 1);
    assert_eq!(st.caption_clips.len(), 1);
    assert_eq!(st.caption_clips[0].text, "Replaced caption");

    // Undo restores the deleted first caption atomically!
    assert!(st.undo_timeline());
    assert_eq!(st.caption_clips.len(), 1);
    assert_eq!(st.caption_clips[0].text, "First caption");

    // Redo re-applies the replacement atomically!
    assert!(st.redo_timeline());
    assert_eq!(st.caption_clips.len(), 1);
    assert_eq!(st.caption_clips[0].text, "Replaced caption");

    // Undo twice returns cleanly to 0 captions.
    assert!(st.undo_timeline());
    assert!(st.undo_timeline());
    assert!(st.caption_clips.is_empty());

    // 2. Multi-hour 7h40m08s (`27_608.27s`) clip scales cleanly to ~33% of viewport width!
    let dur_7h40m = 7.0 * 3600.0 + 40.0 * 60.0 + 8.0 + 8.0 / 30.0;
    let mid = st.add_imported_media(
        "C:/Videos/Belajar Python OOP (Tutorial Lengkap).mp4".to_owned(),
        "Belajar Python OOP (Tutorial Lengkap).mp4".to_owned(),
        MediaAssetKind::Video,
        dur_7h40m,
        1920,
        1080,
        30.0,
        "19:20:00".to_owned(),
    );
    let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "19:20:00".to_owned()).unwrap();
    st.zoom_for_first_clip_in_empty_timeline(650.0, 50.0);
    let pps = 16.0 * 2.0_f32.powf((st.timeline.zoom_level - 0.35) * 10.0);
    let clip_w_px = pps * (dur_7h40m as f32);
    assert!(
        (clip_w_px - 198.0).abs() < 3.0,
        "7h40m clip must span ~33% of 600px canvas (~198px), got {clip_w_px}"
    );
    assert!(pps <= 0.008, "7h40m auto-zoom must enter CapCut 10:00:00 ruler tier (pps={pps})");

    let min_z = TimelineToolState::min_zoom_for_duration(dur_7h40m, 650.0, 50.0);
    assert!(min_z < 0.0, "multi-hour timeline must unlock extended negative zoom floor");
    st.timeline.zoom_out_with_floor(min_z);
    assert!(st.timeline.zoom_level >= min_z - 1e-5);

    // 3. Splitting the 7h40m clip into 4 segments produces 4 pieces each strictly <= 2 hours!
    let split_pts = [6900.0, 13800.0, 20700.0];
    for &t in &split_pts {
        st.timeline_playhead_secs = t;
        // Select the clip spanning `t`.
        let target_id = st
            .timeline_clips
            .iter()
            .find(|c| c.start_secs < t && c.end_secs() > t)
            .map(|c| c.id)
            .unwrap_or(cid);
        st.select_single_timeline_clip(target_id);
        assert!(st.split_timeline_at_playhead(), "split at {t}s must succeed");
    }
    assert_eq!(st.timeline_clips.len(), 4);
    assert!(
        st.timeline_clips.iter().all(|c| c.duration_secs() <= 7200.0),
        "all 4 split clips must be <= 2 hours (7200s)"
    );
}

#[test]
fn two_hour_4000_captions_selection_edit_undo_and_delete_stay_fast() {
    let mut st = EditorWorkspaceState::new_project("TwoHour4k", "C:/Drafts");
    let make_batch = |n: usize| -> Vec<CaptionClip> {
        (0..n)
            .map(|i| {
                let s = (i as f64) * 1.77;
                CaptionClip {
                    id: 0,
                    lane_index: 0,
                    start_secs: s,
                    end_secs: s + 1.65,
                    text: format!("Kalimat nomor {i} silakan lihat dulu ya"),
                    ..CaptionClip::default()
                }
            })
            .collect()
    };

    let t0 = std::time::Instant::now();
    assert_eq!(st.apply_generated_captions(make_batch(4_000), false), 4_000);
    assert!(st.has_selected_caption_clips());
    let eff = st.selected_caption_clip_ids_effective();
    assert_eq!(eff.len(), 4_000);
    assert_eq!(st.selected_caption_clip_id_set().len(), 4_000);

    // Shift all 4,000 selected captions together, verify exact offset.
    assert!(st.shift_caption_clips(&eff, 1.5));
    assert!((st.caption_clips[0].start_secs - 1.5).abs() < 1e-6);

    // Second additive pass overlapping 4,000 clips promotes to lane 1 in O((N+M) log N).
    assert_eq!(st.apply_generated_captions(make_batch(4_000), false), 4_000);
    assert_eq!(st.caption_clips.len(), 8_000);
    assert_eq!(st.caption_lane_count(), 2);

    // Undo / redo & bulk delete of 4,000 selected captions must all stay linear-time.
    assert!(st.undo_timeline());
    assert_eq!(st.caption_clips.len(), 4_000);
    assert!(st.redo_timeline());
    assert_eq!(st.caption_clips.len(), 8_000);
    let lane1_ids: Vec<u64> = st
        .caption_clips
        .iter()
        .filter(|c| c.lane_index == 1)
        .map(|c| c.id)
        .collect();
    assert_eq!(lane1_ids.len(), 4_000);
    st.set_caption_clip_selection(lane1_ids);
    assert!(st.delete_selected_caption_clip());
    assert_eq!(st.caption_clips.len(), 4_000);
    assert!(st.undo_timeline());
    assert_eq!(st.caption_clips.len(), 8_000);

    let elapsed = t0.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(3),
        "4,000-caption selection/edit/undo/delete suite took too long: {elapsed:?}"
    );
}

#[test]
fn default_text_clip_add_style_isolation_undo_and_preset_save_work() {
    let mut st = EditorWorkspaceState::new_project("TextClipDomain", "C:/Drafts");
    let t1 = st
        .add_default_text_clip(0.0, DEFAULT_TEXT_DURATION_SECS)
        .expect("Default text clip must insert on unlocked track");
    assert_eq!(st.caption_clips.len(), 1);
    assert!(st.selected_overlay_is_text());
    assert_eq!(st.text_inspector_tab, 0);
    assert_eq!(st.text_inspector_subtab, 0);
    let c1 = st.selected_text_clip().unwrap();
    assert_eq!(c1.text, "Default text");
    assert_eq!(c1.lane_index, 0);
    assert!((c1.duration_secs() - DEFAULT_TEXT_DURATION_SECS).abs() < 1e-6);
    assert!(
        (c1.effective_style(&st.caption_style).font_size - DEFAULT_TEXT_FONT_SIZE).abs() < 1e-6
    );
    assert_eq!(c1.effective_style(&st.caption_style).font_family, "System");

    // Overlapping second Default text promotes cleanly to lane 1; non-overlapping reuses lane 0.
    let t2 = st.add_default_text_clip(1.0, 2.0).unwrap();
    assert_eq!(
        st.caption_clips.iter().find(|c| c.id == t2).unwrap().lane_index,
        1
    );
    let t3 = st.add_default_text_clip(5.0, 2.0).unwrap();
    assert_eq!(
        st.caption_clips.iter().find(|c| c.id == t3).unwrap().lane_index,
        0
    );

    // Player transform on a Text clip stays isolated from shared `caption_style` (`apply_to_all` true).
    st.caption_style.apply_to_all = true;
    assert!(st.apply_caption_player_transform(t1, Some([0.1, -0.2]), Some(1.4), Some(Some(0.6)), Some(12.0)));
    assert_eq!(st.caption_style.pos_offset_norm, [0.0, 0.0]);
    assert!((st.caption_style.scale - 1.0).abs() < 1e-6);
    let c1_after = st.caption_clips.iter().find(|c| c.id == t1).unwrap();
    assert_eq!(c1_after.effective_pos_offset(&st.caption_style), [0.1, -0.2]);
    assert!((c1_after.effective_scale(&st.caption_style) - 1.4).abs() < 1e-5);

    // Subtitle exporters skip `TextOverlayKind::Text` clips.
    assert!(format_captions_as_srt(&st.caption_clips).is_empty());
    assert!(format_captions_as_txt(&st.caption_clips).is_empty());

    // Saving preset captures the active text clip's style.
    st.select_single_caption_clip(t1);
    let preset_name = st.save_selected_text_preset().unwrap();
    assert_eq!(preset_name, "Preset 1");
    assert_eq!(st.text_presets.len(), 1);
    assert!((st.text_presets[0].style.font_size - DEFAULT_TEXT_FONT_SIZE).abs() < 1e-6);

    // Undo / redo reverses and restores inserted Default text clips cleanly.
    assert!(st.undo_timeline());
    assert_eq!(st.caption_clips.len(), 2);
    assert!(st.redo_timeline());
    assert_eq!(st.caption_clips.len(), 3);
}

#[test]
fn text_basic_caption_style_presets_alignment_effects_and_resets_work() {
    let mut style = CaptionClip::default_text_style();
    assert_eq!(style.alignment, CaptionTextAlignment::Center);
    assert!(!style.alignment.is_vertical());
    assert_eq!(style.color_rgba, [255, 255, 255, 255]);
    assert_eq!(style.char_spacing, 0.0);
    assert_eq!(style.line_spacing, 0.0);
    assert!(style.uniform_scale);
    assert!(style.blend_enabled);
    assert!((style.opacity - 100.0).abs() < 1e-6);
    assert_eq!(TEXT_PRESET_STYLES.len(), 22);

    // Card 2 (idx 1, `Black letters and white edges`): black fill + white 30px stroke (`VECreator.dll`).
    style.apply_preset_style(Some(1));
    assert_eq!(style.preset_style_index, Some(1));
    assert_eq!(style.color_rgba, [0x00, 0x00, 0x00, 0xFF]);
    assert!(style.stroke_enabled);
    assert_eq!(style.stroke_color_rgba, [0xFF, 0xFF, 0xFF, 0xFF]);
    assert!((style.stroke_thickness - 30.0).abs() < 1e-4);

    // Card 3 (idx 2, `Black Shadow of White`): crisp offset drop shadow (`opacity=65, blur=0, dist=8, angle=-45`).
    style.apply_preset_style(Some(2));
    assert!(!style.stroke_enabled);
    assert!(style.shadow_enabled);
    assert!((style.shadow_opacity - 65.0).abs() < 1e-4);
    assert!((style.shadow_blur - 0.0).abs() < 1e-4);
    assert!((style.shadow_distance - 8.0).abs() < 1e-4);
    assert!((style.shadow_angle_deg - (-45.0)).abs() < 1e-4);

    // Card 4 (idx 3, `Black fuzzy shadows in white`): centered fuzzy shadow (`opacity=100, blur=50, dist=0`).
    style.apply_preset_style(Some(3));
    assert!(style.shadow_enabled);
    assert!((style.shadow_opacity - 100.0).abs() < 1e-4);
    assert!((style.shadow_blur - 50.0).abs() < 1e-4);
    assert!((style.shadow_distance - 0.0).abs() < 1e-4);

    // Card 5 (idx 4, `Yellow black edge`): `#F0FF00` fill + black stroke (`thickness=30`).
    style.apply_preset_style(Some(4));
    assert_eq!(style.preset_style_index, Some(4));
    assert_eq!(style.color_rgba, [0xF0, 0xFF, 0x00, 0xFF]);
    assert!(style.stroke_enabled);
    assert_eq!(style.stroke_color_rgba, [0x00, 0x00, 0x00, 0xFF]);
    assert!(!style.background_enabled && !style.shadow_enabled);

    // Card 10 (idx 9, `Black letters and white translucent bottom`): white 50% opacity plate.
    style.apply_preset_style(Some(9));
    assert!(style.background_enabled);
    assert_eq!(style.color_rgba, [0x00, 0x00, 0x00, 0xFF]);
    assert_eq!(style.background_color_rgba, [0xFF, 0xFF, 0xFF, 0xFF]);
    assert!((style.background_opacity - 50.0).abs() < 1e-4);

    // Card 20 (idx 19, `White letters red glow`): `#FF0855` glow (`intensity=40, range=45`).
    style.apply_preset_style(Some(19));
    assert!(!style.stroke_enabled && !style.background_enabled);
    assert!(style.glow_enabled);
    assert_eq!(style.glow_color_rgba, [0xFF, 0x08, 0x55, 0xFF]);
    assert!((style.glow_intensity - 40.0).abs() < 1e-4);
    assert!((style.glow_range - 45.0).abs() < 1e-4);

    // Selecting None (`⊘`) clears preset effects and restores opaque white fill.
    style.apply_preset_style(None);
    assert_eq!(style.preset_style_index, None);
    assert_eq!(style.color_rgba, [255, 255, 255, 255]);
    assert!(!style.glow_enabled && !style.stroke_enabled && !style.background_enabled && !style.shadow_enabled);

    // Transform / curve resets restore defaults cleanly.
    style.alignment = CaptionTextAlignment::VerticalRight;
    assert!(style.alignment.is_vertical());
    style.pos_offset_norm = [0.25, -0.15];
    style.scale = 1.75;
    style.uniform_scale = false;
    style.rotation_deg = 22.5;
    style.reset_transform();
    assert_eq!(style.pos_offset_norm, [0.0, 0.0]);
    assert!((style.scale - 1.0).abs() < 1e-6);
    assert!(style.uniform_scale);
    assert!(style.rotation_deg.abs() < 1e-6);

    style.curve_enabled = true;
    style.curve_strength = 120.0;
    style.reset_curve();
    assert!(!style.curve_enabled && (style.curve_strength - 72.0).abs() < 1e-6);

    // `Text > Bubble` catalog & style application / reset.
    assert!(TEXT_BUBBLE_PRESETS.len() >= 36);
    assert!(TEXT_BUBBLE_PRESETS.iter().any(|b| b.commercial_free));
    assert!(TEXT_BUBBLE_PRESETS.iter().any(|b| !b.commercial_free));
    assert_eq!(style.bubble_style_index, None);
    style.apply_bubble_style(Some(3));
    assert_eq!(style.bubble_style_index, Some(3));
    assert_eq!(TEXT_BUBBLE_PRESETS[3].shape, BubbleShapeKind::FluffyCloud);
    style.apply_bubble_style(Some(999));
    assert_eq!(style.bubble_style_index, None);
    style.apply_bubble_style(Some(0));
    assert_eq!(style.bubble_style_index, Some(0));
    style.reset_bubble();
    assert_eq!(style.bubble_style_index, None);

    // `Text > Effects` domain category & reset helpers.
    assert_eq!(
        TextEffectCategory::ALL,
        &[
            TextEffectCategory::Trending,
            TextEffectCategory::Christmas,
            TextEffectCategory::NewYear,
            TextEffectCategory::Classic,
            TextEffectCategory::New,
            TextEffectCategory::Hits,
        ]
    );
    assert!(TextEffectCategory::Trending.has_none_tile());
    assert!(TextEffectCategory::Classic.has_none_tile());
    assert!(TextEffectCategory::Christmas.has_none_tile());
    assert!(TextEffectCategory::ALL.iter().all(|c| c.has_none_tile()));
    assert_eq!(style.text_effect_index, None);
    assert_eq!(style.text_effect_asset_id, None);
    style.apply_text_effect_asset(Some(2), Some("7551385749896039741".to_owned()));
    assert_eq!(style.text_effect_index, Some(2));
    assert_eq!(style.text_effect_asset_id.as_deref(), Some("7551385749896039741"));
    style.reset_text_effect();
    assert_eq!(style.text_effect_index, None);
    assert_eq!(style.text_effect_asset_id, None);

    // `Text > Effects` Trending & Christmas catalog + search/commercial filters.
    let trending = text_effects_matching(Some(TextEffectCategory::Trending), "", false);
    assert!(trending.len() >= 8);
    let xmas = text_effects_matching(Some(TextEffectCategory::Christmas), "", false);
    assert!(xmas.len() >= 8);
    let commercial_trending = text_effects_matching(Some(TextEffectCategory::Trending), "", true);
    assert!(commercial_trending.iter().all(|(_, s)| s.commercial_free));
    assert!(commercial_trending.len() < trending.len());
    let search_fire = text_effects_matching(None, "inferno", false);
    assert_eq!(search_fire.len(), 1);
    assert_eq!(search_fire[0].1.id, "trend_inferno_ember");

    style.apply_text_effect(Some(trending[0].0));
    assert_eq!(style.text_effect_index, Some(trending[0].0));
    style.apply_text_effect(Some(9999));
    assert_eq!(style.text_effect_index, None);

    // Verify all 6 categories (`Trending`, `Christmas`, `NewYear`, `Classic`, `New`, `Hits`) have
    // non-empty presets, unique IDs, and commercial + non-commercial entries.
    let mut seen_ids = std::collections::HashSet::new();
    for spec in TEXT_EFFECT_PRESETS {
        assert!(seen_ids.insert(spec.id), "duplicate TextEffectSpec id: {}", spec.id);
    }
    for &cat in TextEffectCategory::ALL {
        let items = text_effects_matching(Some(cat), "", false);
        assert!(items.len() >= 6, "category {:?} should have >= 6 effects", cat);
    }
    assert_eq!(
        text_effects_matching(Some(TextEffectCategory::Hits), "aqua", false)[0].1.id,
        "hits_aqua_berry"
    );

    // `Animation` (`In | Out | Loop`) domain defaults, duration clamping, and clear helpers.
    assert_eq!(
        TextAnimationKind::ALL,
        &[TextAnimationKind::In, TextAnimationKind::Out, TextAnimationKind::Loop]
    );
    assert_eq!(style.active_text_animation_id(TextAnimationKind::In), None);
    assert!((style.text_animation_duration(TextAnimationKind::In) - 0.5).abs() < 1e-6);
    assert!((style.text_animation_duration(TextAnimationKind::Loop) - 0.8).abs() < 1e-6);
    style.set_text_animation_duration(TextAnimationKind::In, 99.0);
    assert!((style.text_animation_duration(TextAnimationKind::In) - 5.0).abs() < 1e-6);
    style.set_text_animation_duration(TextAnimationKind::Out, 0.01);
    assert!((style.text_animation_duration(TextAnimationKind::Out) - 0.1).abs() < 1e-6);
    style.in_anim_id = Some("in_typewriter".to_owned());
    style.apply_text_animation(TextAnimationKind::In, None);
    assert_eq!(style.active_text_animation_id(TextAnimationKind::In), None);

    // `In` catalog part 1 & search filtering (`Typewriter`, `Phantom Smoke`, `Cross Glitter`, `Blue Wave`).
    let in_part1 = text_animations_matching(TextAnimationKind::In, "", false);
    assert!(in_part1.len() >= 24);
    assert_eq!(in_part1[0].1.id, "in_phantom_smoke");
    assert_eq!(in_part1[1].1.id, "in_soaked_in");
    assert_eq!(in_part1[2].1.id, "in_thunder_smoke");
    assert_eq!(in_part1[6].1.id, "in_cross_glitter");
    let tw = text_animations_matching(TextAnimationKind::In, "typewriter", false);
    assert!(tw.iter().any(|(_, s)| s.id == "in_typewriter"));
    assert!(tw.iter().any(|(_, s)| s.id == "in_neon_typing"));
    style.apply_text_animation(TextAnimationKind::In, Some("in_typewriter"));
    assert_eq!(style.active_text_animation_id(TextAnimationKind::In), Some("in_typewriter"));
    assert!((style.text_animation_duration(TextAnimationKind::In) - 1.0).abs() < 1e-6);

    // `In` catalog part 2 expands total `In` presets >= 38 (`f_009`..`f_021`).
    let all_in = text_animations_matching(TextAnimationKind::In, "", false);
    assert!(all_in.len() >= 38);
    assert!(find_text_animation("in_glitter_unfurl").is_some());
    assert!(find_text_animation("in_left_slide_in").is_some());
    assert!(find_text_animation("in_heart_hoop_in").is_some());

    // Verify all 3 `Animation` categories (`In`, `Out`, `Loop`) have unique IDs and full presets.
    let mut anim_ids = std::collections::HashSet::new();
    let mut anim_visuals = std::collections::HashSet::new();
    for spec in TEXT_ANIMATION_PRESETS {
        assert!(anim_ids.insert(spec.id), "duplicate TextAnimationSpec id: {}", spec.id);
        anim_visuals.insert(spec.card_visual());
    }
    assert!(anim_visuals.contains(&TextAnimationCardVisual::Typewriter));
    assert!(anim_visuals.contains(&TextAnimationCardVisual::ThunderSmoke));
    assert!(text_animations_matching(TextAnimationKind::Out, "", false).len() >= 16);
    assert!(text_animations_matching(TextAnimationKind::Loop, "", false).len() >= 16);
    style.apply_text_animation(TextAnimationKind::Out, Some("out_fade_out"));
    style.apply_text_animation(TextAnimationKind::Loop, Some("loop_swing"));
    assert_eq!(style.active_text_animation_id(TextAnimationKind::Out), Some("out_fade_out"));
    assert_eq!(style.active_text_animation_id(TextAnimationKind::Loop), Some("loop_swing"));

    // Runtime animation evaluator: Typewriter `In` reveal + Fade `Out` + Swing `Loop` + UTF-8 slicing.
    let mut tw_style = CaptionStyle::default();
    tw_style.apply_text_animation(TextAnimationKind::In, Some("in_typewriter"));
    tw_style.set_text_animation_duration(TextAnimationKind::In, 1.0);
    tw_style.apply_text_animation(TextAnimationKind::Out, Some("out_fade_out"));
    tw_style.set_text_animation_duration(TextAnimationKind::Out, 0.5);
    tw_style.apply_text_animation(TextAnimationKind::Loop, Some("loop_swing"));

    let f_start = evaluate_text_animation(0.0, 4.0, 0.0, &tw_style);
    assert!(f_start.visible_char_frac < 0.05 && f_start.show_typewriter_cursor);
    assert_eq!(slice_chars_by_fraction("Halo Dunia", 0.4, true), "Halo|");
    let f_mid = evaluate_text_animation(0.0, 4.0, 1.25, &tw_style);
    assert!((f_mid.visible_char_frac - 1.0).abs() < 1e-6);
    assert!(f_mid.rotation_delta_deg.abs() > 0.1, "Loop Swing should oscillate rotation");
    let f_end = evaluate_text_animation(0.0, 4.0, 3.9, &tw_style);
    assert!(f_end.alpha_mul < 0.5, "Out Fade should dim opacity near clip end");

    // `Text > Tracking` domain defaults, mode toggle, keyframes, and reset.
    let mut track_style = CaptionStyle::default();
    assert!(track_style.tracking_enabled);
    assert_eq!(track_style.tracking_mode, TextTrackingMode::None);
    assert_eq!(TextTrackingDirection::ALL.len(), 3);
    track_style.set_motion_tracking_mode(TextTrackingMode::MotionTracking);
    assert_eq!(track_style.tracking_mode, TextTrackingMode::MotionTracking);
    track_style.apply_motion_tracking_keyframes(vec![
        TextMotionTrackKeyframe {
            time_secs: 2.0,
            pos_offset_norm: [0.2, -0.1],
            scale_mul: 1.2,
        },
        TextMotionTrackKeyframe {
            time_secs: 0.5,
            pos_offset_norm: [-0.1, 0.05],
            scale_mul: 1.0,
        },
    ]);
    assert!(track_style.tracking_applied);
    assert_eq!(track_style.tracking_keyframes.len(), 2);
    assert!((track_style.tracking_keyframes[0].time_secs - 0.5).abs() < 1e-6);
    track_style.reset_motion_tracking();
    assert_eq!(track_style.tracking_mode, TextTrackingMode::None);
    assert!(!track_style.tracking_applied && track_style.tracking_keyframes.is_empty());

    // Evaluator linear interpolation + pure-Rust SAD luma tracker bridge (`Both` direction around anchor frame).
    let (w, h) = (32_usize, 32_usize);
    let mut frames = Vec::with_capacity(5);
    for step in 0..5_usize {
        let mut buf = vec![16_u8; w * h];
        let bx = 6 + step * 3;
        let by = 10 + step * 2;
        for r in by..(by + 8).min(h) {
            for c in bx..(bx + 8).min(w) {
                buf[r * w + c] = 240;
            }
        }
        frames.push(buf);
    }
    // Anchor at frame 2 (`bx=12, by=14`, center=`(16, 18)` in `32x32` -> `(0.5, 0.5625)`).
    let anchor_roi = [16.0 / 32.0, 18.0 / 32.0, 0.25, 0.25];
    let kfs = compute_text_tracking_keyframes_from_luma(
        &frames,
        w,
        h,
        0.0,
        2.0,
        2,
        anchor_roi,
        TextTrackingDirection::Both,
    );
    assert_eq!(kfs.len(), 5);
    track_style.apply_motion_tracking_keyframes(kfs);
    let (off_start, sc_start) = evaluate_text_motion_tracking(&track_style, 0.0);
    let (off_mid, _) = evaluate_text_motion_tracking(&track_style, 1.0);
    let (off_end, _) = evaluate_text_motion_tracking(&track_style, 2.0);
    assert!((sc_start - 1.0).abs() < 1e-6);
    assert!(off_start[0] < -0.10, "frame 0 left of anchor: got {:?}", off_start);
    assert!(off_mid[0].abs() < 0.04, "anchor frame ~0 offset: got {:?}", off_mid);
    assert!(off_end[0] > 0.10, "frame 4 right of anchor: got {:?}", off_end);

    // `Text to speech` domain catalog categories, lookup, and `CaptionStyle` slots.
    assert_eq!(TEXT_TO_SPEECH_CATEGORIES.len(), 28);
    assert_eq!(TEXT_TO_SPEECH_CATEGORIES[0], TtsVoiceCategory::Trending);
    assert_eq!(TEXT_TO_SPEECH_CATEGORIES[27], TtsVoiceCategory::Anime);
    assert!(TEXT_TO_SPEECH_VOICES.len() >= 40);
    let adam = find_tts_voice("adam_narration").expect("Adam voice in catalog");
    assert_eq!(adam.name, "Adam");
    assert!((-3..=3).contains(&adam.sapi_rate));
    assert!((0.75..=1.35).contains(&adam.pitch_ratio));

    let mut tts_style = CaptionStyle::default();
    assert!(tts_style.tts_voice_id.is_none());
    tts_style.set_tts_voice(Some("adam_narration"));
    assert_eq!(tts_style.tts_voice_id.as_deref(), Some("adam_narration"));
    tts_style.set_custom_tts_voice(Some("custom_1"));
    assert!(tts_style.tts_voice_id.is_none());
    assert_eq!(tts_style.tts_custom_voice_id.as_deref(), Some("custom_1"));
    tts_style.clear_tts_voice();
    assert!(tts_style.tts_voice_id.is_none() && tts_style.tts_custom_voice_id.is_none());

    // `Text to speech` filter engine, Favorites toggle, and Custom voices CRUD.
    let mut ws_tts = EditorWorkspaceState::new_project("TtsFilter", "C:/Projects");
    let def_trending = filter_text_to_speech_voices(
        TtsVoiceCategory::Trending,
        "",
        &TextToSpeechFilter::default(),
        &ws_tts.favorite_tts_voice_ids,
    );
    assert!(!def_trending.is_empty());
    let id_voices = filter_text_to_speech_voices(
        TtsVoiceCategory::Indonesian,
        "",
        &TextToSpeechFilter::default(),
        &ws_tts.favorite_tts_voice_ids,
    );
    assert!(id_voices.iter().any(|v| v.id == "id_hendra") && id_voices.iter().any(|v| v.id == "id_icha_pro"));

    let search_adam = filter_text_to_speech_voices(
        TtsVoiceCategory::Indonesian,
        "adam",
        &TextToSpeechFilter::default(),
        &ws_tts.favorite_tts_voice_ids,
    );
    assert!(search_adam.iter().any(|v| v.id == "adam_narration"));

    let mut flt = TextToSpeechFilter {
        commercial: TtsCommercialFilter::Commercial,
        age: TtsAgeFilter::Youth,
        gender: TtsGenderFilter::Female,
        ..TextToSpeechFilter::default()
    };
    assert_eq!(flt.active_count(), 3);
    let filtered = filter_text_to_speech_voices(
        TtsVoiceCategory::Indonesian,
        "",
        &flt,
        &ws_tts.favorite_tts_voice_ids,
    );
    assert!(filtered.iter().all(|v| v.is_commercial && v.age == TtsAgeFilter::Youth && v.gender == TtsGenderFilter::Female));
    flt.reset();
    assert_eq!(flt.active_count(), 0);

    assert!(filter_text_to_speech_voices(
        TtsVoiceCategory::Favorites,
        "",
        &flt,
        &ws_tts.favorite_tts_voice_ids,
    )
    .is_empty());
    assert!(ws_tts.toggle_favorite_tts_voice("id_icha_pro"));
    assert!(ws_tts.is_tts_voice_favorite("id_icha_pro"));
    let favs = filter_text_to_speech_voices(
        TtsVoiceCategory::Favorites,
        "",
        &flt,
        &ws_tts.favorite_tts_voice_ids,
    );
    assert_eq!(favs.len(), 1);
    assert_eq!(favs[0].id, "id_icha_pro");
    assert!(!ws_tts.toggle_favorite_tts_voice("id_icha_pro"));

    let cid = ws_tts.add_custom_tts_voice(
        "My Studio Voice".to_owned(),
        "C:/Audio/sample10s.wav".to_owned(),
        12.4,
        "10:45:00".to_owned(),
    );
    assert_eq!(ws_tts.custom_tts_voices.len(), 1);
    assert_eq!(ws_tts.custom_tts_voices[0].id, cid);
    assert!(ws_tts.remove_custom_tts_voice(&cid));
    assert!(ws_tts.custom_tts_voices.is_empty());

    // `Text > AI avatars` domain catalog categories, Frame modes, Background palettes, and `CaptionStyle` slots.
    assert_eq!(AI_AVATAR_CATEGORIES.len(), 21);
    assert_eq!(AI_AVATAR_CATEGORIES[0], AiAvatarCategory::MyAvatars);
    assert_eq!(AI_AVATAR_CATEGORIES[20], AiAvatarCategory::Casual);
    assert_eq!(AiAvatarFrameMode::ALL.len(), 4);
    assert!(AI_AVATAR_BG_COLORS.len() >= 48);
    assert!(AI_AVATAR_BG_IMAGES.len() >= 6);
    assert!(AI_AVATAR_PRESETS.len() >= 12);
    let leo = find_ai_avatar("leo_student_3d").expect("Leo-Student preset in catalog");
    assert!(leo.is_stylized && leo.has_glasses);
    assert!(find_ai_avatar_bg_image("bg_cozy_lamp").is_some());

    let mut av_style = CaptionStyle::default();
    assert!(av_style.ai_avatar_id.is_none());
    av_style.set_ai_avatar(Some("leo_student_3d"));
    av_style.ai_avatar_frame = AiAvatarFrameMode::HalfBody;
    av_style.ai_avatar_bg = AiAvatarBackground::PresetImage("bg_white_loft".to_owned());
    assert_eq!(av_style.ai_avatar_id.as_deref(), Some("leo_student_3d"));
    av_style.set_custom_ai_avatar(Some("custom_av_1"));
    assert!(av_style.ai_avatar_id.is_none());
    assert_eq!(av_style.ai_avatar_custom_id.as_deref(), Some("custom_av_1"));
    av_style.reset_ai_avatar();
    assert!(av_style.ai_avatar_id.is_none() && av_style.ai_avatar_custom_id.is_none());
    assert_eq!(av_style.ai_avatar_frame, AiAvatarFrameMode::FullBody);
    assert_eq!(av_style.ai_avatar_bg, AiAvatarBackground::None);

    // `Text > AI avatars` category filter, Background image favorites, and My avatars CRUD.
    assert!(filter_ai_avatars_by_category(AiAvatarCategory::MyAvatars).is_empty());
    let trending_av = filter_ai_avatars_by_category(AiAvatarCategory::Trending);
    assert!(trending_av.iter().any(|a| a.id == "amara_lifestyle") && trending_av.iter().any(|a| a.id == "leo_student_3d"));
    assert_eq!(trending_av[0].portrait_style, AiAvatarPortraitStyle::ParkBraidsHoodie);
    assert_eq!(trending_av[1].portrait_style, AiAvatarPortraitStyle::IndoorHijabSage);
    let covered_styles: std::collections::HashSet<AiAvatarPortraitStyle> =
        AI_AVATAR_PRESETS.iter().map(|a| a.portrait_style).collect();
    assert_eq!(covered_styles.len(), AiAvatarPortraitStyle::ALL.len());
    let gaming_av = filter_ai_avatars_by_category(AiAvatarCategory::Gaming);
    assert!(gaming_av.iter().all(|a| a.categories.contains(&AiAvatarCategory::Gaming)));

    let mut ws_av = EditorWorkspaceState::new_project("AiAvatarState", "C:/Projects");
    assert!(!ws_av.ai_avatar_notice_accepted);
    assert!(ws_av.toggle_favorite_ai_bg("bg_cozy_lamp"));
    assert!(ws_av.is_ai_bg_favorite("bg_cozy_lamp"));
    assert!(!ws_av.toggle_favorite_ai_bg("bg_cozy_lamp"));

    let cav = ws_av.add_custom_ai_avatar(
        "Photo Host".to_owned(),
        CustomAiAvatarSource::Photo,
        "C:/Photos/host.png".to_owned(),
        "11:20:00".to_owned(),
    );
    assert_eq!(ws_av.custom_ai_avatars.len(), 1);
    assert_eq!(ws_av.custom_ai_avatars[0].id, cav);
    assert_eq!(ws_av.custom_ai_avatars[0].source, CustomAiAvatarSource::Photo);
    assert!(ws_av.remove_custom_ai_avatar(&cav));
    assert!(ws_av.custom_ai_avatars.is_empty());

    // `Text > Yours` Favorites, Text template catalog, Brand presets, and Saved AI fonts CRUD.
    assert!(TEXT_TEMPLATE_PRESETS.len() >= 10);
    assert!(find_text_template("tpl_headline_pop").is_some());
    assert!(!filter_text_templates(Some(TextTemplateCategory::Title), false).is_empty());
    assert!(filter_text_templates(None, true).iter().all(|t| t.commercial_free));
    assert!(!filter_text_effects_for_tree_child(capcut_core::editor::TextTreeChild::EffectsNeon).is_empty());

    assert!(ws_av.toggle_favorite_text_effect("trend_gold_sparkle"));
    assert!(ws_av.is_text_effect_favorite("trend_gold_sparkle"));
    assert!(!ws_av.toggle_favorite_text_effect("trend_gold_sparkle"));

    assert!(ws_av.toggle_favorite_text_template("tpl_headline_pop"));
    assert!(ws_av.is_text_template_favorite("tpl_headline_pop"));
    assert!(!ws_av.toggle_favorite_text_template("tpl_headline_pop"));

    // Fresh CapCut 10.0 workspace starts with `"doa ibu778 ruang"` and empty `brand_text_presets` (`No content`).
    assert_eq!(ws_av.brand_space_name, "doa ibu778 ruang");
    assert_eq!(ws_av.brand_spaces.len(), 1);
    assert!(ws_av.brand_text_presets.is_empty());
    ws_av.load_sample_brand_text_presets();
    assert_eq!(ws_av.brand_text_presets.len(), 2);
    assert_eq!(ws_av.brand_text_presets[0].name, "brand_text_1");
    assert_eq!(ws_av.brand_text_presets[1].name, "brand_text_2");

    // Brand space switching and saved text preset Rename / Delete CRUD.
    let team_idx = ws_av.add_brand_space("Studio Team");
    assert_eq!(team_idx, 1);
    assert!(ws_av.switch_brand_space(team_idx));
    assert_eq!(ws_av.brand_space_name, "Studio Team");
    assert!(ws_av.switch_brand_space(0));
    assert_eq!(ws_av.brand_space_name, "doa ibu778 ruang");

    let saved_name = ws_av.save_selected_text_preset().unwrap();
    assert_eq!(saved_name, "Preset 1");
    assert!(ws_av.rename_text_preset(0, "Hero Title"));
    assert_eq!(ws_av.text_presets[0].name, "Hero Title");
    assert!(!ws_av.rename_text_preset(0, "   "));
    assert!(ws_av.remove_text_preset(0).is_some());
    assert!(ws_av.text_presets.is_empty());

    let fid = ws_av.add_saved_ai_font("Neon cyber 3D chrome", "12:00:00".to_owned());
    assert_eq!(ws_av.saved_ai_fonts.len(), 1);
    assert_eq!(ws_av.saved_ai_fonts[0].effect_id.as_deref(), Some("trend_neon_chrome"));
    assert!(ws_av.remove_saved_ai_font(&fid));
    assert!(ws_av.saved_ai_fonts.is_empty());

    // `Audio` catalog (Music, Sound effects, Seed Audio models).
    assert!(MUSIC_TRACK_CATALOG.len() >= 18);
    assert!(SOUND_EFFECT_CATALOG.len() >= 13);
    assert!(find_audio_track("mus_vibrant_horizons").is_some());
    assert!(find_audio_track("sfx_ding").is_some());
    let commercial_sfx = filter_audio_catalog(
        AudioLibraryKind::SoundEffect,
        Some(capcut_core::editor::AudioTreeChild::SfxTrending),
        "",
        true,
    );
    assert!(commercial_sfx.iter().all(|s| s.commercial_free));
    let search_gamelan = filter_audio_catalog(AudioLibraryKind::Music, None, "gamelan", false);
    assert_eq!(search_gamelan.len(), 1);
    assert_eq!(SeedAudioModel::SeedAudio1_5.credit_cost(), 15);
    assert!(!SEED_AUDIO_SHOWCASE_PROMPTS.is_empty());

    // `Audio` workspace state, favorites, Seed Audio history & copyright audit.
    assert_eq!(
        ws_av.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::GroupChild(
            capcut_core::editor::AudioTreeGroup::Music,
            capcut_core::editor::AudioTreeChild::MusicVlog,
        )
    );
    assert!(ws_av.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::Music));
    assert!(!ws_av.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::Yours));

    ws_av.click_audio_group(capcut_core::editor::AudioTreeGroup::Yours);
    assert!(ws_av.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::Yours));
    assert_eq!(
        ws_av.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::GroupChild(
            capcut_core::editor::AudioTreeGroup::Yours,
            capcut_core::editor::AudioTreeChild::Favorites,
        )
    );
    ws_av.click_audio_group(capcut_core::editor::AudioTreeGroup::Copyright);
    assert_eq!(
        ws_av.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::Copyright
    );
    ws_av.select_audio_child(
        capcut_core::editor::AudioTreeGroup::SoundEffects,
        capcut_core::editor::AudioTreeChild::SfxSwooshes,
    );
    assert!(ws_av.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::SoundEffects));

    assert!(ws_av.toggle_favorite_audio_music("mus_vibrant_horizons"));
    assert!(ws_av.is_audio_music_favorite("mus_vibrant_horizons"));
    assert!(ws_av.toggle_favorite_audio_sfx("sfx_ding"));
    assert!(ws_av.is_audio_sfx_favorite("sfx_ding"));
    ws_av.mark_audio_downloaded("mus_vibrant_horizons");
    assert!(ws_av.is_audio_downloaded("mus_vibrant_horizons"));

    let gen_id = ws_av.add_generated_audio_entry(
        "Subway synth pulse".to_owned(),
        "Subway synth pulse".to_owned(),
        SeedAudioModel::SeedAudio1_5,
        false,
        5.0,
        "C:/tmp/seed.wav".to_owned(),
        "12:00:00".to_owned(),
    );
    assert_eq!(ws_av.generated_audio_history.len(), 1);
    assert!(ws_av.remove_generated_audio_entry(&gen_id));
    assert!(ws_av.generated_audio_history.is_empty());

    assert_eq!(
        ws_av.check_timeline_audio_copyright(),
        AudioCopyrightOutcome::NoSoundOnTimeline
    );
    assert!(ws_av
        .add_recorded_voiceover(
            "C:/tmp/vibrant.wav".to_owned(),
            "Vibrant Horizons.wav".to_owned(),
            10.0,
            0.0,
            "12:00:00".to_owned(),
        )
        .is_some());
    assert_eq!(
        ws_av.check_timeline_audio_copyright(),
        AudioCopyrightOutcome::Passed { checked_clips: 1 }
    );
    assert!(ws_av
        .add_recorded_voiceover(
            "C:/tmp/positive.wav".to_owned(),
            "Positive Campaign.wav".to_owned(),
            10.0,
            12.0,
            "12:00:01".to_owned(),
        )
        .is_some());
    assert_eq!(
        ws_av.check_timeline_audio_copyright(),
        AudioCopyrightOutcome::IssuesFound {
            flagged_titles: vec!["Positive Campaign.wav".to_owned()],
        }
    );

    // `Stickers` catalog (Stickers, Shapes, GIPHY, AI styles).
    assert!(STICKER_CATALOG.len() >= 18);
    assert_eq!(SHAPE_CATALOG.len(), 8);
    assert_eq!(GIPHY_CATALOG.len(), 8);
    assert!(find_sticker_item("stk_panah_neon_arrow").is_some());
    assert!(find_sticker_item("shp_square").is_some());
    let panah = filter_sticker_catalog(StickerCatalogKind::Sticker, None, "panah", false);
    assert_eq!(panah.len(), 1);
    let com_stickers = filter_sticker_catalog(
        StickerCatalogKind::Sticker,
        Some(capcut_core::editor::StickerTreeChild::StickersTrending),
        "",
        true,
    );
    assert!(com_stickers.iter().all(|s| s.commercial_free));
    assert_eq!(AI_STICKER_SHOWCASE_PROMPTS[0], "a cupcake with a cherry on top");

    // `Stickers` workspace state, favorites, AI history, and overlay track placement.
    assert_eq!(
        ws_av.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::GroupChild(
            capcut_core::editor::StickerTreeGroup::Stickers,
            capcut_core::editor::StickerTreeChild::StickersTrending,
        )
    );
    assert!(ws_av.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Stickers));
    assert!(!ws_av.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Yours));

    ws_av.click_sticker_group(capcut_core::editor::StickerTreeGroup::Yours);
    assert!(ws_av.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Yours));
    assert_eq!(
        ws_av.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::GroupChild(
            capcut_core::editor::StickerTreeGroup::Yours,
            capcut_core::editor::StickerTreeChild::Favorites,
        )
    );
    ws_av.click_sticker_group(capcut_core::editor::StickerTreeGroup::Shapes);
    assert_eq!(
        ws_av.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::Shapes
    );
    ws_av.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Giphy,
        capcut_core::editor::StickerTreeChild::GiphyGifs,
    );
    assert!(ws_av.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Giphy));

    assert!(ws_av.toggle_favorite_sticker("stk_panah_neon_arrow"));
    assert!(ws_av.is_sticker_favorite("stk_panah_neon_arrow"));
    ws_av.mark_sticker_downloaded("stk_panah_neon_arrow");
    assert!(ws_av.is_sticker_downloaded("stk_panah_neon_arrow"));

    let ai_id = ws_av.add_generated_sticker_entry(
        "a cupcake with a cherry on top".to_owned(),
        "a cupcake with a cherry on...".to_owned(),
        AiStickerStyle::Cartoon3D,
        "C:/tmp/cupcake.png".to_owned(),
        "12:00:00".to_owned(),
    );
    assert_eq!(ws_av.generated_stickers.len(), 1);
    assert!(ws_av.remove_generated_sticker_entry(&ai_id));
    assert!(ws_av.generated_stickers.is_empty());

    let before_stk_clips = ws_av.timeline_clips.len();
    let (_smid, scid) = ws_av
        .add_sticker_overlay_clip(
            "C:/tmp/stk_arrow.png".to_owned(),
            "Panah Neon Arrow.png".to_owned(),
            3.0,
            256,
            256,
            0.0,
            "12:00:01".to_owned(),
        )
        .expect("overlay clip");
    let sclip = ws_av
        .timeline_clips
        .iter()
        .find(|c| c.id == scid)
        .expect("sticker clip");
    assert_eq!(sclip.track_index, 1);
    assert!(sclip.is_sticker_clip());
    assert!((sclip.transform.scale_x - 100.0).abs() < 0.01);
    assert_eq!(sclip.meta.custom_label.as_deref(), Some("Panah Neon Arrow"));
    assert_eq!(sclip.active_effect_badges(), vec!["Sticker: Panah Neon Arrow"]);
    assert!(ws_av.undo_timeline());
    assert_eq!(ws_av.timeline_clips.len(), before_stk_clips);
    assert!(ws_av.redo_timeline());
    assert_eq!(ws_av.timeline_clips.len(), before_stk_clips + 1);
}

#[test]
fn video_effect_catalog_covers_all_video_categories() {
    for &child in capcut_core::editor::EffectsTreeGroup::VideoEffects.children() {
        let items = crate::video_effects_for_category(child);
        assert!(
            !items.is_empty(),
            "expected at least one video effect in category {:?}",
            child
        );
    }
    let trending = crate::video_effects_for_category(
        capcut_core::editor::EffectsTreeChild::VideoTrending,
    );
    let top_titles: Vec<&str> = trending.iter().take(6).map(|s| s.title).collect();
    assert_eq!(
        top_titles,
        vec![
            "Spider Daze",
            "Glitch Tape",
            "Wet Cherry Stain",
            "Laser Nexus",
            "Rainbow Error",
            "Dot Grid",
        ]
    );
    assert!(trending[0].pro);
    assert!(!trending[5].pro);
    assert!(trending.iter().any(|s| s.title == "Red Safelight"));
    assert!(trending.iter().any(|s| s.title == "Gold Sparks"));
}

#[test]
fn body_effect_catalog_and_unified_filter_match_capcut_10() {
    for &child in capcut_core::editor::EffectsTreeGroup::BodyEffects.children() {
        let items = crate::effects_for_category(child);
        assert!(
            !items.is_empty(),
            "expected at least one body effect in category {:?}",
            child
        );
    }

    let selfie = crate::effects_for_category(capcut_core::editor::EffectsTreeChild::BodySelfie);
    assert_eq!(selfie.len(), 3);
    assert_eq!(selfie[0].title, "Flash");
    assert_eq!(selfie[1].title, "In My Heart");
    assert_eq!(selfie[2].title, "<3 Love");

    let image_items = crate::effects_for_category(capcut_core::editor::EffectsTreeChild::BodyImage);
    assert!(image_items.iter().any(|s| s.title == "Pug"));
    assert!(image_items.iter().any(|s| s.title == "Man 3"));
    assert!(image_items.iter().any(|s| s.title == "Man 4"));

    let retro_hits = crate::filter_effects_catalog(
        Some(crate::EffectsCatalogKind::Video),
        None,
        "retro",
        false,
    );
    assert!(retro_hits.iter().any(|s| s.title == "Glow Film Strip"));
    assert!(retro_hits.iter().any(|s| s.title == "Warm Film Grain"));

    let commercial_hits = crate::filter_effects_catalog(
        Some(crate::EffectsCatalogKind::Video),
        Some(capcut_core::editor::EffectsTreeChild::VideoTrending),
        "",
        true,
    );
    assert!(commercial_hits.iter().all(|s| s.commercial_free));
    assert!(!commercial_hits.is_empty());

    assert_eq!(
        crate::find_effect_preset("vfx_red_safelight").map(|s| s.title),
        Some("Red Safelight")
    );
    assert_eq!(
        crate::find_effect_preset("bfx_image_pug").map(|s| s.title),
        Some("Pug")
    );
}

#[test]
fn effects_workspace_navigation_favorites_and_apply_preserve_undo() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup, EffectsTreeSelection};

    let mut ws = EditorWorkspaceState::new_project("fx_test", "C:/tmp");
    assert_eq!(ws.selected_effects_nav, EffectsTreeSelection::default());
    assert!(ws.is_effects_group_expanded(EffectsTreeGroup::VideoEffects));
    assert!(!ws.is_effects_group_expanded(EffectsTreeGroup::BodyEffects));

    ws.click_effects_group(EffectsTreeGroup::BodyEffects);
    assert!(ws.is_effects_group_expanded(EffectsTreeGroup::BodyEffects));
    assert_eq!(
        ws.selected_effects_nav,
        EffectsTreeSelection::GroupChild(
            EffectsTreeGroup::BodyEffects,
            EffectsTreeChild::BodyTrending
        )
    );
    ws.click_effects_group(EffectsTreeGroup::Favorites);
    assert_eq!(ws.selected_effects_nav, EffectsTreeSelection::Favorites);

    assert!(ws.toggle_favorite_effect("vfx_red_safelight"));
    assert!(ws.is_effect_favorite("vfx_red_safelight"));
    assert!(!ws.toggle_favorite_effect("vfx_red_safelight"));
    assert!(!ws.is_effect_favorite("vfx_red_safelight"));

    // Apply onto empty timeline spawns an FX overlay clip at playhead.
    let (fx_clip_id, spawned) = ws
        .apply_effect_to_timeline(
            "vfx_red_safelight",
            Some("C:/tmp/fx_red_safelight.png".to_owned()),
            0.0,
            "12:00:00".to_owned(),
        )
        .expect("spawned fx clip");
    assert!(spawned);
    assert!(ws.is_effect_downloaded("vfx_red_safelight"));
    let fx_clip = ws
        .timeline_clips
        .iter()
        .find(|c| c.id == fx_clip_id)
        .expect("fx clip present");
    assert_eq!(fx_clip.track_index, 1);
    assert!(fx_clip.has_active_effects());
    assert_eq!(fx_clip.meta.active_effects, vec!["Red Safelight".to_owned()]);

    // Applying second effect when fx_clip is selected appends to active_effects, and can be removed.
    let (same_id, spawned2) = ws
        .apply_effect_to_timeline("bfx_image_pug", None, 0.5, "12:00:01".to_owned())
        .expect("attached effect");
    assert_eq!(same_id, fx_clip_id);
    assert!(!spawned2);
    assert!(ws.remove_effect_from_clip(fx_clip_id, "Pug"));
    let updated = ws
        .timeline_clips
        .iter()
        .find(|c| c.id == fx_clip_id)
        .unwrap();
    assert_eq!(updated.meta.active_effects, vec!["Red Safelight".to_owned()]);
    assert!(updated.active_effect_badges().contains(&"Red Safelight"));
}

#[test]
fn transition_catalog_covers_all_18_categories_and_search_matches_capcut_10() {
    for &cat in capcut_core::editor::TransitionTreeGroup::Transitions.children() {
        let items = crate::filter_transitions_catalog(Some(cat), "", false);
        assert!(
            !items.is_empty(),
            "expected at least one transition preset in category {:?}",
            cat
        );
    }

    let pull_in = crate::filter_transitions_catalog(None, "pull in", false);
    assert!(pull_in.iter().any(|t| t.title == "Pull In"));

    let overlay_comm = crate::filter_transitions_catalog(
        Some(capcut_core::editor::TransitionTreeChild::Overlay),
        "",
        true,
    );
    assert!(overlay_comm.iter().all(|t| t.commercial_free));
    assert!(overlay_comm.iter().any(|t| t.title == "Gray-out Swipe"));

    assert_eq!(
        crate::find_transition_preset("tr_card_spin").map(|t| t.title),
        Some("Card Spin")
    );
    assert_eq!(
        crate::find_transition_preset("tr_pisces_card").map(|t| t.title),
        Some("Pisces Card")
    );
}

#[test]
fn clip_in_transition_meta_and_normalized_progress_window_work() {
    let mut clip = crate::clip::TimelineClip {
        id: 1,
        media_id: 1,
        track_index: 0,
        start_secs: 2.0,
        trim_in_secs: 0.0,
        trim_out_secs: 4.0,
        transform: capcut_core::editor::VideoTransform::default(),
        transform_keyframes: capcut_core::editor::TransformKeyframes::default(),
        blend: capcut_core::editor::VideoBlendSettings::default(),
        volume_db: 0.0,
        disabled: false,
        quick_tools: crate::clip::ClipQuickTools::default(),
        meta: crate::clip::ClipExtendedMeta::default(),
    };
    assert!(!clip.has_active_effects());
    assert!(clip.transition_progress_at(2.1).is_none());

    clip.meta.in_transition = Some(crate::clip::ClipTransitionSpec {
        preset_id: "tr_card_spin".to_owned(),
        title: "Card Spin".to_owned(),
        duration_secs: 0.8,
    });
    assert!(clip.has_active_effects());
    let (tr, t0) = clip.transition_progress_at(2.4).expect("inside transition window");
    assert_eq!(tr.title, "Card Spin");
    assert!((t0 - 0.5).abs() < 1e-4);
    assert!(clip.transition_progress_at(3.5).is_none());
    assert!(clip.meta.clone_for_split().in_transition.is_none());
}

#[test]
fn transitions_workspace_navigation_favorites_apply_duration_and_undo_work() {
    use capcut_core::editor::{TransitionTreeChild, TransitionTreeGroup, TransitionTreeSelection};

    let mut ws = EditorWorkspaceState::new_project("TrWs", "C:/tmp");
    assert_eq!(ws.selected_transition_nav, TransitionTreeSelection::default());
    assert!(ws.is_transition_group_expanded(TransitionTreeGroup::Transitions));

    ws.click_transition_group(TransitionTreeGroup::Favorites);
    assert_eq!(ws.selected_transition_nav, TransitionTreeSelection::Favorites);
    ws.select_transition_child(TransitionTreeChild::Blur);
    assert_eq!(
        ws.selected_transition_nav,
        TransitionTreeSelection::Category(TransitionTreeChild::Blur)
    );

    assert!(ws.toggle_favorite_transition("tr_card_spin"));
    assert!(ws.is_transition_favorite("tr_card_spin"));
    assert!(!ws.toggle_favorite_transition("tr_card_spin"));

    // Empty timeline returns None cleanly without panicking.
    assert!(ws
        .apply_transition_to_timeline("tr_card_spin", 0.0, "12:00:00".to_owned())
        .is_none());

    // Place two adjacent Main Track clips at [0..3s] and [3..6s].
    let m1 = ws.add_imported_media(
        "C:/tmp/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        3.0,
        1920,
        1080,
        30.0,
        "12:00:01".to_owned(),
    );
    let m2 = ws.add_imported_media(
        "C:/tmp/b.mp4".to_owned(),
        "b.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        3.0,
        1920,
        1080,
        30.0,
        "12:00:01".to_owned(),
    );
    let c1 = ws.add_media_to_timeline(m1, 0.0, 1.0, "12:00:02".to_owned()).unwrap();
    ws.timeline_playhead_secs = 3.0;
    let c2 = ws.add_media_to_timeline(m2, 0.0, 1.0, "12:00:03".to_owned()).unwrap();
    assert_ne!(c1, c2);

    // Apply near boundary t = 2.9s targets second clip (c2 starting at 3.0s).
    let applied_id = ws
        .apply_transition_to_timeline("tr_motion_blur", 2.9, "12:00:04".to_owned())
        .expect("applied to c2 boundary");
    assert_eq!(applied_id, c2);
    assert!(ws.is_transition_downloaded("tr_motion_blur"));
    assert_eq!(
        ws.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Motion Blur")
    );

    assert!(ws.set_clip_transition_duration(c2, 1.1));
    assert!(
        (ws.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .unwrap()
            .duration_secs
            - 1.1)
            .abs()
            < 1e-6
    );
    assert!(ws.remove_clip_transition(c2));
    assert!(ws
        .timeline_clips
        .iter()
        .find(|c| c.id == c2)
        .unwrap()
        .meta
        .in_transition
        .is_none());
    assert!(ws.undo_timeline());
    assert!(ws
        .timeline_clips
        .iter()
        .find(|c| c.id == c2)
        .unwrap()
        .meta
        .in_transition
        .is_some());
}

#[test]
fn primary_filter_catalog_covers_featured_through_cool_filter() {
    use capcut_core::editor::FilterTreeChild;

    let featured = crate::primary_filters_for_category(FilterTreeChild::Featured);
    assert_eq!(featured[0].title, "Cyber Horror");
    assert_eq!(featured[1].title, "Hardwood Record");
    assert_eq!(featured[2].title, "Old DV");
    assert_eq!(featured[3].title, "Airy Cool");
    assert_eq!(featured[4].title, "Pulp Retro Film");
    assert_eq!(featured[5].title, "CCD Fade");
    assert!(!featured[0].pro && !featured[1].pro && !featured[2].pro);
    assert!(featured[3].pro && featured[4].pro && featured[5].pro);
    assert!(featured.iter().any(|f| f.title == "Aqua Film"));
    assert!(featured.iter().any(|f| f.title == "Fresh Morning"));
    assert!(featured.iter().any(|f| f.title == "Low-Key Stark"));

    let mut scenes = std::collections::HashSet::new();
    for item in featured.iter().take(9) {
        let sc = item.thumb_scene();
        assert_ne!(sc, crate::FilterThumbScene::GenericGrade);
        scenes.insert(sc);
    }
    assert_eq!(scenes.len(), 9);
    assert_eq!(
        crate::find_filter_preset("flt_latte_flash").unwrap().thumb_scene(),
        crate::FilterThumbScene::FlashPortrait
    );

    let tools = crate::primary_filters_for_category(FilterTreeChild::Tools);
    assert!(tools.iter().any(|f| f.title == "4K"));
    assert!(tools.iter().any(|f| f.title == "Opti-clear"));
    assert!(tools.iter().any(|f| f.title == "Backlight Fix"));
}

#[test]
fn full_filter_catalog_covers_all_32_categories_and_search_works() {
    for &cat in capcut_core::editor::FilterTreeGroup::Filters.children() {
        let items = crate::filter_filters_catalog(Some(cat), "", false);
        assert!(
            !items.is_empty(),
            "expected at least one filter preset in category {:?}",
            cat
        );
    }

    let search_8k = crate::filter_filters_catalog(None, "8k", false);
    assert!(search_8k.iter().any(|f| f.title == "4K"));

    let flash_comm = crate::filter_filters_catalog(
        Some(capcut_core::editor::FilterTreeChild::Flash),
        "",
        true,
    );
    assert!(flash_comm.iter().all(|f| f.commercial_free));
    assert!(flash_comm.iter().any(|f| f.title == "Latte Flash"));

    assert_eq!(
        crate::find_filter_preset("flt_cold_thriller").map(|f| f.title),
        Some("Cold Thriller")
    );
}

#[test]
fn clip_active_filter_meta_inherits_across_split_and_emits_badge() {
    let mut clip = crate::clip::TimelineClip {
        id: 1,
        media_id: 1,
        track_index: 0,
        start_secs: 0.0,
        trim_in_secs: 0.0,
        trim_out_secs: 4.0,
        transform: capcut_core::editor::VideoTransform::default(),
        transform_keyframes: capcut_core::editor::TransformKeyframes::default(),
        blend: capcut_core::editor::VideoBlendSettings::default(),
        volume_db: 0.0,
        disabled: false,
        quick_tools: crate::clip::ClipQuickTools::default(),
        meta: crate::clip::ClipExtendedMeta::default(),
    };
    assert!(!clip.has_active_effects());

    clip.meta.active_filter = Some(crate::clip::ClipFilterSpec {
        preset_id: "flt_aqua_film".to_owned(),
        title: "Aqua Film".to_owned(),
        intensity_pct: 75.0,
    });
    assert!(clip.has_active_effects());
    assert!(clip.active_effect_badges().contains(&"Aqua Film"));

    let split_meta = clip.meta.clone_for_split();
    assert_eq!(
        split_meta.active_filter.as_ref().map(|f| f.title.as_str()),
        Some("Aqua Film")
    );
}

#[test]
fn filters_workspace_navigation_favorites_apply_intensity_and_undo_work() {
    use capcut_core::editor::{FilterTreeChild, FilterTreeGroup, FilterTreeSelection};

    let mut ws = EditorWorkspaceState::new_project("FltWs", "C:/tmp");
    assert_eq!(ws.selected_filter_nav, FilterTreeSelection::default());
    assert!(ws.is_filter_group_expanded(FilterTreeGroup::Filters));

    ws.click_filter_group(FilterTreeGroup::Favorites);
    assert_eq!(ws.selected_filter_nav, FilterTreeSelection::Favorites);
    ws.select_filter_child(FilterTreeChild::Night);
    assert_eq!(
        ws.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::Night)
    );

    assert!(ws.toggle_favorite_filter("flt_aqua_film"));
    assert!(ws.is_filter_favorite("flt_aqua_film"));
    assert!(!ws.toggle_favorite_filter("flt_aqua_film"));

    // 1. Applying onto empty timeline spawns a standalone adjustment clip (`track_index = 1`).
    let (flt_clip_id, spawned) = ws
        .apply_filter_to_timeline("flt_aqua_film", 0.0, "12:00:00".to_owned())
        .expect("spawned filter clip");
    assert!(spawned);
    assert!(ws.is_filter_downloaded("flt_aqua_film"));
    assert_eq!(
        ws.timeline_clips
            .iter()
            .find(|c| c.id == flt_clip_id)
            .unwrap()
            .active_effect_badges(),
        vec!["Aqua Film"]
    );

    // 2. Updating intensity and removing filter works with atomic Undo/Redo.
    assert!(ws.set_clip_filter_intensity(flt_clip_id, 45.0));
    assert!(
        (ws.timeline_clips
            .iter()
            .find(|c| c.id == flt_clip_id)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .unwrap()
            .intensity_pct
            - 45.0)
            .abs()
            < 1e-5
    );
    assert!(ws.remove_clip_filter(flt_clip_id));
    assert!(ws
        .timeline_clips
        .iter()
        .find(|c| c.id == flt_clip_id)
        .unwrap()
        .meta
        .active_filter
        .is_none());
    assert!(ws.undo_timeline());
    assert!(ws
        .timeline_clips
        .iter()
        .find(|c| c.id == flt_clip_id)
        .unwrap()
        .meta
        .active_filter
        .is_some());

    // 3. Extended category thumbnail scenes map deterministically across non-Featured sections.
    use crate::{FilterThumbScene, filter_filters_catalog};
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Christmas), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::ChristmasWarm)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::NewYear), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::NewYearSpark)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Food), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::FoodEditorial)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Sundown), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::SunsetHorizon)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Tools), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::Clean4KPortrait)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Mono), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::MonochromePortrait)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Night), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::NightNeonStreet)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Landscape), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::LandscapeScenic)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Portrait), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::PortraitEditorial)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Beach), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::BeachCoastal)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Film), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::FilmHalation)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Creamy), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::CreamySoft)
    );
    assert!(
        filter_filters_catalog(Some(FilterTreeChild::Flash), "", false)
            .iter()
            .any(|f| f.thumb_scene() == FilterThumbScene::FlashPortrait)
    );
}

#[test]
fn primary_template_catalog_covers_for_you_through_velocity() {
    use capcut_core::editor::{
        TemplateClipsFilter, TemplateDurationFilter, TemplateOrientationFilter, TemplateTreeChild,
    };

    let covered = [
        TemplateTreeChild::ForYou,
        TemplateTreeChild::Spark,
        TemplateTreeChild::Seedance2,
        TemplateTreeChild::Selfie,
        TemplateTreeChild::KehidupanSehariHari,
        TemplateTreeChild::Travel,
        TemplateTreeChild::LirikIrama,
        TemplateTreeChild::Pro,
        TemplateTreeChild::Velocity,
    ];
    for cat in covered {
        assert!(
            TEMPLATE_CATALOG_PRIMARY
                .iter()
                .any(|item| item.matches_filters(
                    Some(cat),
                    "",
                    TemplateOrientationFilter::All,
                    TemplateClipsFilter::NoLimit,
                    TemplateDurationFilter::NoLimit,
                )),
            "missing template category {cat:?}"
        );
    }
    assert_eq!(TEMPLATE_CATALOG_PRIMARY[0].title, "EPIC TRANSITION");
    assert!(TEMPLATE_CATALOG_PRIMARY[0].featured);
    assert_eq!(
        TEMPLATE_CATALOG_PRIMARY[0].style,
        crate::TemplateVisualStyle::TransitSplitThree
    );
    assert_eq!(
        TEMPLATE_CATALOG_PRIMARY[1].style,
        crate::TemplateVisualStyle::SplitHipHopCats
    );
    assert!(!TEMPLATE_CATALOG_PRIMARY[1].featured);
}

#[test]
fn full_template_catalog_covers_all_23_categories_and_filters_work() {
    use capcut_core::editor::{
        TemplateClipsFilter, TemplateDurationFilter, TemplateOrientationFilter, TemplateTreeChild,
    };

    for &cat in TemplateTreeChild::ALL {
        let hits = filter_templates_catalog(
            Some(cat),
            "",
            TemplateOrientationFilter::All,
            TemplateClipsFilter::NoLimit,
            TemplateDurationFilter::NoLimit,
        );
        assert!(!hits.is_empty(), "expected templates in {cat:?}");
    }

    assert!(find_template_preset("tpl_anime_miku_pop").is_some());
    let landscape_hits = filter_templates_catalog(
        None,
        "",
        TemplateOrientationFilter::Landscape,
        TemplateClipsFilter::Range5To10,
        TemplateDurationFilter::Sec30To60,
    );
    assert!(landscape_hits.iter().any(|t| t.id == "tpl_travel_horizon"));
    assert!(landscape_hits.iter().any(|t| t.id == "tpl_olahraga_sprint"));

    let custom_hits = filter_templates_catalog(
        None,
        "miku",
        TemplateOrientationFilter::Portrait,
        TemplateClipsFilter::Custom { min: 1, max: 2 },
        TemplateDurationFilter::Sec0To15,
    );
    assert_eq!(custom_hits.len(), 1);
    assert_eq!(custom_hits[0].id, "tpl_anime_miku_pop");
}

#[test]
fn clip_active_template_spec_inherits_across_split_and_emits_badge() {
    let mut ws = EditorWorkspaceState::new_project("TplClip", "C:/Drafts");
    let mid = ws.add_imported_media(
        "C:/Drafts/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        8.0,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    let cid = ws.add_media_to_timeline(mid, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    let clip = ws.timeline_clips.iter_mut().find(|c| c.id == cid).unwrap();
    clip.meta.active_template = Some(ClipTemplateSpec {
        template_id: "tpl_epic_transition".to_owned(),
        title: "EPIC TRANSITION".to_owned(),
        slot_index: 1,
        total_slots: 6,
        overlay_text: "EPIC TRANSITION".to_owned(),
    });
    assert!(clip.has_active_effects());
    assert_eq!(clip.active_effect_badges(), vec!["EPIC TRANSITION"]);

    let split_meta = clip.meta.clone_for_split();
    assert_eq!(split_meta.active_template, clip.meta.active_template);
}

#[test]
fn templates_workspace_navigation_saved_apply_slots_and_undo_work() {
    use capcut_core::editor::{TemplateTreeChild, TemplateTreeGroup, TemplateTreeSelection};

    let mut ws = EditorWorkspaceState::new_project("TplWs", "C:/Drafts");
    assert_eq!(
        ws.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
    );
    assert!(!ws.is_template_group_expanded(TemplateTreeGroup::Yours));
    assert!(ws.is_template_group_expanded(TemplateTreeGroup::Templates));

    ws.click_template_group(TemplateTreeGroup::Yours);
    assert!(ws.is_template_group_expanded(TemplateTreeGroup::Yours));
    assert_eq!(ws.selected_template_nav, TemplateTreeSelection::Yours);

    ws.select_template_child(TemplateTreeChild::Anime);
    assert_eq!(
        ws.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::Anime)
    );

    assert!(ws.toggle_saved_template("tpl_anime_miku_pop"));
    assert!(ws.is_template_saved("tpl_anime_miku_pop"));
    assert!(!ws.toggle_saved_template("tpl_anime_miku_pop"));

    let (first_id, slots) = ws
        .apply_template_to_timeline("tpl_cute_cat_beat", 0.0, "12:00:00".to_owned())
        .expect("applied template");
    assert_eq!(slots, 3);
    assert!(ws.is_template_downloaded("tpl_cute_cat_beat"));
    assert_eq!(ws.timeline_clips.len(), 3);
    assert_eq!(ws.timeline_clips[0].id, first_id);
    assert_eq!(ws.timeline_clips[0].active_effect_badges(), vec!["Cute Cat Beat"]);

    assert!(ws.undo_timeline());
    assert!(ws.timeline_clips.is_empty());
    assert!(ws.redo_timeline());
    assert_eq!(ws.timeline_clips.len(), 3);

    assert!(ws.remove_template_from_clip(first_id));
    assert!(ws.timeline_clips[0].meta.active_template.is_none());
    assert!(ws.undo_timeline());
    assert!(ws.timeline_clips[0].meta.active_template.is_some());
}

#[test]
fn ai_avatar_bg_images_cover_expanded_studio_rows() {
    assert!(AI_AVATAR_BG_IMAGES.len() >= 11);
    assert!(find_ai_avatar_bg_image("bg_podcast_neon").is_some());
    assert!(find_ai_avatar_bg_image("bg_warm_gallery").is_some());
}

#[test]
fn ai_avatar_studio_tool_presets_cover_fashion_translate_and_dialogue() {
    assert!(FASHION_MODEL_PRESETS.len() >= 4);
    assert!(find_fashion_model("fm_runway_minimal").is_some());
    assert!(VIDEO_TRANSLATE_LANGS.len() >= 8);
    assert_eq!(find_translate_lang("id").map(|l| l.label), Some("Indonesian"));
    assert!(DIALOGUE_SCENE_STYLES.len() >= 4);
    assert!(find_dialogue_scene_style("dlg_podcast").is_some());
}

#[test]
fn ai_avatar_studio_workspace_fashion_translate_dialogue_and_undo_work() {
    use capcut_core::editor::AiAvatarTreeItem;

    let mut ws = EditorWorkspaceState::new_project("AvTools", "C:/Drafts");
    assert_eq!(ws.selected_ai_avatar_tool, AiAvatarTreeItem::AvatarLibrary);

    let fm_cid = ws
        .apply_fashion_model_to_timeline("fm_streetwear", "Neon Hoodie", 0.0, "12:00:00".to_owned())
        .expect("applied fashion model");
    assert_eq!(
        ws.timeline_clips
            .iter()
            .find(|c| c.id == fm_cid)
            .unwrap()
            .active_effect_badges(),
        vec!["Fashion: Urban Streetwear"]
    );

    let tr_cid = ws
        .apply_video_translation_to_timeline("id", true, 0.5, "12:00:01".to_owned())
        .expect("translated clip");
    assert_eq!(tr_cid, fm_cid);
    assert!(ws.timeline_clips[0]
        .active_effect_badges()
        .contains(&"Translated: Indonesian"));
    assert!(ws.timeline_clips[0]
        .active_effect_badges()
        .contains(&"Lip-sync"));

    let lines = vec![
        "First turn script".to_owned(),
        "Second speaker response".to_owned(),
        "Closing thought".to_owned(),
    ];
    let (_dlg_first, count) = ws
        .apply_ai_dialogue_scene_to_timeline(
            "dlg_podcast",
            "Amara",
            "Rania",
            &lines,
            4.5,
            "12:00:02".to_owned(),
        )
        .expect("dialogue turns");
    assert_eq!(count, 3);
    assert_eq!(ws.timeline_clips.len(), 4);

    assert!(ws.undo_timeline());
    assert_eq!(ws.timeline_clips.len(), 1);
}

#[test]
fn sticker_visual_motifs_include_capcut_10_trending_variants() {
    let variants = [
        StickerVisualMotif::SmpteColorBars,
        StickerVisualMotif::CatHeartHands,
        StickerVisualMotif::RedCalloutLoop,
        StickerVisualMotif::ScribbleHeart,
        StickerVisualMotif::PandaWave,
        StickerVisualMotif::SparkleFrame,
    ];
    for (i, a) in variants.iter().enumerate() {
        for b in &variants[(i + 1)..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn stickers_catalog_covers_trending_screenshot_and_every_tree_category() {
    use capcut_core::editor::{StickerTreeChild, StickerTreeGroup};

    let trending = filter_sticker_catalog(
        StickerCatalogKind::Sticker,
        Some(StickerTreeChild::StickersTrending),
        "",
        false,
    );
    assert!(trending.len() >= 10);
    assert_eq!(trending[0].id, "stk_cat_heart_hands");
    assert!(trending[0].pro);
    assert_eq!(trending[1].id, "stk_smpte_color_bars");
    assert!(trending[1].pro);
    assert_eq!(trending[2].id, "stk_subscribe_pill");
    assert!(trending[2].pro);
    assert_eq!(trending[3].id, "stk_red_callout_loop");
    assert!(trending[3].pro);
    assert_eq!(trending[4].id, "stk_pink_blossom");
    assert!(!trending[4].pro);
    assert_eq!(trending[5].id, "stk_chef_kiss");
    assert!(!trending[5].pro);
    assert_eq!(trending[8].id, "stk_scribble_heart");
    assert!(trending[8].pro);

    for &cat in StickerTreeGroup::Stickers.children() {
        if cat == StickerTreeChild::StickersAiGenerated {
            continue;
        }
        assert!(
            STICKER_CATALOG.iter().any(|s| s.categories.contains(&cat)),
            "Category {:?} should have dedicated stickers",
            cat
        );
    }
}

#[test]
fn stickers_shapes_and_giphy_use_uniform_capcut_neutral_card_tiles() {
    let expected = capcut_core::editor::StickerPanelMetrics::CARD_TILE_RGB;
    for item in STICKER_CATALOG
        .iter()
        .chain(SHAPE_CATALOG.iter())
        .chain(GIPHY_CATALOG.iter())
    {
        assert_eq!(
            item.bg_rgb, expected,
            "Sticker item {} should use uniform dark tile #2D2D31",
            item.id
        );
    }
}

#[test]
fn capcut_10_1_crop_ratios_rotation_cover_uvs_and_vebox_drag_math() {
    // 1. Exact CapCut 10.1.0.4336 `VideoCuttingDialogViewModel` ratio dropdown order.
    let labels: Vec<&str> = CAPCUT_CROP_RATIOS.iter().map(|(l, _)| *l).collect();
    assert_eq!(labels, vec!["Free", "1:1", "3:4", "4:3", "16:9", "9:16"]);
    assert_eq!(CAPCUT_CROP_RATIOS[0].1, None);
    assert_eq!(CAPCUT_CROP_RATIOS[1].1, Some(1.0));
    assert_eq!(CAPCUT_CROP_RATIOS[2].1, Some(0.75));
    assert!((CAPCUT_CROP_RATIOS[3].1.unwrap() - 4.0 / 3.0).abs() < 1e-6);
    assert!((CAPCUT_CROP_RATIOS[4].1.unwrap() - 16.0 / 9.0).abs() < 1e-6);
    assert!((CAPCUT_CROP_RATIOS[5].1.unwrap() - 9.0 / 16.0).abs() < 1e-6);

    // 2. CapCut `VideoCuttingDialog.qml:95-103` cover-scale guarantees every rotated crop corner
    // stays strictly inside source texture `[0.0, 1.0]^2` for both landscape & portrait clips.
    for (w, h) in [(1920.0_f32, 1080.0_f32), (1080.0, 1920.0), (1080.0, 1080.0)] {
        for deg in (-180..=180).step_by(15) {
            let mut c = ClipCropRect::default();
            c.rotate_deg = deg as f32;
            let s = ClipCropRect::rotation_cover_scale(w, h, c.rotate_deg);
            assert!(s >= 1.0 - 1e-5, "cover scale must never shrink below 1.0 at {deg}deg");
            let uvs = c.corner_uvs(w, h);
            for (u, v) in uvs {
                assert!(
                    (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v),
                    "UV ({u}, {v}) out of bounds for {w}x{h} @ {deg}deg"
                );
            }
            if deg != 0 {
                assert!(!c.is_full(), "non-zero crop rotation must mark crop active");
            }
        }
    }

    // 3. `VEBoxFrame` locked-aspect corner & edge resize + interior pan math.
    let base = ClipCropRect::default().with_capcut_ratio_preset(16.0 / 9.0, 1); // 1:1 inside 16:9
    assert_eq!(base.ratio_idx, 1);
    let (cw, ch) = base.cropped_dimensions(1920.0, 1080.0);
    assert!((cw - ch).abs() < 1.5, "1:1 crop on 16:9 must yield square dims, got {cw}x{ch}");

    // Dragging `RightBottom` inward on locked 1:1 preserves exact 1:1 aspect in pixel space.
    let bw = 800.0_f32;
    let bh = 450.0_f32;
    let dragged_rb = ClipCropRect::apply_vebox_drag(
        base,
        CropDragHandle::RightBottom,
        -100.0,
        -80.0,
        bw,
        bh,
        Some(1.0),
    );
    let px_w = (dragged_rb.right - dragged_rb.left) * bw;
    let px_h = (dragged_rb.bottom - dragged_rb.top) * bh;
    assert!((px_w - px_h).abs() < 1.0, "locked 1:1 corner drag kept square: {px_w}x{px_h}");

    // Dragging `Left` edge symmetrically shrinks height to preserve 1:1 aspect.
    let dragged_l = ClipCropRect::apply_vebox_drag(
        dragged_rb,
        CropDragHandle::Left,
        40.0,
        0.0,
        bw,
        bh,
        Some(1.0),
    );
    let px_w2 = (dragged_l.right - dragged_l.left) * bw;
    let px_h2 = (dragged_l.bottom - dragged_l.top) * bh;
    assert!((px_w2 - px_h2).abs() < 1.0, "locked 1:1 edge drag kept square: {px_w2}x{px_h2}");

    // Center pan moves rect without changing size and clamps cleanly to bounds.
    let panned = ClipCropRect::apply_vebox_drag(
        dragged_l,
        CropDragHandle::Center,
        5000.0,
        -5000.0,
        bw,
        bh,
        Some(1.0),
    );
    assert!((panned.right - 1.0).abs() < 1e-4 && panned.top.abs() < 1e-4);
    assert!(((panned.right - panned.left) - (dragged_l.right - dragged_l.left)).abs() < 1e-4);

    // 4. Undo/Redo persistence of crop + rotation + ratio_idx.
    let mut st = EditorWorkspaceState::new_project("CropTest", "C:/tmp");
    let v1 = st.add_imported_media(
        "C:/v/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let cid = st
        .add_media_to_timeline(v1, 0.0, 1.0, "12:00:01".to_owned())
        .unwrap();
    st.select_single_timeline_clip(cid);
    let mut custom = base;
    custom.rotate_deg = 22.0;
    assert!(st.apply_crop_to_selected_clip(custom));
    assert_eq!(st.selected_timeline_clip().unwrap().meta.crop.rotate_deg, 22.0);
    assert_eq!(st.selected_timeline_clip().unwrap().meta.crop.ratio_idx, 1);
    assert!(st.undo_timeline());
    assert!(st.selected_timeline_clip().unwrap().meta.crop.is_full());
    assert!(st.redo_timeline());
    assert_eq!(st.selected_timeline_clip().unwrap().meta.crop.rotate_deg, 22.0);
}

#[test]
fn capcut_10_1_markers_colors_clip_scope_split_undo_and_10k_ologn_perf() {
    // 1. Exact CapCut 10.1 `TimeMarkEditDialog.qml:264` 5-color palette.
    assert_eq!(
        CAPCUT_MARKER_COLORS_RGB,
        [
            [0x00, 0xC1, 0xCD],
            [0xFC, 0x72, 0x65],
            [0xF0, 0x9B, 0x43],
            [0xA2, 0xC1, 0x5E],
            [0xA4, 0x75, 0xD2],
        ]
    );

    // 2. Exact SMPTE formatting/parsing & title sanitization (`maxLength: 40`, no `/:*?<>|\`).
    assert_eq!(format_marker_smpte(65.5, 30.0), "00:01:05:15");
    assert!((parse_marker_smpte("00:01:05:15", 30.0).unwrap() - 65.5).abs() < 1e-4);
    assert!((parse_marker_smpte("01:05:15", 30.0).unwrap() - 65.5).abs() < 1e-4);
    assert!((parse_marker_smpte("00010515", 30.0).unwrap() - 65.5).abs() < 1e-4);
    assert_eq!(sanitize_marker_title("Intro/Scene:1*?<>|\\"), "IntroScene1");
    assert_eq!(sanitize_marker_title(&"A".repeat(80)).len(), 40);

    // 3. Clip-attached vs Ruler markers + auto-numbering + drag follow + split transfer + Undo/Redo.
    let mut st = EditorWorkspaceState::new_project("MarkerRea", "C:/tmp");
    let v1 = st.add_imported_media(
        "C:/v/demo.mp4".to_owned(),
        "demo.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st
        .add_media_to_timeline(v1, 0.0, 1.0, "12:00:01".to_owned())
        .unwrap();
    st.select_single_timeline_clip(c1);

    // Playhead inside selected unlocked clip -> adds Clip Marker (`Marker 01`, Cyan).
    st.timeline_playhead_secs = 3.0;
    let m1 = st.add_timeline_marker(false);
    let m1_rec = st.timeline_markers.iter().find(|m| m.id == m1).unwrap();
    assert_eq!(m1_rec.clip_id, Some(c1));
    assert_eq!(m1_rec.title, "Marker 01");
    assert_eq!(m1_rec.color_idx, 0);

    // Add second Clip Marker past split point (`Marker 02`, Coral Red via Alt+M).
    st.timeline_playhead_secs = 7.0;
    let m2 = st.add_timeline_marker(true);
    let m2_rec = st.timeline_markers.iter().find(|m| m.id == m2).unwrap();
    assert_eq!(m2_rec.clip_id, Some(c1));
    assert_eq!(m2_rec.title, "Marker 02");
    assert_eq!(m2_rec.color_idx, 1);

    // Clear selection -> adds Timeline Ruler Marker (`Marker 03`).
    st.clear_timeline_selection();
    st.timeline_playhead_secs = 12.0;
    let m3 = st.add_timeline_marker(true);
    let m3_rec = st.timeline_markers.iter().find(|m| m.id == m3).unwrap();
    assert_eq!(m3_rec.clip_id, None);
    assert_eq!(m3_rec.title, "Marker 03");
    assert_eq!(m3_rec.color_idx, 2);

    // Monotonic counter never resets after deletion (`Marker 03` deleted -> next is `Marker 04`)
    // AND normal `Add marker (M)` ALWAYS defaults back to Cyan (`0`) even after recoloring a
    // marker to Purple (`4`) or using `Alt+M` (`v2_05` -> `v2_10` CapCut 10.1 parity)!
    assert!(st.update_marker_color(m1, 4, true));
    assert_eq!(
        st.timeline_markers.iter().find(|m| m.id == m1).unwrap().color_idx,
        4
    );
    assert!(st.delete_marker_by_id(m3));
    let m4 = st.add_timeline_marker(false);
    let m4_rec = st.timeline_markers.iter().find(|m| m.id == m4).unwrap();
    assert_eq!(m4_rec.title, "Marker 04");
    assert_eq!(
        m4_rec.color_idx, 0,
        "Normal Add marker (M) must always return to default Cyan (#00C1CD) after editing color to Purple"
    );

    // Rename, recolor, move & Undo/Redo atomically!
    assert!(st.update_marker_title(m1, "Beat Drop", true));
    assert_eq!(
        st.timeline_markers.iter().find(|m| m.id == m1).unwrap().title,
        "Beat Drop"
    );
    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_markers.iter().find(|m| m.id == m1).unwrap().title,
        "Marker 01"
    );
    assert!(st.redo_timeline());
    assert_eq!(
        st.timeline_markers.iter().find(|m| m.id == m1).unwrap().title,
        "Beat Drop"
    );

    // Split `c1` at 5.0s -> `m1` (3.0s) stays on left clip, `m2` (7.0s) moves to right clip!
    st.select_single_timeline_clip(c1);
    st.timeline_playhead_secs = 5.0;
    assert!(st.split_selected_timeline_clip());
    let right_id = st.selected_timeline_clip_id.unwrap();
    assert_ne!(right_id, c1);
    assert_eq!(st.timeline_markers.iter().find(|m| m.id == m1).unwrap().clip_id, Some(c1));
    assert_eq!(st.timeline_markers.iter().find(|m| m.id == m2).unwrap().clip_id, Some(right_id));

    // Navigation spans both clip & ruler markers cleanly.
    assert_eq!(st.next_marker_after(0.0), Some(3.0));
    assert_eq!(st.next_marker_after(3.0), Some(7.0));
    assert_eq!(st.next_marker_after(7.0), Some(12.0));
    assert_eq!(st.prev_marker_before(12.0), Some(7.0));

    // Delete all markers in clip vs in timeline.
    assert_eq!(st.delete_all_markers_in_clip(c1), 1);
    assert_eq!(st.delete_all_ruler_markers(), 1);
    assert!(st.undo_timeline());
    assert_eq!(st.ruler_markers_slice().len(), 1);

    // 4. Super-Extreme O(log N) performance test with 10,000 ruler markers.
    let mut perf_st = EditorWorkspaceState::new_project("MarkerPerf10K", "C:/tmp");
    perf_st.timeline_markers = (0..10_000_u64)
        .map(|i| TimelineMarker {
            id: i + 1,
            time_secs: (i as f64) * 3.6,
            clip_id: None,
            color_idx: (i % 5) as u8,
            title: format!("Marker {}", i + 1),
            edited_title: false,
        })
        .collect();
    let t0 = std::time::Instant::now();
    let mut hits = 0usize;
    for q in 0..1_000_u64 {
        let t = (q as f64) * 35.0;
        hits += perf_st.visible_ruler_markers_in_range(t, t + 10.0).len();
        hits += perf_st.marker_snap_candidates_near(t + 1.8, 0.25, None).len();
        if perf_st.next_marker_after(t).is_some() {
            hits += 1;
        }
        if perf_st.prev_marker_before(t + 5.0).is_some() {
            hits += 1;
        }
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(hits > 1000);
    assert!(
        elapsed_ms < 50.0,
        "1,000 O(log N) queries over 10,000 markers must stay fast (<50ms), took {elapsed_ms:.2}ms"
    );
}

#[test]
fn split_scenes_preserves_speed_reverse_fades_keyframes_and_clip_markers_atomically() {
    let mut st = EditorWorkspaceState::new_project("SplitScenesParity", "C:/tmp");
    let (v1, _) = st.upsert_imported_media(
        "C:/tmp/scenes.mp4".to_owned(),
        "scenes.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1920,
        1080,
        30.0,
        "10:00:00".to_owned(),
    );
    let cid = st
        .add_media_to_timeline(v1, 0.0, 1.0, "10:00:00".to_owned())
        .expect("place clip");

    // 1. Speed = 2.0x (20s source -> 10s timeline), fade-in = 0.8s, fade-out = 1.2s,
    //    plus two clip markers at source 2.0s (tl=1.0s) and 15.0s (tl=7.5s).
    {
        let c = st.timeline_clips.iter_mut().find(|c| c.id == cid).unwrap();
        c.meta.speed_rate = 2.0;
        c.meta.audio_basic.fade_in_secs = 0.8;
        c.meta.audio_basic.fade_out_secs = 1.2;
    }
    st.select_single_timeline_clip(cid);
    st.timeline_playhead_secs = 1.0; // source 2.0s
    let m1 = st.add_timeline_marker(false);
    st.timeline_playhead_secs = 7.5; // source 15.0s
    let m2 = st.add_timeline_marker(false);

    let parts = st.split_timeline_clip_at_source_times(cid, &[6.0, 12.0]);
    assert_eq!(parts, 3);
    assert_eq!(st.timeline_clips.len(), 3);

    // Exact gapless Timeline durations at 2.0x speed: [0..3s], [3..6s], [6..10s].
    assert!((st.timeline_clips[0].start_secs - 0.0).abs() < 1e-4);
    assert!((st.timeline_clips[0].duration_secs() - 3.0).abs() < 1e-4);
    assert!((st.timeline_clips[1].start_secs - 3.0).abs() < 1e-4);
    assert!((st.timeline_clips[1].duration_secs() - 3.0).abs() < 1e-4);
    assert!((st.timeline_clips[2].start_secs - 6.0).abs() < 1e-4);
    assert!((st.timeline_clips[2].duration_secs() - 4.0).abs() < 1e-4);

    // Fade-in kept ONLY on first part, fade-out kept ONLY on last part.
    assert!((st.timeline_clips[0].meta.audio_basic.fade_in_secs - 0.8).abs() < 1e-4);
    assert_eq!(st.timeline_clips[0].meta.audio_basic.fade_out_secs, 0.0);
    assert_eq!(st.timeline_clips[1].meta.audio_basic.fade_in_secs, 0.0);
    assert_eq!(st.timeline_clips[1].meta.audio_basic.fade_out_secs, 0.0);
    assert_eq!(st.timeline_clips[2].meta.audio_basic.fade_in_secs, 0.0);
    assert!((st.timeline_clips[2].meta.audio_basic.fade_out_secs - 1.2).abs() < 1e-4);

    // Clip markers redistributed to owning segments at exact original Timeline timestamps!
    let p0_id = st.timeline_clips[0].id;
    let p2_id = st.timeline_clips[2].id;
    let m1_after = st.timeline_markers.iter().find(|m| m.id == m1).unwrap().clone();
    let m2_after = st.timeline_markers.iter().find(|m| m.id == m2).unwrap().clone();
    assert_eq!(m1_after.clip_id, Some(p0_id));
    assert_eq!(m2_after.clip_id, Some(p2_id));
    assert!((st.marker_timeline_secs(&m1_after).unwrap() - 1.0).abs() < 1e-3);
    assert!((st.marker_timeline_secs(&m2_after).unwrap() - 7.5).abs() < 1e-3);

    // Single atomic Undo restores BOTH original clip and marker ownership!
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        st.timeline_markers.iter().find(|m| m.id == m2).unwrap().clip_id,
        Some(cid)
    );

    // 2. Reversed clip: source traverses [20..12], [12..6], [6..0] left-to-right on timeline!
    st.timeline_clips[0].quick_tools.reversed = true;
    let rev_parts = st.split_timeline_clip_at_source_times(cid, &[6.0, 12.0]);
    assert_eq!(rev_parts, 3);
    assert!((st.timeline_clips[0].trim_in_secs - 12.0).abs() < 1e-4);
    assert!((st.timeline_clips[0].trim_out_secs - 20.0).abs() < 1e-4);
    assert!((st.timeline_clips[1].trim_in_secs - 6.0).abs() < 1e-4);
    assert!((st.timeline_clips[1].trim_out_secs - 12.0).abs() < 1e-4);
    assert!((st.timeline_clips[2].trim_in_secs - 0.0).abs() < 1e-4);
    assert!((st.timeline_clips[2].trim_out_secs - 6.0).abs() < 1e-4);
    // Marker at source 15.0s belongs to part 0 ([12..20]), marker at source 2.0s belongs to part 2 ([0..6]).
    let m1_rev = st.timeline_markers.iter().find(|m| m.id == m1).unwrap().clone();
    let m2_rev = st.timeline_markers.iter().find(|m| m.id == m2).unwrap().clone();
    assert_eq!(m2_rev.clip_id, Some(st.timeline_clips[0].id));
    assert_eq!(m1_rev.clip_id, Some(st.timeline_clips[2].id));
    assert!((st.marker_timeline_secs(&m2_rev).unwrap() - 2.5).abs() < 1e-3);
    assert!((st.marker_timeline_secs(&m1_rev).unwrap() - 9.0).abs() < 1e-3);
}

#[test]
fn capcut_10_1_freeze_reverse_mirror_rotate_domain_parity() {
    let mut state = EditorWorkspaceState::new_project("CapCut101FRMR", "C:/Projects");
    let vid = state.add_imported_media(
        "C:/Videos/sample.mp4".to_owned(),
        "sample.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let photo = state.add_imported_media(
        "C:/Photos/still.png".to_owned(),
        "still.png".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:01".to_owned(),
    );
    let cid = state
        .add_media_to_timeline(vid, 0.0, 1.0, "12:00:02".to_owned())
        .expect("video placed");

    // 1. CapCut `updateFreezeState`: disabled when playhead is outside clip (`cursor out of slot time`).
    state.timeline_playhead_secs = 12.5;
    assert!(!state.can_freeze_selected_timeline_clip());
    assert_eq!(
        state.freeze_selected_timeline_clip_at_playhead_detailed(),
        FreezeClipOutcome::Unavailable
    );

    // 2. CapCut `VECreator.dll` `0x1829076af..0x1829077b4` Rotate:
    //    `trunc(effective_rotate_deg) + 90`, accumulates `0 -> 90 -> 180 -> 270 -> 360` without wrap,
    //    and updates `KFTypeRotation` keyframes when active!
    state.timeline_playhead_secs = 2.0;
    state.timeline_clips[0].transform.rotate_deg = 15.75;
    assert!(state.rotate_selected_timeline_clip_90());
    assert!((state.timeline_clips[0].transform.rotate_deg - 105.0).abs() < 1e-4);
    state.timeline_clips[0].transform.rotate_deg = 0.0;
    for expected in [90.0_f32, 180.0, 270.0, 360.0] {
        assert!(state.rotate_selected_timeline_clip_90());
        assert!((state.timeline_clips[0].transform.rotate_deg - expected).abs() < 1e-4);
    }
    // Keyframed rotation updates keyframe at playhead instead of bypassing keyframes.
    state.timeline_clips[0]
        .transform_keyframes
        .upsert(capcut_core::editor::TransformChannel::RotateDeg, 0.0, 0.0);
    state.timeline_clips[0]
        .transform_keyframes
        .upsert(capcut_core::editor::TransformChannel::RotateDeg, 4.0, 40.0);
    state.timeline_playhead_secs = 2.0; // interpolated = 20.0°
    assert!(state.rotate_selected_timeline_clip_90());
    assert!(
        (state.timeline_clips[0].effective_transform_at(2.0).rotate_deg - 110.0).abs() < 1e-3,
        "keyframed Rotate must upsert trunc(20)+90 = 110° at playhead"
    );
    assert!(state.undo_timeline());
    state.timeline_clips[0].transform_keyframes = capcut_core::editor::TransformKeyframes::default();
    state.timeline_clips[0].transform.rotate_deg = 0.0;

    // 3. Reverse + split_timeline_clip_at_time + reversed_media_window mapping.
    state.timeline_clips[0].quick_tools.enhance_voice = true;
    state.timeline_clips[0].quick_tools.vocal_isolation = true;
    assert!(state.set_reversed_for_timeline_clips(&[cid], true, &[(cid, (0.0, 10.0))]));
    assert!(state.timeline_clips[0].quick_tools.reversed);
    assert!(!state.timeline_clips[0].quick_tools.enhance_voice);
    assert!(!state.timeline_clips[0].quick_tools.vocal_isolation);
    assert_eq!(state.timeline_clips[0].reversed_media_window(), Some((0.0, 10.0)));

    // Freeze at playhead 3.0s on a REVERSED 10s clip -> source timestamp = 10.0 - 3.0 = 7.0s!
    state.timeline_playhead_secs = 3.0;
    assert!(state.can_freeze_selected_timeline_clip());
    let freeze_res = state.freeze_selected_timeline_clip_at_playhead_detailed();
    let FreezeClipOutcome::Inserted(freeze_id) = freeze_res else {
        panic!("expected FreezeClipOutcome::Inserted, got {freeze_res:?}");
    };
    assert_eq!(state.timeline_clips.len(), 3);
    // Left half plays [10..7] -> trim_in=7, trim_out=10; frozen = 7.0s (3.0s dur); right = [7..0] -> trim_in=0, trim_out=7!
    assert!((state.timeline_clips[0].trim_in_secs - 7.0).abs() < 1e-4);
    assert!((state.timeline_clips[0].trim_out_secs - 10.0).abs() < 1e-4);
    assert_eq!(state.timeline_clips[0].reversed_media_window(), Some((0.0, 3.0)));
    assert_eq!(state.timeline_clips[1].id, freeze_id);
    assert!(state.timeline_clips[1].is_frozen());
    assert!((state.timeline_clips[1].quick_tools.frozen_frame_secs.unwrap() - 7.0).abs() < 1e-4);
    assert!(!state.timeline_clips[1].quick_tools.reversed);
    assert!(state.timeline_clips[1].quick_tools.audio_extracted);
    assert!((state.timeline_clips[1].duration_secs() - 3.0).abs() < 1e-4);
    assert!((state.timeline_clips[2].trim_in_secs - 0.0).abs() < 1e-4);
    assert!((state.timeline_clips[2].trim_out_secs - 7.0).abs() < 1e-4);
    assert_eq!(state.timeline_clips[2].reversed_media_window(), Some((3.0, 10.0)));

    // Frozen segment itself cannot be frozen again or reversed, but CAN be mirrored & rotated!
    assert_eq!(state.selected_timeline_clip_id, Some(freeze_id));
    assert!(!state.can_freeze_selected_timeline_clip());
    assert!(!state.can_reverse_selected_timeline_clip());
    assert!(state.can_mirror_or_rotate_selected_timeline_clip());
    assert!(state.mirror_selected_timeline_clip());
    assert!(state.selected_timeline_clip().unwrap().quick_tools.mirror_h);
    assert!(state.rotate_selected_timeline_clip_90());
    assert!((state.selected_timeline_clip().unwrap().transform.rotate_deg - 90.0).abs() < 1e-4);

    // Undo mirror, rotate, and freeze cleanly back to 1 reversed clip.
    assert!(state.undo_timeline());
    assert!(state.undo_timeline());
    assert!(state.undo_timeline());
    assert_eq!(state.timeline_clips.len(), 1);

    // Freeze at start edge inserts frozen clip BEFORE the video clip!
    state.select_single_timeline_clip(cid);
    state.timeline_playhead_secs = 0.0;
    assert!(matches!(
        state.freeze_selected_timeline_clip_at_playhead_detailed(),
        FreezeClipOutcome::Inserted(_)
    ));
    assert_eq!(state.timeline_clips.len(), 2);
    assert!(state.timeline_clips[0].is_frozen());
    assert!((state.timeline_clips[0].start_secs - 0.0).abs() < 1e-4);
    assert!((state.timeline_clips[1].start_secs - 3.0).abs() < 1e-4);
    assert!(state.undo_timeline());

    // Photo clip: Freeze & Reverse disabled, Mirror & Rotate enabled!
    let pid = state
        .add_media_to_timeline(photo, 0.0, 1.0, "12:00:05".to_owned())
        .expect("photo placed");
    state.select_single_timeline_clip(pid);
    state.timeline_playhead_secs = state.timeline_clips.iter().find(|c| c.id == pid).unwrap().start_secs + 1.0;
    assert!(!state.can_freeze_selected_timeline_clip());
    assert!(!state.can_reverse_selected_timeline_clip());
    assert!(state.can_mirror_or_rotate_selected_timeline_clip());
}

#[test]
fn capcut_10_1_deferred_main_track_left_trim_magnet_and_linked_overlays() {
    let mut state = EditorWorkspaceState::new_project("1230", "C:/Drafts");
    state.timeline.main_track_magnet = true;
    state.timeline.linkage = true;
    state.timeline.linkage_settings.overlay = true;

    let v1 = state.add_imported_media(
        "C:/Media/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        53.533333,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    let v2 = state.add_imported_media(
        "C:/Media/clip2.mp4".to_owned(),
        "clip2.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "12:00:01".to_owned(),
    );
    let ov_m = state.add_imported_media(
        "C:/Media/ov.png".to_owned(),
        "ov.png".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "12:00:02".to_owned(),
    );

    let c1 = state.add_media_to_timeline(v1, 0.0, 1.0, "12:00:03".to_owned()).unwrap();
    state.timeline_playhead_secs = 53.533333;
    let c2 = state.add_media_to_timeline(v2, 0.0, 1.0, "12:00:04".to_owned()).unwrap();
    let ov = state
        .add_media_to_timeline_on_track(ov_m, 0.0, 1.0, 1, 55.0, false, "12:00:05".to_owned())
        .unwrap();

    let main_before = state.snapshot_main_track_clips();
    assert_eq!(main_before.len(), 2);

    // Live left-edge drag on Main Track (`defer_magnet_compact = true`):
    // `c1.start_secs` moves right cleanly while `c1.end_secs()` stays pinned, leaving a temporary
    // dark gap on the left, and neither `c2` nor linked overlay `ov` moves until release.
    assert!(state.trim_timeline_clip_live(c1, true, 9.266667, true));
    let clip1_mid = state.timeline_clips.iter().find(|c| c.id == c1).unwrap();
    let clip2_mid = state.timeline_clips.iter().find(|c| c.id == c2).unwrap();
    let ov_mid = state.timeline_clips.iter().find(|c| c.id == ov).unwrap();
    assert!((clip1_mid.start_secs - 9.266667).abs() < 1e-4);
    assert!((clip1_mid.end_secs() - 53.533333).abs() < 1e-4, "Right edge must stay pinned during live drag");
    assert!((clip1_mid.trim_in_secs - 9.266667).abs() < 1e-4);
    assert!((clip2_mid.start_secs - 53.533333).abs() < 1e-4, "Following Main Track clip must not ripple until release");
    assert!((ov_mid.start_secs - 55.0).abs() < 1e-4, "Linked overlay must wait until release");

    // On mouse release (`cutLeftFinished`): Main Track compacts cleanly to `00:00`, `c2` and linked
    // overlay `ov` shift leftward by `-9.266667s`.
    assert!(state.finish_main_track_trim_magnet(&main_before));
    let clip1_after = state.timeline_clips.iter().find(|c| c.id == c1).unwrap();
    let clip2_after = state.timeline_clips.iter().find(|c| c.id == c2).unwrap();
    let ov_after = state.timeline_clips.iter().find(|c| c.id == ov).unwrap();
    assert!((clip1_after.start_secs - 0.0).abs() < 1e-4);
    assert!((clip1_after.duration_secs() - 44.266666).abs() < 1e-3);
    assert!((clip1_after.trim_in_secs - 9.266667).abs() < 1e-4);
    assert!((clip2_after.start_secs - 44.266666).abs() < 1e-3);
    assert!((ov_after.start_secs - 45.733333).abs() < 1e-3);

    // Un-trimming leftward while flush at `00:00` recovers trimmed source footage without creating
    // a gap or overlapping `c2`.
    assert!(state.trim_timeline_clip_live(c1, true, -3.0, true));
    let clip1_un = state.timeline_clips.iter().find(|c| c.id == c1).unwrap();
    let clip2_un = state.timeline_clips.iter().find(|c| c.id == c2).unwrap();
    assert!((clip1_un.start_secs - 0.0).abs() < 1e-4);
    assert!((clip1_un.trim_in_secs - 6.266667).abs() < 1e-4);
    assert!((clip2_un.start_secs - clip1_un.end_secs()).abs() < 1e-4);
}

#[test]
fn markers_title_smpte_reversed_speed_mapping_and_empty_scope_edges() {
    // 1. Title sanitization strips forbidden filename chars & newlines and caps at 40 Unicode chars.
    assert_eq!(sanitize_marker_title("Intro/:*?<>|\\Line\r\nEnd"), "IntroLineEnd");
    let long_unicode: String = "é".repeat(55);
    let sanitized = sanitize_marker_title(&long_unicode);
    assert_eq!(sanitized.chars().count(), CAPCUT_MARKER_TITLE_MAX_LEN);

    // 2. SMPTE formatter & parser edge cases (negative time, fps clamp, colon variants, raw digits).
    assert_eq!(format_marker_smpte(-5.0, 30.0), "00:00:00:00");
    assert_eq!(format_marker_smpte(2.0, 0.0), "00:00:02:00");
    assert_eq!(format_marker_smpte(1.5, 500.0), "00:00:01:120");
    assert_eq!(parse_marker_smpte("", 30.0), None);
    assert_eq!(parse_marker_smpte("   ", 30.0), None);
    assert_eq!(parse_marker_smpte("abc", 30.0), None);
    assert_eq!(parse_marker_smpte("1:2:3:4:5", 30.0), None);
    assert!((parse_marker_smpte("12:15", 30.0).unwrap() - 12.5).abs() < 1e-4);
    assert!((parse_marker_smpte("01:02:15", 30.0).unwrap() - 62.5).abs() < 1e-4);
    assert!((parse_marker_smpte("01:02:03:15", 30.0).unwrap() - 3_723.5).abs() < 1e-4);
    assert!((parse_marker_smpte("::15", 30.0).unwrap() - 0.5).abs() < 1e-4);
    assert!((parse_marker_smpte("10000", 30.0).unwrap() - 60.0).abs() < 1e-4);
    assert!((parse_marker_smpte("15", 30.0).unwrap() - 0.5).abs() < 1e-4);

    // 3. `TimelineMarker::color_rgb` wraps modulo palette length and `hover_message` matches format.
    let marker = TimelineMarker {
        id: 1,
        time_secs: 2.5,
        clip_id: None,
        color_idx: 7, // 7 % 5 == 2 (Amber Orange)
        title: "Beat Drop".to_owned(),
        edited_title: true,
    };
    assert_eq!(marker.color_rgb(), CAPCUT_MARKER_COLORS_RGB[2]);
    assert_eq!(marker.hover_message(2.5, 30.0), "Beat Drop\n00:00:02:15");

    // 4. Reversed + 2.0x speed source <-> timeline mapping and out-of-trim rejection.
    let mut state = EditorWorkspaceState::new_project("markers-edge", "C:/Drafts");
    let media_id = state.add_imported_media(
        "C:/Media/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let clip_id = state.add_media_to_timeline(media_id, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    {
        let clip = state.timeline_clips.iter_mut().find(|c| c.id == clip_id).unwrap();
        clip.start_secs = 10.0;
        clip.trim_in_secs = 2.0;
        clip.trim_out_secs = 10.0;
        clip.meta.speed_rate = 2.0;
        clip.quick_tools.reversed = true;
    }
    let clip = state.timeline_clips.iter().find(|c| c.id == clip_id).unwrap();
    assert_eq!(clip_source_to_timeline_secs(clip, 1.5), None);
    assert_eq!(clip_source_to_timeline_secs(clip, 10.5), None);
    assert!((clip_source_to_timeline_secs(clip, 10.0).unwrap() - 10.0).abs() < 1e-6);
    assert!((clip_source_to_timeline_secs(clip, 6.0).unwrap() - 12.0).abs() < 1e-6);
    assert!((clip_source_to_timeline_secs(clip, 2.0).unwrap() - 14.0).abs() < 1e-6);
    assert!((clip_timeline_to_source_secs(clip, 12.0) - 6.0).abs() < 1e-6);
    assert!((clip_timeline_to_source_secs(clip, 0.0) - 10.0).abs() < 1e-6);
    assert!((clip_timeline_to_source_secs(clip, 99.0) - 2.0).abs() < 1e-6);

    // 5. Nonexistent ID mutations, empty scope bulk-delete, inverted range, and snap exclusion.
    assert!(!state.update_marker_title(999, "Ghost", true));
    assert!(!state.update_marker_color(999, 2, true));
    assert!(!state.delete_marker_by_id(999));
    assert_eq!(state.move_marker_to_timeline_secs(999, 5.0, true), None);
    assert_eq!(state.delete_all_ruler_markers(), 0);
    assert_eq!(state.delete_all_markers_in_clip(clip_id), 0);
    assert!(state.visible_ruler_markers_in_range(10.0, 2.0).is_empty());

    // Place 1 ruler marker (at 5.0s) and 1 clip marker (at 12.0s), verify snap exclusion & scoped bulk delete.
    state.clear_timeline_selection();
    state.timeline_playhead_secs = 5.0;
    let ruler_id = state.add_timeline_marker(false);
    state.select_single_timeline_clip(clip_id);
    state.timeline_playhead_secs = 12.0;
    let clip_marker_id = state.add_timeline_marker(true);
    assert_ne!(ruler_id, clip_marker_id);
    assert_eq!(state.marker_snap_candidates_near(12.0, 0.5, None).len(), 1);
    assert!(state.marker_snap_candidates_near(12.0, 0.5, Some(clip_id)).is_empty());
    assert_eq!(state.all_visible_marker_timestamps(&[clip_id]).len(), 1);

    assert_eq!(state.delete_all_markers_in_clip(clip_id), 1);
    assert_eq!(state.ruler_markers_slice().len(), 1);
    assert_eq!(state.delete_all_ruler_markers(), 1);
    assert!(state.timeline_markers.is_empty());
}

#[test]
fn linkage_item_kinds_tri_state_select_all_and_per_category_toggle_edges() {
    // 1. All 9 categories expose unique stable IDs and non-empty labels in CapCut's exact order.
    assert_eq!(LinkageItemKind::ALL.len(), 9);
    let ids: Vec<&str> = LinkageItemKind::ALL.iter().map(|k| k.id()).collect();
    assert_eq!(
        ids,
        vec!["text", "effect", "sticker", "filter", "adjust", "vice", "music", "sound", "tts"]
    );
    for kind in LinkageItemKind::ALL {
        assert!(!kind.label().is_empty());
    }

    // 2. Default state is partial (7 of 9 checked; `Overlay` and `Audio` unchecked).
    let mut cfg = MainTrackLinkageSettings::default();
    assert_eq!(cfg.selected_count(), 7);
    assert!(!cfg.all_selected());
    assert!(!cfg.none_selected());
    assert!(!cfg.get(LinkageItemKind::Overlay));
    assert!(!cfg.get(LinkageItemKind::Audio));

    // 3. Tri-state `toggle_select_all`: partial (7) -> all (9) -> none (0) -> all (9).
    cfg.toggle_select_all();
    assert!(cfg.all_selected());
    assert_eq!(cfg.selected_count(), 9);

    cfg.toggle_select_all();
    assert!(cfg.none_selected());
    assert_eq!(cfg.selected_count(), 0);

    cfg.toggle_select_all();
    assert!(cfg.all_selected());

    // 4. Toggling each category flips ONLY that exact category without altering the other 8.
    cfg.set_all(false);
    for target in LinkageItemKind::ALL {
        cfg.toggle(target);
        assert_eq!(cfg.selected_count(), 1);
        for other in LinkageItemKind::ALL {
            assert_eq!(cfg.get(other), other == target);
        }
        cfg.toggle(target);
        assert!(cfg.none_selected());
    }
}

#[test]
fn track_index_helpers_height_modes_and_waveform_layout_cover_boundaries() {
    // 1. Main / Overlay / Audio track index classification and exact boundary around `AUDIO_TRACK_INDEX_BASE`.
    assert!(!is_overlay_track_index(0));
    assert!(!is_audio_track_index(0));
    assert_eq!(audio_track_slot(0), None);

    assert!(is_overlay_track_index(1));
    assert!(is_overlay_track_index(AUDIO_TRACK_INDEX_BASE - 1));
    assert!(!is_audio_track_index(AUDIO_TRACK_INDEX_BASE - 1));
    assert_eq!(audio_track_slot(AUDIO_TRACK_INDEX_BASE - 1), None);

    assert!(!is_overlay_track_index(AUDIO_TRACK_INDEX_BASE));
    assert!(is_audio_track_index(AUDIO_TRACK_INDEX_BASE));
    assert_eq!(audio_track_slot(AUDIO_TRACK_INDEX_BASE), Some(0));
    for slot in [0_usize, 1, 5, 42] {
        let idx = audio_track_index(slot);
        assert!(is_audio_track_index(idx));
        assert!(!is_overlay_track_index(idx));
        assert_eq!(audio_track_slot(idx), Some(slot));
    }

    // 2. `TrackHeightMode` labels, clip/track px math (`clip = track - 2`), and minimalMode threshold.
    assert_eq!(TrackHeightMode::ALL.len(), 3);
    assert_eq!(TrackHeightMode::Short.label(), "Short");
    assert_eq!(TrackHeightMode::Default.label(), "Default");
    assert_eq!(TrackHeightMode::Tall.label(), "Tall");
    for mode in TrackHeightMode::ALL {
        assert_eq!(mode.clip_height_px(), mode.track_height_px() - 2.0);
        assert_eq!(mode.overlay_clip_height_px(), mode.overlay_track_height_px() - 2.0);
        assert_eq!(mode.audio_clip_height_px(), mode.audio_track_height_px() - 2.0);
        assert_eq!(mode.is_minimal_mode(), mode == TrackHeightMode::Short);
    }
    assert!(TrackHeightMode::is_minimal_clip_height(0.0));
    assert!(TrackHeightMode::is_minimal_clip_height(TrackHeightMode::MINIMAL_MODE_MAX_CLIP_H));
    assert!(!TrackHeightMode::is_minimal_clip_height(TrackHeightMode::MINIMAL_MODE_MAX_CLIP_H + 0.1));

    // 3. `AudioWaveformSize` layout boundaries (minimalMode, zero body, main vs overlay tracks).
    assert_eq!(AudioWaveformSize::ALL.len(), 3);
    assert_eq!(AudioWaveformSize::Pct30.label(), "30%");
    assert_eq!(AudioWaveformSize::Pct60.label(), "60%");
    assert_eq!(AudioWaveformSize::Pct100.label(), "100%");

    for size in AudioWaveformSize::ALL {
        assert_eq!(size.waveform_height_px(22.0, 18.0), 0.0);
        assert_eq!(size.waveform_height_px(32.0, 18.0), 0.0);
        assert_eq!(size.waveform_height_px(40.0, 40.0), 0.0);
        assert_eq!(size.waveform_height_px(40.0, 60.0), 0.0);
    }
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(74.0, 18.0), 16.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(74.0, 18.0), 37.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(74.0, 18.0), 56.0);
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(111.0, 18.0), 27.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(111.0, 18.0), 62.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(111.0, 18.0), 93.0);
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_for_track_px(50.0, 10.0, false), 16.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_for_track_px(50.0, 10.0, false), 26.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_for_track_px(50.0, 10.0, false), 40.0);

    // 4. `TimelineSelectTool` labels & shortcuts.
    assert_eq!(TimelineSelectTool::ALL.len(), 4);
    let shortcuts: Vec<&str> = TimelineSelectTool::ALL.iter().map(|t| t.shortcut()).collect();
    assert_eq!(shortcuts, vec!["A", "B", "[", "]"]);
    for tool in TimelineSelectTool::ALL {
        assert!(!tool.label().is_empty());
    }
}

#[test]
fn timeline_tool_state_zoom_clamps_floors_zero_duration_and_extreme_viewports() {
    let mut tool = TimelineToolState::default();
    assert!((tool.zoom_level - 0.35).abs() < 1e-6);

    // Standard `zoom_in` / `zoom_out` clamp cleanly to `0.0..=1.0`, `zoom_fit` resets to `0.35`.
    for _ in 0..20 {
        tool.zoom_in();
    }
    assert_eq!(tool.zoom_level, 1.0);
    for _ in 0..20 {
        tool.zoom_out();
    }
    assert_eq!(tool.zoom_level, 0.0);
    tool.zoom_fit();
    assert!((tool.zoom_level - 0.35).abs() < 1e-6);

    // `zoom_out_with_floor` / `zoom_in_with_floor` clamp extreme negative & positive floors.
    for _ in 0..30 {
        tool.zoom_out_with_floor(-5.0);
    }
    assert_eq!(tool.zoom_level, TimelineToolState::MIN_LONG_ZOOM_LEVEL);
    for _ in 0..30 {
        tool.zoom_in_with_floor(-5.0);
    }
    assert_eq!(tool.zoom_level, 1.0);

    // Positive floor clamps to `0.0` so zoom-out still reaches `0.0`.
    for _ in 0..20 {
        tool.zoom_out_with_floor(0.5);
    }
    assert_eq!(tool.zoom_level, 0.0);

    // Zero/negative durations return exact defaults without NaN or panic.
    for dur in [0.0, -10.0, 1e-5] {
        assert_eq!(TimelineToolState::min_zoom_for_duration(dur, 1000.0, 120.0), 0.0);
        assert_eq!(TimelineToolState::compute_zoom_fit_level(dur, 1000.0, 120.0), 0.35);
        assert_eq!(TimelineToolState::compute_empty_project_zoom_level(dur, 1000.0, 120.0), 0.35);
    }

    // Extreme tiny viewport / large margin / huge duration stay finite and within `[MIN_LONG_ZOOM_LEVEL, 1.0]`.
    let tiny_vp = TimelineToolState::compute_zoom_fit_level(60.0, 10.0, 500.0);
    assert!(tiny_vp.is_finite() && (TimelineToolState::MIN_LONG_ZOOM_LEVEL..=1.0).contains(&tiny_vp));

    let neg_margin = TimelineToolState::compute_empty_project_zoom_level(10.0, 800.0, -50.0);
    assert!(neg_margin.is_finite() && (TimelineToolState::MIN_LONG_ZOOM_LEVEL..=1.0).contains(&neg_margin));

    let short_floor = TimelineToolState::min_zoom_for_duration(5.0, 1000.0, 120.0);
    assert_eq!(short_floor, 0.0);

    let multi_hour_floor = TimelineToolState::min_zoom_for_duration(27_608.0, 1000.0, 120.0);
    assert!(multi_hour_floor < 0.0 && multi_hour_floor >= TimelineToolState::MIN_LONG_ZOOM_LEVEL);

    let extreme_fit = TimelineToolState::compute_zoom_fit_level(10_000_000.0, 1000.0, 120.0);
    assert_eq!(extreme_fit, TimelineToolState::MIN_LONG_ZOOM_LEVEL);
}

#[test]
fn toggle_enhance_audio_group_and_multi_clip_mixed_snapshot_match_capcut_sound_quality() {
    let mut ws = EditorWorkspaceState::new_project("SoundQualityGroup", "C:/Drafts");
    let m1 = ws.add_imported_media(
        "C:/Media/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "11:00:00".to_owned(),
    );
    let m2 = ws.add_imported_media(
        "C:/Media/b.mp4".to_owned(),
        "b.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "11:00:01".to_owned(),
    );
    let c1 = ws
        .add_media_to_timeline(m1, 0.0, 1.0, "11:00:02".to_owned())
        .expect("clip 1");
    let c2 = ws
        .add_media_to_timeline(m2, 12.0, 1.0, "11:00:03".to_owned())
        .expect("clip 2");
    ws.select_single_timeline_clip(c1);

    // Enable only Reduce noise on c1, then invoke `toggle_enhance_audio_group`:
    // must enable only the remaining two (Enhance voice + Normalize loudness).
    assert!(ws.set_selected_clip_reduce_noise(true));
    assert_eq!(ws.toggle_enhance_audio_group(), (None, Some(true), Some(true)));
    let q1 = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools;
    assert!(q1.reduce_noise && q1.enhance_voice && q1.normalize_loudness);

    // When all 3 are ON, a second group click disables all 3 in one undoable step.
    assert_eq!(ws.toggle_enhance_audio_group(), (Some(false), Some(false), Some(false)));
    let q1_off = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools;
    assert!(!q1_off.enhance_audio_active());

    // Multi-clip mixed state detection: c1 has Enhance voice ON (intensity 100) + Normalize loudness ON;
    // c2 has Enhance voice OFF + Normalize loudness OFF.
    assert!(ws.set_selected_clip_enhance_voice(true));
    assert!(ws.set_selected_clip_enhance_voice_intensity(100, true));
    assert!(ws.set_selected_clip_normalize_loudness(true));
    ws.selected_timeline_clip_ids = vec![c1, c2];
    let mixed_snap = ws.selected_clip_audio_basic_snapshot();
    assert!(mixed_snap.enhance_voice_mixed);
    assert!(!mixed_snap.enhance_voice);
    assert!(mixed_snap.normalize_loudness_mixed);
    assert!(!mixed_snap.normalize_loudness);

    // Enable Enhance voice on c2 at default intensity 75 -> both ON, intensity becomes mixed!
    ws.select_single_timeline_clip(c2);
    assert!(ws.set_selected_clip_enhance_voice(true));
    ws.selected_timeline_clip_id = Some(c1);
    ws.selected_timeline_clip_ids = vec![c1, c2];
    let int_mixed_snap = ws.selected_clip_audio_basic_snapshot();
    assert!(int_mixed_snap.enhance_voice);
    assert!(!int_mixed_snap.enhance_voice_mixed);
    assert!(int_mixed_snap.enhance_voice_intensity_mixed);

    // Group toggle across multi-clip selection enables Reduce noise + Normalize loudness on both,
    // keeping Enhance voice ON because it was already ON on both clips.
    assert_eq!(ws.toggle_enhance_audio_group(), (Some(true), None, Some(true)));
    for cid in [c1, c2] {
        let q = ws.timeline_clips.iter().find(|c| c.id == cid).unwrap().quick_tools;
        assert!(q.reduce_noise && q.enhance_voice && q.normalize_loudness);
    }

    // Audio-extracted video clip is excluded from group toggle.
    ws.select_single_timeline_clip(c1);
    ws.timeline_clips
        .iter_mut()
        .find(|c| c.id == c1)
        .unwrap()
        .quick_tools
        .audio_extracted = true;
    assert_eq!(ws.toggle_enhance_audio_group(), (None, None, None));
}

#[test]
fn sticker_and_internal_overlay_media_stay_hidden_from_media_bin_and_do_not_trigger_video_fx() {
    let mut ws = EditorWorkspaceState::new_project("StickerBinIsolation", "C:/Drafts");
    assert!(!ws.has_visible_media_in_bin());

    // Inserting a sticker into an otherwise empty workspace must NOT make the Media bin populated.
    let (stk_mid, stk_cid) = ws
        .add_sticker_overlay_clip_with_meta(
            "C:/Users/agung/AppData/Local/Temp/alurstudio_sticker_cache_v3/cc_7585339314700094773.png"
                .to_owned(),
            "Pets EN - Pet Meme.png".to_owned(),
            3.0,
            512,
            512,
            0.0,
            "18:20:38".to_owned(),
            Some("7585339314700094773".to_owned()),
            None,
            None,
        )
        .expect("insert sticker");
    assert!(
        !ws.has_visible_media_in_bin(),
        "Stickers belong in materials.stickers, never in Import > Media"
    );
    let stk_asset = ws.media_by_id(stk_mid).expect("sticker asset resolves by id");
    assert!(!ws.is_media_visible_in_bin(stk_asset));
    let stk_clip = ws
        .timeline_clips
        .iter()
        .find(|c| c.id == stk_cid)
        .expect("sticker clip");
    assert!(stk_clip.is_sticker_clip());
    assert!(
        !stk_clip.has_active_effects(),
        "Plain sticker clip must not report active Video Effects"
    );

    // User-imported photo MUST stay visible while sticker stays hidden even after sticker clip deletion.
    let user_mid = ws.add_imported_media(
        "C:/Users/agung/Pictures/download (4).jpg".to_owned(),
        "download (4).jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        736,
        736,
        30.0,
        "18:20:40".to_owned(),
    );
    assert!(ws.has_visible_media_in_bin());
    let visible_ids: Vec<u64> = ws
        .imported_media
        .iter()
        .filter(|m| ws.is_media_visible_in_bin(m))
        .map(|m| m.id)
        .collect();
    assert_eq!(visible_ids, vec![user_mid]);

    // Round-trip through project JSON preserves `internal_media_ids`.
    let json = crate::project_store::serialize_workspace_json(&ws);
    let parsed = crate::project_store::parse_json(&json).expect("parse json");
    let mut reloaded =
        crate::project_store::deserialize_workspace_json(&parsed, "C:/Drafts").expect("reload");
    assert!(reloaded.internal_media_ids.contains(&stk_mid));
    assert!(!reloaded.is_media_visible_in_bin(reloaded.media_by_id(stk_mid).unwrap()));
    assert!(reloaded.is_media_visible_in_bin(reloaded.media_by_id(user_mid).unwrap()));

    // Legacy saved draft compatibility: even if `internal_media_ids` is cleared (draft saved before
    // this fix), sticker cache path / sticker-only clip still stays hidden from Import > Media.
    reloaded.internal_media_ids.clear();
    assert!(!reloaded.is_media_visible_in_bin(reloaded.media_by_id(stk_mid).unwrap()));
    assert!(reloaded.is_media_visible_in_bin(reloaded.media_by_id(user_mid).unwrap()));
}

#[test]
fn sticker_clips_stay_strictly_on_sticker_overlay_tracks_and_swap_layer_z_order_cleanly() {
    let mut ws = EditorWorkspaceState::new_project("StickerLayerOrder", "C:/Drafts");
    let photo_mid = ws.add_imported_media(
        "C:/Users/agung/Pictures/download (4).jpg".to_owned(),
        "download (4).jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        736,
        736,
        30.0,
        "18:40:43".to_owned(),
    );
    let main_cid = ws
        .add_media_to_timeline_on_track(photo_mid, 0.0, 1.0, 0, 0.0, false, "18:40:43".to_owned())
        .expect("main photo clip");

    let (_, cat_cid) = ws
        .add_sticker_overlay_clip_with_meta(
            "C:/Temp/alurstudio_sticker_cache_v3/cc_cat.png".to_owned(),
            "Pets EN - Pet Meme.png".to_owned(),
            3.0,
            512,
            512,
            0.0,
            "18:40:43".to_owned(),
            Some("cat".to_owned()),
            None,
            None,
        )
        .expect("cat sticker");
    let (_, skull_cid) = ws
        .add_sticker_overlay_clip_with_meta(
            "C:/Temp/alurstudio_sticker_cache_v3/cc_skull.png".to_owned(),
            "Epic King Skull EN.png".to_owned(),
            3.0,
            512,
            512,
            0.0,
            "18:40:43".to_owned(),
            Some("skull".to_owned()),
            None,
            None,
        )
        .expect("skull sticker");

    // Initial order: Track 1 = Cat, Track 2 = Skull -> Player renders Skull in front of Cat.
    let ids_at = |w: &EditorWorkspaceState, t: f64| -> Vec<u64> {
        w.active_visible_video_clips_at(t)
            .into_iter()
            .map(|(c, _)| c.id)
            .collect()
    };
    assert_eq!(ids_at(&ws, 0.7), vec![main_cid, cat_cid, skull_cid]);

    // Sticker clips MUST NEVER move onto Main Track 0 or Audio tracks.
    assert!(!ws.move_timeline_clip(skull_cid, 0, 0.0, false));
    assert!(!ws.move_timeline_clip(skull_cid, crate::AUDIO_TRACK_INDEX_BASE, 0.0, false));
    assert!(!ws.move_timeline_clips_group(&[skull_cid], skull_cid, 0, 0.0, false));

    // Insert Skull at Track 1 (`insert_new_track = true`) + cleanup -> Track 2 = Cat, Track 1 = Skull!
    assert!(ws.move_timeline_clip(skull_cid, 1, 0.0, true));
    ws.finish_clip_move_cleanup();
    assert_eq!(ws.overlay_track_count(), 2);
    assert_eq!(
        ws.timeline_clips.iter().find(|c| c.id == skull_cid).unwrap().track_index,
        1
    );
    assert_eq!(
        ws.timeline_clips.iter().find(|c| c.id == cat_cid).unwrap().track_index,
        2
    );
    assert_eq!(ids_at(&ws, 0.7), vec![main_cid, skull_cid, cat_cid]);

    // Dragging Skull below Main Track to 4.8s (`insert_new_track = true` at Track 1) keeps Cat on
    // Track 2 (`0..3s`), Skull on Track 1 (`4.8..7.8s`), and Main Track untouched (`0..5s`).
    assert!(ws.move_timeline_clip(skull_cid, 1, 4.8, true));
    ws.finish_clip_move_cleanup();
    assert_eq!(ws.overlay_track_count(), 2);
    let skull = ws.timeline_clips.iter().find(|c| c.id == skull_cid).unwrap();
    assert_eq!(skull.track_index, 1);
    assert!((skull.start_secs - 4.8).abs() < 1e-4);
    assert_eq!(ids_at(&ws, 6.0), vec![skull_cid]);
    let main = ws.timeline_clips.iter().find(|c| c.id == main_cid).unwrap();
    assert_eq!(main.track_index, 0);
    assert!((main.start_secs - 0.0).abs() < 1e-4);

    // Track-type separation: a Video/Photo overlay clip cannot merge onto an existing Sticker track.
    let ov_video_cid = ws
        .add_media_to_timeline_on_track(photo_mid, 0.0, 1.0, 3, 0.0, true, "18:40:50".to_owned())
        .expect("video overlay clip");
    assert!(!ws.move_timeline_clip(ov_video_cid, 1, 0.0, false));
    assert!(!ws.move_timeline_clip(skull_cid, 3, 5.5, false));
}

#[test]
fn sticker_animations_evaluate_persist_and_copy_paste_cleanly() {
    use crate::clip::{
        ClipStickerSpec, TextAnimationKind, TextAnimationMotion, evaluate_sticker_animation,
        sticker_animations_matching,
    };
    use crate::clip_menu_ops::PasteAttributesSelection;
    use crate::project_store::{deserialize_workspace_json, parse_json, serialize_workspace_json};

    // 1. Visual sticker animation catalogs cover In / Out / Loop and exclude pure text typewriters.
    for &kind in TextAnimationKind::ALL {
        let presets = sticker_animations_matching(kind, "");
        assert!(!presets.is_empty(), "sticker catalog for {kind:?} must be non-empty");
        assert!(
            presets.iter().all(|(_, s)| !matches!(
                s.motion,
                TextAnimationMotion::Typewriter | TextAnimationMotion::TypewriterCursor
            )),
            "sticker animation presets must exclude character-only typewriter motions"
        );
    }

    let in_id = sticker_animations_matching(TextAnimationKind::In, "")[0].1.id;
    let out_id = sticker_animations_matching(TextAnimationKind::Out, "")[0].1.id;
    let loop_id = sticker_animations_matching(TextAnimationKind::Loop, "")[0].1.id;

    let mut ws = EditorWorkspaceState::new_project("StickerAnimAudit", "c:/tmp");
    let (_, cid_a) = ws
        .add_sticker_overlay_clip_with_meta(
            "c:/tmp/stk_a.png".to_owned(),
            "stk_a.png".to_owned(),
            3.0,
            512,
            512,
            0.0,
            "Cat Meme".to_owned(),
            Some("eff_cat".to_owned()),
            Some("c:/tmp/cat.awebp".to_owned()),
            Some("c:/tmp/cat.webp".to_owned()),
        )
        .expect("sticker A");
    let (_, cid_b) = ws
        .add_sticker_overlay_clip_with_meta(
            "c:/tmp/stk_b.png".to_owned(),
            "stk_b.png".to_owned(),
            3.0,
            512,
            512,
            3.0,
            "Arrow".to_owned(),
            Some("eff_arrow".to_owned()),
            None,
            None,
        )
        .expect("sticker B");

    // 2. Apply In / Out / Loop animations + Tracking Scale/Distance flags to Sticker A.
    let clip_a = ws.timeline_clips.iter_mut().find(|c| c.id == cid_a).unwrap();
    clip_a.transform.scale_x = 125.0;
    clip_a.transform.scale_y = 125.0;
    clip_a.transform.pos_x = 180.0;
    clip_a.quick_tools.mirror_h = true;
    let sm = clip_a.meta.sticker_meta.as_mut().expect("sticker_meta");
    sm.apply_animation(TextAnimationKind::In, Some(in_id));
    sm.set_animation_duration(TextAnimationKind::In, 0.8);
    sm.apply_animation(TextAnimationKind::Out, Some(out_id));
    sm.set_animation_duration(TextAnimationKind::Out, 0.6);
    sm.apply_animation(TextAnimationKind::Loop, Some(loop_id));
    sm.set_animation_duration(TextAnimationKind::Loop, 1.2);
    sm.tracking_scale = false;
    sm.tracking_distance = true;

    // 3. Evaluate animation frames at entrance, midpoint, and exit.
    let f_in = evaluate_sticker_animation(0.0, 3.0, 0.05, sm);
    let f_mid = evaluate_sticker_animation(0.0, 3.0, 1.5, sm);
    let f_out = evaluate_sticker_animation(0.0, 3.0, 2.95, sm);
    assert!(f_in.alpha_mul < 0.99 || (f_in.scale_mul - 1.0).abs() > 1e-3 || f_in.offset_norm[0].abs() > 1e-3 || f_in.offset_norm[1].abs() > 1e-3);
    assert!(f_out.alpha_mul < 0.99 || (f_out.scale_mul - 1.0).abs() > 1e-3 || f_out.offset_norm[0].abs() > 1e-3 || f_out.offset_norm[1].abs() > 1e-3);
    let _ = f_mid;

    // 4. Draft JSON round-trip preserves all ClipStickerSpec fields cleanly.
    let json = serialize_workspace_json(&ws);
    let val = parse_json(&json).expect("valid workspace json");
    let reloaded = deserialize_workspace_json(&val, "c:/tmp").expect("reloaded workspace");
    let rel_a = reloaded.timeline_clips.iter().find(|c| c.id == cid_a).unwrap();
    let rel_sm: &ClipStickerSpec = rel_a.meta.sticker_meta.as_ref().expect("persisted sticker_meta");
    assert_eq!(rel_sm.in_anim_id.as_deref(), Some(in_id));
    assert!((rel_sm.in_anim_duration_secs - 0.8).abs() < 1e-3);
    assert_eq!(rel_sm.out_anim_id.as_deref(), Some(out_id));
    assert!((rel_sm.out_anim_duration_secs - 0.6).abs() < 1e-3);
    assert_eq!(rel_sm.loop_anim_id.as_deref(), Some(loop_id));
    assert!((rel_sm.loop_anim_speed_secs - 1.2).abs() < 1e-3);
    assert!(!rel_sm.tracking_scale);
    assert!(rel_sm.tracking_distance);

    // 5. Copy attributes from Sticker A -> Paste attributes onto Sticker B transfers Transform,
    //    Mirror, and Sticker Animations without corrupting video-only crop or LUT fields.
    ws.select_single_timeline_clip(cid_a);
    let copied = ws.copy_selected_clip_attributes().expect("copied attrs");
    ws.select_single_timeline_clip(cid_b);
    let pasted = ws.paste_attributes_to_selected_clips(&copied, PasteAttributesSelection::default());
    assert_eq!(pasted, 1);
    let clip_b = ws.timeline_clips.iter().find(|c| c.id == cid_b).unwrap();
    assert!((clip_b.transform.scale_x - 125.0).abs() < 1e-3);
    assert!((clip_b.transform.pos_x - 180.0).abs() < 1e-3);
    assert!(clip_b.quick_tools.mirror_h);
    let sm_b = clip_b.meta.sticker_meta.as_ref().expect("sticker B meta");
    assert_eq!(sm_b.in_anim_id.as_deref(), Some(in_id));
    assert_eq!(sm_b.out_anim_id.as_deref(), Some(out_id));
    assert_eq!(sm_b.loop_anim_id.as_deref(), Some(loop_id));
    assert!(clip_b.meta.crop.is_full());
    assert!(clip_b.meta.restore_lut.is_none());
}

#[test]
fn fundamental_shapes_defaults_persistence_and_copy_paste_match_capcut_10_2() {
    use crate::project_store::{deserialize_workspace_json, parse_json, serialize_workspace_json};

    // 1. Exact CapCut 10.2.0.4372 8-shape catalog titles & metadata (`en.po` + `VECreator.dll`).
    assert_eq!(SHAPE_CATALOG.len(), 8);
    assert_eq!(SHAPE_CATALOG[0].id, "shp_square");
    assert_eq!(SHAPE_CATALOG[0].title, "Rectangle");
    assert_eq!(SHAPE_CATALOG[7].id, "shp_pen_frame");
    assert_eq!(SHAPE_CATALOG[7].title, "Custom");

    // 2. Per-shape defaults & capability invariants (`Line`/`Arrow` vs closed shapes vs `Custom`).
    let rect = ClipShapeSpec::default_for(StickerShapeKind::Square);
    assert!(!rect.is_line_shape());
    assert!(rect.supports_corner_radius());
    assert!(rect.supports_per_corner_radius());
    assert!(!rect.supports_endpoint_caps());
    assert_eq!(rect.timeline_tag_label(), "Vector image");
    assert_eq!(rect.fill_color_rgb, [0x94, 0x94, 0x94]);
    assert_eq!((rect.width_px, rect.height_px), (569.0, 569.0));
    assert!(!rect.lock_aspect);
    assert!(!rect.stroke_enabled);
    assert_eq!(rect.stroke_color_rgb, [0xCC, 0xCC, 0xCC]);
    assert!((rect.stroke_weight - 4.0).abs() < 1e-4);
    assert!((rect.shadow_distance - 10.0).abs() < 1e-4);
    assert!((rect.shadow_opacity_pct - 50.0).abs() < 1e-4);
    assert!(!rect.is_custom_shape());

    let circle = ClipShapeSpec::default_for(StickerShapeKind::Circle);
    assert!(!circle.supports_corner_radius());
    assert!(!circle.supports_per_corner_radius());
    assert!(circle.polygon_vertices_local(100.0, 100.0).is_empty());

    // Triangle (`polycon_item`): defaults to `569x569` with exactly 3 polygon vertices & positive inradius.
    let tri = ClipShapeSpec::default_for(StickerShapeKind::Triangle);
    assert_eq!((tri.width_px, tri.height_px), (569.0, 569.0));
    let (tri_r_max, tri_fillet) = tri.polygon_fillet_geometry(100.0, 100.0);
    assert_eq!(tri_fillet.len(), 3, "Triangle must have exactly 3 interior corner-radius vertices");
    assert!(tri_r_max > 50.0 && tri_r_max < 70.0, "Inradius of 200x200 triangle ~61.8px, got {tri_r_max}");
    // Top apex `(0, -100)` inward bisector points straight down `(0, +1)`.
    assert!(tri_fillet[0].1[0].abs() < 1e-4 && (tri_fillet[0].1[1] - 1.0).abs() < 1e-4);

    // Parallelogram & Trapezoid each expose 4 convex vertices with positive `r_max`.
    for kind in [StickerShapeKind::Parallelogram, StickerShapeKind::Trapezoid] {
        let sh = ClipShapeSpec::default_for(kind);
        assert_eq!((sh.width_px, sh.height_px), (569.0, 569.0));
        let (rm, fv) = sh.polygon_fillet_geometry(100.0, 100.0);
        assert_eq!(fv.len(), 4);
        assert!(rm > 40.0);
    }

    let line = ClipShapeSpec::default_for(StickerShapeKind::Line);
    assert!(line.is_line_shape());
    assert!(!line.fill_enabled);
    assert!(line.stroke_enabled);
    assert_eq!(line.stroke_color_rgb, [0x94, 0x94, 0x94]);
    assert!((line.stroke_weight - 4.0).abs() < 1e-4);
    assert_eq!((line.width_px, line.height_px), (569.0, 0.0));
    assert_eq!(line.line_vector_px(), (569.0, 0.0));
    assert_eq!(line.effective_dimensions(), (569.0, 0.0));

    let arrow = ClipShapeSpec::default_for(StickerShapeKind::Arrow);
    assert!(arrow.is_line_shape());
    assert!(!arrow.fill_enabled);
    assert!(arrow.stroke_enabled);
    assert_eq!(arrow.stroke_color_rgb, [0x94, 0x94, 0x94]);
    assert!((arrow.stroke_weight - 4.0).abs() < 1e-4);
    assert_eq!((arrow.width_px, arrow.height_px), (569.0, 0.0));
    assert!(arrow.supports_endpoint_caps());
    assert_eq!(arrow.stroke_start_cap, ShapeEndpointCap::None);
    assert_eq!(arrow.stroke_end_cap, ShapeEndpointCap::Arrow);

    // Editing W/H on a negative diagonal line preserves endpoint direction sign!
    let mut diag_line = line.clone();
    diag_line.line_dx = -424.0;
    diag_line.line_dy = -593.0;
    diag_line.width_px = 500.0;
    diag_line.height_px = 300.0;
    diag_line.sync_line_vector_from_size();
    assert_eq!(diag_line.line_vector_px(), (-500.0, -300.0));
    assert_ne!(line.content_hash(), diag_line.content_hash());

    let mut custom = ClipShapeSpec::default_for(StickerShapeKind::AnchorBox);
    assert!(custom.is_custom_shape());
    assert!(custom.is_awaiting_custom_draw());
    assert!(custom.custom_drawing_active);
    assert_eq!(custom.timeline_tag_label(), "Shape to draw");
    let pen_nodes = vec![
        CustomBezierNode::sharp(427.0, 1020.0),
        CustomBezierNode {
            anchor: [558.0, 740.0],
            handle_in: [-40.0, 60.0],
            handle_out: [40.0, -60.0],
        },
        CustomBezierNode::sharp(774.0, 620.0),
    ];
    let pos = custom
        .set_custom_nodes_from_canvas(&pen_nodes, 1920.0, 1080.0)
        .expect("custom bezier bbox");
    assert!(!custom.is_awaiting_custom_draw());
    assert_eq!(custom.timeline_tag_label(), "Custom shape");
    assert!(custom.width_px >= 340.0 && custom.height_px >= 390.0);
    let mut tf = VideoTransform::default();
    tf.pos_x = pos.0;
    tf.pos_y = pos.1;
    let recovered = custom.custom_nodes_in_canvas(&tf, 1920.0, 1080.0);
    assert_eq!(recovered.len(), 3);
    assert!((recovered[0].anchor[0] - 427.0).abs() < 2.0);
    assert!((recovered[1].handle_out[0] - 40.0).abs() < 2.0);

    // 3. `content_hash` changes whenever any visual parameter changes.
    let h0 = rect.content_hash();
    let mut rect_mod = rect.clone();
    rect_mod.fill_mode = ShapeFillMode::Gradient;
    rect_mod.fill_gradient_end_rgb = [0x00, 0xC1, 0xCD];
    rect_mod.fill_gradient_angle_deg = 45.0;
    rect_mod.stroke_style = ShapeStrokeStyle::Dashed;
    rect_mod.stroke_weight = 14.0;
    rect_mod.radius_enabled = true;
    rect_mod.per_corner_enabled = true;
    rect_mod.corner_radii = [10.0, 25.0, 40.0, 5.0];
    rect_mod.shadow_enabled = true;
    rect_mod.shadow_distance = 35.0;
    rect_mod.shadow_angle_deg = 120.0;
    rect_mod.shadow_opacity_pct = 55.0;
    rect_mod.opacity_pct = 88.0;
    assert_ne!(h0, rect_mod.content_hash());

    // 4. Add two Shape overlay clips, edit Shape A, persist JSON round-trip, and verify Copy/Paste attributes.
    let mut ws = EditorWorkspaceState::new_project("ShapesReaParity", "c:/tmp");
    let (_, cid_a) = ws
        .add_shape_overlay_clip(
            "c:/tmp/rect.png".to_owned(),
            "Rectangle.png".to_owned(),
            3.0,
            512,
            512,
            0.0,
            "12:00:00".to_owned(),
            "shp_square".to_owned(),
            StickerShapeKind::Square,
        )
        .expect("shape A");
    let (_, cid_b) = ws
        .add_shape_overlay_clip(
            "c:/tmp/custom.png".to_owned(),
            "Custom.png".to_owned(),
            3.0,
            512,
            512,
            3.0,
            "12:00:01".to_owned(),
            "shp_pen_frame".to_owned(),
            StickerShapeKind::AnchorBox,
        )
        .expect("shape B");
    let (_, cid_line) = ws
        .add_shape_overlay_clip(
            "c:/tmp/line.png".to_owned(),
            "Line.png".to_owned(),
            3.0,
            512,
            512,
            6.0,
            "12:00:02".to_owned(),
            "shp_line".to_owned(),
            StickerShapeKind::Line,
        )
        .expect("shape Line");

    // Shape clips stay invisible in Import > Media bin (CapCut overlay invariant).
    assert!(
        !ws.has_visible_media_in_bin(),
        "Shapes must stay out of Import > Media bin"
    );
    {
        let ca = ws.timeline_clips.iter_mut().find(|c| c.id == cid_a).unwrap();
        assert!(ca.is_shape_clip());
        *ca.shape_spec_mut().expect("shape_spec") = rect_mod.clone();
        let cl = ws.timeline_clips.iter_mut().find(|c| c.id == cid_line).unwrap();
        let sl = cl.shape_spec_mut().expect("line spec");
        sl.line_dx = -424.0;
        sl.line_dy = 593.0;
        sl.width_px = 424.0;
        sl.height_px = 593.0;
    }

    let json = serialize_workspace_json(&ws);
    let val = parse_json(&json).expect("valid json");
    let reloaded = deserialize_workspace_json(&val, "c:/tmp").expect("reloaded");
    let rel_line = reloaded.timeline_clips.iter().find(|c| c.id == cid_line).unwrap();
    let rel_line_sh = rel_line.shape_spec().expect("persisted line");
    assert_eq!(rel_line_sh.line_vector_px(), (-424.0, 593.0));
    assert_eq!(rel_line_sh.effective_dimensions(), (424.0, 593.0));
    let rel_a = reloaded.timeline_clips.iter().find(|c| c.id == cid_a).unwrap();
    let rel_sh = rel_a.shape_spec().expect("persisted shape");
    assert_eq!(rel_sh.kind, StickerShapeKind::Square);
    assert_eq!(rel_sh.fill_mode, ShapeFillMode::Gradient);
    assert_eq!(rel_sh.fill_gradient_end_rgb, [0x00, 0xC1, 0xCD]);
    assert_eq!(rel_sh.stroke_style, ShapeStrokeStyle::Dashed);
    assert!(rel_sh.per_corner_enabled);
    assert_eq!(rel_sh.corner_radii, [10.0, 25.0, 40.0, 5.0]);
    assert!(rel_sh.shadow_enabled);
    assert!((rel_sh.opacity_pct - 88.0).abs() < 1e-3);

    let rel_b = reloaded.timeline_clips.iter().find(|c| c.id == cid_b).unwrap();
    assert!(rel_b.shape_spec().unwrap().is_custom_shape());

    // Copy attributes from Rectangle A -> Paste onto Custom B transfers Fill/Stroke/Shadow/Opacity
    // while keeping Custom B's own shape kind & geometry intact!
    ws.select_single_timeline_clip(cid_a);
    let copied = ws.copy_selected_clip_attributes().expect("copy shape attrs");
    assert!(copied.shape_style.is_some());
    ws.select_single_timeline_clip(cid_b);
    assert_eq!(
        ws.paste_attributes_to_selected_clips(&copied, PasteAttributesSelection::default()),
        1
    );
    let cb = ws.timeline_clips.iter().find(|c| c.id == cid_b).unwrap();
    let sb = cb.shape_spec().unwrap();
    assert_eq!(sb.kind, StickerShapeKind::AnchorBox, "Paste attributes must preserve target shape kind");
    assert_eq!(sb.fill_mode, ShapeFillMode::Gradient);
    assert_eq!(sb.fill_gradient_end_rgb, [0x00, 0xC1, 0xCD]);
    assert_eq!(sb.stroke_style, ShapeStrokeStyle::Dashed);
    assert!(sb.shadow_enabled);
    assert!((sb.opacity_pct - 88.0).abs() < 1e-3);
}

#[test]
fn active_and_upcoming_unoccluded_video_clips_cull_covered_tracks_and_prewarm_reveal() {
    let mut ws = EditorWorkspaceState::new_project("0102", "C:/Drafts");
    let v_road = ws.add_imported_media(
        "C:/Media/road.mp4".to_owned(),
        "road.mp4".to_owned(),
        MediaAssetKind::Video,
        53.64,
        720,
        1280,
        30.0,
        "09:00:00".to_owned(),
    );
    let v_talk = ws.add_imported_media(
        "C:/Media/talk.mp4".to_owned(),
        "talk.mp4".to_owned(),
        MediaAssetKind::Video,
        46.72,
        1080,
        1920,
        30.0,
        "09:00:01".to_owned(),
    );
    let v_wide = ws.add_imported_media(
        "C:/Media/wide.mp4".to_owned(),
        "wide.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "09:00:02".to_owned(),
    );

    // Project 0102 exact layout: Track 0 (road 53.64s), Track 1 (road 53.64s), Track 2 (talk 46.72s).
    let c0 = ws
        .add_media_to_timeline_on_track(v_road, 0.0, 1.0, 0, 0.0, false, "09:00:03".to_owned())
        .expect("track 0");
    let c1 = ws
        .add_media_to_timeline_on_track(v_road, 0.0, 1.0, 1, 0.0, false, "09:00:03".to_owned())
        .expect("track 1");
    let c2 = ws
        .add_media_to_timeline_on_track(v_talk, 0.0, 1.0, 2, 0.0, false, "09:00:03".to_owned())
        .expect("track 2");

    // All 3 tracks remain visible in full query, but Track 2 (opaque 9:16) culls Track 1 & Track 0!
    assert_eq!(ws.active_visible_video_clips_at(25.0).len(), 3);
    let unocc: Vec<u64> = ws
        .active_unoccluded_video_clips_at(25.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(unocc, vec![c2]);

    // Audio remains 100% intact across all 3 tracks (culling never mutes lower tracks!).
    assert_eq!(ws.active_audio_clips_at(25.0).len(), 3);

    // Within 0.8s of Track 2 ending (at 46.72s), upcoming lookahead pre-warms Track 1 (NOT Track 0,
    // since Track 1 still covers Track 0 once Track 2 ends!).
    let pre: Vec<u64> = ws
        .upcoming_unoccluded_video_clips_after(46.1, 0.8)
        .into_iter()
        .map(|(_, c, _)| c.id)
        .collect();
    assert_eq!(pre, vec![c1]);

    // After Track 2 ends (t = 48.0s), Track 1 culls Track 0.
    let after: Vec<u64> = ws
        .active_unoccluded_video_clips_at(48.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(after, vec![c1]);

    // Semi-transparent, blended, rotated, PiP-scaled, or Remove-BG Track 2 reveals Track 1
    // (while opaque Track 1 still culls Track 0!).
    ws.timeline_clips.iter_mut().find(|c| c.id == c2).unwrap().blend.opacity = 75.0;
    let semi: Vec<u64> = ws
        .active_unoccluded_video_clips_at(25.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(semi, vec![c1, c2]);

    let top = ws.timeline_clips.iter_mut().find(|c| c.id == c2).unwrap();
    top.blend.opacity = 100.0;
    top.transform.scale_x = 50.0;
    top.transform.scale_y = 50.0;
    let pip: Vec<u64> = ws
        .active_unoccluded_video_clips_at(25.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(pip, vec![c1, c2]);

    // Restore Track 2 to full opaque, then place a 16:9 clip on Track 3 over 9:16 canvas:
    // 16:9 only covers center strip so Track 2 (9:16) peeks above/below and must NOT be culled!
    let top = ws.timeline_clips.iter_mut().find(|c| c.id == c2).unwrap();
    top.transform.scale_x = 100.0;
    top.transform.scale_y = 100.0;
    let c3 = ws
        .add_media_to_timeline_on_track(v_wide, 0.0, 1.0, 3, 0.0, false, "09:00:04".to_owned())
        .expect("track 3 wide");
    let wide_over_tall: Vec<u64> = ws
        .active_unoccluded_video_clips_at(5.0)
        .into_iter()
        .map(|(c, _)| c.id)
        .collect();
    assert_eq!(wide_over_tall, vec![c2, c3]);
    let _ = c0;
}
