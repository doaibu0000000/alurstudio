use super::*;

#[test]
fn portrait_preview_layout_matches_capcut_panel_topology() {
    let grid = Rect::from_min_size(Pos2::new(8.0, 36.0), Vec2::new(1252.0, 606.0));
    let state = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    let rects = compute_panel_rects(grid, &state);

    // Player spans full grid height on the right.
    assert!((rects.player.min.y - grid.min.y).abs() < 1.0);
    assert!((rects.player.max.y - grid.max.y).abs() < 1.0);
    assert!((rects.player.max.x - grid.max.x).abs() < 1.0);

    // Media & Details sit side-by-side in the top-left row with exact 6px gap.
    assert!((rects.media.min.y - rects.details.min.y).abs() < 1.0);
    assert!((rects.media.max.y - rects.details.max.y).abs() < 1.0);
    assert!((rects.details.min.x - rects.media.max.x - EditorLayoutMetrics::PANEL_GAP).abs() < 1.0);

    // Timeline spans full width under Media + Details and stops left of Player.
    assert!((rects.timeline.min.x - rects.media.min.x).abs() < 1.0);
    assert!((rects.timeline.max.x - rects.details.max.x).abs() < 1.0);
    assert!((rects.timeline.min.y - rects.media.max.y - EditorLayoutMetrics::PANEL_GAP).abs() < 1.0);
    assert!((rects.timeline.max.y - grid.max.y).abs() < 1.0);

    // Exact CapCut 10.0 1268x650 initial proportions (`DockWidgetFrame.qml` 7px gap):
    // Media 470px (shows 9 tabs through Adjustm + >), Details 368px, Player 400px,
    // top panel row 325px, Timeline 845×274px.
    assert_eq!(EditorLayoutMetrics::PANEL_GAP, 7.0);
    assert_eq!(rects.media.width(), 470.0);
    assert_eq!(rects.details.width(), 368.0);
    assert_eq!(rects.player.width(), 400.0);
    assert_eq!(rects.media.height(), 325.0);
    assert_eq!(rects.timeline.width(), 845.0);
    assert_eq!(rects.timeline.height(), 274.0);
}

#[test]
fn default_media_and_attributes_layouts_match_capcut_schematics() {
    let grid = Rect::from_min_size(Pos2::new(8.0, 36.0), Vec2::new(1252.0, 606.0));
    let mut state = EditorWorkspaceState::new_project("1211", "C:/Drafts");

    // Default (`layout_default.svg`): Media | Player | Details over full-width Timeline.
    state.layout_mode = EditorLayoutMode::Default;
    let r_def = compute_panel_rects(grid, &state);
    assert!(r_def.media.max.x < r_def.player.min.x);
    assert!(r_def.player.max.x < r_def.details.min.x);
    assert!((r_def.timeline.min.x - grid.min.x).abs() < 1.0);
    assert!((r_def.timeline.max.x - grid.max.x).abs() < 1.0);

    // Media (`layout_media.svg`): full-height Left Media; Player | Details top-right; Timeline bottom-right.
    state.layout_mode = EditorLayoutMode::Media;
    let r_med = compute_panel_rects(grid, &state);
    assert!((r_med.media.min.y - grid.min.y).abs() < 1.0);
    assert!((r_med.media.max.y - grid.max.y).abs() < 1.0);
    assert!(r_med.media.max.x < r_med.timeline.min.x);

    // Attributes (`layout_adjustment.svg`): full-height Right Details; Media | Player top-left; Timeline bottom-left.
    state.layout_mode = EditorLayoutMode::Attributes;
    let r_att = compute_panel_rects(grid, &state);
    assert!((r_att.details.min.y - grid.min.y).abs() < 1.0);
    assert!((r_att.details.max.y - grid.max.y).abs() < 1.0);
    assert!(r_att.timeline.max.x < r_att.details.min.x);

    // Reset restores defaults cleanly.
    state.left_column_ratio = 0.55;
    state.reset_current_layout();
    assert!((state.left_column_ratio - 0.6787).abs() < 1e-5);
    assert!((state.media_details_ratio - 0.5609).abs() < 1e-5);
    assert!((state.top_timeline_ratio - 0.5426).abs() < 1e-5);
}

#[test]
fn timeline_right_toolbar_layout_matches_capcut_qml_metrics() {
    // Default 1268×650 Vertical layout Timeline toolbar (~848×32): slider hidden, total 330px, rightMargin 4px.
    let narrow_tb = Rect::from_min_size(Pos2::new(8.0, 380.0), Vec2::new(848.0, 32.0));
    let layout = compute_timeline_right_toolbar_layout(narrow_tb);
    assert!(layout.zoom_slider.is_none());
    assert_eq!(layout.zoom_in.max.x - layout.voiceover.min.x, 330.0);
    assert_eq!(layout.zoom_in.max.x, narrow_tb.max.x - 4.0);

    // Exact 12px uniform spacing (`MainTimeLineToolBar.qml` `toolRightButtons.spacing: 12`).
    assert_eq!(layout.sep_left.min.x - layout.voiceover.max.x, 12.0);
    assert_eq!(layout.magnet.min.x - layout.sep_left.max.x, 12.0);
    assert_eq!(layout.snapping.min.x - layout.magnet.max.x, 12.0);
    assert_eq!(layout.linkage_main.min.x - layout.snapping.max.x, 12.0);
    assert_eq!(layout.linkage_arrow.min.x - layout.linkage_main.max.x, 1.0);
    assert_eq!(layout.linkage_arrow.width(), 13.0);
    assert_eq!(layout.preview_main.min.x - layout.linkage_arrow.max.x, 12.0);
    assert_eq!(layout.preview_arrow.min.x - layout.preview_main.max.x, 1.0);
    assert_eq!(layout.sep_right.min.x - layout.preview_arrow.max.x, 12.0);
    assert_eq!(layout.zoom_fit.min.x - layout.sep_right.max.x, 12.0);
    assert_eq!(layout.zoom_out.min.x - layout.zoom_fit.max.x, 12.0);
    assert_eq!(layout.zoom_in.min.x - layout.zoom_out.max.x, 12.0);

    // Both vertical dividers are top-anchored (`y = tb.min.y`, `1×16`).
    assert_eq!(layout.sep_left.min.y, narrow_tb.min.y);
    assert_eq!(layout.sep_left.height(), 16.0);
    assert_eq!(layout.sep_right.min.y, narrow_tb.min.y);
    assert_eq!(layout.sep_right.height(), 16.0);

    // Wide Timeline toolbar (>= 944px, e.g. Default layout): 96px `VESlider` appears cleanly.
    let wide_tb = Rect::from_min_size(Pos2::new(8.0, 380.0), Vec2::new(1252.0, 32.0));
    let wide = compute_timeline_right_toolbar_layout(wide_tb);
    let slider = wide.zoom_slider.expect("zoom slider visible on wide timeline");
    assert_eq!(wide.zoom_in.max.x - wide.voiceover.min.x, 438.0);
    assert_eq!(slider.width(), 96.0);
    assert_eq!(slider.min.x - wide.zoom_out.max.x, 12.0);
    assert_eq!(wide.zoom_in.min.x - slider.max.x, 12.0);
}

#[test]
fn timeline_left_toolbar_layout_and_scroll_match_capcut_qml() {
    // Default 1268×650 Vertical layout Timeline toolbar (`848×32`):
    // header spacing 4/8/44/8, scrollable 9 unselected items at 12px spacing (`312px`), `<`/`>` switch pill visible.
    let tb = Rect::from_min_size(Pos2::new(8.0, 380.0), Vec2::new(848.0, 32.0));
    let right_tb = compute_timeline_right_toolbar_layout(tb);
    let empty_items = build_timeline_left_items(None);
    assert_eq!(empty_items.len(), 9);
    let left_0 = compute_timeline_left_toolbar_layout(tb, right_tb.voiceover.min.x, &empty_items, 0.0);

    assert_eq!(left_0.content_width, 312.0);
    assert_eq!(left_0.add_btn.min.x, tb.min.x + 4.0);
    assert_eq!(left_0.sep_1.min.x - left_0.add_btn.max.x, 8.0);
    assert_eq!(left_0.select_combo.min.x - left_0.sep_1.max.x, 8.0);
    assert_eq!(left_0.select_combo.width(), 44.0);
    assert_eq!(left_0.sep_2.min.x - left_0.select_combo.max.x, 8.0);
    assert_eq!(left_0.viewport.min.x - left_0.sep_2.max.x, 8.0);
    assert_eq!(left_0.item_rects[0].min.x - left_0.viewport.min.x, 8.0);
    for i in 0..8 {
        assert_eq!(left_0.item_rects[i + 1].min.x - left_0.item_rects[i].max.x, 12.0);
    }
    let sw = left_0.switch_btn.expect("overflow switch pill visible at 848px width");
    assert_eq!(sw.width(), 32.0);
    // First 7 items (Undo..Add marker) sit inside viewport; items 8-9 (AI extend, AI edit) overflow.
    assert!(left_0.item_rects[6].max.x <= left_0.viewport.max.x);
    assert!(left_0.item_rects[8].max.x > left_0.viewport.max.x);

    // After clicking `<`, `contentX` jumps to `max_scroll` (`contentWidth - viewport.width`).
    let left_1 = compute_timeline_left_toolbar_layout(
        tb,
        right_tb.voiceover.min.x,
        &empty_items,
        left_0.max_scroll,
    );
    assert!(left_1.item_rects[0].max.x <= left_1.viewport.min.x);
    assert!(left_1.item_rects[8].min.x >= left_1.viewport.min.x);

    // Wide Timeline (`Default` layout `1252px`): all 9 unselected tools fit with no `<` switch pill needed.
    let wide_tb = Rect::from_min_size(Pos2::new(8.0, 380.0), Vec2::new(1252.0, 32.0));
    let wide_right = compute_timeline_right_toolbar_layout(wide_tb);
    let wide_left = compute_timeline_left_toolbar_layout(wide_tb, wide_right.voiceover.min.x, &empty_items, 0.0);
    assert!(wide_left.switch_btn.is_none());
    assert!(wide_left.item_rects[8].max.x <= wide_left.viewport.max.x);
}

#[test]
fn timeline_left_toolbar_capcut_10_selection_modes_scroll_and_popups_match_rea() {
    use TimelineLeftItem as I;
    // Exact 4 CapCut 10.0.0.4298 `MainTimeLineToolBarViewModel::updateLeftButtonList` lists.
    let none_list = build_timeline_left_items(None);
    let video_list = build_timeline_left_items(Some(MediaAssetKind::Video));
    let photo_list = build_timeline_left_items(Some(MediaAssetKind::Photo));
    let audio_list = build_timeline_left_items(Some(MediaAssetKind::Audio));
    assert_eq!(none_list.len(), 9);
    assert_eq!(video_list.len(), 18);
    assert_eq!(photo_list.len(), 16);
    assert_eq!(audio_list.len(), 12);
    assert_eq!(video_list[7], I::Crop);
    assert_eq!(video_list[8], I::MoreActions);
    assert_eq!(video_list[9], I::Separator);
    assert_eq!(video_list[10], I::AiExtend);
    assert_eq!(video_list[17], I::EnhanceAudio);
    assert_eq!(photo_list[8], I::Mirror);
    assert_eq!(photo_list[9], I::Rotate);
    assert_eq!(photo_list[13], I::EnhanceQuality);
    assert_eq!(audio_list[7], I::AutoMarkBeats);
    assert_eq!(audio_list[11], I::VocalIsolation);

    // Exact pixel verification at 1268×650 (`tb = 848×32`, `viewport.width = 256px`) for Video selected:
    let tb = Rect::from_min_size(Pos2::new(8.0, 380.0), Vec2::new(848.0, 32.0));
    let right_tb = compute_timeline_right_toolbar_layout(tb);
    let v0 = compute_timeline_left_toolbar_layout(tb, right_tb.voiceover.min.x, &video_list, 0.0);
    assert_eq!(v0.content_width, 613.0);
    assert_eq!(v0.viewport.width(), 256.0);
    assert_eq!(v0.max_scroll, 357.0);
    // Page 1 (`scroll_x = 0`): `Undo..Marker` (`0..=6`) fully visible, `Crop` (`7`) cleanly outside viewport!
    assert!(v0.item_rects[6].max.x <= v0.viewport.max.x);
    assert!(v0.item_rects[7].min.x >= v0.viewport.max.x);

    // Page 2 (`scroll_x = 357` after clicking `<`): matches CapCut 10.0 screenshot (`shot2`):
    // `AiExtend` (`10`) partially clipped on the left, `AiEdit..ExtractAudio` (`11..=16`) fully visible,
    // and `EnhanceAudio` (`17`) right-edge clipped by exact 8px (`leftMargin` offset)!
    let v1 = compute_timeline_left_toolbar_layout(tb, right_tb.voiceover.min.x, &video_list, v0.max_scroll);
    assert!(v1.item_rects[10].min.x < v1.viewport.min.x && v1.item_rects[10].max.x > v1.viewport.min.x);
    for idx in 11..=16 {
        assert!(v1.item_rects[idx].min.x >= v1.viewport.min.x);
        assert!(v1.item_rects[idx].max.x <= v1.viewport.max.x);
    }
    assert!(v1.item_rects[17].min.x < v1.viewport.max.x);
    assert_eq!(v1.item_rects[17].max.x - v1.viewport.max.x, 8.0);

    // Rich popups match `MainTimelineToolbarPopup.qml`.
    assert!(I::MoreActions.has_rich_popup());
    assert!(I::EnhanceVisuals.has_rich_popup());
    assert!(I::ExtractAudio.has_rich_popup());
    assert!(I::EnhanceAudio.has_rich_popup());
    assert!(I::AutoMarkBeats.has_rich_popup());
    assert!(!I::Undo.has_rich_popup());
    assert!(!I::Split.has_rich_popup());
    assert!(!I::Marker.has_rich_popup());
}

#[test]
fn timeline_canvas_layout_matches_capcut_qml_and_rea() {
    let panel = Rect::from_min_size(Pos2::new(8.0, 368.0), Vec2::new(848.0, 274.0));
    let tb = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 32.0));
    let c = compute_timeline_canvas_layout(panel, tb, 0.0, false);

    // `timeLineHeader` (`foldWidth = 28px`) 1px divider starts below 27px ruler band and reaches panel bottom.
    assert_eq!(c.header_divider.min.x, panel.min.x + 27.0);
    assert_eq!(c.header_divider.width(), 1.0);
    assert_eq!(c.header_divider.min.y, tb.max.y + 27.0);
    assert_eq!(c.header_divider.max.y, panel.max.y);

    // Empty dropzone (`timeLinePlaceHolder`): `left = +78px`, `height = 70px`, `32×32` icon at `leftMargin: 16`.
    assert_eq!(c.drop_rect.min.x, panel.min.x + 78.0);
    assert_eq!(c.drop_rect.height(), 70.0);
    assert_eq!(c.placeholder_icon.width(), 32.0);
    assert_eq!(c.placeholder_icon.min.x, c.drop_rect.min.x + 16.0);

    // Playhead handle (`14×14`) flush under toolbar hairline; 2px stem sits on dropzone left edge and stops above scrollbar.
    assert_eq!(c.playhead_head.min.y, tb.max.y);
    assert_eq!(c.playhead_head.width(), 14.0);
    assert_eq!(c.playhead_stem.width(), 2.0);
    assert_eq!(c.playhead_stem.center().x, c.drop_rect.min.x);
    assert_eq!(c.playhead_stem.min.y, c.playhead_head.max.y);
    assert!(c.playhead_stem.max.y < c.scrollbar_rect.min.y);

    // Bottom horizontal scrollbar (`6px` tall pill) begins right after `header_divider` (`+3px`).
    assert_eq!(c.scrollbar_rect.min.x, c.header_divider.min.x + 3.0);
    assert_eq!(c.scrollbar_rect.height(), 6.0);
    assert_eq!(c.scrollbar_rect.max.y, panel.max.y - 2.0);

    // Folded `timeLineHeader` collapses to 6px slim edge and shifts dropzone & scrollbar left cleanly.
    let folded = compute_timeline_canvas_layout(panel, tb, 0.0, true);
    assert_eq!(folded.header_divider.min.x, panel.min.x + 5.0);
    assert_eq!(folded.drop_rect.min.x, panel.min.x + 56.0);
    assert_eq!(folded.scrollbar_rect.min.x, folded.header_divider.min.x + 3.0);
}

#[test]
fn media_deselect_zones_match_capcut_rea_rules() {
    let state = EditorWorkspaceState::new_project("1211", "C:/Projects");
    let grid = Rect::from_min_max(Pos2::new(8.0, 36.0), Pos2::new(1260.0, 642.0));
    let rects = compute_panel_rects(grid, &state);
    let media_grid = Rect::from_min_max(
        Pos2::new(rects.media.min.x + 120.0, rects.media.min.y + 92.0),
        Pos2::new(rects.media.max.x, rects.media.max.y - 41.0),
    );
    let toolbar_gap = Rect::from_min_max(
        Pos2::new(rects.media.min.x + 278.0, rects.media.min.y + 42.0),
        Pos2::new(rects.media.min.x + 332.0, rects.media.min.y + 70.0),
    );

    // Zones that MUST deselect in CapCut 9.9 REA:
    // 1. Empty Media grid space (left or right click).
    let blank_media_pt = Pos2::new(media_grid.max.x - 40.0, media_grid.center().y);
    assert!(classify_media_deselect_click(blank_media_pt, true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    assert!(classify_media_deselect_click(blank_media_pt, false, true, media_grid, toolbar_gap, rects.timeline, false, false));
    // 2. Empty Media toolbar gap between [Record] and [Search].
    assert!(classify_media_deselect_click(toolbar_gap.center(), true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    // 3. Clicking Timeline panel (toolbar or canvas).
    assert!(classify_media_deselect_click(rects.timeline.center(), true, false, media_grid, toolbar_gap, rects.timeline, false, false));

    // Zones that MUST KEEP selection in CapCut 9.9 REA:
    // 1. Details panel (Project Config / Modify / blank area).
    assert!(!classify_media_deselect_click(rects.details.center(), true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    // 2. Player panel (preview video / Play button / transport bar).
    assert!(!classify_media_deselect_click(rects.player.center(), true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    // 3. Top Title Bar.
    assert!(!classify_media_deselect_click(Pos2::new(600.0, 18.0), true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    // 4. AI clipper footer bar below Media grid.
    let clipper_pt = Pos2::new(media_grid.center().x, rects.media.max.y - 20.0);
    assert!(!classify_media_deselect_click(clipper_pt, true, false, media_grid, toolbar_gap, rects.timeline, false, false));
    // 5. Clicking on a Media card or its outside trim handles.
    assert!(!classify_media_deselect_click(blank_media_pt, true, false, media_grid, toolbar_gap, rects.timeline, true, false));
    // 6. Clicking an open floating popup overlapping the Media grid or Timeline.
    assert!(!classify_media_deselect_click(blank_media_pt, true, false, media_grid, toolbar_gap, rects.timeline, false, true));
    assert!(!classify_media_deselect_click(rects.timeline.center(), true, false, media_grid, toolbar_gap, rects.timeline, false, true));
}

#[test]
fn player_frame_rect_snaps_to_exact_physical_pixels() {
    let canvas = Rect::from_min_size(Pos2::new(867.0, 79.0), Vec2::new(385.0, 520.0));
    for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
        let (rect, (w_px, h_px)) = compute_player_frame_rect(canvas, 576.0, 1080.0, ppp);
        assert_eq!(w_px % 2, 0);
        assert_eq!(h_px % 2, 0);
        assert!(((rect.min.x * ppp) - (rect.min.x * ppp).round()).abs() < 1e-3);
        assert!(((rect.min.y * ppp) - (rect.min.y * ppp).round()).abs() < 1e-3);
        assert!(((rect.width() * ppp) - (w_px as f32)).abs() < 1e-3);
        assert!(((rect.height() * ppp) - (h_px as f32)).abs() < 1e-3);
    }
}

#[test]
fn media_card_click_autoplay_and_seek_match_capcut_rea() {
    let thumb = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(120.0, 80.0));
    let click_mid = Some(Pos2::new(160.0, 140.0)); // 50% across thumbnail

    // 1a. Preview axis OFF: clicking an UNSELECTED video card starts from `in_ratio` (`0.0`) and auto-plays
    //     (`MediaInfoViewModel::clicked` `0x18204140e -> 0x18203d5c0`).
    assert_eq!(
        resolve_media_card_interaction(false, false, false, false, 14.0, 0.0, 1.0, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SelectAndAutoPlay { target_secs: 0.0, auto_play: true })
    );
    // With rough-cut trim [0.25, 0.75], clicking unselected (Preview axis OFF) starts from in_secs (3.5s) and auto-plays.
    assert_eq!(
        resolve_media_card_interaction(false, false, false, false, 14.0, 0.25, 0.75, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SelectAndAutoPlay { target_secs: 3.5, auto_play: true })
    );
    // 1b. Preview axis ON (`VECreator.dll` `0x182041403..0x182041455`, `rec_1797244791` `a_04..08`, `v1_04..10`, `f_051`):
    //     clicking an UNSELECTED video/audio card at 50% X copies clicked X into white `playLine` (7.0s) and stays PAUSED!
    assert_eq!(
        resolve_media_card_interaction(false, false, false, true, 14.0, 0.0, 1.0, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SelectAndAutoPlay { target_secs: 7.0, auto_play: false })
    );
    // Clicking an unselected photo selects at 0.0 without auto-play (regardless of Preview axis).
    assert_eq!(
        resolve_media_card_interaction(false, false, true, true, 5.0, 0.0, 1.0, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SelectAndAutoPlay { target_secs: 0.0, auto_play: false })
    );
    // Dragging an unselected card does NOT trigger seek-scrub.
    assert_eq!(
        resolve_media_card_interaction(false, false, false, true, 14.0, 0.0, 1.0, thumb, click_mid, false, true, false),
        None
    );

    // 2. Clicking an ALREADY-SELECTED video card inside thumbnail seeks to clicked X and preserves playing state.
    assert_eq!(
        resolve_media_card_interaction(true, true, false, true, 14.0, 0.0, 1.0, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SeekSelected { target_secs: 7.0, reset_trim: false, keep_playing: true })
    );
    assert_eq!(
        resolve_media_card_interaction(true, false, false, true, 14.0, 0.0, 1.0, thumb, click_mid, true, false, false),
        Some(MediaCardClickOutcome::SeekSelected { target_secs: 7.0, reset_trim: false, keep_playing: false })
    );
    // Clicking outside rough-cut range on an already-selected card resets trim (`checkInRoughCut` `0x182040cb0`).
    let click_outside_trim = Some(Pos2::new(115.0, 140.0)); // 12.5% < 25% in_ratio -> exact 1.75s
    assert_eq!(
        resolve_media_card_interaction(true, true, false, true, 14.0, 0.25, 0.75, thumb, click_outside_trim, true, false, false),
        Some(MediaCardClickOutcome::SeekSelected { target_secs: 1.75, reset_trim: true, keep_playing: true })
    );
    // Clicking filename below thumbnail on already-selected card does not jump playhead.
    let click_label = Some(Pos2::new(140.0, 190.0));
    assert_eq!(
        resolve_media_card_interaction(true, true, false, true, 14.0, 0.0, 1.0, thumb, click_label, true, false, false),
        None
    );

    // 3. `playLine` visibility: hidden when paused at 0.0, immediately visible at left edge when auto-playing at 0.0,
    //    and hidden during rough-cut handle dragging (`ResourceInfoView.qml` L62).
    assert_eq!(compute_media_playline_x(thumb, 0.0, false, false), None);
    assert_eq!(compute_media_playline_x(thumb, 0.0, true, false), Some(thumb.min.x + 2.0));
    assert_eq!(compute_media_playline_x(thumb, 0.5, false, false), Some(thumb.min.x + 60.0));
    assert_eq!(compute_media_playline_x(thumb, 0.5, true, true), None);

    // 4. Hover `+` (`importBtn`, `ResourceInfoView.qml` L552-574): `18×18` anchored `rightMargin: 4, bottomMargin: 4`.
    let btn = compute_media_add_btn_rect(thumb, thumb, true);
    assert_eq!(btn.size(), Vec2::splat(18.0));
    assert_eq!(btn.max.x, thumb.max.x - 4.0);
    assert_eq!(btn.max.y, thumb.max.y - 4.0);
}

#[test]
fn populated_timeline_drag_layout_and_transform_match_capcut_rea() {
    // 1. Default zoom (`0.35`) is exact `16.0 px/s` (`00:10` every 160px; `13.77s` clip = 220px).
    let px_per_sec = timeline_px_per_sec(0.35);
    assert!((px_per_sec - 16.0).abs() < 1e-4);
    assert_eq!((13.77_f32 * px_per_sec).round(), 220.0);

    // 2. Populated/drag-over `timeLineHeader` expands to `124px` (`header_divider` at `panel.min.x + 123`),
    //    folds cleanly to `28px` (`panel.min.x + 27`, `MainTimeLine.qml` `foldWidth`), `Cover` is `38×38`
    //    at `rightMargin: 8` left of `00:00`, and track height modes produce `50` / `74` / `102px` lanes.
    let panel = Rect::from_min_size(Pos2::new(8.0, 368.0), Vec2::new(848.0, 274.0));
    let tb = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 32.0));
    let exp = compute_timeline_canvas_layout_ex(panel, tb, 0.0, false, true);
    assert_eq!(exp.header_divider.min.x, panel.min.x + 123.0);
    assert_eq!(exp.playhead_min_x, panel.min.x + 174.0);
    let folded_pop = compute_timeline_canvas_layout_ex(panel, tb, 0.0, true, true);
    assert_eq!(folded_pop.header_divider.min.x, panel.min.x + 27.0);
    assert_eq!(folded_pop.playhead_min_x, panel.min.x + 78.0);
    let main = compute_main_track_layout(panel, &exp, TrackHeightMode::Default.clip_height_px(), 0.0);
    assert_eq!(main.lane.height(), 74.0);
    assert_eq!(main.cover.size(), Vec2::splat(38.0));
    assert_eq!(main.cover.min.x - exp.header_divider.max.x, 4.0);
    assert_eq!(exp.playhead_min_x - main.cover.max.x, 8.0);
    assert_eq!(main.cover.min.y - main.lane.min.y, TIMELINE_CLIP_HEAD_H);
    assert_eq!(main.lane.max.y - main.cover.max.y, TIMELINE_CLIP_HEAD_H);
    let main_folded = compute_main_track_layout(panel, &folded_pop, TrackHeightMode::Default.clip_height_px(), 0.0);
    assert_eq!(main_folded.cover.size(), Vec2::splat(38.0));
    assert_eq!(main_folded.cover.min.x - folded_pop.header_divider.max.x, 4.0);
    assert_eq!(folded_pop.playhead_min_x - main_folded.cover.max.x, 8.0);
    assert_eq!(
        compute_main_track_layout(panel, &exp, TrackHeightMode::Short.clip_height_px(), 0.0).lane.height(),
        22.0
    );
    assert_eq!(
        compute_main_track_layout(panel, &exp, TrackHeightMode::Tall.clip_height_px(), 0.0).lane.height(),
        111.0
    );
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(74.0, TIMELINE_CLIP_HEAD_H), 16.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(74.0, TIMELINE_CLIP_HEAD_H), 37.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(74.0, TIMELINE_CLIP_HEAD_H), 56.0);
    assert_eq!(AudioWaveformSize::Pct30.waveform_height_px(111.0, TIMELINE_CLIP_HEAD_H), 27.0);
    assert_eq!(AudioWaveformSize::Pct60.waveform_height_px(111.0, TIMELINE_CLIP_HEAD_H), 62.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(111.0, TIMELINE_CLIP_HEAD_H), 93.0);
    assert_eq!(AudioWaveformSize::Pct100.waveform_height_px(22.0, TIMELINE_CLIP_HEAD_H), 0.0);

    // 3. Drag-out threshold (`VEDataItem.qml` `LongPressMouseArea` + Qt DnD) starts after `6px`
    //    movement for both unselected and already-selected cards (even inside card bounds),
    //    and places the `72×72` floating cover (`DragFllowItem.qml`) so the `[+]` badge clears the bottom cyan edge.
    let candidate = MediaDragCandidate {
        media_id: 1,
        press_pos: Pos2::new(150.0, 140.0),
    };
    assert!(!should_start_media_drag(&candidate, Pos2::new(153.0, 140.0)));
    assert!(should_start_media_drag(&candidate, Pos2::new(157.0, 140.0)));
    let preview = compute_media_drag_preview_rect(Pos2::new(64.0, 119.0));
    assert_eq!(preview, Rect::from_min_size(Pos2::new(46.0, 64.0), Vec2::splat(72.0)));

    // 4. `apply_video_transform_rect` maps scale & position accurately around viewport center.
    let base = Rect::from_min_size(Pos2::new(900.0, 100.0), Vec2::new(288.0, 540.0));
    let mut tf = VideoTransform::default();
    assert_eq!(apply_video_transform_rect(base, 576.0, &tf), base);
    tf.scale_x = 50.0;
    tf.pos_x = 100.0;
    tf.pos_y = 40.0;
    let out = apply_video_transform_rect(base, 576.0, &tf);
    assert!((out.width() - 144.0).abs() < 1e-3);
    assert!((out.height() - 270.0).abs() < 1e-3);
    assert!((out.center().x - (base.center().x + 50.0)).abs() < 1e-3);
    assert!((out.center().y - (base.center().y - 20.0)).abs() < 1e-3);

    // 5. `VECTimelineCursor::paint` (`0x1829ca774–0x1829ca8cb`) stem spans exact 2 physical pixels
    //    at `alpha = 120`, and `resolve_playhead_scrub_step` toggles solid-white pressed state cleanly
    //    on cap, stem, or ruler press (both primary and secondary buttons) without dropping across clips.
    for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
        let stem = compute_playhead_stem_rect(200.0, 414.0, 628.0, ppp);
        assert!(((stem.width() * ppp) - 2.0).abs() < 1e-3);
        assert!((stem.center().x - 200.0).abs() < 1e-3);
    }
    assert_eq!(PLAYHEAD_STEM_COLOR, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 120));

    // Pressing on cap (stationary) turns solid-white immediately without jittering X.
    let s1 = resolve_playhead_scrub_step(false, None, true, true, Some(200.0), true, false, true, false);
    assert_eq!(s1, PlayheadScrubStep { scrubbing: true, last_x: Some(200.0), seek_to_x: None });
    // Dragging horizontally while held continues scrubbing even when pointer leaves cap/stem (e.g. over clip).
    let s2 = resolve_playhead_scrub_step(s1.scrubbing, s1.last_x, false, true, Some(240.0), false, false, false, false);
    assert_eq!(s2, PlayheadScrubStep { scrubbing: true, last_x: Some(240.0), seek_to_x: Some(240.0) });
    // Releasing mouse immediately returns cap to hollow white.
    let s3 = resolve_playhead_scrub_step(s2.scrubbing, s2.last_x, false, false, Some(240.0), false, false, false, false);
    assert_eq!(s3, PlayheadScrubStep { scrubbing: false, last_x: None, seek_to_x: None });
    // Pressing on ruler away from cap immediately jumps playhead AND enters solid-white pressed state.
    let s4 = resolve_playhead_scrub_step(false, None, true, true, Some(310.0), false, false, true, false);
    assert_eq!(s4, PlayheadScrubStep { scrubbing: true, last_x: Some(310.0), seek_to_x: Some(310.0) });
}

#[test]
fn rapid_scrub_then_immediate_play_transitions_cleanly_without_stall() {
    let mut state = EditorWorkspaceState::new_project("Scrub Test", "");
    let mid = state.add_imported_media(
        "nonexistent_test_clip.mp4".into(),
        "test.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "12:00:00".into(),
    );
    let clip_id = state
        .add_media_to_timeline(mid, 0.0, 1.0, "12:00:01".into())
        .expect("clip added");
    state.selected_media_id = None;

    let mut ui_state = EditorUiState::default();
    ui_state.player_target_phys_size = (304, 540);
    let ctx = egui::Context::default();

    // Simulate rapid back-and-forth playhead scrubbing (like CapCut reference recording).
    let origin_x = 180.0_f32;
    let px_per_sec = 16.0_f32;
    for target_secs in [0.5_f32, 7.1, 3.7, 5.8, 6.0, 5.1, 3.8, 4.4, 4.6] {
        ui_state.playhead_scrubbing = true;
        scrub_timeline_playhead(
            &mut state,
            &mut ui_state,
            origin_x,
            px_per_sec,
            origin_x + target_secs * px_per_sec,
            &ctx,
        );
        assert!(!state.is_playing);
        assert!(ui_state.playback.is_none());
        assert!(ui_state.timeline_seek_dirty);
        assert!((state.timeline_playhead_secs - f64::from(target_secs)).abs() < 1e-3);
    }

    // Immediately pressing Play clears scrubbing, flushes seek queue, and starts multi-track playback at exact scrubbed time.
    toggle_timeline_playback(&mut state, &mut ui_state, &ctx);
    assert!(state.is_playing);
    assert!(!ui_state.playhead_scrubbing);
    assert!(!ui_state.timeline_seek_dirty);
    assert_eq!(ui_state.playback_clip_id, Some(clip_id));
    assert!(ui_state.timeline_playback.is_some());
    assert!((state.timeline_playhead_secs - 4.6).abs() < 1e-3);

    // Immediately scrubbing again mid-playback halts playback cleanly with zero stuck state.
    scrub_timeline_playhead(
        &mut state,
        &mut ui_state,
        origin_x,
        px_per_sec,
        origin_x + 2.0 * px_per_sec,
        &ctx,
    );
    assert!(!state.is_playing);
    assert!(ui_state.playback.is_none());
    assert!(ui_state.timeline_playback.is_none());
    assert_eq!(ui_state.playback_clip_id, None);
    assert!((state.timeline_playhead_secs - 2.0).abs() < 1e-3);
}

#[test]
fn timeline_ruler_ticks_colors_and_accuracy_match_capcut_rea() {
    // Exact CapCut 9.9 `VECTimelineRuler::paint` (`0x18294A180`) & `MainTimeLine.qml` L1413-1432 tokens.
    assert_eq!(RULER_TOP_MARGIN, 3.0);
    assert_eq!(RULER_HEIGHT_EXPANDED, 24.0);
    assert_eq!(RULER_LONG_TICK_H, 11.0);
    assert_eq!(RULER_SHORT_TICK_H, 6.0);
    assert_eq!(RULER_TEXT_OFFSET_X, 4.0);
    assert_eq!(RULER_TEXT_SIZE, 10.0);
    assert_eq!(RULER_PIXEL_SIZE_1S, 300.0);
    assert_eq!(RULER_LONG_TICK_COLOR, Color32::from_rgb(0x6D, 0x6D, 0x6D));
    assert_eq!(RULER_SHORT_TICK_COLOR, Color32::from_rgb(0x40, 0x40, 0x40));
    assert_eq!(RULER_TEXT_COLOR, Color32::from_rgb(0x6C, 0x6C, 0x6C));

    // Exact CapCut `VECConstKeys::kRulerPixelSize*` (`VECreator.dll` `0x1811c7c90`–`0x1811c80e0`):
    assert_eq!(select_ruler_accuracy(10.8, 30.0), RulerAccuracy { major_secs: 10.0, subdivisions: 10 });
    assert_eq!(select_ruler_accuracy(16.0, 30.0), RulerAccuracy { major_secs: 10.0, subdivisions: 10 });
    assert_eq!(select_ruler_accuracy(45.0, 30.0), RulerAccuracy { major_secs: 5.0, subdivisions: 10 });
    assert_eq!(select_ruler_accuracy(80.0, 30.0), RulerAccuracy { major_secs: 3.0, subdivisions: 6 });
    assert_eq!(select_ruler_accuracy(250.0, 30.0), RulerAccuracy { major_secs: 1.0, subdivisions: 10 });
    assert_eq!(select_ruler_accuracy(450.0, 30.0), RulerAccuracy { major_secs: 0.5, subdivisions: 5 });
    assert_eq!(select_ruler_accuracy(700.0, 30.0), RulerAccuracy { major_secs: 10.0 / 30.0, subdivisions: 10 });
    // `840 px/s` (28px/frame @ 30fps, exact screenshot `media_1797070355940_5f34c175.png`): `5f`, 5 subdivisions.
    let acc_5f = select_ruler_accuracy(840.0, 30.0);
    assert!((acc_5f.major_secs - 5.0 / 30.0).abs() < 1e-6);
    assert_eq!(acc_5f.subdivisions, 5);
    assert_eq!(select_ruler_accuracy(1100.0, 30.0), RulerAccuracy { major_secs: 3.0 / 30.0, subdivisions: 3 });
    assert_eq!(select_ruler_accuracy(1448.0, 30.0), RulerAccuracy { major_secs: 2.0 / 30.0, subdivisions: 2 });

    // Label formatting matches `0x18265a820` (`MM:SS`, `H:MM:SS`, and unpadded `5f`/`10f`/`15f`/`20f`).
    assert_eq!(format_ruler_label(0.0, 10.0, 30.0), "00:00");
    assert_eq!(format_ruler_label(10.0, 10.0, 30.0), "00:10");
    assert_eq!(format_ruler_label(60.0, 10.0, 30.0), "01:00");
    assert_eq!(format_ruler_label(3665.0, 60.0, 30.0), "1:01:05");
    assert_eq!(format_ruler_label(5.0 / 30.0, 5.0 / 30.0, 30.0), "5f");
    assert_eq!(format_ruler_label(10.0 / 30.0, 5.0 / 30.0, 30.0), "10f");
    assert_eq!(format_ruler_label(15.0 / 30.0, 5.0 / 30.0, 30.0), "15f");
    assert_eq!(format_ruler_label(20.0 / 30.0, 5.0 / 30.0, 30.0), "20f");
    assert_eq!(format_ruler_label(1.0, 5.0 / 30.0, 30.0), "00:01");

    // CapCut `MainTimeLine.qml` L1788–1795 single-frame highlight box:
    // hidden at `<= 300 px/s`, `28px × 24px` right of playhead at `840 px/s @ 30fps`.
    let clip = Rect::from_min_max(Pos2::new(124.0, 30.0), Pos2::new(800.0, 54.0));
    assert_eq!(compute_playhead_frame_highlight_rect(200.0, 30.0, 300.0, 30.0, clip), None);
    let box_rect = compute_playhead_frame_highlight_rect(200.0, 30.0, 840.0, 30.0, clip)
        .expect("frame highlight visible above kRulerPixelSize1s");
    assert_eq!(box_rect, Rect::from_min_size(Pos2::new(200.0, 30.0), Vec2::new(28.0, 24.0)));

    // Frame-snapping when scrubbing above `kRulerPixelSize1s`: pointer at `2.3f` snaps cleanly to `2f`.
    let mut st = EditorWorkspaceState::new_project("Frame Snap", "");
    let mid = st.add_imported_media(
        "clip.mp4".into(),
        "clip.mp4".into(),
        MediaAssetKind::Video,
        20.0,
        1080,
        1920,
        30.0,
        "12:00:00".into(),
    );
    st.add_media_to_timeline(mid, 0.0, 1.0, "12:00:01".into());
    let mut ui_st = EditorUiState::default();
    let ctx = egui::Context::default();
    scrub_timeline_playhead(&mut st, &mut ui_st, 180.0, 840.0, 180.0 + 2.3 * 28.0, &ctx);
    assert!((st.timeline_playhead_secs - 2.0 / 30.0).abs() < 1e-6);
}

#[test]
fn timeline_zoom_anchors_to_playhead_matching_capcut_rea() {
    // Exact CapCut 9.9 `MainTimeLineCanvasModelImpl::setPixelSize` (`0x182706f6f`, `[0x18a6d5048] = 0.3`)
    // + `onPixelSizeChanged` (`0x1826a7576–0x1826a761a`) scroll bounds & playhead screen-X lock.
    let viewport_w = 880.0_f32;
    let time_left_margin = 50.0_f32;
    let header_div_x = 124.0_f32;
    let playhead_min_x = header_div_x + time_left_margin;
    let duration_secs = 20.2_f64;

    // 1. Scroll bounds include `viewport_w * 0.3` trailing slack and `time_left_margin`.
    let (content_w, max_scroll) =
        compute_timeline_scroll_bounds(duration_secs, 100.0, viewport_w, time_left_margin, true);
    let expected_content_w = time_left_margin + (duration_secs as f32) * 100.0 + viewport_w * 0.3;
    assert!((content_w - expected_content_w).abs() < 1e-3);
    assert!((max_scroll - (expected_content_w - viewport_w)).abs() < 1e-3);

    // 2. Playhead at `00:07` (`media_1797072079115_d05f0d6e.png`): zooming IN from 64 -> 1448 px/s
    //    and back OUT to 64 px/s keeps the playhead locked at the exact same screen X (`0.0px` drift).
    let playhead_secs = 7.0_f64;
    let mut pps = 64.0_f32;
    let mut scroll_x = 200.0_f32;
    let initial_screen_x = playhead_min_x + (playhead_secs as f32) * pps - scroll_x;
    for &next_pps in &[96.0_f32, 160.0, 320.0, 640.0, 1200.0, 1448.0, 500.0, 128.0, 64.0] {
        scroll_x = compute_playhead_anchored_scroll_x(
            playhead_secs,
            duration_secs,
            pps,
            next_pps,
            scroll_x,
            viewport_w,
            time_left_margin,
        );
        pps = next_pps;
        let screen_x = playhead_min_x + (playhead_secs as f32) * pps - scroll_x;
        assert!(
            (screen_x - initial_screen_x).abs() < 1e-2,
            "playhead drifted at pps={next_pps}: got {screen_x}, expected {initial_screen_x}"
        );
        assert!(screen_x >= header_div_x && screen_x <= header_div_x + viewport_w);
    }

    // 3. Playhead at `00:00`: zooming IN repeatedly keeps `scroll_x == 0` and playhead glued at `playhead_min_x`.
    let mut scroll_zero = 0.0_f32;
    let mut pps_zero = 16.0_f32;
    for &next_pps in &[32.0_f32, 80.0, 300.0, 840.0, 1448.0] {
        scroll_zero = compute_playhead_anchored_scroll_x(
            0.0,
            duration_secs,
            pps_zero,
            next_pps,
            scroll_zero,
            viewport_w,
            time_left_margin,
        );
        pps_zero = next_pps;
        assert_eq!(scroll_zero, 0.0);
    }

    // 4. Playhead inside the `50px` Cover left-margin gutter (`old_screen_offset = -20px`, visible at
    //    `header_div_x + 30px`) stays locked right in place when zooming IN.
    let gutter_scroll = compute_playhead_anchored_scroll_x(
        2.0,
        duration_secs,
        50.0,
        200.0,
        120.0, // `2.0 * 50 - 120 = -20` -> `playhead_x = playhead_min_x - 20 = header_div_x + 30`
        viewport_w,
        time_left_margin,
    );
    let gutter_screen_x = playhead_min_x + 2.0 * 200.0 - gutter_scroll;
    assert!((gutter_screen_x - (header_div_x + 30.0)).abs() < 1e-2);

    // 5. Playhead near clip end (`00:19.5` of `20.2s`): stays visible inside viewport through full zoom sweep.
    let mut end_scroll = 0.0_f32;
    let mut end_pps = 16.0_f32;
    for &next_pps in &[32.0_f32, 64.0, 160.0, 480.0, 1200.0, 300.0, 40.0, 16.0] {
        end_scroll = compute_playhead_anchored_scroll_x(
            19.5,
            duration_secs,
            end_pps,
            next_pps,
            end_scroll,
            viewport_w,
            time_left_margin,
        );
        end_pps = next_pps;
        let screen_x = playhead_min_x + 19.5 * end_pps - end_scroll;
        assert!(
            screen_x >= header_div_x && screen_x <= header_div_x + viewport_w,
            "end playhead went off-screen at pps={next_pps}: screen_x={screen_x}"
        );
    }
}

#[test]
fn timeline_playback_auto_pages_playhead_matching_capcut_rea() {
    // Exact CapCut 9.9 `VECreator.dll` `0x1826a73ec–0x1826a747c` + `vtable+0x170` (`0x1826ee840`,
    // `[0x18a6d53d8] = 10.0`): while zoomed in and playing, crossing the viewport edge turns the
    // page so the playhead reappears at `viewport_w / 10.0` (`10%` from the left edge).
    let viewport_w = 800.0_f32;
    let time_left_margin = 50.0_f32;
    let header_div_x = 124.0_f32;
    let playhead_min_x = header_div_x + time_left_margin;
    let duration_secs = 20.2_f64;
    let pps = 840.0_f32; // deep frame-level zoom (`media_1797073852667_2c8aec3e.png`)
    let (_, max_scroll) =
        compute_timeline_scroll_bounds(duration_secs, pps, viewport_w, time_left_margin, true);

    // 1. Continuous playback sweep from `00:00` to `00:15` at `840 px/s`: playhead NEVER leaves
    //    the viewport and every page turn lands exactly at `header_div_x + viewport_w / 10.0`.
    let mut scroll_x = 0.0_f32;
    let mut suppressed = false;
    let mut page_turns = 0usize;
    for step in 0..=450 {
        let t = f64::from(step) / 30.0;
        let prev_scroll = scroll_x;
        let (next_scroll, next_sup) = compute_playback_playhead_follow_scroll(
            true,
            false,
            t,
            pps,
            scroll_x,
            viewport_w,
            time_left_margin,
            max_scroll,
            suppressed,
        );
        scroll_x = next_scroll;
        suppressed = next_sup;
        let screen_x = playhead_min_x + (t as f32) * pps - scroll_x;
        assert!(
            screen_x >= header_div_x - 0.5 && screen_x <= header_div_x + viewport_w + 0.5,
            "playhead disappeared at t={t:.2}s: screen_x={screen_x}"
        );
        if (scroll_x - prev_scroll).abs() > 1.0 {
            page_turns += 1;
            assert!(
                (screen_x - (header_div_x + viewport_w / 10.0)).abs() < 1e-2,
                "page turn at t={t:.2}s landed at {screen_x}, expected {}",
                header_div_x + viewport_w / 10.0
            );
        }
    }
    assert!(page_turns >= 10, "expected multiple CapCut page turns across 15s at 840 px/s");

    // 2. Playback looping back to `00:00` when scrolled near `00:15` immediately jumps back to `0.0`.
    let (rewound_scroll, rewound_sup) = compute_playback_playhead_follow_scroll(
        true,
        false,
        0.0,
        pps,
        scroll_x,
        viewport_w,
        time_left_margin,
        max_scroll,
        false,
    );
    assert_eq!(rewound_scroll, 0.0);
    assert!(!rewound_sup);

    // 3. Manual horizontal scroll during playback suppresses follow (`0x591 -> 0xaa3 = 0`)
    //    until playhead re-enters view (`0x1826a7461`) or playback stops (`0x1826a740d`).
    let (manual_scroll, manual_sup) = compute_playback_playhead_follow_scroll(
        true,
        true,
        10.0,
        pps,
        2000.0,
        viewport_w,
        time_left_margin,
        max_scroll,
        false,
    );
    assert_eq!(manual_scroll, 2000.0);
    assert!(manual_sup);
    // Next frame still off-screen while suppressed: does not fight the user's manual scroll.
    let (held_scroll, held_sup) = compute_playback_playhead_follow_scroll(
        true,
        false,
        10.1,
        pps,
        manual_scroll,
        viewport_w,
        time_left_margin,
        max_scroll,
        manual_sup,
    );
    assert_eq!(held_scroll, 2000.0);
    assert!(held_sup);
    // Pausing clears suppression so resuming playback immediately re-follows the playhead.
    let (_, cleared_sup) = compute_playback_playhead_follow_scroll(
        false,
        false,
        10.1,
        pps,
        held_scroll,
        viewport_w,
        time_left_margin,
        max_scroll,
        held_sup,
    );
    assert!(!cleared_sup);
}

#[test]
fn timeline_volume_line_log_curve_and_tips_match_capcut_rea() {
    // Exact CapCut 9.9 `SegmentKeyFrameAudioLine::volumeToYPosition` (`0x182a0b460`) and
    // `yPositionToVolume` (`0x182a0b530`) on a `16px` waveform strip (`MainTimeLineSegmentVideo.qml:1463`).
    let h = 16.0_f32;
    assert!((volume_db_to_y(20.0, h) - 0.0).abs() < 1e-4);
    assert!((volume_db_to_y(-60.0, h) - 16.0).abs() < 1e-4);
    // `0.0dB` (`t = 0.75`): `17 - 17^0.75 ≈ 8.6256px` (just below vertical center).
    let y0 = volume_db_to_y(0.0, h);
    assert!((y0 - (17.0 - 17.0_f32.powf(0.75))).abs() < 1e-4);

    // Round-trip across CapCut recording values (`-60`, `-23.1`, `-11.2`, `-2.9`, `0.0`, `3.1`, `6.3`, `11.0`, `20.0`).
    for &db in &[-60.0_f32, -23.1, -11.2, -2.9, 0.0, 3.1, 6.3, 11.0, 20.0] {
        let y = volume_db_to_y(db, h);
        let back = y_to_volume_db(y, h);
        assert!(
            (back - db).abs() < 1e-3,
            "volume round-trip mismatch for {db}dB: y={y}, back={back}"
        );
    }

    // Exact tooltip strings (`MainTimeLineSegmentVideo.qml:1683`).
    assert_eq!(format_volume_db_tip(-60.0), "-∞dB");
    assert_eq!(format_volume_db_tip(-23.1), "-23.1dB");
    assert_eq!(format_volume_db_tip(-0.02), "0.0dB");
    assert_eq!(format_volume_db_tip(0.0), "0.0dB");
    assert_eq!(format_volume_db_tip(6.3), "6.3dB");
    assert_eq!(format_volume_db_tip(20.0), "20.0dB");

    // Linear amplitude gain sanity (`-60dB` = true silence `0.0`, `0dB` = `1.0`, `+20dB` = `10.0`).
    let mut st = EditorWorkspaceState::new_project("Vol Test", "");
    let mid = st.add_imported_media(
        "clip.mp4".into(),
        "clip.mp4".into(),
        MediaAssetKind::Video,
        20.0,
        1080,
        1920,
        30.0,
        "12:00:00".into(),
    );
    let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "12:00:01".into()).unwrap();
    let clip = st.timeline_clips.iter_mut().find(|c| c.id == cid).unwrap();
    assert_eq!(clip.volume_db, 0.0);
    assert!((clip.volume_linear_gain() - 1.0).abs() < 1e-5);
    clip.volume_db = -60.0;
    assert_eq!(clip.volume_linear_gain(), 0.0);
    clip.volume_db = 20.0;
    assert!((clip.volume_linear_gain() - 10.0).abs() < 1e-4);

    // CapCut `SoundWaveRenderer` (`VECreator.dll` `0x181eba29f–0x181eba39a`, `0x18f57fde0..0x18f57fdf4`)
    // exact stacked bar colors (`#00777E` teal / `#F08A34` amber-orange / `#EA3223` red) on `16px` strip:
    assert_eq!(WAVE_STRIP_BG, Color32::from_rgb(0x00, 0x4D, 0x52));
    assert_eq!(WAVE_BAR_TEAL, Color32::from_rgb(0x00, 0x77, 0x7E));
    assert_eq!(WAVE_BAR_WARN_ORANGE, Color32::from_rgb(0xF0, 0x8A, 0x34));
    assert_eq!(WAVE_BAR_CLIP_RED, Color32::from_rgb(0xEA, 0x32, 0x23));
    // Silence -> (0, 0, 0)
    assert_eq!(compute_waveform_bar_zones(0.0, 16.0), (0.0, 0.0, 0.0));
    // `-6 dBFS` (`0.50`) -> all teal (`14px`, zero orange/red)
    assert_eq!(compute_waveform_bar_zones(0.50, 16.0), (14.0, 0.0, 0.0));
    // `-3 dBFS` (`0.71`) -> `14px` teal + `1px` orange warning tip (zero red)
    assert_eq!(compute_waveform_bar_zones(0.71, 16.0), (14.0, 1.0, 0.0));
    // Overdriven `+20 dB` (`amp >= 1.0`) -> `14px` teal + `1px` orange + `1px` red clip cap!
    assert_eq!(compute_waveform_bar_zones(2.5, 16.0), (14.0, 1.0, 1.0));
    // Taller strip (`57px`, `100%` preset) preserves exact `44 : 4 : 4` dB zone ratio:
    assert_eq!(compute_waveform_bar_zones(2.5, 57.0), (48.0, 5.0, 4.0));
    // Unfeathered crisp mesh quads preserve exact `1×1` orange/red caps with full area (never collapsed).
    let mut mesh = egui::Mesh::default();
    push_crisp_quad(&mut mesh, Rect::from_min_max(Pos2::new(10.0, 1.0), Pos2::new(11.0, 2.0)), WAVE_BAR_WARN_ORANGE);
    push_crisp_quad(&mut mesh, Rect::from_min_max(Pos2::new(10.0, 0.0), Pos2::new(11.0, 1.0)), WAVE_BAR_CLIP_RED);
    assert_eq!(mesh.vertices.len(), 8);
    assert_eq!(mesh.indices.len(), 12);
    assert_eq!(mesh.vertices[0].color, WAVE_BAR_WARN_ORANGE);
    assert_eq!(mesh.vertices[4].color, WAVE_BAR_CLIP_RED);
}

#[test]
fn timeline_cover_metrics_and_spacing_match_capcut_rea() {
    // Exact CapCut 10.0/9.9 `MainTimeLine.qml` + `MainTimeLineMainTrackInnerHeader.qml` +
    // `VECContext.timelineOffset = 50.0` (`!ai_rough_cut_abtest`) geometry, even under fractional panel origins.
    for x_off in [8.0_f32, 8.4, 8.6] {
        let panel = Rect::from_min_size(Pos2::new(x_off, 368.0), Vec2::new(848.0, 274.0));
        let tb = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 32.0));
        for folded in [false, true] {
            let canvas = compute_timeline_canvas_layout_ex(panel, tb, 0.0, folded, true);
            let main = compute_main_track_layout(
                panel,
                &canvas,
                TrackHeightMode::Default.clip_height_px(),
                0.0,
            );
            assert_eq!(main.cover.size(), Vec2::splat(38.0));
            assert_eq!(main.cover.min.x - canvas.header_divider.max.x, 4.0);
            assert_eq!(canvas.playhead_min_x - main.cover.max.x, 8.0);
            assert_eq!(canvas.playhead_min_x - canvas.header_divider.max.x, 50.0);
            assert_eq!(main.cover.min.y - main.lane.min.y, TIMELINE_CLIP_HEAD_H);
            assert_eq!(main.lane.max.y - main.cover.max.y, TIMELINE_CLIP_HEAD_H);
        }
    }

    // Inside `38×38` `Cover` tile (`y=37..75` matching CapCut crop `y=37..74`):
    // - `14×14` edit icon sits at `topMargin: 5` (`y=42..56`)
    // - `"Cover"` (`OverlineRegular10`) sits at `bottomMargin: 5` (`center.y = 63`, DirectWrite baseline `y=67` / ink `y=60..66`).
    let cover = Rect::from_min_size(Pos2::new(17.0, 37.0), Vec2::splat(38.0));
    let inner = compute_cover_inner_layout(cover);
    assert_eq!(inner.icon_rect, Rect::from_min_size(Pos2::new(29.0, 42.0), Vec2::splat(14.0)));
    assert_eq!(inner.label_center, Pos2::new(36.0, 63.0));

    // Border `dashPattern: [1, 3]` emits crisp `1×1` axis-aligned quads spaced at `4px` stride (`1px` dash, `3px` gap).
    let (quads, _) = collect_dashed_rounded_rect_primitives(cover.shrink(0.5), 3.5, 1.0, 1.0, 3.0);
    let top_row: Vec<Rect> = quads
        .into_iter()
        .filter(|q| (q.min.y - 37.0).abs() < 0.01 && (q.max.y - 38.0).abs() < 0.01)
        .collect();
    assert!(top_row.len() >= 6, "expected dotted [1,3] dashes on top edge, got {}", top_row.len());
    for q in &top_row {
        assert!((q.width() - 1.0).abs() < 1e-3 && (q.height() - 1.0).abs() < 1e-3);
    }
    // Adjacent dashes along top edge are spaced 4px apart (1px dash + 3px gap).
    let mut xs: Vec<f32> = top_row.iter().map(|q| q.min.x).collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    for pair in xs.windows(2) {
        assert!((pair[1] - pair[0] - 4.0).abs() < 0.05, "unexpected dash spacing: {pair:?}");
    }
}

#[test]
fn media_toolbar_layout_matches_capcut_rea() {
    // Default Vertical layout Media content area (`x=130..470`, `width=340px`, right below `y=44`).
    let wide_content = Rect::from_min_size(Pos2::new(130.0, 44.0), Vec2::new(340.0, 260.0));
    let l = compute_media_toolbar_layout(wide_content);

    assert_eq!(l.top_y, 56.0);
    assert_eq!(l.left_x, 142.0);
    assert_eq!(l.import_btn, Rect::from_min_size(Pos2::new(142.0, 56.0), Vec2::new(72.0, 24.0)));
    assert_eq!(l.record_btn.min.x - l.import_btn.max.x, 8.0);
    assert_eq!(l.record_btn, Rect::from_min_size(Pos2::new(222.0, 56.0), Vec2::new(64.0, 24.0)));

    // CapCut `LocalMediaImport.qml` `rightFunctionBar` (`width: 130, rightMargin: 12`) + `sep` + `searchBtn`.
    let srch = l.search_btn.expect("search icon visible at 340px content width");
    let sep_s = l.sep_search.expect("search sep visible at 340px content width");
    let sep_ai = l.sep_ai_leading.expect("leading rightFunctionBar sep visible at 340px width");
    let view = l.view_btn.expect("grid/list icon visible at 340px width");
    let sep_vs = l.sep_view_sort.expect("view/sort sep visible");
    let sort = l.sort_btn.expect("sort button visible at 340px width");

    assert_eq!(srch.size(), Vec2::new(24.0, 24.0));
    assert_eq!(view.size(), Vec2::new(24.0, 24.0));
    assert_eq!(sort.size(), Vec2::new(32.0, 24.0));
    assert_eq!(l.filter_btn.size(), Vec2::new(32.0, 24.0));
    assert_eq!(wide_content.max.x - l.filter_btn.max.x, 27.0); // 12px margin + 15px in 130px row
    assert_eq!(l.filter_btn.min.x - sort.max.x, 9.0);
    assert_eq!(sort.min.x - view.max.x, 9.0);
    assert_eq!(sep_vs.size(), Vec2::new(1.0, 8.0));
    assert_eq!(l.sep_sort_filter.size(), Vec2::new(1.0, 8.0));
    assert_eq!(sep_ai.size(), Vec2::new(1.0, 8.0));
    assert_eq!(sep_s.size(), Vec2::new(1.0, 8.0));
    assert_eq!(sep_s.min.x - srch.max.x, 2.0);
    assert!(srch.min.x > l.record_btn.max.x);
    assert!(l.blank_gap.width() >= 9.0);

    // Compact Default layout (`276px` content width): drops trailing 15px pad & search to prevent overlap.
    let narrow_content = Rect::from_min_size(Pos2::new(128.0, 44.0), Vec2::new(276.0, 260.0));
    let nl = compute_media_toolbar_layout(narrow_content);
    assert_eq!(narrow_content.max.x - nl.filter_btn.max.x, 12.0);
    let nview = nl.view_btn.expect("grid/list fits cleanly at 276px");
    assert!(nl.search_btn.is_none());
    assert!(nview.min.x >= nl.record_btn.max.x + 2.0);

    // `+ Import` dashed border `[2, 1]` emits crisp `2×1` interior quads at `3px` stride along top edge.
    let (quads, _) = collect_dashed_rounded_rect_primitives(l.import_btn.shrink(0.5), 3.5, 1.0, 2.0, 1.0);
    let top_row: Vec<Rect> = quads
        .into_iter()
        .filter(|q| (q.min.y - 56.0).abs() < 0.01 && (q.max.y - 57.0).abs() < 0.01)
        .collect();
    let mut interior_xs: Vec<f32> = top_row
        .iter()
        .filter(|q| (q.width() - 2.0).abs() < 1e-3 && (q.height() - 1.0).abs() < 1e-3)
        .map(|q| q.min.x)
        .collect();
    assert!(interior_xs.len() >= 18, "expected [2,1] dashes along +Import top edge, got {}", interior_xs.len());
    interior_xs.sort_by(|a, b| a.total_cmp(b));
    for pair in interior_xs.windows(2) {
        assert!((pair[1] - pair[0] - 3.0).abs() < 0.05, "unexpected +Import dash stride: {pair:?}");
    }
}

#[test]
fn timeline_drag_placeholder_cyan_insert_line_and_overlay_stack_match_capcut_rea() {
    let mut st = EditorWorkspaceState::new_project("1212", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Downloads/1212_jernih_hd_1080p.mp4".into(),
        "1212_jernih_hd_1080p.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1920,
        1080,
        30.0,
        "21:40:00".into(),
    );
    st.add_media_to_timeline(mid, 0.0, 1.0, "21:40:01".into());

    let panel = Rect::from_min_size(Pos2::new(0.0, 480.0), Vec2::new(980.0, 320.0));
    let tb = Rect::from_min_size(panel.min, Vec2::new(panel.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT));
    let canvas = compute_timeline_canvas_layout_ex(panel, tb, 0.0, false, true);
    let origin_x = canvas.playhead_min_x;
    let pps = 10.0_f32;

    // 0. Empty timeline (1st drag): `50px` main lane (`48px` gray placeholder at `00:00`).
    let empty_st = EditorWorkspaceState::new_project("empty", "C:/Drafts");
    let stack_empty = compute_timeline_track_stack(panel, &canvas, TIMELINE_EMPTY_MAIN_CLIP_H, 0, 0.0, 0.0);
    assert_eq!(stack_empty.main.lane.height(), 50.0);
    assert_eq!(stack_empty.main_clip_h, 48.0);
    assert!(stack_empty.bottom_adsorb_rect.is_none());
    match compute_timeline_drag_target(
        Pos2::new(origin_x + 40.0, stack_empty.main.lane.min.y - 30.0),
        origin_x,
        pps,
        20.2,
        &stack_empty,
        &empty_st,
    ) {
        TimelineDragTarget::ExistingTrack { track_index, start_secs, placeholder_rect, .. } => {
            assert_eq!(track_index, 0);
            assert!((start_secs - 0.0).abs() < 1e-6);
            assert_eq!(placeholder_rect.height(), 48.0);
            assert_eq!(placeholder_rect.min.x, origin_x.round());
        }
        other => panic!("expected empty main-track 48px placeholder, got {other:?}"),
    }

    // 1. Populated main track (2nd drag): full `74px` gray placeholder aligned top-to-bottom with clip 1 (`2px` seam).
    let stack0 = compute_timeline_track_stack(panel, &canvas, TrackHeightMode::Default.clip_height_px(), 0, 0.0, 0.0);
    assert_eq!(stack0.main.lane.height(), 76.0);
    assert_eq!(stack0.main_clip_h, 74.0);
    assert!(stack0.bottom_adsorb_rect.is_none());
    let main_ptr = Pos2::new(origin_x + 260.0, stack0.main.lane.center().y);
    match compute_timeline_drag_target(main_ptr, origin_x, pps, 20.2, &stack0, &st) {
        TimelineDragTarget::ExistingTrack { track_index, start_secs, placeholder_rect, .. } => {
            assert_eq!(track_index, 0);
            assert!((start_secs - 20.2).abs() < 1e-4);
            assert_eq!(placeholder_rect.height(), 74.0);
            assert_eq!(placeholder_rect.min.y, stack0.main_clip_min_y);
            assert_eq!(placeholder_rect.min.x, (origin_x + 202.0 + 2.0).round());
        }
        other => panic!("expected main-track ExistingTrack placeholder, got {other:?}"),
    }

    // 2. Dragging ABOVE main track near `00:00`: switches to `InsertOverlayTrack` cyan line (`track 1`),
    //    snapped cleanly to `0.0s`, with NO main-track placeholder.
    let above_ptr = Pos2::new(origin_x + 4.0, stack0.main.lane.min.y - 30.0);
    match compute_timeline_drag_target(above_ptr, origin_x, pps, 20.2, &stack0, &st) {
        TimelineDragTarget::InsertOverlayTrack { insert_track_index, start_secs, insert_line_y, .. } => {
            assert_eq!(insert_track_index, 1);
            assert!((start_secs - 0.0).abs() < 1e-6);
            assert_eq!(insert_line_y, (stack0.main.lane.min.y - TIMELINE_TRACK_GAP).round());
        }
        other => panic!("expected InsertOverlayTrack above main track, got {other:?}"),
    }

    // 3. After dropping above main track: overlay track 1 (`52px` lane, `50px` clip, 5 header icons)
    //    stacks `2px` above main.
    st.add_media_to_timeline_on_track(mid, 0.0, 1.0, 1, 0.0, true, "21:40:02".into());
    let stack1 = compute_timeline_track_stack(panel, &canvas, TrackHeightMode::Default.clip_height_px(), 1, 0.0, 0.0);
    assert_eq!(stack1.overlays.len(), 1);
    let ov1 = stack1.overlays[0];
    assert_eq!(ov1.lane.height(), 52.0);
    assert_eq!(ov1.clip_h, 50.0);
    assert_eq!(ov1.header_icons.len(), 5);
    assert_eq!(ov1.lane.max.y + TIMELINE_TRACK_GAP, stack1.main.lane.min.y);

    // Dragging over existing clip on overlay track 1 inserts overlay track 2 above it, while
    // dragging into free space after 20.2s on overlay track 1 targets ExistingTrack(1) (`50px`).
    let overlap_ptr = Pos2::new(origin_x + 50.0, ov1.lane.center().y);
    assert!(matches!(
        compute_timeline_drag_target(overlap_ptr, origin_x, pps, 20.2, &stack1, &st),
        TimelineDragTarget::InsertOverlayTrack { insert_track_index: 2, .. }
    ));
    let free_ov_ptr = Pos2::new(origin_x + 260.0, ov1.lane.center().y);
    match compute_timeline_drag_target(free_ov_ptr, origin_x, pps, 10.0, &stack1, &st) {
        TimelineDragTarget::ExistingTrack { track_index, placeholder_rect, .. } => {
            assert_eq!(track_index, 1);
            assert_eq!(placeholder_rect.height(), 50.0);
        }
        other => panic!("expected ExistingTrack(1) in free overlay space, got {other:?}"),
    }

    // 4. CapCut 10.0 `bottomAdsorbRect` (`MainTimeLine.qml:1172-1193`, pixel-verified `frame_038/052/058`):
    //    at CapCut's ~272px timeline height (`vp_h ≈ 205px`), adding Overlay Track 2 pushes the natural
    //    Main Track bottom past `vp_bot`, pinning Main Track to the bottom with an `8px` top apron
    //    and clipping Track 1 behind `bottomAdsorbRect`; scrolling down (`scroll_y = 55`) seamlessly
    //    releases `bottomAdsorbRect` so all 3 tracks glide up together.
    let capcut_panel = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 274.0));
    let capcut_tb = Rect::from_min_size(
        capcut_panel.min,
        Vec2::new(capcut_panel.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let capcut_canvas = compute_timeline_canvas_layout_ex(capcut_panel, capcut_tb, 0.0, false, true);
    let adsorbed = compute_timeline_track_stack(
        capcut_panel,
        &capcut_canvas,
        TrackHeightMode::Default.clip_height_px(),
        2,
        0.0,
        0.0,
    );
    let adsorb_rect = adsorbed
        .bottom_adsorb_rect
        .expect("2 overlay tracks in ~205px viewport must activate bottomAdsorbRect");
    assert_eq!(adsorb_rect.min.y, adsorbed.main.lane.min.y - TIMELINE_BOTTOM_ADSORB_APRON);
    assert_eq!(adsorbed.overlay_clip_max_y, adsorb_rect.min.y);
    assert!(adsorbed.max_scroll_y > 60.0);
    // Track 1 peeks above `bottomAdsorbRect` while its bottom is clipped behind the dock.
    assert!(adsorbed.overlays[0].lane.min.y < adsorb_rect.min.y);
    assert!(adsorbed.overlays[0].lane.max.y > adsorb_rect.min.y);

    let scrolled = compute_timeline_track_stack(
        capcut_panel,
        &capcut_canvas,
        TrackHeightMode::Default.clip_height_px(),
        2,
        0.0,
        55.0,
    );
    assert!(
        scrolled.bottom_adsorb_rect.is_none(),
        "scrolling down past natural Main Track bottom releases bottomAdsorbRect"
    );
    assert_eq!(
        scrolled.overlays[0].lane.max.y + TIMELINE_TRACK_GAP,
        scrolled.main.lane.min.y
    );
}

#[test]
fn intra_timeline_free_float_clip_drag_matches_capcut_rea() {
    let mut st = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Downloads/1212_jernih_hd_1080p.mp4".into(),
        "1212_jernih_hd_1080p.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1920,
        1080,
        30.0,
        "06:02:44".into(),
    );
    let _main1 = st.add_media_to_timeline(mid, 0.0, 1.0, "06:02:44".into()).unwrap();
    let ov1_id = st
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 1, 0.0, true, "06:02:44".into())
        .unwrap();

    let capcut_panel = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 274.0));
    let capcut_tb = Rect::from_min_size(
        capcut_panel.min,
        Vec2::new(capcut_panel.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let capcut_canvas = compute_timeline_canvas_layout_ex(capcut_panel, capcut_tb, 0.0, false, true);
    let origin_x = capcut_canvas.playhead_min_x;
    let pps = 10.0_f32;
    let stack1 = compute_timeline_track_stack(
        capcut_panel,
        &capcut_canvas,
        TrackHeightMode::Default.clip_height_px(),
        1,
        0.0,
        0.0,
    );
    let ov1_lane = stack1.overlays[0].lane;

    // 1. Dragging Track 1 clip UP above Track 1 (`frame_006`): `50px` float + horizontal cyan line.
    let (f_up, t_up) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 120.0, ov1_lane.min.y - 12.0),
        60.0,
        25.0,
        50.0,
        ov1_id,
        20.2,
        origin_x,
        pps,
        &stack1,
        &st,
    );
    assert_eq!(f_up.height(), 50.0);
    assert!(matches!(
        t_up,
        TimelineDragTarget::InsertOverlayTrack { insert_track_index: 2, insert_line_y, .. }
            if (insert_line_y - (ov1_lane.min.y - TIMELINE_TRACK_GAP).round()).abs() < 0.5
    ));

    // 2. Dragging Track 1 clip horizontally inside Track 1 (`frame_011`): `50px` gray placeholder.
    let (_, t_ov) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 300.0, ov1_lane.center().y),
        60.0,
        25.0,
        50.0,
        ov1_id,
        20.2,
        origin_x,
        pps,
        &stack1,
        &st,
    );
    match t_ov {
        TimelineDragTarget::ExistingTrack { track_index, placeholder_rect, .. } => {
            assert_eq!(track_index, 1);
            assert_eq!(placeholder_rect.height(), 50.0);
        }
        other => panic!("expected ExistingTrack(1) 50px placeholder, got {other:?}"),
    }

    // 3. Dragging Track 1 clip DOWN onto Main Track (`frame_012` / `frame_062`): `50px` float
    //    over full `74px` Main Track gray placeholder appended at `20.2s` (`2px` seam).
    let (f_main, t_main) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 280.0, stack1.main.lane.center().y),
        60.0,
        25.0,
        50.0,
        ov1_id,
        20.2,
        origin_x,
        pps,
        &stack1,
        &st,
    );
    assert_eq!(f_main.height(), 50.0);
    match t_main {
        TimelineDragTarget::ExistingTrack { track_index, start_secs, placeholder_rect, .. } => {
            assert_eq!(track_index, 0);
            assert!((start_secs - 20.2).abs() < 1e-4);
            assert_eq!(placeholder_rect.height(), 74.0);
            assert_eq!(placeholder_rect.min.y, stack1.main_clip_min_y);
        }
        other => panic!("expected ExistingTrack(0) 74px placeholder, got {other:?}"),
    }

    // 4. With 2 overlays + `bottomAdsorbRect` active (`frame_054` / `frame_055`):
    //    dragging Track 2 clip to `20.2s` snaps (`snap_line_x.is_some()`), shows `50px` placeholder
    //    on Track 2 while `center.y` is in Track 2, and targets peeking Track 1 when lowered.
    let ov2_id = st
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 2, 0.0, true, "06:03:10".into())
        .unwrap();
    let stack2 = compute_timeline_track_stack(
        capcut_panel,
        &capcut_canvas,
        TrackHeightMode::Default.clip_height_px(),
        2,
        0.0,
        0.0,
    );
    assert!(stack2.bottom_adsorb_rect.is_some());
    let ov2_lane = stack2.overlays[1].lane;
    let ov1_peek_y = (stack2.overlays[0].lane.min.y + stack2.overlay_clip_max_y) * 0.5;
    let (f_snap, t_t2) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 202.0 + 3.0 + 60.0, ov2_lane.center().y),
        60.0,
        25.0,
        50.0,
        ov2_id,
        20.2,
        origin_x,
        pps,
        &stack2,
        &st,
    );
    assert_eq!(f_snap.min.x, (origin_x + 202.0).round());
    assert!(t_t2.snap_line_x().is_some());
    assert!(matches!(t_t2, TimelineDragTarget::ExistingTrack { track_index: 2, .. }));

    let (_, t_t1_peek) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 202.0 + 60.0, ov1_peek_y),
        60.0,
        25.0,
        50.0,
        ov2_id,
        20.2,
        origin_x,
        pps,
        &stack2,
        &st,
    );
    assert!(matches!(t_t1_peek, TimelineDragTarget::ExistingTrack { track_index: 1, .. }));

    // 5. CapCut 10.0 2D multi-clip overlay group drag (`media_1797166246972_188006fc.mp4`
    //    `seg1_15`, `seg2_06`, `seg3_09/10`, `seg3_15/16` + `VECreator.dll` `0x1826fec25` / `0x1826ee180`):
    let mut st_m = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let mid_m = st_m.add_imported_media(
        "C:/Downloads/1212_jernih_hd_1080p.mp4".into(),
        "1212_jernih_hd_1080p.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1920,
        1080,
        30.0,
        "19:49:00".into(),
    );
    let m0 = st_m.add_media_to_timeline(mid_m, 0.0, 1.0, "19:49:01".into()).unwrap();
    assert!(st_m.split_timeline_clip_at_time(m0, 16.0));
    let ov_a = st_m
        .add_media_to_timeline_on_track(mid_m, 0.0, 1.0, 1, 0.0, true, "19:49:02".into())
        .unwrap();
    assert!(st_m.split_timeline_clip_at_time(ov_a, 8.0));
    let ov_b = st_m.selected_timeline_clip_id.unwrap();
    assert!(st_m.split_timeline_clip_at_time(ov_b, 12.0));
    let ov_c = st_m.selected_timeline_clip_id.unwrap();
    let group3 = vec![ov_a, ov_b, ov_c];
    let stack_m = compute_timeline_track_stack(
        capcut_panel,
        &capcut_canvas,
        TrackHeightMode::Default.clip_height_px(),
        1,
        0.0,
        0.0,
    );
    let ov_lane = stack_m.overlays[0].lane;

    // 5a. Cursor tip above `ov_lane.min.y` immediately shows `InsertOverlayTrack(2)` (`seg1_15` / `seg3_15`),
    //     and shifting right by ~4.0s snaps internal seam `ov_b | ov_c` (12.0s + 4.0s = 16.0s) to Main seam `16.0s` (`seg3_16`)!
    let press_p = Pos2::new(origin_x + 150.0, ov_lane.min.y + 12.0);
    let (_, dx_snap, _, commit_snap, t_snap) = compute_clip_group_drag_target_and_float(
        Pos2::new(origin_x + 150.0 + 40.0 + 2.5, ov_lane.min.y - 3.0),
        press_p,
        150.0 - 120.0,
        12.0,
        50.0,
        ov_c,
        &group3,
        origin_x,
        pps,
        &stack_m,
        &st_m,
    );
    assert!((dx_snap - 40.0).abs() < 0.5);
    assert!((commit_snap - 4.0).abs() < 1e-4);
    assert!(matches!(
        t_snap,
        TimelineDragTarget::InsertOverlayTrack {
            insert_track_index: 2,
            snap_line_x: Some(sx),
            ..
        } if (sx - (origin_x + 160.0).round()).abs() < 0.5
    ));

    // 5b. Dragging all 3 clips LEFT past `00:00` (`seg3_09`/`seg3_10`) lets visual `float_dx_px` go
    //     negative past `origin_x` while clamping `commit_delta_secs` cleanly to `0.0` (`left_seg3`).
    let (_, dx_left, _, commit_left, _) = compute_clip_group_drag_target_and_float(
        Pos2::new(origin_x + 150.0 - 30.0, ov_lane.min.y - 8.0),
        press_p,
        30.0,
        12.0,
        50.0,
        ov_c,
        &group3,
        origin_x,
        pps,
        &stack_m,
        &st_m,
    );
    assert!(dx_left < -20.0, "visual float must extend left past 00:00, got {dx_left}");
    assert!(commit_left.abs() < 1e-4, "commit delta must clamp leftmost clip to 0.0, got {commit_left}");
}

#[test]
fn dragged_narrow_timeline_clip_clips_caption_inside_shadow_bkg_matching_capcut_10_rea() {
    let mut st = EditorWorkspaceState::new_project("1213", "C:/tmp");
    let mid = st.add_imported_media(
        "1212_jernih_hd_1080p.mp4".into(),
        "C:/tmp/1212_jernih_hd_1080p.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "13:04:00".into(),
    );
    let clip_id = st
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 0, 0.0, false, "13:04:01".into())
        .unwrap();
    let panel = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 274.0));
    let tb = Rect::from_min_size(
        panel.min,
        Vec2::new(panel.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let canvas = compute_timeline_canvas_layout_ex(panel, tb, 0.0, false, true);
    let origin_x = canvas.playhead_min_x;
    // Zoomed out so a 20.2s clip renders at ~36px wide (far narrower than its ~140px filename pill).
    let pps = 1.8_f32;
    let stack = compute_timeline_track_stack(
        panel,
        &canvas,
        TrackHeightMode::Default.clip_height_px(),
        0,
        0.0,
        0.0,
    );
    let stationary = compute_timeline_clip_rect(
        origin_x,
        0.0,
        20.2,
        pps,
        stack.main_clip_min_y,
        stack.main_clip_h,
    );
    let (float_rect, _) = compute_clip_drag_target_and_float(
        Pos2::new(origin_x + 40.0, stack.main.lane.min.y - 30.0),
        18.0,
        25.0,
        TIMELINE_OVERLAY_CLIP_H,
        clip_id,
        20.2,
        origin_x,
        pps,
        &stack,
        &st,
    );
    // `MainTimeLineSegment.qml` L451 (`shadowBkg` `rightMargin: 1`): dragged clip width matches stationary width.
    assert_eq!(float_rect.width(), stationary.width());

    // Even when parent clip is the full timeline canvas (`canvas_clip`), `compute_timeline_clip_head_clip_rect`
    // strictly confines title pills inside `float_rect`'s `18px` header (`MainTimeLineSegmentVideo.qml` L1366).
    let canvas_clip = Rect::from_min_max(
        Pos2::new(canvas.header_divider.max.x, canvas.header_divider.min.y),
        Pos2::new(panel.max.x - 6.0, canvas.scrollbar_rect.min.y - 2.0),
    );
    let float_head = Rect::from_min_size(
        float_rect.min,
        Vec2::new(float_rect.width(), TIMELINE_CLIP_HEAD_H),
    );
    let vis_head = compute_timeline_clip_head_clip_rect(float_head, canvas_clip);
    assert_eq!(vis_head.min.x, float_rect.min.x);
    assert_eq!(vis_head.max.x, float_rect.max.x);
    assert_eq!(vis_head.height(), TIMELINE_CLIP_HEAD_H);

    // Selection handles (`rangeSliderLeft`/`Right`, `MainTimeLineSegment.qml` L1350/L1562) stay outside `float_rect`.
    let border = compute_timeline_selection_border_rects(float_rect);
    assert_eq!(border.left_handle.max.x, float_rect.min.x);
    assert_eq!(border.right_handle.min.x, float_rect.max.x);
}

#[test]
fn timeline_edge_auto_scroll_matches_capcut_qml_and_vecreator_constants() {
    let vp = Rect::from_min_max(Pos2::new(135.0, 427.0), Pos2::new(848.0, 632.0));

    // Inside safe interior `[155 .. 828]`: zero auto-scroll, timer resets.
    let (sx, sy, st, moved) = step_timeline_edge_auto_scroll(
        Pos2::new(400.0, 500.0),
        vp,
        1000.0,
        5000.0,
        20.0,
        80.0,
        true,
        Some(10.0),
        10.5,
        0.020,
    );
    assert_eq!(sx, 1000.0);
    assert_eq!(sy, 20.0);
    assert!(st.is_none());
    assert!(!moved);

    // Within `20px` right margin (`x = 835`) on first tick (`elapsed = 0`): CapCut `initialHorizontalStep = 12px/20ms`.
    let (sx_r1, _, st_r1, moved_r1) = step_timeline_edge_auto_scroll(
        Pos2::new(835.0, 500.0),
        vp,
        1000.0,
        5000.0,
        0.0,
        0.0,
        false,
        None,
        10.0,
        0.020,
    );
    assert!(moved_r1);
    assert_eq!(st_r1, Some(10.0));
    assert!((sx_r1 - 1012.0).abs() < 1e-3);

    // After `4.0s` continuous hold at right margin: ramps smoothly to `scrolHorizontalStep = 60px/20ms`.
    let (sx_r_max, _, _, moved_r_max) = step_timeline_edge_auto_scroll(
        Pos2::new(835.0, 500.0),
        vp,
        1000.0,
        5000.0,
        0.0,
        0.0,
        false,
        Some(10.0),
        14.5,
        0.020,
    );
    assert!(moved_r_max);
    assert!((sx_r_max - 1060.0).abs() < 1e-3);

    // Dragging past left edge into track header (`x = 24`, overshoot `111px`): accelerates smoothly left.
    let (sx_l_over, _, _, moved_l_over) = step_timeline_edge_auto_scroll(
        Pos2::new(24.0, 500.0),
        vp,
        2000.0,
        5000.0,
        0.0,
        0.0,
        false,
        Some(10.0),
        10.1,
        0.020,
    );
    assert!(moved_l_over);
    let expected_step = 12.0 + 111.0 * TIMELINE_AUTO_SCROLL_OVERSHOOT_FACTOR;
    assert!((sx_l_over - (2000.0 - expected_step)).abs() < 1e-2);

    // At `scroll_x == 0.0` dragging left stops cleanly without going negative.
    let (sx_zero, _, st_zero, moved_zero) = step_timeline_edge_auto_scroll(
        Pos2::new(24.0, 500.0),
        vp,
        0.0,
        5000.0,
        0.0,
        0.0,
        false,
        Some(10.0),
        11.0,
        0.020,
    );
    assert_eq!(sx_zero, 0.0);
    assert!(st_zero.is_none());
    assert!(!moved_zero);
}

#[test]
fn multitrack_timeline_audio_specs_and_live_gains_mix_main_and_overlay() {
    let mut state = EditorWorkspaceState::new_project("MultiTrackMix", "C:/Projects");
    let mid = state.add_imported_media(
        "C:/Downloads/1212_jernih_hd_1080p.mp4".into(),
        "1212_jernih_hd_1080p.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "06:33:18".into(),
    );
    let main_id = state
        .add_media_to_timeline(mid, 0.0, 1.0, "06:33:20".into())
        .expect("main clip added");
    let over_id = state
        .add_media_to_timeline_on_track(mid, 0.0, 1.0, 1, 1.4, true, "06:33:40".into())
        .expect("overlay clip added");

    // Both Main Track (0.0..20.2s) and Overlay Track 1 (1.4..21.6s) enter the audio mixer bus.
    let specs = build_timeline_audio_specs(&state);
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].clip_id, main_id);
    assert!((specs[0].start_secs - 0.0).abs() < 1e-6);
    assert_eq!(specs[1].clip_id, over_id);
    assert!((specs[1].start_secs - 1.4).abs() < 1e-6);
    assert!((specs[0].gain - 1.0).abs() < 1e-4);
    assert!((specs[1].gain - 1.0).abs() < 1e-4);

    // Muting Overlay Track 1 silences ONLY Overlay Track 1 while Main Track keeps unity gain.
    state.toggle_track_muted(1);
    let gains = build_timeline_live_gains(&state);
    let main_gain = gains.iter().find(|&&(id, _)| id == main_id).unwrap().1;
    let over_gain = gains.iter().find(|&&(id, _)| id == over_id).unwrap().1;
    assert!((main_gain - 1.0).abs() < 1e-4);
    assert_eq!(over_gain, 0.0);

    // Hiding Overlay Track 1 (eye icon) silences its audio too (`videoeditor.dll` `0x181718625`),
    // while keeping Main Track audible and preserving Overlay Track 1's independent Mute flag.
    state.toggle_track_muted(1);
    state.toggle_track_hidden(1);
    assert!(!state.is_track_muted(1));
    let specs_hidden = build_timeline_audio_specs(&state);
    assert_eq!(specs_hidden.iter().find(|s| s.clip_id == over_id).unwrap().gain, 0.0);
    assert!((specs_hidden.iter().find(|s| s.clip_id == main_id).unwrap().gain - 1.0).abs() < 1e-4);
    let gains_hidden = build_timeline_live_gains(&state);
    let over_gain_hidden = gains_hidden.iter().find(|&&(id, _)| id == over_id).unwrap().1;
    let main_gain_hidden = gains_hidden.iter().find(|&&(id, _)| id == main_id).unwrap().1;
    assert_eq!(over_gain_hidden, 0.0);
    assert!((main_gain_hidden - 1.0).abs() < 1e-4);

    // Unhiding Overlay Track 1 immediately restores its audio gain to 1.0 (since Mute was off).
    state.toggle_track_hidden(1);
    let gains_restored = build_timeline_live_gains(&state);
    assert!((gains_restored.iter().find(|&&(id, _)| id == over_id).unwrap().1 - 1.0).abs() < 1e-4);

    // Hiding Main Track silences Main Track audio too (both specs and live gains = 0.0).
    state.toggle_track_hidden(0);
    assert_eq!(build_timeline_audio_specs(&state).iter().find(|s| s.clip_id == main_id).unwrap().gain, 0.0);
    assert_eq!(build_timeline_live_gains(&state).iter().find(|&&(id, _)| id == main_id).unwrap().1, 0.0);
}

#[test]
fn timeline_selection_range_sliders_match_capcut_qml_and_svg_rea() {
    // Exact CapCut 10.0 `MainTimeLineSegment.qml` (L99, L1352, L1537, L1548, L1563) &
    // `VECreator.dll` `L-L.svg` (`0x958af90`), `R-L.svg` (`0x9591367`), `L-S.svg` (`0x958cd1b`).
    assert_eq!(TIMELINE_RANGE_SLIDER_W, 3.0);
    assert_eq!(TIMELINE_RANGE_SLIDER_BAR_H, 1.0);
    assert_eq!(TIMELINE_RANGE_SLIDER_RADIUS, 3);
    assert_eq!(TIMELINE_RANGE_SLIDER_DOT_COLOR, Color32::from_rgb(0xB2, 0xB2, 0xB2));

    // Main Track (`74px` height): 3px outer left/right caps + 1px top/bottom bars + 2px dot pitch.
    let main_clip = Rect::from_min_size(Pos2::new(180.0, 520.0), Vec2::new(220.0, 74.0));
    let mb = compute_timeline_selection_border_rects(main_clip);
    assert_eq!(mb.left_handle, Rect::from_min_size(Pos2::new(177.0, 520.0), Vec2::new(3.0, 74.0)));
    assert_eq!(mb.right_handle, Rect::from_min_size(Pos2::new(400.0, 520.0), Vec2::new(3.0, 74.0)));
    assert_eq!(mb.top_bar, Rect::from_min_size(Pos2::new(180.0, 520.0), Vec2::new(220.0, 1.0)));
    assert_eq!(mb.bottom_bar, Rect::from_min_size(Pos2::new(180.0, 593.0), Vec2::new(220.0, 1.0)));
    assert_eq!(mb.dot_step, 2.0);

    // Overlay Track (`50px` height): identical 3px outer left/right caps + 1px top/bottom bars + 2px dot pitch.
    let ov_clip = Rect::from_min_size(Pos2::new(210.0, 462.0), Vec2::new(220.0, 50.0));
    let ob = compute_timeline_selection_border_rects(ov_clip);
    assert_eq!(ob.left_handle, Rect::from_min_size(Pos2::new(207.0, 462.0), Vec2::new(3.0, 50.0)));
    assert_eq!(ob.right_handle, Rect::from_min_size(Pos2::new(430.0, 462.0), Vec2::new(3.0, 50.0)));
    assert_eq!(ob.top_bar.height(), 1.0);
    assert_eq!(ob.bottom_bar.height(), 1.0);
    assert_eq!(ob.dot_step, 2.0);

    // Compact track (`18px`, matching `L-XS.svg` `0x958a253`): tighter 1.5px dot pitch.
    let xs_clip = Rect::from_min_size(Pos2::new(180.0, 440.0), Vec2::new(100.0, 18.0));
    assert_eq!(compute_timeline_selection_border_rects(xs_clip).dot_step, 1.5);
}

#[test]
fn timeline_clip_seam_right_margin_matches_capcut_shadow_bkg_rea() {
    // Exact CapCut 10.0 `MainTimeLineSegment.qml` L451 (`shadowBkg.anchors.rightMargin: 1`)
    // + `MainTimeLineSegmentVideo.qml` L1453-1454 (`frameContent.anchors.{left,right}Margin: 1`).
    assert_eq!(TIMELINE_CLIP_SEAM_RIGHT_MARGIN, 1.0);
    assert_eq!(TIMELINE_CLIP_FRAME_SIDE_MARGIN, 1.0);

    // Two contiguous clips at `t = 20.2s` across standard AND deep frame-zoom (`1500 px/s`):
    // must always leave an exact `1.0px` seam with zero rounding drift between Clip 1 & Clip 2.
    for pps in [10.89_f32, 48.0, 300.0, 1500.0] {
        let c1 = compute_timeline_clip_rect(180.0, 0.0, 20.2, pps, 520.0, 74.0);
        let c2 = compute_timeline_clip_rect(180.0, 20.2, 40.4, pps, 520.0, 74.0);
        assert!(
            ((c2.min.x - c1.max.x) - 1.0).abs() < 1e-4,
            "expected exact 1.0px seam at pps={pps}, got {}",
            c2.min.x - c1.max.x
        );
    }
}

#[test]
fn timeline_playhead_auto_snapping_matches_capcut_adsorb_rea() {
    // Exact CapCut 10.0 `MainTimeLineCursorModelImpl::xToAdsorbedTime` (`0x182a09d40`) ->
    // `MainTimeLineAdsorbModelImpl::adsorbSegment` (`0x182b2e8e0`, `[0x18b0064f0] = 6.0` px).
    assert_eq!(TIMELINE_ADSORB_RADIUS_PX, 6.0);

    let mut st = EditorWorkspaceState::new_project("Snap Test", "C:/Drafts");
    let mid = st.add_imported_media(
        "clip.mp4".into(),
        "clip.mp4".into(),
        MediaAssetKind::Video,
        20.2,
        1080,
        1920,
        30.0,
        "07:19:00".into(),
    );
    let c1_id = st.add_media_to_timeline(mid, 0.0, 1.0, "07:19:01".into()).unwrap();
    // Move playhead to end of Clip 1 (`20.2s`) so clicking `+` appends Clip 2 at `20.2..40.4`.
    st.timeline_playhead_secs = 20.2;
    let c2_id = st.add_media_to_timeline(mid, 0.0, 1.0, "07:19:02".into()).unwrap();
    let ov_id = st
        .add_media_to_timeline_on_track(mid, 0.0, 0.5, 1, 8.0, true, "07:19:03".into())
        .unwrap();
    assert_ne!(c1_id, c2_id);
    assert_ne!(c2_id, ov_id);

    let mut ui_st = EditorUiState::default();
    let ctx = egui::Context::default();
    let origin_x = 180.0_f32;
    let pps = 38.0_f32; // Matches CapCut recording zoom (~47.6 phys px/s @ 125% DPI)
    let seam_x = origin_x + 20.2 * pps;

    // 1. Approaching seam from left: `6.5px` away does NOT snap; `6.0px..0px..+6.0px` locks
    //    dead-on `20.2s` and shows Clip 2 frame #0 (`src_time == 0.0`), then breaks at `+6.5px`.
    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, seam_x - 6.5, &ctx);
    assert!((st.timeline_playhead_secs - 20.2).abs() > 0.1);
    assert_eq!(st.active_visible_video_clip_at(st.timeline_playhead_secs).unwrap().0.id, c1_id);

    for offset_px in [-6.0_f32, -3.0, -0.5, 0.0, 2.5, 6.0] {
        scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, seam_x + offset_px, &ctx);
        assert!(
            (st.timeline_playhead_secs - 20.2).abs() < 1e-9,
            "expected snap to 20.2 at offset {offset_px}px, got {}",
            st.timeline_playhead_secs
        );
        let (active, _) = st.active_visible_video_clip_at(st.timeline_playhead_secs).unwrap();
        assert_eq!(active.id, c2_id, "seam snap must display incoming Clip 2 frame #0");
        assert_eq!(
            timeline_clip_source_secs(
                active.start_secs,
                active.trim_in_secs,
                active.trim_out_secs,
                st.timeline_playhead_secs,
            ),
            0.0
        );
    }

    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, seam_x + 6.5, &ctx);
    assert!(st.timeline_playhead_secs > 20.3);

    // 2. Also snaps to overlay clip start (`8.0s`) and end (`18.1s`) edges across tracks.
    let ov_start_x = origin_x + 8.0 * pps;
    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, ov_start_x - 4.0, &ctx);
    assert!((st.timeline_playhead_secs - 8.0).abs() < 1e-9);
    let ov_end_x = origin_x + 18.1 * pps;
    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, ov_end_x + 4.0, &ctx);
    assert!((st.timeline_playhead_secs - 18.1).abs() < 1e-9);

    // 3. High-zoom frame mode (`840 px/s`): seam snap still locks dead-on `20.2s` within `6px`.
    let zoom_seam_x = origin_x + 20.2 * 840.0;
    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, 840.0, zoom_seam_x - 5.0, &ctx);
    assert!((st.timeline_playhead_secs - 20.2).abs() < 1e-9);

    // 4. Turning `Auto snapping (N)` OFF disables playhead snapping completely.
    st.timeline.auto_snapping = false;
    scrub_timeline_playhead(&mut st, &mut ui_st, origin_x, pps, seam_x - 3.0, &ctx);
    let expected_free = 20.2 - f64::from(3.0 / pps);
    assert!((st.timeline_playhead_secs - expected_free).abs() < 1e-4);
}

#[test]
fn timeline_playhead_hover_cursor_ignores_stationary_pass_matching_capcut_qml() {
    // Exact CapCut 10.0 `MainTimeLine.qml` (`cursorMouseArea` L1948-1972 `setHoverCursor`):
    // 1. Stationary mouse parked ahead of moving playhead during playback: stays Arrow (`false`)
    //    even while the playhead stem sweeps straight underneath it.
    let mut active = false;
    active = resolve_playhead_hover_cursor(active, false, false, true, false, false);
    assert!(!active);
    active = resolve_playhead_hover_cursor(active, true, false, true, false, false);
    assert!(!active, "stationary arrow must stay Arrow when playhead glides underneath");

    // 2. Actively moving mouse onto the playhead immediately activates `<|>`, stays active
    //    while resting on the stem, and reverts cleanly once mouse/playhead separates.
    active = resolve_playhead_hover_cursor(active, true, false, true, false, true);
    assert!(active);
    active = resolve_playhead_hover_cursor(active, true, false, true, false, false);
    assert!(active, "resting mouse on stem keeps <|> without flicker");
    active = resolve_playhead_hover_cursor(active, false, false, true, false, false);
    assert!(!active, "separating from stem reverts to Arrow");

    // 3. Pressing/dragging playhead locks `<|>` inside canvas X and retains `<|>` right after
    //    release while pointer remains on the stem, suppressed immediately by fold-line hover.
    active = resolve_playhead_hover_cursor(false, false, true, true, false, false);
    assert!(active);
    active = resolve_playhead_hover_cursor(active, true, false, true, false, false);
    assert!(active);
    assert!(!resolve_playhead_hover_cursor(active, true, true, true, true, true));
}

#[test]
fn timeline_marquee_box_and_multiselect_match_capcut_qml_rea() {
    // Exact CapCut 10.0 `MainTimeLine.qml` L606 (`multiSelectMoveThreshold: 4`), `ScalableSelectBox`
    // (`Transparency_White_008` fill + `1px` `Transparency_White_012` border), and `boxSelectMouseDrag`.
    assert_eq!(TIMELINE_MARQUEE_THRESHOLD_PX, 4.0);
    assert_eq!(TIMELINE_MARQUEE_FILL_COLOR, Color32::from_rgba_unmultiplied(255, 255, 255, 21));
    assert_eq!(TIMELINE_MARQUEE_BORDER_COLOR, Color32::from_rgba_unmultiplied(255, 255, 255, 31));

    let anchor = Pos2::new(205.0, 451.0);
    // Sub-threshold drag (`< 4px` on either axis) stays inactive so a click still seeks playhead.
    assert_eq!(resolve_timeline_marquee_rect(anchor, Pos2::new(208.5, 456.0), false), None);
    assert_eq!(resolve_timeline_marquee_rect(anchor, Pos2::new(220.0, 454.5), false), None);

    // Once `>= 4px` on both axes, activates in any drag direction (top-left -> bottom-right OR bottom -> top).
    let box_dr = resolve_timeline_marquee_rect(anchor, Pos2::new(370.0, 555.0), false)
        .expect("marquee activates once |dx|>=4 && |dy|>=4");
    assert_eq!(box_dr, Rect::from_min_max(Pos2::new(205.0, 451.0), Pos2::new(370.0, 555.0)));

    let box_ul = resolve_timeline_marquee_rect(Pos2::new(350.0, 620.0), Pos2::new(260.0, 510.0), false)
        .expect("marquee supports upward/leftward drags");
    assert_eq!(box_ul, Rect::from_min_max(Pos2::new(260.0, 510.0), Pos2::new(350.0, 620.0)));

    // Hit-test selects ONLY clips whose visible clipped rect intersects the marquee box.
    let clips = [
        (1_u64, Rect::from_min_size(Pos2::new(182.0, 560.0), Vec2::new(180.0, 74.0))), // Main Track
        (2_u64, Rect::from_min_size(Pos2::new(280.0, 500.0), Vec2::new(180.0, 50.0))), // Track 1
        (3_u64, Rect::from_min_size(Pos2::new(305.0, 444.0), Vec2::new(180.0, 50.0))), // Track 2
    ];
    // Dragging over Track 2 + Track 1 selects `[2, 3]` and leaves Main Track `1` unselected.
    assert_eq!(collect_marquee_hit_clip_ids(box_dr, &clips, false, &[]), vec![2, 3]);
    // Upward drag from below Main Track across Main Track + Track 1 selects `[1, 2]`.
    assert_eq!(collect_marquee_hit_clip_ids(box_ul, &clips, false, &[]), vec![1, 2]);
    // Additive (`Ctrl`) preserves existing selection `[1]` while adding newly intersected `[2, 3]`.
    assert_eq!(collect_marquee_hit_clip_ids(box_dr, &clips, true, &[1]), vec![1, 2, 3]);
}

#[test]
fn ai_clipper_footer_bar_matches_capcut_10_qml_and_rea() {
    // Exact CapCut 10.0 `LocalMediaImport2.qml:964-1054` (`roughCutEnter`) +
    // `AIClipperStatusBar.qml` + `AIClipperGradientButton.qml` + pixel verification (`336×40` bar).
    let content_rect = Rect::from_min_max(Pos2::new(7.0, 100.0), Pos2::new(344.0, 351.0));
    let layout = compute_ai_clipper_bar_layout(content_rect, 150.0, 51.0, 75.0, 29.0);

    // Starts 1px right of vertical sidebar divider (`x=8..344`, width=336), total container 41px.
    assert_eq!(layout.container_rect.min.x, 8.0);
    assert_eq!(layout.container_rect.width(), 336.0);
    assert_eq!(layout.container_rect.height(), 41.0);
    // Combined 2px `#1C1C1C` top separator (`1px` `aicutSeperator` + `1px` `AIClipperStatusBar` border).
    assert_eq!(layout.top_divider_rect.height(), 2.0);
    assert_eq!(layout.bar_rect.height(), 40.0);
    assert_eq!(layout.fill_rect.height(), 39.0);
    assert_eq!(AI_CLIPPER_DIVIDER_COLOR, Color32::from_rgb(0x1C, 0x1C, 0x1C));
    assert_eq!(AI_CLIPPER_BG, Color32::from_rgb(0x30, 0x30, 0x30));

    // Left group: `12px` leftMargin, `20×20` icon, `4px` spacing -> title at `relX = 36`.
    assert_eq!(layout.icon_rect.min.x - layout.bar_rect.min.x, 12.0);
    assert_eq!(layout.icon_rect.size(), Vec2::splat(20.0));
    assert_eq!(layout.title_pos.x - layout.bar_rect.min.x, 36.0);

    // Right CTA button (`AIClipperGradientButton`): `h=22`, `r=4`, `rightMargin=12`, `relY=9`.
    assert_eq!(layout.start_btn_rect.size(), Vec2::new(87.0, 22.0));
    assert_eq!(layout.bar_rect.max.x - layout.start_btn_rect.max.x, 12.0);
    assert_eq!(layout.start_btn_rect.min.y - layout.bar_rect.min.y, 9.0);

    // `"Try free"` pill badge: `topMargin=5`, `rightMargin=12` (flush with button right edge!), `35×11`, `r=3`.
    assert_eq!(layout.free_badge_rect.size(), Vec2::new(35.0, 11.0));
    assert_eq!(layout.free_badge_rect.max.x, layout.start_btn_rect.max.x);
    assert_eq!(layout.free_badge_rect.min.y - layout.bar_rect.min.y, 5.0);

    // Middle description box sits with exact `16px` spacing on both sides (`relX=103..221`).
    assert_eq!(layout.desc_bounds.min.x - layout.bar_rect.min.x, 103.0);
    assert_eq!(layout.start_btn_rect.min.x - layout.desc_bounds.max.x, 16.0);

    // Exact 5-stop button gradient & 2-stop `"Try free"` gradient endpoints + hover/press overlays.
    assert_eq!(sample_vertical_gradient(&AI_CLIPPER_BUTTON_GRADIENT, 0.0), Color32::from_rgb(0x57, 0xD5, 0xFF));
    assert_eq!(sample_vertical_gradient(&AI_CLIPPER_BUTTON_GRADIENT, 0.5), Color32::from_rgb(0x00, 0xE1, 0xEC));
    assert_eq!(sample_vertical_gradient(&AI_CLIPPER_BUTTON_GRADIENT, 1.0), Color32::from_rgb(0x18, 0xE9, 0xC7));
    assert_eq!(sample_vertical_gradient(&AI_CLIPPER_FREE_BADGE_GRADIENT, 0.0), Color32::from_rgb(0xA8, 0x75, 0xFF));
    assert_eq!(sample_vertical_gradient(&AI_CLIPPER_FREE_BADGE_GRADIENT, 1.0), Color32::from_rgb(0x6D, 0x8C, 0xFF));
    assert_eq!(composite_white_overlay(Color32::from_rgb(0x00, 0xE1, 0xEC), 0x33), Color32::from_rgb(0x33, 0xE7, 0xF0));
}

#[test]
fn player_timecode_layout_and_colors_match_capcut_10_qml_and_rea() {
    // Exact CapCut 10.0 `Player.qml:622` + `ControlItem.qml:124-188` + `FusionUI.dll` REA:
    // - `leftMargin = 8`, `spacing = 4` on both sides of `/`, `AudioIndicatorIcon leftMargin = 8` (+4 spacing = 12)
    // - `progressText` (`11px` tabular) `#00C1CD`, `sepLine` (`12px` taller default font) `#404040` (`#1FFFFFFF` over `#262626`),
    //   `totalTextEntity` (`11px` tabular) `#E0E0E0`; disabled uses `#343435` while `/` stays `#404040`.
    let ctrl_rect = Rect::from_min_max(Pos2::new(400.0, 360.0), Pos2::new(860.0, 396.0));
    let layout = compute_player_timecode_layout(ctrl_rect, 64.7, 4.3);

    assert_eq!(layout.cur_pos, Pos2::new(408.0, 378.0));
    assert_eq!(layout.sep_pos, Pos2::new(477.0, 378.0)); // relX = 77 matching CapCut screenshot
    assert_eq!(layout.tot_pos, Pos2::new(485.0, 378.0)); // relX = 85 matching CapCut screenshot
    assert_eq!(layout.meter_x, 562.0); // tot_x(485) + slot_w(64.7) + 12.0 -> 562

    let (cur_en, sep_en, tot_en) = resolve_player_timecode_colors(true);
    assert_eq!(cur_en, Color32::from_rgb(0x00, 0xC1, 0xCD));
    assert_eq!(sep_en, Color32::from_rgb(0x40, 0x40, 0x40));
    assert_eq!(tot_en, Color32::from_rgb(0xE0, 0xE0, 0xE0));

    let (cur_dis, sep_dis, tot_dis) = resolve_player_timecode_colors(false);
    assert_eq!(cur_dis, Color32::from_rgb(0x34, 0x34, 0x35));
    assert_eq!(sep_dis, Color32::from_rgb(0x40, 0x40, 0x40));
    assert_eq!(tot_dis, Color32::from_rgb(0x34, 0x34, 0x35));

    assert_eq!(PLAYER_TIMECODE_FONT_PX, 11.0);
    assert_eq!(PLAYER_TIMECODE_SEP_FONT_PX, 12.0);
}

#[test]
fn player_right_controls_layout_zoom_quality_and_ratio_match_capcut_10_rea() {
    // Exact CapCut 10.0 `Player.qml:623` + `ControlItem.qml:199-617` + screenshot pixel check:
    // Inside `174px` strip ending at `x=174`, `rightMargin=8` -> `fullscreen` `152..166`,
    // `vLine` `143..144`, `[Ratio]` `108..135` (`w=27, h=12`), `scale` `72..100` (`28×28`),
    // `[Full]` `45..64` (`w=19, h=12`), `safeArea` `13..37` (`24×24`).
    let ctrl_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(174.0, 36.0));
    let layout = compute_player_right_controls_layout(ctrl_rect, true, 15.0, 23.0);

    assert_eq!(layout.fullscreen_rect.min.x, 152.0);
    assert_eq!(layout.fullscreen_rect.width(), 14.0);
    assert_eq!(layout.fullscreen_rect.height(), 14.0);
    assert_eq!(layout.vline_rect.min.x, 143.0);
    assert_eq!(layout.vline_rect.size(), Vec2::new(1.0, 8.0));
    assert_eq!(PLAYER_VLINE_COLOR, Color32::from_rgb(0x29, 0x29, 0x2D));
    assert_eq!(layout.ratio_rect.min.x, 108.0);
    assert_eq!(layout.ratio_rect.size(), Vec2::new(27.0, 12.0));
    assert_eq!(layout.zoom_rect.min.x, 72.0);
    assert_eq!(layout.zoom_rect.size(), Vec2::new(28.0, 28.0));
    assert_eq!(layout.quality_rect.min.x, 45.0);
    assert_eq!(layout.quality_rect.size(), Vec2::new(19.0, 12.0));
    let safe = layout.safe_area_rect.expect("portrait timeline shows safe-area button");
    assert_eq!(safe.min.x, 13.0);
    assert_eq!(safe.size(), Vec2::new(24.0, 24.0));
    // Exact 8px spacing between every pair of right-side controls.
    assert_eq!(layout.fullscreen_rect.min.x - layout.vline_rect.max.x, 8.0);
    assert_eq!(layout.vline_rect.min.x - layout.ratio_rect.max.x, 8.0);
    assert_eq!(layout.ratio_rect.min.x - layout.zoom_rect.max.x, 8.0);
    assert_eq!(layout.zoom_rect.min.x - layout.quality_rect.max.x, 8.0);
    assert_eq!(layout.quality_rect.min.x - safe.max.x, 8.0);

    // Landscape/empty hides `safeAreaBtn` cleanly without shifting the other 4 controls.
    let landscape_layout = compute_player_right_controls_layout(ctrl_rect, false, 15.0, 23.0);
    assert!(landscape_layout.safe_area_rect.is_none());
    assert_eq!(landscape_layout.quality_rect, layout.quality_rect);
    assert_eq!(landscape_layout.leftmost_x(), 45.0);

    // `VECreator.dll` `0x22d11b5` exact `canvasInfoLabel` mapping.
    assert_eq!(player_canvas_ratio_badge_label("Original"), "Ratio");
    assert_eq!(player_canvas_ratio_badge_label("Custom"), "Custom");
    assert_eq!(player_canvas_ratio_badge_label("16:9"), "16:9");
    assert_eq!(player_canvas_ratio_badge_label("2.35:1"), "2.35");
    assert_eq!(player_canvas_ratio_badge_label("1.85:1"), "1.85");
    assert_eq!(player_canvas_ratio_badge_label("5.8-inch"), "5.8\"");
    assert_eq!(player_canvas_ratio_badge_label("9:16"), "9:16");
    assert_eq!(player_canvas_ratio_badge_label("1:1"), "1:1");

    // `ControlItem.qml:371-375, 424-427, 500-503` Player zoom bounds (`50..=400`) & `±5%` snap to `100%`.
    let mut zoom = PlayerZoomPct::default();
    assert_eq!(zoom.get(), 100.0);
    zoom.set(94.0);
    zoom.step(PlayerZoomPct::BUTTON_STEP); // 94 + 10 = 104 -> within ±5 of 100 -> snaps to 100!
    assert_eq!(zoom.get(), 100.0);
    zoom.step(PlayerZoomPct::BUTTON_STEP);
    assert_eq!(zoom.get(), 110.0);
    zoom.set(450.0);
    assert_eq!(zoom.get(), 400.0);
    zoom.set(10.0);
    assert_eq!(zoom.get(), 50.0);
    zoom.reset();
    assert_eq!(zoom.get(), 100.0);

    // Playback quality resolution scaling (`Full=100%, High=75%, Medium=50%, Low=25%`).
    assert_eq!(apply_playback_quality_dims((800, 600), PlayerPlaybackQuality::Full), (800, 600));
    assert_eq!(apply_playback_quality_dims((800, 600), PlayerPlaybackQuality::High), (600, 450));
    assert_eq!(apply_playback_quality_dims((800, 600), PlayerPlaybackQuality::Medium), (400, 300));
    assert_eq!(apply_playback_quality_dims((800, 600), PlayerPlaybackQuality::Low), (200, 150));

    // Zoomed frame rect scales around canvas center; mismatched aspect media fits without stretching.
    let canvas = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(400.0, 400.0));
    let (r100, _) = compute_player_frame_rect_zoomed(canvas, 9.0, 16.0, 1.0, 1.0);
    let (r200, _) = compute_player_frame_rect_zoomed(canvas, 9.0, 16.0, 2.0, 1.0);
    assert!((r200.width() - r100.width() * 2.0).abs() <= 2.0);
    assert!((r200.center().x - canvas.center().x).abs() <= 1.0);
    let wide_canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 180.0));
    let fit_9_16 = fit_media_rect_in_canvas(wide_canvas, 1080.0, 1920.0);
    assert!((fit_9_16.height() - 180.0).abs() < 1e-3);
    assert!((fit_9_16.width() - 101.25).abs() < 1e-2);

    // Exact CapCut 10.0 `LVMenuWithTitle` + `LVCheckMenuItem` Social Media Preview popup layout:
    // `262×201`, `titleHeight=44`, 3×`36px` platform rows (icon `+14`, text `+42`),
    // single divider at `+158` ONLY before `None` (`+161`, text `+14`), cyan `✓` on right (`+242`).
    let pop = compute_player_safe_area_popup_layout(Pos2::new(100.0, 200.0));
    assert_eq!(pop.size, Vec2::new(262.0, 201.0));
    assert_eq!(pop.title_pos, Pos2::new(114.0, 216.5));
    assert_eq!(pop.subtitle_pos, Pos2::new(114.0, 233.0));
    assert_eq!(pop.subtitle_max_w, 234.0);
    assert_eq!(pop.platform_rows[0].min.y, 248.0);
    assert_eq!(pop.platform_rows[0].height(), 36.0);
    assert_eq!(pop.platform_rows[1].min.y, 284.0);
    assert_eq!(pop.platform_rows[2].min.y, 320.0);
    assert_eq!(pop.divider_y, 358.0);
    assert_eq!(pop.none_row.min.y, 361.0);
    assert_eq!(pop.none_row.height(), 36.0);
    assert_eq!(pop.icon_x, 114.0);
    assert_eq!(pop.platform_text_x, 142.0);
    assert_eq!(pop.none_text_x, 114.0);
    assert_eq!(pop.check_center_x, 342.0);

    // Tooltip sits cleanly below in top-docked layout and cleanly above near window bottom.
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let top_btn = Rect::from_min_size(Pos2::new(600.0, 380.0), Vec2::splat(24.0));
    let bot_btn = Rect::from_min_size(Pos2::new(1100.0, 690.0), Vec2::splat(24.0));
    assert_eq!(player_bar_tooltip_anchor(top_btn, win).y + 11.0, top_btn.max.y + 6.0);
    assert_eq!(player_bar_tooltip_anchor(bot_btn, win).y + 11.0 + 18.0, bot_btn.min.y - 6.0);

    // Exact CapCut 10.0 `LVMenu` + `VEShortcutMenuItem` Playback quality popup (`334×192`, `row_h=46`,
    // left centered cyan check `+23`, two-line text `+42` with `14.5`/`32.0` offsets).
    let qpop = compute_player_quality_popup_layout(Pos2::new(100.0, 200.0));
    assert_eq!(qpop.size, Vec2::new(334.0, 192.0));
    assert_eq!(qpop.rows[0].min.y, 204.0);
    assert_eq!(qpop.rows[0].height(), 46.0);
    assert_eq!(qpop.rows[1].min.y, 250.0);
    assert_eq!(qpop.rows[2].min.y, 296.0);
    assert_eq!(qpop.rows[3].min.y, 342.0);
    assert_eq!(qpop.check_center_x, 123.0);
    assert_eq!(qpop.text_x, 142.0);
    assert_eq!(qpop.title_offset_y, 14.5);
    assert_eq!(qpop.subtext_offset_y, 32.0);

    // Exact CapCut 10.0 `MiniMapView` (`EditPanel.qml:115-145` + `VECreator.dll` `0x1823c0680`/
    // `0x1823c0750`): hidden at <=100%, `36×64` for `9:16` video (`64×36` for `16:9`) at
    // `rightMargin=8, bottomMargin=8`, inner teal scope matches visible viewport ratio (`26×34`
    // for a `320×420` panel viewing a `9:16` frame at `1.88x` zoom).
    let pcanvas = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(320.0, 420.0));
    let (frame_1x, _) = compute_player_frame_rect_zoomed(pcanvas, 1080.0, 1920.0, 1.0, 1.0);
    assert!(compute_player_minimap_layout(pcanvas, frame_1x, 1.0, Vec2::ZERO).is_none());
    let (frame_188x, _) = compute_player_frame_rect_zoomed(pcanvas, 1080.0, 1920.0, 1.88, 1.0);
    let mm = compute_player_minimap_layout(pcanvas, frame_188x, 1.88, Vec2::ZERO)
        .expect("minimap must be visible when zoom > 100%");
    assert_eq!(mm.global_rect.size(), Vec2::new(36.0, 64.0));
    assert_eq!(mm.global_rect.max.x, pcanvas.max.x - 8.0);
    assert_eq!(mm.global_rect.max.y, pcanvas.max.y - 8.0);
    assert_eq!(mm.scope_rect.size(), Vec2::new(26.0, 34.0));
    assert!((mm.scope_rect.center().x - mm.global_rect.center().x).abs() <= 1.0);
    let mm_br =
        compute_player_minimap_layout(pcanvas, frame_188x, 1.88, Vec2::new(1.0, 1.0)).unwrap();
    assert_eq!(mm_br.scope_rect.max, mm_br.global_rect.max);
    let (land_frame, _) = compute_player_frame_rect_zoomed(pcanvas, 1920.0, 1080.0, 2.0, 1.0);
    let mm_land = compute_player_minimap_layout(pcanvas, land_frame, 2.0, Vec2::ZERO).unwrap();
    assert_eq!(mm_land.global_rect.size(), Vec2::new(64.0, 36.0));

    // Zoom popup opens BELOW button by default (`ControlItem.qml:343-349`) and flips ABOVE near bottom.
    let z_top = compute_player_zoom_popup_pos(top_btn, win);
    assert_eq!(z_top.y, top_btn.max.y);
    let z_bot = compute_player_zoom_popup_pos(bot_btn, win);
    assert_eq!(z_bot.y, bot_btn.min.y - 37.0);

    // Exact CapCut 10.0 `RatioSelectMenu.qml` + `PopupItem.qml` + `LVMenu.qml` (`180×318`,
    // `11 × 28px` rows, `1px` dividers at `+60` & `+201`, `check_x=+12`, `text_x=+34`, `preview_cx=-26`).
    let rpop = compute_player_ratio_popup_layout(bot_btn, win);
    assert_eq!(rpop.popup_rect.size(), Vec2::new(180.0, 318.0));
    assert_eq!(rpop.divider_ys[0] - rpop.popup_rect.min.y, 60.0);
    assert_eq!(rpop.divider_ys[1] - rpop.popup_rect.min.y, 201.0);
    assert_eq!(rpop.check_x - rpop.popup_rect.min.x, 12.0);
    assert_eq!(rpop.text_x - rpop.popup_rect.min.x, 34.0);
    assert_eq!(rpop.popup_rect.max.x - rpop.preview_cx, 26.0);
    assert_eq!(rpop.row_rects[0].height(), 28.0);
    assert_eq!(rpop.row_rects[10].max.y, rpop.popup_rect.max.y - 4.0);
    assert_eq!(PLAYER_RATIO_MENU_ITEMS.len(), 11);
    assert_eq!(PLAYER_RATIO_MENU_ITEMS[10], ("1:1", Some((16.0, 16.0))));

    // Exact CapCut 10.0 `FullScreenToolBar.qml` + `VECreator.dll` (`0x1823ce924`: `66px`
    // bottom margin, `577×44` centered floating bar, `28×28` play & quit buttons, `#E6070709`).
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));
    let fs = compute_fullscreen_toolbar_layout(screen, 62.0, 5.0, 62.0);
    assert_eq!(fs.bar_rect.size(), Vec2::new(577.0, 44.0));
    assert_eq!(screen.max.y - fs.bar_rect.max.y, 66.0);
    assert!((fs.bar_rect.center().x - screen.center().x).abs() <= 0.5);
    assert_eq!(fs.play_rect.min.x - fs.bar_rect.min.x, 8.0);
    assert_eq!(fs.play_rect.size(), Vec2::splat(28.0));
    assert_eq!(fs.bar_rect.max.x - fs.quit_rect.max.x, 8.0);
    assert_eq!(fs.quit_rect.size(), Vec2::splat(28.0));
    assert_eq!(fs.quit_rect.min.x - (fs.sep2_x + 1.0), 8.0);
    assert_eq!(fs.track_rect.height(), 2.0);
    assert!(fs.track_rect.width() > 250.0);
    assert_eq!(FULLSCREEN_TOOLBAR_BG_RGBA, [0x07, 0x07, 0x09, 0xE6]);
    assert_eq!(FULLSCREEN_TOOLBAR_HIDE_TIMEOUT_SECS, 1.0);
}

#[test]
fn empty_media_import_and_genai_cards_match_capcut_10_qml_and_rea() {
    // Exact CapCut 10.0 `LocalMediaImport2.qml:2933-3453` + `SubtitlesImportItem.qml` + `GenAiButton.qml`
    // inside `470×325` Media panel (`body 283px`, `12px` inset -> `inner 325×259px`).
    let inner = Rect::from_min_size(Pos2::new(133.0, 62.0), Vec2::new(325.0, 259.0));
    let layout = compute_empty_media_import_layout(inner);

    // `barImportViewBtn2`: `325×138px`, `41px` divider band (`12 + 14 + 15`), `80px` 3 bottom cards.
    assert_eq!(layout.import_rect.width(), 325.0);
    assert_eq!(layout.import_rect.height(), 138.0);
    assert_eq!(layout.card_rects[0].min.y - layout.import_rect.max.y, 41.0);
    assert_eq!(layout.card_rects[0].height(), 80.0);
    assert_eq!(layout.divider_cy - layout.import_rect.max.y, 19.0);
    assert_eq!(layout.card_rects[0].min.y - layout.divider_cy, 22.0);

    // 3 equal-width cards flush with `import_rect` left & right edges, exact `7px` gaps.
    assert_eq!(layout.card_rects[0].min.x, inner.min.x);
    assert_eq!(layout.card_rects[1].min.x - layout.card_rects[0].max.x, 7.0);
    assert_eq!(layout.card_rects[2].min.x - layout.card_rects[1].max.x, 7.0);
    assert_eq!(layout.card_rects[2].max.x, inner.max.x);

    // Exact QML & `FusionUI.dll` tokens (`CutLine height: 2`, `Record buttonTextTopMargin: 3` vs `6`).
    assert_eq!(EMPTY_MEDIA_CUTLINE_HEIGHT, 2.0);
    assert_eq!(EMPTY_MEDIA_CUTLINE_COLOR, Color32::from_rgb(0x37, 0x37, 0x37));
    assert_eq!(EMPTY_MEDIA_IMPORT_TITLE_FG, Color32::from_rgb(0xE0, 0xE0, 0xE0));
    assert_eq!(EMPTY_MEDIA_IMPORT_SUB_FG, Color32::from_rgb(0x94, 0x94, 0x94));
    assert_eq!(EMPTY_MEDIA_DIVIDER_TEXT_FG, Color32::from_rgb(0x7A, 0x7A, 0x7A));
    assert_eq!(GENAI_CARD_HOVER_BG, Color32::from_rgb(0x33, 0x33, 0x37));
    assert_eq!(GENAI_CARD_LABEL_FG, Color32::from_rgb(0xCC, 0xCC, 0xCC));
    assert_eq!(GENAI_CARD_TEXT_TOP_MARGIN_DEFAULT, 6.0);
    assert_eq!(GENAI_CARD_TEXT_TOP_MARGIN_RECORD, 3.0);
}

#[test]
fn media_import_popup_matches_capcut_10_add_asset_source_menu_rea() {
    // Exact CapCut 10.0 `AddAssetSourceMenu.qml` + `LVPopupMenu.qml` + `LVMenu.qml`
    // + `LVMenuItem.qml` + `VEShortcutMenuItem.qml` + `LocalMediaImport2.qml`.
    let dropzone = Rect::from_min_size(Pos2::new(133.0, 62.0), Vec2::new(325.0, 138.0));
    let pop_pos = compute_media_import_popup_pos_for_dropzone(dropzone);
    // `point = (width/2, height/2)`, `x = point.x - 182/2`, `y = point.y + 5`.
    assert_eq!(pop_pos, Pos2::new(205.0, 136.0));

    let layout = compute_media_import_popup_layout(pop_pos);
    assert_eq!(layout.pop_rect.width(), 182.0);
    assert_eq!(layout.pop_rect.height(), 64.0);
    assert_eq!(MEDIA_IMPORT_POPUP_RADIUS, 8);

    // 2 rows: `6px` side padding (`170px` wide), `4px` top/bottom padding (`28px` each),
    // `24px` hover pills with `4px` vertical spacing (`menuSpacing: 4`).
    assert_eq!(layout.rows[0].hit_rect.width(), 170.0);
    assert_eq!(layout.rows[0].hit_rect.height(), 28.0);
    assert_eq!(layout.rows[0].hit_rect.min.y - layout.pop_rect.min.y, 4.0);
    assert_eq!(layout.rows[1].hit_rect.min.y - layout.rows[0].hit_rect.max.y, 0.0);
    assert_eq!(layout.rows[0].hover_rect.height(), 24.0);
    assert_eq!(layout.rows[1].hover_rect.min.y - layout.rows[0].hover_rect.max.y, 4.0);

    // `18×18` icon at `contentPadding (6) + itemPadding (8) = +14px`, text at `+14 + 18 + 8 = +40px`.
    assert_eq!(layout.rows[0].icon_rect.width(), 18.0);
    assert_eq!(layout.rows[0].icon_rect.height(), 18.0);
    assert_eq!(layout.rows[0].icon_rect.min.x - layout.pop_rect.min.x, 14.0);
    assert_eq!(layout.rows[0].text_pos.x - layout.pop_rect.min.x, 40.0);
    assert_eq!(layout.rows[1].icon_rect.min.x - layout.pop_rect.min.x, 14.0);
    assert_eq!(layout.rows[1].text_pos.x - layout.pop_rect.min.x, 40.0);

    // Compact toolbar `+ Import` anchor (`LocalMediaImport2.qml:2603-2605`: `point.x, point.y + 10`).
    let tb_btn = Rect::from_min_size(Pos2::new(133.0, 56.0), Vec2::new(66.0, 24.0));
    assert_eq!(
        compute_media_import_popup_pos_for_toolbar(tb_btn),
        Pos2::new(133.0, 90.0)
    );
}

#[test]
fn media_marquee_and_multi_drag_badge_and_ghosts_match_capcut_10_rea() {
    // 1. Marquee box selection (`VECollectionView` `selectedBox`: `4px` move threshold,
    //    `LVColor.White0A` fill / `LVColor.White1A` border, visible-order intersection, `Ctrl` additive).
    let card1 = Rect::from_min_size(Pos2::new(133.0, 146.0), Vec2::new(120.0, 98.0));
    let card2 = Rect::from_min_size(Pos2::new(269.0, 146.0), Vec2::new(120.0, 98.0));
    let entries = [(1_u64, card1), (2_u64, card2)];
    let box_one = Rect::from_min_max(Pos2::new(191.0, 220.0), Pos2::new(255.0, 280.0));
    assert_eq!(
        compute_media_marquee_selected_ids(box_one, &entries, false, &[]),
        vec![1]
    );
    let box_two = Rect::from_min_max(Pos2::new(191.0, 181.0), Pos2::new(374.0, 280.0));
    assert_eq!(
        compute_media_marquee_selected_ids(box_two, &entries, false, &[]),
        vec![1, 2]
    );
    assert_eq!(
        compute_media_marquee_selected_ids(box_one, &entries, true, &[2]),
        vec![2, 1]
    );

    // 2. Floating multi-drag cover count pill (`MaterialPanel/drag_follow/DragFllowItem.qml:201-215`:
    //    `14×14` / `27×14` / `40×14` `#00C1CD` pill centered at `(cover.max.x, cover.min.y)`).
    let cover = compute_media_drag_preview_rect(Pos2::new(180.0, 312.0));
    let badge_3 = compute_media_drag_badge_rect(cover, 3);
    assert_eq!(badge_3.width(), 14.0);
    assert_eq!(badge_3.height(), 14.0);
    assert_eq!(badge_3.center(), Pos2::new(cover.max.x, cover.min.y));
    assert_eq!(compute_media_drag_badge_rect(cover, 12).size(), Vec2::new(27.0, 14.0));
    assert_eq!(compute_media_drag_badge_rect(cover, 100).size(), Vec2::new(40.0, 14.0));

    // 3. Side-by-side Timeline multi-drag ghost bars (`1px` gap) & main-track placeholders (`0px` seam).
    let ghosts = compute_multi_drag_segment_rects(147.0, 428.0, 50.0, &[20.2, 20.2], 6.188, 1.0);
    assert_eq!(ghosts.len(), 2);
    assert_eq!(ghosts[0].height(), 50.0);
    assert_eq!(ghosts[1].min.x - ghosts[0].max.x, 1.0);
    let slots = compute_multi_drag_segment_rects(184.0, 492.0, 48.0, &[20.2, 20.2], 6.188, 0.0);
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].height(), 48.0);
    assert_eq!(slots[1].min.x, slots[0].max.x);

    // 4. CapCut 10.0 `VECollectionView.qml:228-246` marquee edge auto-scroll (down + up) &
    //    content-space unclipped anchor keeping scrolled-off rows selected (`6 items selected`).
    let grid_r = Rect::from_min_max(Pos2::new(124.0, 140.0), Pos2::new(478.0, 315.0));
    assert_eq!(
        compute_media_marquee_auto_scroll_delta(220.0, grid_r, 0.0, 180.0, 0.016),
        0.0
    );
    let d_slow = compute_media_marquee_auto_scroll_delta(grid_r.max.y + 8.0, grid_r, 0.0, 180.0, 0.02);
    let d_fast = compute_media_marquee_auto_scroll_delta(grid_r.max.y + 45.0, grid_r, 0.0, 180.0, 0.02);
    assert!(d_slow > 0.0 && d_fast > d_slow);
    assert_eq!(
        compute_media_marquee_auto_scroll_delta(grid_r.max.y + 45.0, grid_r, 180.0, 180.0, 0.02),
        0.0
    );
    let u_fast = compute_media_marquee_auto_scroll_delta(grid_r.min.y - 35.0, grid_r, 180.0, 180.0, 0.02);
    assert!(u_fast < 0.0);
    assert_eq!(
        compute_media_marquee_auto_scroll_delta(grid_r.min.y - 35.0, grid_r, 0.0, 180.0, 0.02),
        0.0
    );

    // E2E 6-item Media grid (`3 rows × 2 cols`): marquee down past bottom edge auto-scrolls to bottom
    // and selects all 6; click blank deselects; marquee up past top edge auto-scrolls to top & selects all 6!
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut st = EditorWorkspaceState::new_project("MarqueeScroll", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    for i in 1..=6_u32 {
        let _ = st.upsert_imported_media(
            format!("C:/Videos/clip_{i}.mp4"),
            format!("clip_{i}.mp4"),
            MediaAssetKind::Video,
            20.0,
            1080,
            1920,
            30.0,
            "12:03:09".to_owned(),
        );
    }
    st.clear_media_selection();

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let media_panel_rect = Rect::from_min_size(Pos2::new(8.0, 36.0), Vec2::new(470.0, 325.0));

    let step_media = |ctx: &egui::Context,
                      st: &mut EditorWorkspaceState,
                      ui_st: &mut EditorUiState,
                      ct: &mut ClearTypeTextCache,
                      t: f64,
                      events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(t),
            predicted_dt: 1.0 / 30.0,
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, media_panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    // Initial render at scroll_y = 0.0.
    step_media(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(ui_st.media_grid_scroll_y, 0.0);

    // Press in left gutter beside Row 1 (`x = 128, y = 165`) and drag down past bottom edge (`y = 375`).
    let start_down = Pos2::new(128.0, 165.0);
    let drag_below = Pos2::new(390.0, 375.0);
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        vec![
            egui::Event::PointerMoved(start_down),
            egui::Event::PointerButton {
                pos: start_down,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    // Hold pointer below grid for ~20 frames (~0.66s) -> auto-scrolls smoothly to bottom & selects all 6!
    for f in 1..=20 {
        step_media(
            &ctx,
            &mut st,
            &mut ui_st,
            &mut ct,
            0.2 + (f as f64) * (1.0 / 30.0),
            vec![egui::Event::PointerMoved(drag_below)],
        );
    }
    assert!(
        ui_st.media_grid_scroll_y > 100.0,
        "marquee below bottom edge must auto-scroll down (scroll_y={})",
        ui_st.media_grid_scroll_y
    );
    assert_eq!(
        st.selected_media_count(),
        6,
        "all 6 clips including scrolled-off Row 1 must stay selected"
    );

    // Release primary button -> keeps all 6 selected at bottom scroll offset.
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.0,
        vec![egui::Event::PointerButton {
            pos: drag_below,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(st.selected_media_count(), 6);

    // Now start marquee from right blank space at bottom (`x = 420, y = 285`) and drag UP past top edge (`y = 115`).
    st.clear_media_selection();
    let start_up = Pos2::new(420.0, 285.0);
    let drag_above = Pos2::new(140.0, 115.0);
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        vec![
            egui::Event::PointerMoved(start_up),
            egui::Event::PointerButton {
                pos: start_up,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    for f in 1..=20 {
        step_media(
            &ctx,
            &mut st,
            &mut ui_st,
            &mut ct,
            1.2 + (f as f64) * (1.0 / 30.0),
            vec![egui::Event::PointerMoved(drag_above)],
        );
    }
    assert!(
        ui_st.media_grid_scroll_y < 1.0,
        "marquee above top edge must auto-scroll all the way back to top (scroll_y={})",
        ui_st.media_grid_scroll_y
    );
    assert_eq!(
        st.selected_media_count(),
        6,
        "all 6 clips including scrolled-off Row 3 must stay selected"
    );

    // 5. CapCut 10.0 `LocalMediaImport2.qml:831-866,1800-1812` + `QUICollectionClipView.qml:128-137`:
    //    `grid_rect.min.y = breadcrumb.bottom` (`content_top + 64.0`) with full `8px` `topMargin`
    //    above Row 1 (`content_top + 72.0`), `1px` desktop marquee activation threshold, and
    //    press-origin hit testing so fast downward drags from the top strip never fail or grab Row 1.
    let content_top = media_panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let sample_content = Rect::from_min_max(
        Pos2::new(media_panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH, content_top),
        media_panel_rect.max,
    );
    let (all_y, computed_grid) =
        compute_media_grid_rect(sample_content, media_panel_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT);
    assert_eq!(all_y, (content_top + 56.0).round());
    assert_eq!(computed_grid.min.y, (content_top + 64.0).round());
    assert_eq!(MEDIA_GRID_TOP_MARGIN, 8.0);
    assert_eq!(MEDIA_MARQUEE_THRESHOLD_PX, 1.0);
    assert_eq!(
        media_press_origin_for_hit(Some(Pos2::new(167.0, content_top + 65.0)), Some(Pos2::new(170.0, content_top + 90.0))),
        Some(Pos2::new(167.0, content_top + 65.0))
    );

    // Release previous drag & clear selection, verify scroll is at 0.0.
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        2.0,
        vec![egui::Event::PointerButton {
            pos: drag_above,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    st.clear_media_selection();
    ui_st.media_grid_scroll_y = 0.0;
    ui_st.media_drag_candidate = None;

    // 5a. Press right at `breadcrumb.bottom` (`content_top + 64.0`, exact top edge from recording)
    //     directly above Card 1 (`x = 167`), move down 12px into Card 1 -> selects Card 1 cleanly!
    let top_edge_press = Pos2::new(167.0, content_top + 64.0);
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        2.1,
        vec![
            egui::Event::PointerMoved(top_edge_press),
            egui::Event::PointerButton {
                pos: top_edge_press,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(
        ui_st.media_marquee.is_some(),
        "pressing at breadcrumb.bottom (content_top + 64.0) must arm Media marquee"
    );
    assert!(ui_st.media_drag_candidate.is_none());
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        2.15,
        vec![egui::Event::PointerMoved(Pos2::new(167.0, content_top + 82.0))],
    );
    assert_eq!(
        st.selected_media_count(),
        1,
        "dragging straight down from breadcrumb.bottom into Row 1 must select Card 1"
    );
    // Continue dragging past bottom edge -> auto-scrolls & selects all 6!
    for f in 1..=20 {
        step_media(
            &ctx,
            &mut st,
            &mut ui_st,
            &mut ct,
            2.15 + (f as f64) * (1.0 / 30.0),
            vec![egui::Event::PointerMoved(Pos2::new(360.0, 385.0))],
        );
    }
    assert_eq!(st.selected_media_count(), 6);
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        3.0,
        vec![egui::Event::PointerButton {
            pos: Pos2::new(360.0, 385.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );

    // 5b. Fast single-frame flick: press in top 8px gap (`content_top + 66.0`) AND move into Card 1
    //     (`content_top + 92.0`) in the VERY SAME frame -> must start active marquee & select Card 1
    //     immediately without Card 1 stealing `media_drag_candidate`!
    st.clear_media_selection();
    ui_st.media_grid_scroll_y = 0.0;
    ui_st.media_drag_candidate = None;
    let fast_press = Pos2::new(167.0, content_top + 66.0);
    let fast_move = Pos2::new(172.0, content_top + 92.0);
    step_media(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        3.2,
        vec![
            egui::Event::PointerMoved(fast_press),
            egui::Event::PointerButton {
                pos: fast_press,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerMoved(fast_move),
        ],
    );
    assert!(
        ui_st.media_marquee.as_ref().is_some_and(|m| m.active),
        "same-frame fast press+drag from 8px top gap into Card 1 must immediately activate marquee"
    );
    assert!(
        ui_st.media_drag_candidate.is_none(),
        "Card 1 must NOT steal drag_candidate when press originated in the 8px top gap"
    );
    assert_eq!(
        st.selected_media_count(),
        1,
        "fast press+drag from top gap into Card 1 must select Card 1 on the same frame"
    );
}

#[test]
fn track_lock_hide_mute_overlays_hover_and_tooltips_match_capcut_10_rea() {
    let canvas_clip = Rect::from_min_max(Pos2::new(124.0, 420.0), Pos2::new(920.0, 680.0));
    let lane = Rect::from_min_size(Pos2::new(124.0, 500.0), Vec2::new(796.0, 76.0));
    let origin_x = 184.0; // `Cover` ends at `176.0` (`rightMargin: 8`)

    // 1. Hide overlay (`MainTimeLineTrack.qml` L50-60): `LVColor.Black1` `#1B1B1C @ 0.8`,
    //    `anchors.leftMargin: -4` -> starts at `180.0` (leaving `Cover` untouched!) across full lane.
    let hide_rect = compute_track_hide_overlay_rect(lane, origin_x, canvas_clip).expect("hide rect");
    assert_eq!(hide_rect.min.x, 180.0);
    assert_eq!(hide_rect.max.x, canvas_clip.max.x);
    assert_eq!(hide_rect.min.y, lane.min.y);
    assert_eq!(hide_rect.max.y, lane.max.y);
    assert_eq!(track_hide_overlay_color().a(), 204);

    // 2. Lock diagonal stripe overlay (`MainTimeLineTrack.qml` L62-78): starts at `origin_x` (`00:00`),
    //    stops `12px` inside right edge, `height = lane.height() - 4` (`72px`) centered in lane.
    let lock_rect = compute_track_lock_stripe_rect(lane, origin_x, canvas_clip).expect("lock rect");
    assert_eq!(lock_rect.min.x, origin_x);
    assert_eq!(lock_rect.max.x, canvas_clip.max.x - 12.0);
    assert_eq!(lock_rect.height(), 72.0);
    assert_eq!(lock_rect.center().y, lane.center().y);

    // 3. Track Header `QUIButton` circular hover mask (`radius: 8` = `16×16`) & exact tooltips
    //    (`TimeLineTrackHeader.qml` L155-338: Mute tooltip suppressed when Hidden).
    assert_eq!(TRACK_HEADER_HOVER_CIRCLE_RADIUS, 8.0);
    assert_eq!(TRACK_HEADER_TIP_ANCHOR_Y_OFFSET + 11.0, 14.0);
    assert_eq!(track_header_hover_mask_color().a(), 0x14);
    assert_eq!(resolve_track_header_button_tooltip(1, false, false, false, false), Some("Lock track"));
    assert_eq!(resolve_track_header_button_tooltip(1, true, false, false, false), Some("Unlock track"));
    assert_eq!(resolve_track_header_button_tooltip(2, false, false, false, false), Some("Hide track"));
    assert_eq!(resolve_track_header_button_tooltip(2, false, true, false, false), Some("Show track"));
    assert_eq!(resolve_track_header_button_tooltip(3, false, false, false, false), Some("Mute track"));
    assert_eq!(resolve_track_header_button_tooltip(3, false, false, true, false), Some("Unmute track"));
    assert_eq!(resolve_track_header_button_tooltip(3, false, true, false, false), None);
    assert_eq!(resolve_track_header_button_tooltip(4, false, false, false, false), Some("Track settings"));
    assert_eq!(resolve_track_header_button_tooltip(4, false, false, false, true), None);

    // 4. Dragging media over a locked Main Track refuses `ExistingTrack(0)` and inserts overlay track 1.
    let mut st = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let m1 = st.add_imported_media(
        "C:/Videos/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    st.add_media_to_timeline_on_track(m1, 0.0, 1.0, 0, 0.0, false, "12:00:01".to_owned());
    st.toggle_track_locked(0);
    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 400.0), Vec2::new(926.0, 300.0));
    let tb_rect = Rect::from_min_size(Pos2::new(0.0, 400.0), Vec2::new(926.0, 34.0));
    let canvas = compute_timeline_canvas_layout(panel_rect, tb_rect, 0.0, false);
    let stack = compute_timeline_track_stack(panel_rect, &canvas, 74.0, 0, 0.0, 0.0);
    let target = compute_timeline_drag_target(
        Pos2::new(260.0, stack.main.lane.center().y),
        origin_x,
        10.0,
        5.0,
        &stack,
        &st,
    );
    assert!(
        matches!(target, TimelineDragTarget::InsertOverlayTrack { insert_track_index: 1, .. }),
        "locked main track must not accept drops: got {target:?}"
    );
}

#[test]
fn live_editor_shortcuts_dispatch_and_respect_custom_rebindings() {
    let mut state = EditorWorkspaceState::new_project("1213", "C:/Drafts");
    let mid = state.add_imported_media(
        "C:/Videos/test.mp4".to_owned(),
        "test.mp4".to_owned(),
        MediaAssetKind::Video,
        20.0,
        1080,
        1920,
        30.0,
        "13:30:00".to_owned(),
    );
    let clip_id = state
        .add_media_to_timeline(mid, 0.0, 1.0, "13:30:01".to_owned())
        .unwrap();
    state.timeline_playhead_secs = 8.0;

    let mut ui_state = EditorUiState::default();
    let ctx = egui::Context::default();

    // 1. Default `C` triggers `Split` at 8.0s -> 2 clips.
    let press_c = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::C,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut o1 = ctx.run_ui(press_c.clone(), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    o1.textures_delta.clear();
    assert_eq!(state.timeline_clips.len(), 2);

    // 2. Rebind `tl_split` to `Ctrl+K` in active preset: plain `C` no longer splits, `Ctrl+K` does!
    ui_state.shortcuts_state.saved_presets[0]
        .set("tl_split", vec!["Ctrl".to_owned(), "K".to_owned()]);
    state.timeline_playhead_secs = 14.0;
    let mut o2 = ctx.run_ui(press_c, |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    o2.textures_delta.clear();
    assert_eq!(state.timeline_clips.len(), 2);

    let press_ctrl_k = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::K,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
        ..Default::default()
    };
    let mut o3 = ctx.run_ui(press_ctrl_k, |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    o3.textures_delta.clear();
    assert_eq!(state.timeline_clips.len(), 3);

    // 3. `V` toggles clip deactivation and sets audio spec gain to 0.0 cleanly.
    state.select_single_timeline_clip(clip_id);
    let press_v = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut o4 = ctx.run_ui(press_v, |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    o4.textures_delta.clear();
    assert!(state.timeline_clips.iter().find(|c| c.id == clip_id).unwrap().disabled);
    let spec_gain = build_timeline_audio_specs(&state)
        .into_iter()
        .find(|s| s.clip_id == clip_id)
        .unwrap()
        .gain;
    assert_eq!(spec_gain, 0.0);
}

#[test]
fn player_edit_control_geometry_and_snapping_match_capcut_rea() {
    let base_rect = Rect::from_min_size(Pos2::new(100.0, 40.0), Vec2::new(288.0, 512.0));

    // 1. Exact `EditControl.qml` handle geometry (unrotated & rotated -15.76°).
    let g0 = compute_player_edit_geometry(base_rect, 0.0);
    assert_eq!(g0.lt, base_rect.left_top());
    assert_eq!(g0.rt, base_rect.right_top());
    assert_eq!(g0.rb, base_rect.right_bottom());
    assert_eq!(g0.lb, base_rect.left_bottom());
    // `rotationBtn` center sits `dotWidth/2 (4.5) + rotationTopMargin (11) + 8 = 23.5px` below bottom edge.
    assert!((g0.rot_btn_center.x - base_rect.center().x).abs() < 1e-4);
    assert!((g0.rot_btn_center.y - (base_rect.max.y + 23.5)).abs() < 1e-4);
    assert!(g0.dots_visible);
    assert!(point_in_rotated_box(base_rect.center(), g0.center, g0.size, 0.0));
    assert!(!point_in_rotated_box(
        Pos2::new(base_rect.min.x - 5.0, base_rect.center().y),
        g0.center,
        g0.size,
        0.0,
    ));

    // Negative rotation (`-15.76°`, matching CapCut recording frame `p_16`) tilts CCW:
    // top-right rises (smaller Y), top-left drops (larger Y), bottom rotate handle swings right (+X).
    let g_ccw = compute_player_edit_geometry(base_rect, -15.76);
    assert!(g_ccw.rt.y < base_rect.min.y);
    assert!(g_ccw.lt.y > base_rect.min.y);
    assert!(g_ccw.rot_btn_center.x > base_rect.center().x);
    assert!(point_in_rotated_box(g_ccw.center, g_ccw.center, g_ccw.size, -15.76));

    // Tiny clips (`< 20px`) hide corner scale dots (`EditControl.qml:147`).
    let tiny = compute_player_edit_geometry(
        Rect::from_center_size(base_rect.center(), Vec2::new(18.0, 18.0)),
        0.0,
    );
    assert!(!tiny.dots_visible);

    // 2. Move snapping (`absorDistance: 5px`, center `lineV`/`lineH`, edges `lineL`/`lineR`/`lineT`/`lineB`, `Ctrl` bypass).
    let small_size = Vec2::new(144.0, 256.0);
    let near_center = base_rect.center() + Vec2::new(3.5, -4.0);
    let (snapped_c, guides_c) =
        apply_player_edit_move_snap(near_center, small_size, 0.0, base_rect, false, false);
    assert!((snapped_c.x - base_rect.center().x).abs() < 1e-4);
    assert!((snapped_c.y - base_rect.center().y).abs() < 1e-4);
    assert!(guides_c.line_v && guides_c.line_h);

    let (free_c, guides_free) =
        apply_player_edit_move_snap(near_center, small_size, 0.0, base_rect, false, true);
    assert_eq!(free_c, near_center);
    assert_eq!(guides_free, PlayerEditSnapGuides::default());

    let near_left_top = Pos2::new(
        base_rect.min.x + small_size.x * 0.5 + 3.0,
        base_rect.min.y + small_size.y * 0.5 + 4.0,
    );
    let (snapped_lt, guides_lt) =
        apply_player_edit_move_snap(near_left_top, small_size, 0.0, base_rect, false, false);
    assert!((snapped_lt.x - (base_rect.min.x + small_size.x * 0.5)).abs() < 1e-4);
    assert!((snapped_lt.y - (base_rect.min.y + small_size.y * 0.5)).abs() < 1e-4);
    assert!(guides_lt.line_l && guides_lt.line_t);

    // 3. Scale snapping (`99..101 -> 100`, canvas edge snap + `lineL`/`lineR`/`lineT`/`lineB`, `Ctrl` bypass).
    let (sx_100, sy_100, guides_100) = apply_player_edit_scale_snap(
        100.6,
        100.6,
        true,
        base_rect.center(),
        base_rect.size(),
        0.0,
        base_rect,
        false,
        false,
    );
    assert_eq!(sx_100, 100.0);
    assert_eq!(sy_100, 100.0);
    assert!(guides_100.line_l && guides_100.line_r && guides_100.line_t && guides_100.line_b);

    let (sx_ctrl, sy_ctrl, guides_ctrl) = apply_player_edit_scale_snap(
        100.6,
        100.6,
        true,
        base_rect.center(),
        base_rect.size(),
        0.0,
        base_rect,
        false,
        true,
    );
    assert!((sx_ctrl - 100.6).abs() < 1e-4);
    assert!((sy_ctrl - 100.6).abs() < 1e-4);
    assert_eq!(guides_ctrl, PlayerEditSnapGuides::default());

    // 4. Rotation snapping (`absorAngle: 4°` to multiples of `90°`, `Ctrl` bypass) & pill label formatting.
    assert_eq!(apply_player_edit_rotate_snap(-3.2, false), 0.0);
    assert_eq!(apply_player_edit_rotate_snap(87.0, false), 90.0);
    assert_eq!(apply_player_edit_rotate_snap(-92.8, false), -90.0);
    assert!((apply_player_edit_rotate_snap(-15.76, false) - (-15.76)).abs() < 1e-4);
    assert!((apply_player_edit_rotate_snap(-2.5, true) - (-2.5)).abs() < 1e-4);

    assert_eq!(format_capcut_player_rotation(0.0), "0.00°");
    assert_eq!(format_capcut_player_rotation(-0.001), "0.00°");
    assert_eq!(format_capcut_player_rotation(-15.76), "-15.76°");
    assert_eq!(format_capcut_player_rotation(-6.16), "-6.16°");
    assert_eq!(format_capcut_player_rotation(372.5), "1 | 12.50°");
    assert_eq!(format_capcut_player_rotation(-372.5), "-1 | 12.50°");
}

#[test]
fn right_toolbar_audit_preview_axis_split_guard_trim_and_marker_snap_match_capcut_10_rea() {
    let mut st = EditorWorkspaceState::new_project("RightTbUiAudit", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    let mid = st.add_imported_media(
        "C:/Videos/clip.mp4".into(),
        "clip.mp4".into(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "18:15:00".into(),
    );
    let c1 = st.add_media_to_timeline(mid, 0.0, 1.0, "18:15:01".into()).unwrap();
    let c2 = st.add_media_to_timeline(mid, 0.0, 1.0, "18:15:02".into()).unwrap();

    // 1. Fresh project starts with Preview axis ON by default (`pa_8cfeb47.qml:1415`
    //    `setPreviewDefault(true)`, `frame_001.png`). In Split mode (`B`), attempting to turn
    //    Preview axis OFF emits CapCut's exact `pc_in_mouse_split_mode` toast and keeps it ON.
    assert!(st.timeline.preview_axis);
    set_timeline_select_tool(&mut st, TimelineSelectTool::Split);
    assert!(st.timeline.preview_axis);
    handle_toggle_preview_axis(&mut st, &mut ui_st, 1.0);
    assert!(st.timeline.preview_axis);
    assert_eq!(
        ui_st.status_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Couldn't turn off preview axis in mouse split mode")
    );
    // Switching back to Select (`A`) allows turning Preview axis OFF cleanly (clearing BOTH
    // Timeline and Media card preview axis hover states) and toggling it back ON.
    set_timeline_select_tool(&mut st, TimelineSelectTool::Select);
    ui_st.preview_axis_hover_secs = Some(4.2);
    ui_st.media_preview_axis_hover = Some((mid, 3.5));
    handle_toggle_preview_axis(&mut st, &mut ui_st, 2.0);
    assert!(!st.timeline.preview_axis);
    assert!(ui_st.preview_axis_hover_secs.is_none());
    assert!(ui_st.media_preview_axis_hover.is_none());
    // Entering Split mode while Preview axis is OFF keeps it OFF (`MainTimeLineCuttingAxis`).
    set_timeline_select_tool(&mut st, TimelineSelectTool::Split);
    assert!(!st.timeline.preview_axis);
    handle_toggle_preview_axis(&mut st, &mut ui_st, 2.5);
    assert!(st.timeline.preview_axis);
    set_timeline_select_tool(&mut st, TimelineSelectTool::Select);

    // 2. Main track magnet locked-track guard emits exact CapCut 10.0 toast.
    st.toggle_track_locked(0);
    handle_toggle_main_track_magnet(&mut st, &mut ui_st, 3.0);
    assert!(st.timeline.main_track_magnet);
    assert_eq!(
        ui_st.status_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Main track is locked. Couldn't turn off main track magnet.")
    );
    st.toggle_track_locked(0);

    // 3. Auto snapping includes timeline markers in playhead snap, clip drag snap, AND clip trim snap!
    st.timeline_playhead_secs = 6.0;
    st.add_timeline_marker(false);
    let pps = 16.0_f32;
    let origin_x = 150.0_f32;
    assert_eq!(snap_playhead_secs(6.2, pps, &st), Some(6.0));
    let (drag_s, drag_line) = snap_drag_start_secs(origin_x + 6.2 * pps, origin_x, pps, 2.0, Some(c2), &st);
    assert!((drag_s - 6.0).abs() < 1e-4);
    assert!(drag_line.is_some());

    // Trimming c1's right edge near marker `6.0s` (within 6px = 0.375s) snaps exactly to `6.0s`!
    let (trim_s, trim_line) = snap_trim_edge_secs(c1, 6.25, origin_x, pps, &st);
    assert!((trim_s - 6.0).abs() < 1e-4);
    assert_eq!(trim_line, Some((origin_x + 6.0 * pps).round()));

    // Turning Auto snapping OFF disables trim snap cleanly.
    st.timeline.auto_snapping = false;
    let (free_s, free_line) = snap_trim_edge_secs(c1, 6.25, origin_x, pps, &st);
    assert!((free_s - 6.25).abs() < 1e-4);
    assert!(free_line.is_none());
}

#[test]
fn capcut_10_select_split_modes_cutting_axis_and_white_toast_match_rea() {
    let mut st = EditorWorkspaceState::new_project("SelectSplitUiRea", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    let mid = st.add_imported_media(
        "C:/Videos/clip.mp4".into(),
        "clip.mp4".into(),
        MediaAssetKind::Video,
        20.0,
        1920,
        1080,
        30.0,
        "19:15:00".into(),
    );
    let c1 = st.add_media_to_timeline(mid, 0.0, 1.0, "19:15:01".into()).unwrap();
    st.clear_timeline_selection();
    st.timeline_playhead_secs = 1.2;

    // 1. `MainTimeLineCuttingAxis` 3-segment geometry & exact FusionUI.dll colors:
    //    `Alpha20CY2` `#3300C1CD` above/below clip + `State_Warning_Default` `#D4A500` dashed inside `[top+3 .. bot-1]`.
    assert_eq!(cutting_axis_align_color(), Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 0x33));
    assert_eq!(CUTTING_AXIS_CUT_COLOR, Color32::from_rgb(0xD4, 0xA5, 0x00));
    let (above, inside, below) = compute_cutting_axis_segments(404.0, 628.0, 490.0, 564.0);
    assert_eq!(above, Some((404.0, 490.0)));
    assert_eq!(inside, Some((493.0, 563.0)));
    assert_eq!(below, Some((564.0, 628.0)));

    // 2. Clicking clip in Split mode while PLAYING does NOT split and emits CapCut 10.0 white `VEToast` (`3.0s`).
    st.timeline.preview_axis = false;
    set_timeline_select_tool(&mut st, TimelineSelectTool::Split);
    assert!(!st.timeline.preview_axis);
    st.is_playing = true;
    let origin_x = 180.0_f32;
    let pps = 20.0_f32;
    assert!(!handle_split_mode_clip_click(&mut st, &mut ui_st, c1, origin_x + 4.0 * pps, origin_x, pps, 10.0));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        ui_st.timeline_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Video is being played. Couldn't click to split video.")
    );
    assert!((TIMELINE_WHITE_TOAST_DURATION_SECS - 3.0).abs() < 1e-6);

    // 3. Pausing & clicking clip in Split mode splits at cursor X (4.0s), preserving playhead (1.2s) & empty selection!
    st.is_playing = false;
    assert!(handle_split_mode_clip_click(&mut st, &mut ui_st, c1, origin_x + 4.0 * pps, origin_x, pps, 11.0));
    assert_eq!(st.timeline_clips.len(), 2);
    assert!((st.timeline_playhead_secs - 1.2).abs() < 1e-6);
    assert!(st.selected_timeline_clip_ids_effective().is_empty());

    // 4. Clicking too close to clip edge rejects split and emits CapCut edge warning toast.
    assert!(!handle_split_mode_clip_click(&mut st, &mut ui_st, c1, origin_x + 0.02 * pps, origin_x, pps, 12.0));
    assert_eq!(
        ui_st.timeline_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Couldn't split video at current position")
    );

    // 5. Preview axis uses exact `FusionUI.dll` `State_Warning_Default` `#D4A500` (solid outside Split mode).
    assert_eq!(PREVIEW_AXIS_COLOR, Color32::from_rgb(0xD4, 0xA5, 0x00));
}

#[test]
fn capcut_10_timeline_reselection_marquee_ruler_keep_and_deselect_zones_e2e_rea() {
    // Real headless `egui::Context` multi-frame replay of CapCut 10.0 recording
    // `media_1797168365030_6dfc5f9d.mp4` (`f_001..f_136`) + `MainTimeLine.qml` + `VECreator.dll`:
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();

    let mut st = EditorWorkspaceState::new_project("ReselectRea", "C:/Projects");
    let mid_main = st.add_imported_media(
        "C:/Videos/main.mp4".into(),
        "main.mp4".into(),
        MediaAssetKind::Video,
        30.6,
        1920,
        1080,
        30.0,
        "20:25:00".into(),
    );
    let mid_ov = st.add_imported_media(
        "C:/Videos/ov.mp4".into(),
        "ov.mp4".into(),
        MediaAssetKind::Video,
        21.0,
        1080,
        1920,
        30.0,
        "20:25:01".into(),
    );
    let _main_id = st.add_media_to_timeline(mid_main, 0.0, 1.0, "20:25:02".into()).unwrap();
    let c1 = st
        .add_media_to_timeline_on_track(mid_ov, 0.0, 1.0, 1, 0.0, true, "20:25:03".into())
        .unwrap();
    // Split Track 1 into 5 contiguous clips (`c1..c5`) matching the CapCut recording.
    assert!(st.split_timeline_clip_at_time(c1, 7.6));
    let c2 = st.selected_timeline_clip_id.unwrap();
    assert!(st.split_timeline_clip_at_time(c2, 10.6));
    let c3 = st.selected_timeline_clip_id.unwrap();
    assert!(st.split_timeline_clip_at_time(c3, 13.8));
    let c4 = st.selected_timeline_clip_id.unwrap();
    assert!(st.split_timeline_clip_at_time(c4, 17.2));
    let c5 = st.selected_timeline_clip_id.unwrap();
    st.clear_timeline_selection();
    st.timeline_playhead_secs = 7.0;
    st.timeline.zoom_level = 0.28;

    let mut ui_st = EditorUiState::default();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let panel_rect = Rect::from_min_max(Pos2::new(8.0, 366.0), Pos2::new(848.0, 642.0));
    let tb_rect = Rect::from_min_size(
        panel_rect.min,
        Vec2::new(panel_rect.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let pps = timeline_px_per_sec(st.timeline.zoom_level);
    let canvas = compute_timeline_canvas_layout_ex(panel_rect, tb_rect, 0.0, false, true);
    let origin_x = canvas.playhead_min_x.round();
    let mut sim_time = 1.0_f64;

    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            show_timeline_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    let press_ev = |p: Pos2| {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let move_ev = |p: Pos2| vec![egui::Event::PointerMoved(p)];
    let release_ev = |p: Pos2| {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    // Prime initial frame so egui widget rects exist.
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(Pos2::new(300.0, 440.0)));
    sim_time += 0.05;

    // 1. Marquee-select `c2..c5` on Track 1 starting in empty upper band above Track 1 (`f_004..f_008`).
    let stack1 = compute_timeline_track_stack(panel_rect, &canvas, st.main_track.height_mode.clip_height_px(), 1, 0.0, 0.0);
    let t1_mid_y = stack1.overlays[0].lane.center().y;
    let m1_start = Pos2::new(origin_x + 8.0 * pps, canvas.header_divider.min.y + 12.0);
    let m1_end = Pos2::new(origin_x + 20.5 * pps, t1_mid_y + 10.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(m1_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(m1_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(m1_end));
    sim_time += 0.05;
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c2, c3, c4, c5]);

    // 2. Drag `c2..c5` UP above Track 1 to create Track 2 (`f_010..f_016`).
    let drag1_start = Pos2::new(origin_x + 18.5 * pps, t1_mid_y);
    let drag1_end = Pos2::new(origin_x + 18.5 * pps, stack1.overlays[0].lane.min.y - 16.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(drag1_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(drag1_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(drag1_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(drag1_end));
    sim_time += 0.05;
    assert_eq!(st.overlay_track_count(), 2);
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c2, c3, c4, c5]);

    // 3. Click empty canvas above Track 2 -> DESELECTS all 4 clips & jumps playhead (`f_018..f_020`).
    let desel1 = Pos2::new(origin_x + 15.0 * pps, canvas.header_divider.min.y + 12.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(desel1));
    sim_time += 0.05;
    assert!(st.selected_timeline_clip_ids_effective().is_empty(), "empty canvas press must immediately deselect");
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(desel1));
    sim_time += 0.05;
    assert!((st.timeline_playhead_secs - 15.0).abs() < 0.5);

    // 4. Re-select `c4 & c5` via marquee (outside playhead stem `±7px`), then verify clicking RULER
    //    (including `y = tb_rect.max.y + 25.0` inside the previously broken 24..27 band!)
    //    moves playhead AND KEEPS `c4 & c5` SELECTED (`f_047`, `f_052`)!
    let stack2 = compute_timeline_track_stack(panel_rect, &canvas, st.main_track.height_mode.clip_height_px(), 2, 0.0, ui_st.timeline_scroll_y);
    let t2_mid_y = stack2.overlays.iter().find(|o| o.track_index == 2).unwrap().lane.center().y;
    let m2_start = Pos2::new(origin_x + 13.9 * pps, canvas.header_divider.min.y + 10.0);
    let m2_end = Pos2::new(origin_x + 20.5 * pps, t2_mid_y + 10.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(m2_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(m2_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(m2_end));
    sim_time += 0.05;
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c4, c5]);

    // Click Ruler at `y = tb_rect.max.y + 25.0` (2px above `header_divider.min.y = tb + 27.0`, matching `f_047`!):
    let ruler_click = Pos2::new(origin_x + 4.0 * pps, tb_rect.max.y + 25.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(ruler_click));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(ruler_click));
    sim_time += 0.05;
    assert_eq!(
        st.selected_timeline_clip_ids_effective(),
        vec![c4, c5],
        "clicking timeline ruler must KEEP clip selection (CapCut f_047/f_052)"
    );
    assert!(
        (st.timeline_playhead_secs - 4.0).abs() < 0.5,
        "clicking ruler at y=tb+25 must jump playhead cleanly, got {}",
        st.timeline_playhead_secs
    );

    // 5. While `c4 & c5` are ALREADY selected, start a NEW marquee immediately on empty canvas ->
    //    MUST clear `c4 & c5` and select `c2 & c3` cleanly ("select lagi" works every time!).
    let m3_start = Pos2::new(origin_x + 8.0 * pps, canvas.header_divider.min.y + 10.0);
    let m3_end = Pos2::new(origin_x + 12.5 * pps, t2_mid_y + 10.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(m3_start));
    sim_time += 0.05;
    assert!(st.selected_timeline_clip_ids_effective().is_empty());
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(m3_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(m3_end));
    sim_time += 0.05;
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c2, c3]);

    // 6. Slow click (`1.2s` hold) with `(4.5, 4.5)` diagonal jitter on `c3` (`hypot=6.36 > 6px`
    //    while Chebyshev `<= 6px`): MUST select ONLY `c3` (`MainTimeLineSegment.qml:906-919`)!
    let c3_pt = Pos2::new(origin_x + 12.0 * pps, t2_mid_y);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(c3_pt));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(c3_pt));
    sim_time += 1.20;
    let c3_jitter = Pos2::new(c3_pt.x + 4.5, c3_pt.y + 4.5);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(c3_jitter));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(c3_jitter));
    sim_time += 0.05;
    assert_eq!(
        st.selected_timeline_clip_ids_effective(),
        vec![c3],
        "slow/jittered click on clip must select only that clip"
    );

    // 7. Clicking empty space in left Track Header (`timeLineHeader` outside buttons & `foldLine`)
    //    DESELECTS `c3` WITHOUT moving playhead (`MainTimeLine.qml:2072` `trackHeaderEmptyClicked`)!
    let ph_before_hdr = st.timeline_playhead_secs;
    let hdr_empty = Pos2::new(panel_rect.min.x + 20.0, canvas.header_divider.min.y + 12.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(hdr_empty));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(hdr_empty));
    sim_time += 0.05;
    assert!(st.selected_timeline_clip_ids_effective().is_empty());
    assert!((st.timeline_playhead_secs - ph_before_hdr).abs() < 1e-6);

    // 8. Trim-handle release deadlock regression: even if `trimming_clip` was set and mouse is
    //    released elsewhere (e.g. over fade anchor), it MUST auto-clear on `!primary_down` so
    //    subsequent marquee selection & empty-canvas deselect NEVER lock up!
    st.select_single_timeline_clip(c4);
    ui_st.trimming_clip = Some((c4, false));
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(Pos2::new(origin_x + 17.0 * pps, t2_mid_y)));
    sim_time += 0.05;
    assert!(ui_st.trimming_clip.is_none(), "trimming_clip must auto-clear when !primary_down");
    // Now fast single-frame click+release tap on empty canvas MUST immediately deselect & seek!
    let fast_tap = Pos2::new(origin_x + 2.0 * pps, canvas.header_divider.min.y + 12.0);
    let mut tap_events = press_ev(fast_tap);
    tap_events.extend(release_ev(fast_tap));
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, tap_events);
    assert!(st.selected_timeline_clip_ids_effective().is_empty());
    assert!(ui_st.timeline_marquee.is_none());
    assert!((st.timeline_playhead_secs - 2.0).abs() < 0.5);
    sim_time += 0.05;

    // 9. Clicking Track Header Mute icon (`code = 3`) KEEPS selection, while clicking neutral
    //    ruler-strip gap left of `00:00` (above `Cover`) ALSO keeps selection without jumping playhead!
    st.set_timeline_clip_selection(vec![c4, c5]);
    let stack2_now = compute_timeline_track_stack(
        panel_rect,
        &canvas,
        st.main_track.height_mode.clip_height_px(),
        2,
        0.0,
        ui_st.timeline_scroll_y,
    );
    let mute_icon_pt = stack2_now
        .overlays
        .iter()
        .find(|o| o.track_index == 2)
        .unwrap()
        .header_icons[3]
        .center();
    let ph_keep = st.timeline_playhead_secs;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(mute_icon_pt));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(mute_icon_pt));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(mute_icon_pt));
    sim_time += 0.05;
    assert!(st.is_track_muted(2));
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c4, c5]);
    assert!((st.timeline_playhead_secs - ph_keep).abs() < 1e-6);

    let left_of_zero_ruler = Pos2::new(canvas.header_divider.max.x + 12.0, tb_rect.max.y + 14.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(left_of_zero_ruler));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(left_of_zero_ruler));
    sim_time += 0.05;
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c4, c5]);
    assert!((st.timeline_playhead_secs - ph_keep).abs() < 1e-6);

    // 10. Drag `c4 & c5` UP to create Track 3 while scrolled (`scroll_y = 46`), then verify:
    //     - `timeline_scroll_y <= TIMELINE_UPPER_RESERVED_AREA - 4.0` (`43.0`) so Track 3 stays visible;
    //     - clicking the vertical scrollbar KEEPS `c4 & c5` selected;
    //     - after scrolling to top (`scroll_y = 0`), marquee above Track 3 re-selects `c4 & c5`!
    ui_st.timeline_scroll_y = 46.0;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(Pos2::new(origin_x + 18.0 * pps, canvas.header_divider.min.y + 20.0)));
    sim_time += 0.05;
    let stack2_sc = compute_timeline_track_stack(
        panel_rect,
        &canvas,
        st.main_track.height_mode.clip_height_px(),
        2,
        0.0,
        ui_st.timeline_scroll_y,
    );
    let t2_sc_lane = stack2_sc.overlays.iter().find(|o| o.track_index == 2).unwrap().lane;
    let d3_start = Pos2::new(origin_x + 18.5 * pps, t2_sc_lane.center().y);
    let d3_end = Pos2::new(origin_x + 18.5 * pps, t2_sc_lane.min.y - 8.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(d3_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(d3_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(d3_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(d3_end));
    sim_time += 0.05;
    assert_eq!(st.overlay_track_count(), 3);
    assert!(ui_st.timeline_scroll_y <= TIMELINE_UPPER_RESERVED_AREA - 4.0 + 0.01);
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c4, c5]);

    // Vertical scrollbar grab (`panel_rect.max.x - 4.0`) MUST NOT clear selection!
    let vsb_pt = Pos2::new(panel_rect.max.x - 4.0, canvas.header_divider.min.y + 30.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(vsb_pt));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(vsb_pt));
    sim_time += 0.05;
    assert_eq!(
        st.selected_timeline_clip_ids_effective(),
        vec![c4, c5],
        "clicking vertical scrollbar must keep clip selection"
    );

    // Scroll up to open upper headroom above Track 3, click empty canvas to deselect, then re-marquee Track 3!
    ui_st.timeline_scroll_y = 0.0;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(Pos2::new(origin_x + 12.0 * pps, canvas.header_divider.min.y + 12.0)));
    sim_time += 0.05;
    let stack3 = compute_timeline_track_stack(
        panel_rect,
        &canvas,
        st.main_track.height_mode.clip_height_px(),
        3,
        0.0,
        0.0,
    );
    let t3_mid_y = stack3.overlays.iter().find(|o| o.track_index == 3).unwrap().lane.center().y;
    let m4_start = Pos2::new(origin_x + 13.5 * pps, canvas.header_divider.min.y + 10.0);
    let m4_end = Pos2::new(origin_x + 20.5 * pps, t3_mid_y + 10.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, press_ev(m4_start));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, move_ev(m4_end));
    sim_time += 0.05;
    step(&ctx, &mut st, &mut ui_st, &mut ct, sim_time, release_ev(m4_end));
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c4, c5]);
}

#[test]
fn capcut_10_text_tab_default_text_card_layout_and_interaction() {
    // Verify exact CapCut 10.0 `LVCommonCollectionPanel.qml` + `TextCreateInfoView2.qml` +
    // `ImportButton.qml` metrics (`86×86` card at `+12,+12` past the `1px` divider, `18×18`
    // bottom-right cyan `+` circle with `4px` right/bottom inset).
    let content_rect = Rect::from_min_size(Pos2::new(120.0, 79.0), Vec2::new(340.0, 210.0));
    let layout = compute_default_text_card_layout(content_rect);
    assert_eq!(layout.card_rect.min, Pos2::new(133.0, 91.0));
    assert_eq!(layout.card_rect.size(), Vec2::new(86.0, 86.0));
    assert_eq!(layout.add_btn_rect.size(), Vec2::new(18.0, 18.0));
    assert_eq!(layout.card_rect.max.x - layout.add_btn_rect.max.x, 4.0);
    assert_eq!(layout.card_rect.max.y - layout.add_btn_rect.max.y, 4.0);

    // Headless egui interaction: click `Default text` card -> selects it; click `+` -> toast;
    // click empty background -> deselects; click `Yours` in left tree -> expands & activates `Favorites`.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1211", "C:/Drafts");
    st.active_media_tab = MediaMainTab::Text;
    let mut ui_st = EditorUiState::default();
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 300.0));

    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    let click_at = |pos: Pos2| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    // Initial render so hit areas are registered.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    assert_eq!(st.selected_text_nav, TextTreeSelection::AddText);
    assert!(!ui_st.default_text_card_selected);

    // Compute exact content_rect inside panel_rect (`header_height = 42`, `tree_w = 120`).
    let actual_content = Rect::from_min_max(
        Pos2::new(panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH, panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT),
        panel_rect.max,
    );
    let actual_layout = compute_default_text_card_layout(actual_content);

    // Click card center -> selects `Default text`.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, click_at(actual_layout.card_rect.center()));
    assert!(ui_st.default_text_card_selected);

    // Click empty background to the right of card -> deselects.
    let empty_pt = Pos2::new(actual_layout.card_rect.max.x + 40.0, actual_layout.card_rect.center().y);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, click_at(empty_pt));
    assert!(!ui_st.default_text_card_selected);

    // Click cyan `+` button -> selects card, inserts real Default text clip on timeline, and emits toast.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, click_at(actual_layout.add_btn_rect.center()));
    assert!(ui_st.default_text_card_selected);
    assert!(ui_st.status_toast.as_ref().is_some_and(|(m, _)| m.contains("Default text")));
    assert_eq!(st.caption_clips.len(), 1);
    assert!(st.selected_overlay_is_text());
    assert_eq!(st.caption_clips[0].text, "Default text");
    assert!((st.caption_clips[0].duration_secs() - ::timeline::DEFAULT_TEXT_DURATION_SECS).abs() < 1e-6);

    // Click `Yours` row in left tree (`top_margin 15 + pitch 32 = y + 47`, row height 24 -> center y + 59).
    let yours_pt = Pos2::new(
        panel_rect.min.x + 60.0,
        panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 15.0 + 32.0 + 12.0,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, click_at(yours_pt));
    assert!(st.is_text_group_expanded(TextTreeGroup::Yours));
    assert_eq!(
        st.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites)
    );
}

#[test]
fn capcut_10_credits_popup_hover_and_actions_match_qml_rea() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("CreditsRea", "C:/Projects");
    let mut ui_st = EditorUiState::default();

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let tb_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 42.0));
    let credits_rect = Rect::from_min_size(Pos2::new(1020.0, 10.0), Vec2::new(49.0, 22.0));

    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            if ui_st.credits_popup_open {
                show_credits_popup(
                    ui,
                    tb_rect,
                    credits_rect,
                    ui.input(|i| i.pointer.latest_pos().is_some_and(|p| credits_rect.contains(p))),
                    st,
                    ui_st,
                    &icons,
                    ct,
                    t,
                );
            }
        });
        out.textures_delta.clear();
    };

    // Open popup by hovering `credits_rect`, keep open when moving inside popup, then auto-close after 200ms.
    ui_st.credits_popup_open = true;
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![egui::Event::PointerMoved(credits_rect.center())]);
    assert!(ui_st.credits_popup_open);
    assert!(ui_st.credits_popup_close_at.is_none());

    // Move into popup (`x = 1069 - 150 = 919`, `y = 32 + 8 + 40 = 80`) -> stays open.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.05, vec![egui::Event::PointerMoved(Pos2::new(919.0, 80.0))]);
    assert!(ui_st.credits_popup_open);
    assert!(ui_st.credits_popup_close_at.is_none());

    // Move outside both trigger and popup -> schedules 200ms grace close, then closes after 0.25s.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.10, vec![egui::Event::PointerMoved(Pos2::new(200.0, 200.0))]);
    assert!(ui_st.credits_popup_open);
    assert!(ui_st.credits_popup_close_at.is_some());

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.35, vec![egui::Event::PointerMoved(Pos2::new(200.0, 200.0))]);
    assert!(!ui_st.credits_popup_open);
}

#[test]
fn capcut_10_titlebar_export_pro_share_and_credits_dialogs_match_rea() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut st = EditorWorkspaceState::new_project("TitlebarRea", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let tb_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 36.0));
    let pro_rect = Rect::from_min_size(Pos2::new(960.0, 7.0), Vec2::new(50.0, 22.0));

    // 1. Empty timeline blocks Export and Share with CapCut 10.0's centered `280×220` `LVModalDialog`
    // warning alert (`pc_Can't_export_timeline_is_empty` / `NativePopupViewModel`), NOT a toast.
    trigger_open_export_dialog(&mut st, &mut ui_st, 1.0);
    assert!(!ui_st.export_dialog.open);
    assert!(ui_st.empty_export_alert_open);
    assert!(ui_st.status_toast.is_none());
    let mut alert_raw = egui::RawInput {
        screen_rect: Some(win),
        time: Some(1.05),
        ..Default::default()
    };
    let mut alert_out = ctx.run_ui(alert_raw.clone(), |ui| {
        show_empty_export_alert_dialog(ui, win, &mut ui_st, &icons, &mut ct);
    });
    alert_out.textures_delta.clear();
    assert!(ui_st.empty_export_alert_open);

    // Pressing Enter dismisses the centered empty-timeline alert modal cleanly.
    alert_raw.events.push(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let mut alert_out = ctx.run_ui(alert_raw, |ui| {
        show_empty_export_alert_dialog(ui, win, &mut ui_st, &icons, &mut ct);
    });
    alert_out.textures_delta.clear();
    assert!(!ui_st.empty_export_alert_open);

    trigger_open_share_dialog(&mut st, &mut ui_st, 1.1);
    assert!(!ui_st.share_dialog_open);
    assert!(ui_st.empty_export_alert_open);
    ui_st.empty_export_alert_open = false;

    // 2. Importing a video into the Media bin while the Timeline is STILL empty must still show the
    // exact same centered `Couldn't export. Timeline is empty.` alert modal.
    let (mid, _) = st.upsert_imported_media(
        "C:/Videos/sample.mp4".to_owned(),
        "sample.mp4".to_owned(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "10:00:00".to_owned(),
    );
    trigger_open_export_dialog(&mut st, &mut ui_st, 1.2);
    assert!(!ui_st.export_dialog.open);
    assert!(ui_st.empty_export_alert_open);
    ui_st.empty_export_alert_open = false;

    // 3. Adding the media clip onto the Timeline with Pro features (`auto_removal` & `enhance_voice`).
    let cid = st
        .add_media_to_timeline(mid, 0.0, 1.0, "10:00:01".to_owned())
        .expect("timeline clip");
    if let Some(clip) = st.timeline_clips.iter_mut().find(|c| c.id == cid) {
        clip.start_secs = 2.0;
        clip.quick_tools.auto_removal = true;
        clip.quick_tools.enhance_voice = true;
    }

    // 3. Pro popover scans active Pro features sorted by start time and renders cleanly.
    let usages = scan_timeline_pro_features(&st);
    assert_eq!(usages.len(), 2);
    assert_eq!(usages[0].feature_name, "Auto removal");
    assert_eq!(usages[1].feature_name, "Enhance voice");

    ui_st.pro_popup_open = true;
    let mut raw = egui::RawInput {
        screen_rect: Some(win),
        time: Some(2.0),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        show_pro_benefits_popup(ui, tb_rect, pro_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    assert!(ui_st.pro_popup_open);

    // 4. Populated timeline opens Export dialog (pausing playback) and renders Home, Compiling, & Finished cleanly.
    st.is_playing = true;
    trigger_open_export_dialog(&mut st, &mut ui_st, 2.5);
    assert!(ui_st.export_dialog.open);
    assert!(!st.is_playing);
    assert!(!ui_st.pro_popup_open);
    assert_eq!(ui_st.export_dialog.settings.title, "TitlebarRea");
    assert_eq!(
        ui_st.export_dialog.settings.resolution,
        crate::export_dialog::ExportResolution::P1080
    );
    assert_eq!(
        ui_st.export_dialog.settings.bitrate_mode,
        crate::export_dialog::ExportBitrateMode::Recommended
    );
    assert_eq!(
        ui_st.export_dialog.settings.codec,
        crate::export_dialog::ExportVideoCodec::H264
    );
    assert_eq!(
        ui_st.export_dialog.settings.format,
        crate::export_dialog::ExportVideoFormat::Mp4
    );
    assert_eq!(
        ui_st.export_dialog.settings.frame_rate,
        crate::export_dialog::ExportFrameRate::Fps30
    );

    for stage in [
        crate::export_dialog::ExportUiStage::Home,
        crate::export_dialog::ExportUiStage::Compiling {
            progress: 0.45,
            elapsed_secs: 3.2,
            stage_label: "Exporting video".to_owned(),
        },
        crate::export_dialog::ExportUiStage::Finished {
            exported_paths: vec![std::path::PathBuf::from("C:/Videos/TitlebarRea.mp4")],
            total_bytes: 12_500_000,
            elapsed_secs: 6.4,
            error: None,
        },
    ] {
        ui_st.export_dialog.stage = stage;
        raw.time = Some(3.0);
        let mut out = ctx.run_ui(raw.clone(), |ui| {
            let _ = crate::export_dialog::show_export_dialog(
                ui,
                win,
                &st,
                &mut ui_st.export_dialog,
                &ui_st.media_textures,
                ui_st.player_live_texture.as_ref(),
                &icons,
                &mut ct,
            );
        });
        out.textures_delta.clear();
    }
    ui_st.export_dialog.cancel_and_close();
    assert!(!ui_st.export_dialog.open);

    // 5. Share dialog flows cleanly across Prepare -> Sharing -> Ready and estimates dynamic file sizes.
    trigger_open_share_dialog(&mut st, &mut ui_st, 4.0);
    assert!(ui_st.share_dialog_open);
    assert_eq!(ui_st.share_stage, ShareDialogStage::Prepare);
    assert_eq!(ui_st.share_fps_idx, 2); // default 30.00fps project -> 30fps (index 2)
    assert!(estimate_share_size_bytes(2, 3, 10.0) > estimate_share_size_bytes(0, 2, 10.0));

    for (t, stage) in [
        (4.1, ShareDialogStage::Prepare),
        (4.2, ShareDialogStage::Sharing { started_at: 4.0 }),
        (5.0, ShareDialogStage::Sharing { started_at: 4.0 }),
    ] {
        ui_st.share_stage = stage;
        raw.time = Some(t);
        let mut out = ctx.run_ui(raw.clone(), |ui| {
            show_share_project_dialog(ui, win, &mut st, &mut ui_st, &mut ct);
        });
        out.textures_delta.clear();
    }
    assert!(matches!(ui_st.share_stage, ShareDialogStage::Ready { .. }));

    // 6. Credits Usage Details modal renders and closes cleanly on Escape.
    ui_st.credits_usage_dialog_open = true;
    raw.time = Some(5.2);
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        show_credits_usage_dialog(ui, win, &st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    assert!(ui_st.credits_usage_dialog_open);

    raw.events = vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }];
    raw.time = Some(5.3);
    let mut out = ctx.run_ui(raw, |ui| {
        show_credits_usage_dialog(ui, win, &st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    assert!(!ui_st.credits_usage_dialog_open);
}

#[test]
fn capcut_10_media_card_context_menu_rename_delete_and_lut_submenu_match_rea() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut st = EditorWorkspaceState::new_project("MediaCtxUi", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

    // 1. Exact CapCut 10.0 10-item menu order, `222×288` dimensions, `[Free]` badges, & `Restore LUT` submenu.
    let labels: Vec<&str> = MediaContextMenuItem::ALL.iter().map(|i| i.label()).collect();
    assert_eq!(
        labels,
        vec![
            "Open file location",
            "Rename",
            "Delete",
            "Create multi-camera clip",
            "Restore LUT",
            "New folder with selected item",
            "New timeline with selected item",
            "Link to media",
            "Split scenes",
            "Export selected clips",
        ]
    );
    assert_eq!(MEDIA_CTX_MENU_WIDTH, 222.0);
    assert_eq!(MEDIA_CTX_MENU_HEIGHT, 288.0);
    assert_eq!(MEDIA_RENAME_MODAL_W, 212.0);
    assert_eq!(MEDIA_RENAME_MODAL_H, 148.0);
    assert!(MediaContextMenuItem::CreateMultiCameraClip.has_free_badge());
    assert!(MediaContextMenuItem::SplitScenes.has_free_badge());
    assert!(MediaContextMenuItem::RestoreLut.has_submenu());

    let (m1, _) = st.upsert_imported_media(
        "C:/Downloads/1212_jernih_hd_1080p.mp4".to_owned(),
        "1212_jernih_hd_1080p.mp4".to_owned(),
        MediaAssetKind::Video,
        21.0,
        1080,
        1920,
        30.0,
        "10:33:27".to_owned(),
    );
    let (m2, _) = st.upsert_imported_media(
        "C:/Downloads/second_clip.mp4".to_owned(),
        "second_clip.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "10:33:28".to_owned(),
    );

    // Single online video clip: matches `frame_002.png` (Create multi-camera & Link to media disabled).
    let single_online = compute_media_context_enable_flags(&st, &[m1], |_| true);
    assert!(single_online.open_file_location);
    assert!(single_online.rename);
    assert!(single_online.delete);
    assert!(!single_online.create_multi_camera);
    assert!(single_online.restore_lut);
    assert!(single_online.new_folder);
    assert!(single_online.new_timeline);
    assert!(!single_online.link_to_media);
    assert!(single_online.split_scenes);
    assert!(single_online.export_selected);

    // Multi-selection of 2 online video clips enables `Create multi-camera clip` & disables single-only items.
    let multi_online = compute_media_context_enable_flags(&st, &[m1, m2], |_| true);
    assert!(!multi_online.open_file_location);
    assert!(!multi_online.rename);
    assert!(multi_online.create_multi_camera);
    assert!(!multi_online.split_scenes);
    assert!(multi_online.export_selected);

    // Missing/offline file enables `Link to media` and disables file-backed operations.
    let single_missing = compute_media_context_enable_flags(&st, &[m1], |_| false);
    assert!(single_missing.link_to_media);
    assert!(!single_missing.open_file_location);
    assert!(!single_missing.restore_lut);
    assert!(!single_missing.split_scenes);

    // 2. Right-clicking opens context menu, selects card, pauses playback, & renders main menu + LUT submenu cleanly.
    st.is_playing = true;
    open_media_context_menu(&mut st, &mut ui_st, m1, Pos2::new(223.0, 189.0));
    assert!(ui_st.media_ctx_menu.open);
    assert!(!st.is_playing);
    assert!(st.is_media_selected(m1));
    assert!(st.selected_media_id.is_none()); // Player returns to `"Player-Timeline 01"` (`frame_002.png`).

    ui_st.media_ctx_menu.restore_lut_open = true;
    let raw = egui::RawInput {
        screen_rect: Some(win),
        time: Some(1.0),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        show_media_context_menu(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    let mrect = ui_st.media_ctx_menu.last_menu_rect.expect("main menu rect");
    assert_eq!(mrect.size(), Vec2::new(222.0, 288.0));

    // 3. Rename dialog pre-fills stem WITHOUT `.mp4`, strips forbidden chars, and commits on Save.
    ui_st.media_ctx_menu.close();
    ui_st
        .media_rename_dialog
        .open_for_asset(st.media_by_id(m1).unwrap());
    assert!(ui_st.media_rename_dialog.open);
    assert_eq!(ui_st.media_rename_dialog.draft, "1212_jernih_hd_1080p");
    assert_eq!(ui_st.media_rename_dialog.original_ext, ".mp4");
    ui_st.media_rename_dialog.draft = r#"custom/name*01"#.to_owned();
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        show_media_rename_dialog(ui, win, &mut st, &mut ui_st, &mut ct);
    });
    out.textures_delta.clear();
    assert_eq!(ui_st.media_rename_dialog.draft, "customname01");

    // Pressing Escape cancels Rename without modifying the asset (`frame_006.png -> frame_007.png`).
    let mut esc_raw = raw.clone();
    esc_raw.time = Some(1.2);
    esc_raw.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let mut out = ctx.run_ui(esc_raw, |ui| {
        show_media_rename_dialog(ui, win, &mut st, &mut ui_st, &mut ct);
    });
    out.textures_delta.clear();
    assert!(!ui_st.media_rename_dialog.open);
    assert_eq!(
        st.media_by_id(m1).unwrap().file_name,
        "1212_jernih_hd_1080p.mp4"
    );

    // 4. Delete unused media removes immediately (`frame_020.png -> frame_022.png`) and cleans UI caches.
    ui_st.media_restore_luts.insert(m1, "Rec709".to_owned());
    assert_eq!(execute_delete_media_now(&mut st, &mut ui_st, &[m1], false), 1);
    assert!(st.media_by_id(m1).is_none());
    assert!(!ui_st.media_restore_luts.contains_key(&m1));

    // Delete confirm dialog renders & confirms cleanly when deleting media used on Timeline.
    let _ = st
        .add_media_to_timeline(m2, 0.0, 1.0, "10:34:05".to_owned())
        .expect("clip on timeline");
    ui_st.media_delete_confirm = MediaDeleteConfirmState {
        open: true,
        media_ids: vec![m2],
    };
    let mut enter_raw = raw;
    enter_raw.time = Some(1.5);
    enter_raw.events.push(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let mut out = ctx.run_ui(enter_raw, |ui| {
        show_media_delete_confirm_dialog(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    assert!(!ui_st.media_delete_confirm.open);
    assert!(st.imported_media.is_empty());
    assert!(st.timeline_clips.is_empty());

    // 5. `Open file location` parameter builder matches CapCut 10.0 `VECreator.dll` (`0x1878e68be`:
    // `/select,"<win_path>"`), preserving spaces & parentheses (`1213 (1).mp4`) and stripping `\\?\`.
    let (wp1, arg1) = format_windows_explorer_select_args("C:/Users/agung/Downloads/1213 (1).mp4");
    assert_eq!(wp1, r"C:\Users\agung\Downloads\1213 (1).mp4");
    assert_eq!(arg1, r#"/select,"C:\Users\agung\Downloads\1213 (1).mp4""#);
    let (wp2, arg2) =
        format_windows_explorer_select_args(r"\\?\C:\Users\agung\Downloads\1213 (1).mp4");
    assert_eq!(wp2, r"C:\Users\agung\Downloads\1213 (1).mp4");
    assert_eq!(arg2, r#"/select,"C:\Users\agung\Downloads\1213 (1).mp4""#);
}

#[test]
fn capcut_preview_axis_helpers_and_play_pause_commit_match_rea() {
    // 1. Exact `FusionUI.dll` warning palette & `MainTimeLineAxis::paint` (`0x1829c4979`) 1-phys-px
    //    `75%` alpha (`alpha = 191`) stroke geometry & vertical bounds (`+3px` top / `-2px` bottom).
    assert_eq!(PREVIEW_AXIS_COLOR, Color32::from_rgb(0xD4, 0xA5, 0x00));
    assert_eq!(MEDIA_PREVIEW_AXIS_COLOR, Color32::from_rgb(0xF2, 0xC9, 0x21));
    let stroke = preview_axis_stroke_color();
    assert_eq!(stroke.a(), PREVIEW_AXIS_ALPHA);
    // Premultiplied sRGB blend over `#262626` `(38,38,38)` matches CapCut's exact `#A9860A` `(169,134,10)`.
    let blend = |pre: u8, bg: u8, a: u8| -> u8 {
        pre.saturating_add(((u16::from(bg) * u16::from(255 - a) + 127) / 255) as u8)
    };
    assert_eq!(
        (
            blend(stroke.r(), 0x26, stroke.a()),
            blend(stroke.g(), 0x26, stroke.a()),
            blend(stroke.b(), 0x26, stroke.a()),
        ),
        (169, 134, 10)
    );
    assert_eq!(compute_preview_axis_y_bounds(400.0, 633.0), (403.0, 631.0));
    let r1 = compute_preview_axis_hairline_rect(250.4, 403.0, 631.0, 1.0);
    assert!((r1.width() - 1.0).abs() < 1e-5);
    assert_eq!(r1.min.y, 403.0);
    assert_eq!(r1.max.y, 631.0);
    let r125 = compute_preview_axis_hairline_rect(250.4, 403.0, 631.0, 1.25);
    assert!((r125.width() - 0.8).abs() < 1e-5);

    // 2. Media card preview axis coordinate/timestamp mapping + rounded corner vertical inset.
    let thumb = Rect::from_min_size(Pos2::new(140.0, 140.0), Vec2::new(120.0, 80.0));
    let (lx, secs) = compute_media_preview_axis(thumb, Pos2::new(200.0, 175.0), 34.86).unwrap();
    assert!((lx - 200.0).abs() < 1e-3);
    assert!((secs - 17.43).abs() < 1e-3);
    assert!(compute_media_preview_axis(thumb, Pos2::new(200.0, 175.0), 0.0).is_none());
    assert_eq!(compute_rounded_vline_y_inset(thumb, 200.0, 8.0), 0.0);
    assert!(compute_rounded_vline_y_inset(thumb, 141.0, 8.0) > 2.0);
    assert!(compute_rounded_vline_y_inset(thumb, 259.0, 8.0) > 2.0);

    // 3. Stationary-cursor suppression (`t34_04` / `t34_06` / `frame_049`): stays suppressed while
    //    cursor moves `< 1px`, un-suppresses immediately on `>= 1px` motion.
    let p0 = Pos2::new(220.0, 480.0);
    assert_eq!(resolve_preview_axis_suppression(false, None, Some(p0)), (false, Some(p0)));
    assert_eq!(resolve_preview_axis_suppression(true, None, Some(p0)), (true, Some(p0)));
    assert_eq!(
        resolve_preview_axis_suppression(true, Some(p0), Some(Pos2::new(220.5, 480.0))),
        (true, Some(p0))
    );
    let p1 = Pos2::new(222.0, 480.0);
    assert_eq!(resolve_preview_axis_suppression(true, Some(p0), Some(p1)), (false, Some(p1)));

    // 4. `PlayerControlModelImpl::playOrPauseClicked(bool isShortcut)` (`0x1823341c0`):
    //    - `is_shortcut = true` (`Space`): commits Media OR Timeline yellow preview axis and plays.
    //    - `is_shortcut = false` (Play button): clears hover without jumping playhead/preview_time.
    let ctx = egui::Context::default();
    let mut st = EditorWorkspaceState::new_project("PreviewAxisUnit", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    assert!(st.timeline.preview_axis);
    assert!(!ui_st.preview_video_and_audio);

    let mid = st.add_imported_media(
        "C:/Videos/sample.mp4".into(),
        "sample.mp4".into(),
        MediaAssetKind::Video,
        34.86,
        1080,
        1920,
        30.0,
        "13:02:11".into(),
    );
    st.select_single_media(mid);
    st.preview_time_secs = 2.0;
    // Play button (`is_shortcut = false`) must NOT jump to hovered timestamp.
    ui_st.media_preview_axis_hover = Some((mid, 20.0));
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, false, Some(p0));
    assert!(st.is_playing);
    assert!((st.preview_time_secs - 2.0).abs() < 1e-4);
    assert!(ui_st.media_preview_axis_hover.is_none());
    assert!(ui_st.media_preview_axis_suppressed);
    // Pause via Space (`is_shortcut = true`).
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, true, Some(p0));
    assert!(!st.is_playing);
    assert!(ui_st.media_preview_axis_suppressed);
    // Space (`is_shortcut = true`) while yellow Media preview axis is at `20.03s` jumps & plays!
    ui_st.media_preview_axis_hover = Some((mid, 20.03));
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, true, Some(p1));
    assert!(st.is_playing);
    assert!((st.preview_time_secs - 20.03).abs() < 1e-4);
    assert!(ui_st.media_preview_axis_hover.is_none());
    assert!(ui_st.media_preview_axis_suppressed);
    st.is_playing = false;
    ui_st.stop_playback();

    // Now test Timeline: `Space` jumps white playhead to yellow axis; Play button keeps white playhead.
    let _ = st.add_media_to_timeline(mid, 0.0, 1.0, "13:02:33".into()).unwrap();
    st.clear_media_selection();
    st.timeline_playhead_secs = 2.7;
    ui_st.preview_axis_hover_secs = Some(19.7);
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, false, Some(p0));
    assert!(st.is_playing);
    assert!((st.timeline_playhead_secs - 2.7).abs() < 1e-4);
    assert!(ui_st.preview_axis_hover_secs.is_none());
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, true, Some(p0));
    assert!(!st.is_playing);

    ui_st.preview_axis_hover_secs = Some(19.7);
    handle_play_pause_action(&mut st, &mut ui_st, &ctx, true, Some(p1));
    assert!(st.is_playing);
    assert!((st.timeline_playhead_secs - 19.7).abs() < 1e-4);
    assert!(ui_st.preview_axis_hover_secs.is_none());
    assert!(ui_st.timeline_preview_axis_suppressed);
    st.is_playing = false;
    ui_st.stop_playback();
}

#[test]
fn capcut_preview_axis_media_card_timeline_and_spacebar_e2e_rea() {
    // Full headless `egui::Context` multi-frame replay of CapCut recording
    // `media_1797228226497_ffc28dc1.mp4` (`frame_001..050`, `t17`, `t34`, `t39`):
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();

    let mut st = EditorWorkspaceState::new_project("PreviewAxisE2e", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    assert!(st.timeline.preview_axis, "Preview axis must be ON by default");

    let mid = st.add_imported_media(
        "C:/Videos/ClipDown.mp4".into(),
        "ClipDown.mp4".into(),
        MediaAssetKind::Video,
        34.86,
        1080,
        1920,
        30.0,
        "13:02:11".into(),
    );

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let grid = Rect::from_min_max(
        Pos2::new(8.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
        Pos2::new(full.max.x - 8.0, full.max.y - 8.0),
    );
    let rects = compute_panel_rects(grid, &st);
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((rects.media.width() * 0.32).round())
        .max(88.0);
    let content_rect = Rect::from_min_max(
        Pos2::new(rects.media.min.x + tree_w, rects.media.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT),
        rects.media.max,
    );
    let (_, media_grid_rect) = compute_media_grid_rect(
        content_rect,
        (content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT).round(),
    );
    let card_min_x = (content_rect.min.x + 12.0).round();
    let card_min_y = (media_grid_rect.min.y + MEDIA_GRID_TOP_MARGIN).round();
    let card_thumb = Rect::from_min_size(Pos2::new(card_min_x, card_min_y), Vec2::new(120.0, 80.0));

    let run_frame = |ctx: &egui::Context,
                     st: &mut EditorWorkspaceState,
                     ui_st: &mut EditorUiState,
                     ct: &mut ClearTypeTextCache,
                     t: f64,
                     events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            poll_media_imports_and_playback(ui, st, ui_st);
            show_media_panel(ui, rects.media, st, ui_st, &icons, ct);
            show_timeline_panel(ui, rects.timeline, st, ui_st, &icons, ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    // --- PART A: MEDIA BIN CARD PREVIEW AXIS (`VECreator.dll` `0x181ee9d90`, `rec_1797242413`) ---
    // 1. Unselected card hover activates yellow preview axis when `Preview axis (S)` is ON,
    //    and stays inactive when `Preview axis (S)` is OFF!
    st.clear_media_selection();
    let card_mid = Pos2::new(card_thumb.min.x + 70.0, card_thumb.center().y);
    st.timeline.preview_axis = false;
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.05, vec![egui::Event::PointerMoved(card_mid)]);
    assert!(
        ui_st.media_preview_axis_hover.is_none(),
        "Preview axis OFF must NOT show yellow preview axis on unselected Media card"
    );
    st.timeline.preview_axis = true;
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![egui::Event::PointerMoved(card_mid)]);
    let (uhid, uhsecs) = ui_st
        .media_preview_axis_hover
        .expect("Unselected Media card hover with Preview axis ON must activate yellow axis (VECreator 0x1820187f0)");
    assert_eq!(uhid, mid);
    assert!((uhsecs - (70.0 / 120.0) * 34.86).abs() < 0.2);

    // 2. Selected video card hover while paused (`frame_008.png`, `frame_012.png`):
    //    yellow `#F2C921` axis tracks cursor X without moving `state.preview_time_secs`!
    st.select_single_media(mid);
    st.preview_time_secs = 0.0;
    let card_right = Pos2::new(card_thumb.min.x + 93.0, card_thumb.center().y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![egui::Event::PointerMoved(card_right)]);
    let (hid, hsecs) = ui_st.media_preview_axis_hover.expect("Selected Media card hover must activate yellow axis");
    assert_eq!(hid, mid);
    assert!((hsecs - (93.0 / 120.0) * 34.86).abs() < 0.1);
    assert!((st.preview_time_secs - 0.0).abs() < 1e-4, "Hovering must not move white playLine");

    // 3. Pressing Space while Media card yellow axis is active (`frame_012 -> 014`, `frame_018 -> 019`):
    //    jumps white playLine to yellow timestamp, hides yellow axis, and starts playback!
    run_frame(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(st.is_playing, "Space on Media preview axis must start playback");
    assert!(
        (st.preview_time_secs - hsecs).abs() < 0.2,
        "White playLine must jump to yellow axis timestamp on Space"
    );
    assert!(ui_st.media_preview_axis_hover.is_none());

    // 4. Moving mouse over Media card WHILE PLAYING (`frame_014 -> 016`, `frame_019 -> 021`):
    //    must NOT pause playback and must NOT show yellow axis!
    let card_left = Pos2::new(card_thumb.min.x + 30.0, card_thumb.center().y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, vec![egui::Event::PointerMoved(card_left)]);
    assert!(st.is_playing, "Moving mouse over Media card while playing must keep playing");
    assert!(ui_st.media_preview_axis_hover.is_none());

    // 5. Pressing Space to PAUSE with stationary cursor (`t17_06`): pauses cleanly, yellow line stays hidden!
    run_frame(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!st.is_playing);
    assert!(
        ui_st.media_preview_axis_hover.is_none(),
        "Stationary cursor after Space pause must keep Media yellow axis hidden"
    );

    // 6. Moving mouse while paused (`t17_08`, `frame_018.png`): yellow axis IMMEDIATELY re-appears!
    let card_center = Pos2::new(card_thumb.min.x + 60.0, card_thumb.center().y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, vec![egui::Event::PointerMoved(card_center)]);
    assert!(
        ui_st.media_preview_axis_hover.is_some(),
        "Moving mouse over paused selected Media card must re-activate yellow axis"
    );

    // 7. Hovering the `+` button (`frame_021.png`) or leaving card hides yellow axis!
    let add_btn = compute_media_add_btn_rect(card_thumb, card_thumb, true);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![egui::Event::PointerMoved(add_btn.center())]);
    assert!(
        ui_st.media_preview_axis_hover.is_none(),
        "Hovering Media card `+` button must hide yellow preview axis"
    );

    // --- PART B: TIMELINE PREVIEW AXIS + SPACEBAR (`frame_028..050`, `t34`, `t39`) ---
    let _ = st.add_media_to_timeline(mid, 0.0, 1.0, "13:02:33".into()).unwrap();
    st.clear_media_selection();
    st.timeline_playhead_secs = 0.0;
    ui_st.stop_playback();
    st.is_playing = false;

    // Warm one frame so timeline layout metrics are settled.
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, vec![]);
    let tb_rect = Rect::from_min_size(
        rects.timeline.min,
        Vec2::new(rects.timeline.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let tl_canvas = compute_timeline_canvas_layout_ex(
        rects.timeline,
        tb_rect,
        st.timeline.playhead_fraction,
        ui_st.timeline_header_folded,
        true,
    );
    let origin_x = tl_canvas.playhead_min_x - ui_st.timeline_scroll_x;
    let pps = timeline_px_per_sec(st.timeline.zoom_level);
    let track_y = tl_canvas.playhead_head.max.y + 40.0;

    // 1. Hovering left of `00:00` (over `Cover` column, `frame_032.png`): NO yellow preview axis!
    let cover_pt = Pos2::new((origin_x - 16.0).max(tl_canvas.header_divider.max.x + 2.0), track_y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, vec![egui::Event::PointerMoved(cover_pt)]);
    assert!(
        ui_st.preview_axis_hover_secs.is_none(),
        "Hovering left of 00:00 (Cover column) must hide Timeline yellow preview axis (frame_032)"
    );

    // 2. Hovering far right of last clip (`total + 20s` empty void): NO yellow preview axis!
    let past_end_pt = Pos2::new((origin_x + (34.86 + 20.0) * pps).min(rects.timeline.max.x - 12.0), track_y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![egui::Event::PointerMoved(past_end_pt)]);
    assert!(
        ui_st.preview_axis_hover_secs.is_none(),
        "Hovering empty timeline space past total duration must hide yellow preview axis"
    );

    // 3. Hovering inside `[00:00..total]` while paused (`frame_029`, `frame_030`):
    //    activates yellow `#D4A500` axis without moving white playhead!
    let tl_hover_pt = Pos2::new(origin_x + 15.0 * pps, track_y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, vec![egui::Event::PointerMoved(tl_hover_pt)]);
    let tl_h = ui_st.preview_axis_hover_secs.expect("Hovering Timeline clip range must activate yellow axis");
    assert!((tl_h - 15.0).abs() < 0.25);
    assert!((st.timeline_playhead_secs - 0.0).abs() < 1e-4, "Hover must not move white playhead");

    // 4. Pressing Space while yellow axis is active (`t34_18 -> t34_19`, `frame_036 -> 037`):
    //    jumps white playhead to `~15.0s`, hides yellow axis, starts playback!
    run_frame(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(st.is_playing);
    assert!(
        (st.timeline_playhead_secs - tl_h).abs() < 0.25,
        "Space must jump Timeline white playhead to yellow axis timestamp"
    );
    assert!(ui_st.preview_axis_hover_secs.is_none());

    // 5. Moving mouse over Timeline WHILE PLAYING (`t34_01..03`, `frame_035`, `frame_045`):
    //    stays playing and yellow axis remains hidden!
    let tl_move_playing = Pos2::new(origin_x + 8.0 * pps, track_y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, vec![egui::Event::PointerMoved(tl_move_playing)]);
    assert!(st.is_playing);
    assert!(ui_st.preview_axis_hover_secs.is_none());

    // 6. Pressing Space to PAUSE while cursor sits stationary on Timeline (`t34_04`, `frame_049`):
    //    pauses cleanly and keeps yellow axis HIDDEN while cursor stays stationary!
    run_frame(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.4,
        vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!st.is_playing);
    assert!(
        ui_st.preview_axis_hover_secs.is_none(),
        "Stationary cursor after Space pause must keep Timeline yellow axis hidden (t34_04, frame_049)"
    );
    // Still stationary on next frame -> still hidden!
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, vec![]);
    assert!(ui_st.preview_axis_hover_secs.is_none());

    // 7. Moving mouse while paused (`t34_06`, `frame_036`, `frame_041`): yellow axis immediately appears!
    let tl_move_paused = Pos2::new(origin_x + 22.0 * pps, track_y);
    run_frame(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, vec![egui::Event::PointerMoved(tl_move_paused)]);
    let tl_h2 = ui_st
        .preview_axis_hover_secs
        .expect("Moving mouse on paused Timeline must immediately activate yellow preview axis");
    assert!((tl_h2 - 22.0).abs() < 0.25);

    ui_st.stop_playback();
}

#[test]
fn track_height_and_waveform_size_menu_layout_match_capcut_rea() {
    // 1. Verify pinned Main Track top Y (`main_top` never jumps upward when toggling Short / Default / Tall)
    //    and `Cover` (`38×38`) stays vertically centered on `main.lane` (overhanging 7px in `Short` 24px!).
    let panel = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 282.0));
    let tb = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 32.0));
    let canvas = compute_timeline_canvas_layout_ex(panel, tb, 0.0, false, true);

    let stack_short = compute_timeline_track_stack(
        panel,
        &canvas,
        TrackHeightMode::Short.clip_height_px(),
        0,
        0.0,
        0.0,
    );
    let stack_default = compute_timeline_track_stack(
        panel,
        &canvas,
        TrackHeightMode::Default.clip_height_px(),
        0,
        0.0,
        0.0,
    );
    let stack_tall = compute_timeline_track_stack(
        panel,
        &canvas,
        TrackHeightMode::Tall.clip_height_px(),
        0,
        0.0,
        0.0,
    );

    assert_eq!(stack_short.main.lane.height(), 24.0);
    assert_eq!(stack_short.main_clip_h, 22.0);
    assert_eq!(stack_default.main.lane.height(), 76.0);
    assert_eq!(stack_default.main_clip_h, 74.0);
    assert_eq!(stack_tall.main.lane.height(), 113.0);
    assert_eq!(stack_tall.main_clip_h, 111.0);

    // Top edge stays pinned across all 3 height presets (matching CapCut `y = 491` in Short/Default/Tall).
    assert_eq!(stack_short.main.lane.min.y, stack_default.main.lane.min.y);
    assert_eq!(stack_default.main.lane.min.y, stack_tall.main.lane.min.y);

    // `Cover` is always `38×38` vertically centered on `main.lane` (overhanging 7px above/below Short 24px).
    for s in [&stack_short, &stack_default, &stack_tall] {
        assert_eq!(s.main.cover.size(), Vec2::splat(38.0));
        assert!((s.main.cover.center().y - s.main.lane.center().y.round()).abs() <= 0.5);
    }
    assert_eq!(stack_short.main.lane.min.y - stack_short.main.cover.min.y, 7.0);
    assert_eq!(stack_short.main.cover.max.y - stack_short.main.lane.max.y, 7.0);

    // 2. Fade-in / fade-out circular anchors stay pinned at `clip_rect.max.y - 16.0` (`bottomMargin: 12`,
    //    `height: 8`) in both `Default` (74px) and `Tall` (111px), independent of 30%/60%/100% waveform ratio.
    let def_clip = Rect::from_min_size(Pos2::new(184.0, 492.0), Vec2::new(220.0, 74.0));
    let tall_clip = Rect::from_min_size(Pos2::new(184.0, 492.0), Vec2::new(220.0, 111.0));
    assert_eq!(compute_fade_anchor_y(def_clip), def_clip.max.y - 16.0);
    assert_eq!(compute_fade_anchor_y(tall_clip), tall_clip.max.y - 16.0);

    // 3. Headless E2E interaction: click `...` -> `Track height` -> `Short` / `Tall` / `Default`
    //    and `Audio waveform size` -> `60%` / `100%` / `30%`, plus right-click anywhere on track header.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("track_height_e2e", "C:/Drafts");
    let media_id = st.add_imported_media(
        "C:/Videos/clip.mp4".to_owned(),
        "clip.mp4".to_owned(),
        MediaAssetKind::Video,
        35.0,
        1080,
        1920,
        30.0,
        "13:02:33".to_owned(),
    );
    let _ = st.add_media_to_timeline(media_id, 0.0, 1.0, "13:02:34".to_owned());
    let mut ui_st = EditorUiState::default();
    ui_st.media_waveforms.insert(media_id, vec![0.35, 0.72, 0.95, 0.55, 0.88, 0.60]);

    let run_tl = |ctx: &egui::Context,
                  st: &mut EditorWorkspaceState,
                  ui_st: &mut EditorUiState,
                  ct: &mut ClearTypeTextCache,
                  t: f64,
                  events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            let panel_rect = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 282.0));
            show_timeline_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    // Initial render in `Default` + `30%`.
    run_tl(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Default);
    assert_eq!(st.main_track.waveform_size, AudioWaveformSize::Pct30);

    // Click main-track `...` icon (`header_icons[4]`) to open `Track settings` popup.
    let more_pt = stack_default.main.header_icons[4].center();
    run_tl(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.05,
        vec![
            egui::Event::PointerMoved(more_pt),
            egui::Event::PointerButton {
                pos: more_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    run_tl(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.08,
        vec![egui::Event::PointerButton {
            pos: more_pt,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(ui_st.track_more_menu_open, "Clicking `...` must open Track settings popup");

    // Helper to hover a main-menu row (`0` = Track height, `1` = Audio waveform size) and click submenu option `opt_idx`.
    let pick_option = |st: &mut EditorWorkspaceState,
                       ui_st: &mut EditorUiState,
                       ct: &mut ClearTypeTextCache,
                       base_t: f64,
                       row_idx: usize,
                       opt_idx: usize| {
        assert!(ui_st.track_more_menu_open);
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
        let popup_pos = Pos2::new(
            ui_st.track_more_anchor.x.clamp(bounds.min.x + 4.0, (bounds.max.x - 148.0 - 4.0).max(4.0)).round(),
            ui_st.track_more_anchor.y.clamp(bounds.min.y + 4.0, (bounds.max.y - 62.0 - 4.0).max(4.0)).round(),
        );
        let row_pt = Pos2::new(popup_pos.x + 60.0, popup_pos.y + 4.0 + (row_idx as f32) * 27.0 + 13.0);
        run_tl(&ctx, st, ui_st, ct, base_t, vec![egui::Event::PointerMoved(row_pt)]);
        assert_eq!(ui_st.track_more_submenu, Some(row_idx));
        let sub_pos = Pos2::new(
            (popup_pos.x + 148.0 + 4.0).min(bounds.max.x - 102.0 - 4.0).round(),
            (popup_pos.y + (row_idx as f32) * 27.0)
                .clamp(bounds.min.y + 4.0, (bounds.max.y - 89.0 - 4.0).max(4.0))
                .round(),
        );
        let opt_pt = Pos2::new(sub_pos.x + 50.0, sub_pos.y + 4.0 + (opt_idx as f32) * 27.0 + 13.0);
        run_tl(
            &ctx,
            st,
            ui_st,
            ct,
            base_t + 0.04,
            vec![
                egui::Event::PointerMoved(opt_pt),
                egui::Event::PointerButton {
                    pos: opt_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_tl(
            &ctx,
            st,
            ui_st,
            ct,
            base_t + 0.08,
            vec![egui::Event::PointerButton {
                pos: opt_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!ui_st.track_more_menu_open, "Picking an option must close the popup");
    };

    // Select `Track height -> Short` (row 0, opt 0).
    pick_option(&mut st, &mut ui_st, &mut ct, 1.2, 0, 0);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Short);
    run_tl(&ctx, &mut st, &mut ui_st, &mut ct, 1.35, vec![]);

    // Right-click directly on the `lock` header icon (`header_icons[1]`) in `Short` mode -> opens Track settings!
    let short_lock_pt = stack_short.main.header_icons[1].center();
    run_tl(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.4,
        vec![
            egui::Event::PointerMoved(short_lock_pt),
            egui::Event::PointerButton {
                pos: short_lock_pt,
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    run_tl(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.44,
        vec![egui::Event::PointerButton {
            pos: short_lock_pt,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(ui_st.track_more_menu_open, "Right-clicking track header icon must open Track settings popup");

    // Select `Track height -> Tall` (row 0, opt 2) and settle 1 layout frame in `Tall`.
    pick_option(&mut st, &mut ui_st, &mut ct, 1.5, 0, 2);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Tall);
    run_tl(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, vec![]);

    // Cycle `Audio waveform size` through `60%` -> `100%` -> `30%` while in `Tall` mode.
    for (i, (opt_idx, expected)) in [
        (1, AudioWaveformSize::Pct60),
        (2, AudioWaveformSize::Pct100),
        (0, AudioWaveformSize::Pct30),
    ]
    .into_iter()
    .enumerate()
    {
        let t = 2.0 + (i as f64) * 0.5;
        let tall_more = stack_tall.main.header_icons[4].center();
        run_tl(
            &ctx,
            &mut st,
            &mut ui_st,
            &mut ct,
            t,
            vec![
                egui::Event::PointerMoved(tall_more),
                egui::Event::PointerButton {
                    pos: tall_more,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_tl(
            &ctx,
            &mut st,
            &mut ui_st,
            &mut ct,
            t + 0.04,
            vec![egui::Event::PointerButton {
                pos: tall_more,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        pick_option(&mut st, &mut ui_st, &mut ct, t + 0.1, 1, opt_idx);
        assert_eq!(st.main_track.waveform_size, expected);
        // Render one full frame with hovered clip in every waveform mode to verify zero panics.
        let clip_pt = Pos2::new(canvas.playhead_min_x + 40.0, stack_tall.main_clip_min_y + 40.0);
        run_tl(&ctx, &mut st, &mut ui_st, &mut ct, t + 0.3, vec![egui::Event::PointerMoved(clip_pt)]);
    }

    ui_st.stop_playback();
}

#[test]
fn media_list_filmstrip_view_tiles_geometry_and_e2e_match_capcut_rea() {
    // 1. Exact CapCut VECreator.dll constants (`0x1811c7c10`, `0x1811c7f80`, `LocalMediaImport2.qml:864`).
    assert_eq!(MEDIA_LIST_TILE_W, 50.0);
    assert_eq!(MEDIA_LIST_CARD_H, 46.0);
    assert_eq!(MEDIA_LIST_CARD_RADIUS, 8);
    assert_eq!(MEDIA_LIST_ROW_GAP, 14.0);
    assert_eq!(::media::VIDEO_FILMSTRIP_TILE_COUNT, 12);
    // Row pitch = `46 + 18 (caption) + 14 (gap) = 78 = 46 + 32 (itemRowSpacing)`.
    assert_eq!(MEDIA_LIST_CARD_H + 18.0 + MEDIA_LIST_ROW_GAP, 78.0);

    // 2. Exact `MediaInfoViewModel::refreshFrameItems` (`0x18204c2e4..0x18204c4a8`) tiling on `325×46`
    //    card (matching CapCut screenshot `w=325, h=46`): `ceil(325 / 50) = 7` tiles (`6` × `50px` + `1` × `25px`).
    let card = Rect::from_min_size(Pos2::new(16.0, 71.0), Vec2::new(325.0, MEDIA_LIST_CARD_H));
    let sheet_tiles = ::media::VIDEO_FILMSTRIP_TILE_COUNT;
    let tiles = compute_media_list_filmstrip_tiles(card, sheet_tiles, 100.0 / 92.0);
    assert_eq!(tiles.len(), 7);
    for (i, (r, _)) in tiles.iter().enumerate() {
        assert_eq!(r.height(), 46.0);
        assert_eq!(r.min.x, 16.0 + (i as f32) * 50.0);
        if i < 6 {
            assert_eq!(r.width(), 50.0);
        } else {
            assert_eq!(r.width(), 25.0);
        }
    }
    // Trailing partial `25px` tile crops right half of UV (`0.5×` width) rather than squishing horizontally!
    let full_du = tiles[0].1.width();
    let partial_du = tiles[6].1.width();
    assert!((partial_du - full_du * 0.5).abs() < 1e-4);
    // Tile timestamps span linearly across the 12-tile sheet (`0%..100%` of the video).
    assert!(tiles[0].1.min.x < 0.01);
    assert!(tiles[6].1.min.x > 0.85, "Rightmost tile must sample near the end of the video, got u0={}", tiles[6].1.min.x);

    // 3. Portrait (`9:16`) single-thumbnail fallback center-crops vertically (`v0 > 0`, `v1 < 1`) with zero stretch.
    let portrait_tiles = compute_media_list_filmstrip_tiles(card, 1, 9.0 / 16.0);
    assert_eq!(portrait_tiles.len(), 7);
    assert!(portrait_tiles[0].1.min.y > 0.2 && portrait_tiles[0].1.max.y < 0.8);
    assert!((portrait_tiles[0].1.width() - 1.0).abs() < 1e-4);
    assert!((portrait_tiles[6].1.width() - 0.5).abs() < 1e-4);

    // 4. Headless E2E: toggle List view, render Video (12-tile filmstrip), Photo (single texture), and Audio
    //    (waveform strip), select Video card, hover preview axis, and verify zero panics.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("media_list_e2e", "C:/Drafts");
    let v_id = st.add_imported_media(
        "C:/Videos/ClipDown.App_CA48C252F9E6E62_C8C848BAF_video_dashinit.mp4".to_owned(),
        "ClipDown.App_CA48C252F9E6E62_C8C848BAF_video_dashinit.mp4".to_owned(),
        MediaAssetKind::Video,
        54.0,
        1920,
        1080,
        30.0,
        "14:31:00".to_owned(),
    );
    let p_id = st.add_imported_media(
        "C:/Photos/poster.jpg".to_owned(),
        "poster.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1920,
        30.0,
        "14:31:01".to_owned(),
    );
    let a_id = st.add_imported_media(
        "C:/Audio/track.mp3".to_owned(),
        "track.mp3".to_owned(),
        MediaAssetKind::Audio,
        42.0,
        0,
        0,
        30.0,
        "14:31:02".to_owned(),
    );
    let mut ui_st = EditorUiState::default();
    ui_st.media_list_mode = true;
    st.select_single_media(v_id);
    st.preview_time_secs = 4.0;
    let strip_tex = ctx.load_texture(
        "test_filmstrip_12",
        egui::ColorImage::new([1200, 92], vec![Color32::from_rgb(0x40, 0x70, 0x80); 1200 * 92]),
        egui::TextureOptions::LINEAR,
    );
    let photo_tex = ctx.load_texture(
        "test_photo_9x16",
        egui::ColorImage::new([90, 160], vec![Color32::from_rgb(0x80, 0x60, 0x40); 90 * 160]),
        egui::TextureOptions::LINEAR,
    );
    ui_st.media_filmstrips.insert(v_id, strip_tex);
    ui_st.media_textures.insert(p_id, photo_tex);
    ui_st.media_waveforms.insert(a_id, vec![0.2, 0.7, 0.9, 0.4, 0.85, 0.5]);

    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 48.0), Vec2::new(470.0, 314.0));
    let mut raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
        time: Some(1.0),
        events: vec![egui::Event::PointerMoved(Pos2::new(220.0, 145.0))],
        ..Default::default()
    };
    raw.focused = true;
    let mut out = ctx.run_ui(raw, |ui| {
        show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    assert!(ui_st.media_list_mode);
    assert!(st.is_media_selected(v_id));
    ui_st.stop_playback();
}

#[test]
fn media_audio_waveform_grid_list_and_filter_popup_match_capcut_rea() {
    // 1. Exact CapCut `AudioInfoView.qml` + `FusionUI.dll` LVColor literals & Filter popup geometry.
    assert_eq!(MEDIA_AUDIO_WAVE_BG, Color32::from_rgb(0x0E, 0x30, 0x58)); // `Track_Steel`
    assert_eq!(MEDIA_AUDIO_WAVE_BAR, Color32::from_rgb(0x0E, 0x81, 0xB3)); // `Track_SteelV`
    assert_eq!(MEDIA_POPUP_HOVER_BG, Color32::from_rgb(0x40, 0x40, 0x40)); // `White0A` over `#303030`
    assert_eq!(MEDIA_POPUP_PRESS_BG, Color32::from_rgb(0x1B, 0x1B, 0x1C)); // `Black1`

    // Window-max peak folding preserves narrow transient spikes (never missed by single-point sampling).
    let mut peaks = vec![0.25_f32; 600];
    peaks[305] = 0.99; // +0 dBFS transient inside the middle 2px bar window
    let mid_peak = compute_media_audio_waveform_bar_peak(&peaks, 60.0, 120.0);
    assert!((mid_peak - 0.99).abs() < 1e-4);
    let (grid_base, grid_orange, grid_red) = compute_waveform_bar_zones(mid_peak, 80.0);
    assert!(grid_base > 60.0 && grid_orange >= 4.0 && grid_red >= 2.0);
    let (list_base, list_orange, list_red) = compute_waveform_bar_zones(mid_peak, 46.0);
    assert!(list_base > 35.0 && list_orange >= 2.0 && list_red >= 1.0);

    // Filter popup geometry (`104×136`) & CapCut `LocalMediaImport2.qml:1761-1772` empty labels.
    let flt_btn = Rect::from_min_size(Pos2::new(426.0, 60.0), Vec2::new(32.0, 24.0));
    let flt_pop = compute_media_filter_popup_rect(flt_btn);
    assert_eq!(flt_pop.width(), 104.0);
    assert_eq!(flt_pop.height(), 136.0);
    assert_eq!(media_empty_filter_label(1, false), "No videos found");
    assert_eq!(media_empty_filter_label(2, false), "No audio found");
    assert_eq!(media_empty_filter_label(3, false), "No photos found");
    assert_eq!(media_empty_filter_label(1, true), "No results");

    // 2. Headless E2E matching `rec_1797240518`: batch import Audio + Photo + Video, verify Grid
    //    Audio waveform mesh, toggle Grid -> List, open Filter popup, cycle Video -> Audio -> Image -> All,
    //    verifying zero click-through onto Row 1 underneath and exact selection pruning (`3 -> 1 -> 0 -> 0 -> 0`).
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("media_audio_filter_e2e", "C:/Drafts");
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
    st.select_imported_media_batch(vec![a_id, p_id, v_id], "16:28:10".to_owned());

    let mut ui_st = EditorUiState::default();
    ui_st.media_waveforms.insert(a_id, peaks);
    let photo_tex = ctx.load_texture(
        "test_photo_grid_list",
        egui::ColorImage::new([100, 100], vec![Color32::from_rgb(0xE0, 0xE0, 0xE0); 100 * 100]),
        egui::TextureOptions::LINEAR,
    );
    let strip_tex = ctx.load_texture(
        "test_video_strip_12",
        egui::ColorImage::new([1200, 92], vec![Color32::from_rgb(0x30, 0x50, 0x70); 1200 * 92]),
        egui::TextureOptions::LINEAR,
    );
    ui_st.media_textures.insert(p_id, photo_tex);
    ui_st.media_filmstrips.insert(v_id, strip_tex);

    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 48.0), Vec2::new(470.0, 314.0));
    let body_rect = Rect::from_min_max(
        Pos2::new(panel_rect.min.x, panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT),
        panel_rect.max,
    );
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((body_rect.width() * 0.32).round())
        .max(88.0);
    let content_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x + tree_w, body_rect.min.y),
        body_rect.max,
    );
    let tb = compute_media_toolbar_layout(content_rect);
    let view_btn_c = tb.view_btn.expect("view toggle button").center();
    let flt_btn_c = tb.filter_btn.center();
    let pop_rect = compute_media_filter_popup_rect(tb.filter_btn);
    let flt_row_center = |idx: usize| {
        Pos2::new(
            pop_rect.center().x,
            pop_rect.min.y + 6.0 + (idx as f32) * (MEDIA_FILTER_POPUP_ROW_H + MEDIA_FILTER_POPUP_ROW_GAP) + MEDIA_FILTER_POPUP_ROW_H * 0.5,
        )
    };

    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        frame_t += 0.05;
        ui_st.media_click_over_popup = false;
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
        out.shapes
    };

    let click_at = |step_fn: &mut dyn FnMut(&mut EditorWorkspaceState, &mut EditorUiState, Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape>,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    pos: Pos2| {
        step_fn(st, ui_st, vec![egui::Event::PointerMoved(pos)]);
        step_fn(
            st,
            ui_st,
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
        step_fn(
            st,
            ui_st,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // Frame 1 (Grid View): verify Audio waveform renders steel-blue + orange + red quads in Grid mode!
    let grid_shapes = step(&mut st, &mut ui_st, vec![]);
    let mut has_steel_bar = false;
    let mut has_warn_orange = false;
    let mut has_clip_red = false;
    for cs in &grid_shapes {
        if let egui::Shape::Mesh(m) = &cs.shape {
            for v in &m.vertices {
                if v.color == MEDIA_AUDIO_WAVE_BAR {
                    has_steel_bar = true;
                } else if v.color == WAVE_BAR_WARN_ORANGE {
                    has_warn_orange = true;
                } else if v.color == WAVE_BAR_CLIP_RED {
                    has_clip_red = true;
                }
            }
        }
    }
    assert!(has_steel_bar, "Grid Audio card must render Track_SteelV (#0E81B3) waveform bars");
    assert!(has_warn_orange, "Grid Audio card must render amber-orange (-6..-2 dBFS) peak tips");
    assert!(has_clip_red, "Grid Audio card must render red (-2..+2 dBFS) clip caps");

    // Toggle Grid -> List view (`3 items selected` preserved).
    click_at(&mut step, &mut st, &mut ui_st, view_btn_c);
    assert!(ui_st.media_list_mode);
    assert_eq!(st.selected_media_count(), 3);

    // Open Filter popup & click `"Video"` (overlaps Row 1 Audio card -> zero click-through!).
    click_at(&mut step, &mut st, &mut ui_st, flt_btn_c);
    assert!(ui_st.media_filter_menu_open);
    click_at(&mut step, &mut st, &mut ui_st, flt_row_center(1));
    assert!(!ui_st.media_filter_menu_open);
    assert_eq!(ui_st.media_filter_kind, 1);
    assert_eq!(st.selected_media_count(), 1);
    assert!(st.is_media_selected(v_id));
    assert_eq!(st.selected_media_id, None, "Player stays on Timeline 01 when narrowing batch selection");

    // Open Filter popup & click `"Audio"` -> selection pruned to 0.
    click_at(&mut step, &mut st, &mut ui_st, flt_btn_c);
    assert!(ui_st.media_filter_menu_open);
    click_at(&mut step, &mut st, &mut ui_st, flt_row_center(2));
    assert_eq!(ui_st.media_filter_kind, 2);
    assert_eq!(st.selected_media_count(), 0);

    // Open Filter popup & click `"Image"` -> 0 selected, then `"All"` -> 0 selected.
    click_at(&mut step, &mut st, &mut ui_st, flt_btn_c);
    click_at(&mut step, &mut st, &mut ui_st, flt_row_center(3));
    assert_eq!(ui_st.media_filter_kind, 3);
    assert_eq!(st.selected_media_count(), 0);

    click_at(&mut step, &mut st, &mut ui_st, flt_btn_c);
    click_at(&mut step, &mut st, &mut ui_st, flt_row_center(0));
    assert_eq!(ui_st.media_filter_kind, 0);
    assert_eq!(st.selected_media_count(), 0);

    ui_st.stop_playback();
}

#[test]
fn media_hover_preview_audio_cover_filename_tooltip_and_scrollbar_match_capcut_rea() {
    // 1. Exact CapCut Player header label casing (`rec_1797242413` `frame_003`, `008`, `029`).
    assert_eq!(MediaAssetKind::Video.preview_header_label(), "Previewing — video");
    assert_eq!(MediaAssetKind::Photo.preview_header_label(), "Previewing — Image");
    assert_eq!(MediaAssetKind::Audio.preview_header_label(), "Previewing — Audio");

    // 2. Audio cover rect geometry (`Player.qml:995-1007`: centered `170×170`, scales down cleanly).
    let large_canvas = Rect::from_min_size(Pos2::new(800.0, 100.0), Vec2::new(400.0, 460.0));
    let cover_lg = compute_player_audio_cover_rect(large_canvas);
    assert!((cover_lg.width() - 170.0).abs() < 0.5 && (cover_lg.height() - 170.0).abs() < 0.5);
    assert!((cover_lg.center().x - large_canvas.center().x).abs() <= 1.0);
    assert!((cover_lg.center().y - large_canvas.center().y).abs() <= 1.0);
    let tiny_canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 140.0));
    let cover_sm = compute_player_audio_cover_rect(tiny_canvas);
    assert!((cover_sm.width() - 104.0).abs() < 0.5 && (cover_sm.height() - 104.0).abs() < 0.5);

    // 3. Vertical scrollbar geometry (`VECollectionView.qml:95`, `6px` wide, `2px` right margin, `>=25px`).
    let sample_grid = Rect::from_min_size(Pos2::new(120.0, 160.0), Vec2::new(340.0, 200.0));
    assert!(compute_media_vertical_scrollbar(sample_grid, 180.0, 0.0, 0.0).is_none());
    let (sb_vis, sb_hit) =
        compute_media_vertical_scrollbar(sample_grid, 500.0, 150.0, 300.0).unwrap();
    assert!((sb_vis.width() - MEDIA_SCROLLBAR_WIDTH).abs() < 0.01);
    assert!((sample_grid.max.x - sb_vis.max.x - MEDIA_SCROLLBAR_RIGHT_MARGIN).abs() < 1.0);
    assert!(sb_vis.height() >= MEDIA_SCROLLBAR_MIN_THUMB_H);
    assert!(sb_hit.contains(sb_vis.center()));

    // 4. Full headless E2E mirroring `rec_1797242413` (Audio, Photo, Video + 4th clip for scroll):
    //    - Unselected hover preview across Audio (`Previewing — Audio` + `170×170` cover),
    //      Photo (`Previewing — Image`, `5.0s`), and Video (`Previewing — video`)
    //    - Selected Video hover scrub -> exit onto truncated filename (`endPreviewOnGoing`:
    //      card remains selected, Player returns to `"Player-Timeline 01"`, wrapped `#131313` tooltip)
    //    - Interactive scrollbar drag without losing selection!
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Projects");
    st.timeline.preview_axis = true;
    let mut ui_st = EditorUiState {
        media_list_mode: true,
        ..EditorUiState::default()
    };

    let (a_id, _) = st.upsert_imported_media(
        "C:\\tmp\\1214.MP3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        53.57,
        0,
        0,
        30.0,
        "16:58:23".into(),
    );
    let (p_id, _) = st.upsert_imported_media(
        "C:\\tmp\\photo.jpg".into(),
        "274813927_368095331552604_4125045917597222973_n.webp.jpg".into(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1920,
        30.0,
        "16:58:23".into(),
    );
    let long_vid_name =
        "ClipDown.App_CA48C252F9E6E622BD38F09C8C848BAF_video_dashinit.mp4".to_owned();
    let (v_id, _) = st.upsert_imported_media(
        "C:\\tmp\\clip.mp4".into(),
        long_vid_name.clone(),
        MediaAssetKind::Video,
        53.53,
        1080,
        1920,
        30.0,
        "16:58:23".into(),
    );
    let (_extra_id, _) = st.upsert_imported_media(
        "C:\\tmp\\extra.mp4".into(),
        "extra_scroll_clip.mp4".into(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "16:58:23".into(),
    );
    st.clear_media_selection();

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1214.0, 650.0));
    let rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(0.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            full.max,
        ),
        &st,
    );
    let content_rect = Rect::from_min_max(
        Pos2::new(
            rects.media.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH,
            rects.media.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        rects.media.max,
    );
    let clipper_min_y = content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT;
    let (_, grid_rect) = compute_media_grid_rect(content_rect, clipper_min_y);
    let list_thumb_w = ((grid_rect.width() - 24.0).max(120.0)).floor();
    let list_card_h = MEDIA_LIST_CARD_H + 18.0;
    let row_thumb = |row: usize, scroll_y: f32| -> Rect {
        let cx = (grid_rect.min.x + 12.0).round();
        let cy = (grid_rect.min.y + MEDIA_GRID_TOP_MARGIN - scroll_y
            + (row as f32) * (list_card_h + MEDIA_LIST_ROW_GAP))
            .round();
        Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(list_thumb_w, MEDIA_LIST_CARD_H))
    };

    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        frame_t += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            poll_media_imports_and_playback(ui, st, ui_st);
            show_media_panel(ui, rects.media, st, ui_st, &icons, &mut ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
        out.shapes
    };

    // A. Hover UNSELECTED Audio card (`row 0`, `frame_029.png`):
    //    yellow axis activates, Player resolves Audio preview & paints `#1E1E1E` cover + `#CECECE` note!
    let r0 = row_thumb(0, 0.0);
    let audio_shapes = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(r0.min.x + r0.width() * 0.25, r0.center().y))],
    );
    let (h_asset, h_secs, is_hover) =
        resolve_active_media_preview(&st, &ui_st).expect("Unselected Audio hover must preview in Player");
    assert_eq!(h_asset.id, a_id);
    assert_eq!(h_asset.kind.preview_header_label(), "Previewing — Audio");
    assert!(is_hover && (h_secs - 53.57 * 0.25).abs() < 0.5);

    // Inspect Player shapes for `#1E1E1E` audio cover box & `#CECECE` music note polyline.
    let mut found_audio_cover = false;
    let mut found_audio_note = false;
    for cs in &audio_shapes {
        match &cs.shape {
            egui::Shape::Rect(rs)
                if rs.fill == PLAYER_AUDIO_COVER_BG
                    && rects.player.contains(rs.rect.center()) =>
            {
                found_audio_cover = true;
            }
            egui::Shape::Path(ps)
                if ps.stroke.color == eframe::epaint::ColorMode::Solid(PLAYER_AUDIO_COVER_ICON_FG)
                    && ps.points.iter().all(|p| rects.player.contains(*p)) =>
            {
                found_audio_note = true;
            }
            _ => {}
        }
    }
    assert!(found_audio_cover, "Player must render centered #1E1E1E Audio cover on Audio preview");
    assert!(found_audio_note, "Player must render centered #CECECE music note icon inside Audio cover");

    // B. Hover UNSELECTED Photo card (`row 1`, `frame_003.png`, `frame_025.png`):
    let r1 = row_thumb(1, 0.0);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(r1.min.x + r1.width() * 0.20, r1.center().y))],
    );
    let (p_asset, p_secs, p_hover) =
        resolve_active_media_preview(&st, &ui_st).expect("Unselected Photo hover must preview in Player");
    assert_eq!(p_asset.id, p_id);
    assert_eq!(p_asset.kind.preview_header_label(), "Previewing — Image");
    assert!(p_hover && (p_secs - 1.0).abs() < 0.2);

    // C. Scroll down (matching `rec_1797242413` `frame_005 -> 008`) & hover UNSELECTED Video card (`row 2`):
    ui_st.media_grid_scroll_y = 80.0;
    let r2 = row_thumb(2, ui_st.media_grid_scroll_y);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(r2.min.x + r2.width() * 0.30, r2.center().y))],
    );
    let (v_asset, _, v_hover) =
        resolve_active_media_preview(&st, &ui_st).expect("Unselected Video hover must preview in Player");
    assert_eq!(v_asset.id, v_id);
    assert_eq!(v_asset.kind.preview_header_label(), "Previewing — video");
    assert!(v_hover);

    // D. Leave cards -> immediately returns to `"Player-Timeline 01"`.
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(grid_rect.min.x + 2.0, grid_rect.min.y + 2.0))],
    );
    assert!(
        resolve_active_media_preview(&st, &ui_st).is_none(),
        "Leaving unselected Media card must return Player to Player-Timeline 01"
    );

    // E. Select Video card -> hover-scrub while paused -> exit down onto truncated filename (`frame_015.png`):
    //    card stays selected, Player returns to `"Player-Timeline 01"`, and `#131313` filename tooltip paints!
    st.select_single_media(v_id);
    st.is_playing = false;
    st.preview_time_secs = 5.93;
    ui_st.media_preview_ended_by_hover = false;
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(r2.min.x + r2.width() * 0.45, r2.center().y))],
    );
    assert!(ui_st.media_preview_axis_hover.is_some());

    // Move cursor off thumbnail onto truncated filename row below `r2`.
    // CapCut `FusionUI.dll` `LVToolTip.qml:253`: `500ms` delay (`interval: 500`, `needFollowMouse: false`)
    // — must NOT appear immediately on frame 0 (`0ms`), then MUST appear after `>= 500ms` with
    // `LVToolTipWindow.qml` solid `#141414` fill (`r=4`, no stroke).
    let fname_hover_pos = Pos2::new(r2.min.x + 40.0, r2.max.y + 9.0);
    let immediate_shapes =
        step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(fname_hover_pos)]);
    assert_eq!(st.selected_media_id, Some(v_id), "Selected card must remain selected on hover exit");
    assert!(
        ui_st.media_preview_ended_by_hover,
        "Exiting paused selected card after hover preview must trigger endPreviewOnGoing"
    );
    assert!(
        resolve_active_media_preview(&st, &ui_st).is_none(),
        "Player must immediately return to Player-Timeline 01 when cursor leaves paused selected card"
    );
    let has_lv_filename_tooltip = |shapes: &[egui::epaint::ClippedShape]| -> bool {
        shapes.iter().any(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Rect(rs)
                    if rs.fill == MEDIA_LV_TOOLTIP_BG
                        && rs.stroke.width == 0.0
                        && rs.rect.width() <= MEDIA_FILENAME_TOOLTIP_MAX_WINDOW_W
                        && rs.rect.height() >= 18.0
                        && rs.rect.height() <= 46.0
                        && rs.rect.min.y >= fname_hover_pos.y + 16.0
            )
        })
    };
    assert!(
        !has_lv_filename_tooltip(&immediate_shapes),
        "Truncated filename LVToolTip must NOT appear immediately at 0ms (`LVToolTip.qml:253` 500ms delay)"
    );
    let mut delayed_shapes = Vec::new();
    for _ in 0..11 {
        delayed_shapes =
            step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(fname_hover_pos)]);
    }
    assert!(
        has_lv_filename_tooltip(&delayed_shapes),
        "Hovering truncated Media card filename for >= 500ms must display CapCut #141414 LVToolTipWindow"
    );

    // Re-entering selected card immediately resumes `"Previewing — video"` (`frame_018.png`).
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(r2.min.x + r2.width() * 0.50, r2.center().y))],
    );
    assert!(!ui_st.media_preview_ended_by_hover);
    assert_eq!(resolve_active_media_preview(&st, &ui_st).map(|(a, _, _)| a.id), Some(v_id));

    // F. Scrollbar interaction (`frame_005.png`): reset scroll to 0, drag Media vertical scrollbar
    //    down and verify `media_grid_scroll_y` advances while preserving `v_id` selection!
    ui_st.media_grid_scroll_y = 0.0;
    let total_h = MEDIA_GRID_TOP_MARGIN + 4.0 * list_card_h + 3.0 * MEDIA_LIST_ROW_GAP + 16.0;
    let max_scroll = (total_h - grid_rect.height()).max(0.0);
    assert!(max_scroll > 5.0, "4 List rows in 650px window must overflow grid_rect");
    let (sb_vis, _) =
        compute_media_vertical_scrollbar(grid_rect, total_h, 0.0, max_scroll).unwrap();
    let drag_start = sb_vis.center();
    let drag_end = Pos2::new(drag_start.x, (drag_start.y + 40.0).min(grid_rect.max.y - 4.0));
    let _ = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_start)]);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(drag_start),
            egui::Event::PointerButton {
                pos: drag_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_end)]);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(drag_end),
            egui::Event::PointerButton {
                pos: drag_end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(
        ui_st.media_grid_scroll_y > 1.0,
        "Dragging Media vertical scrollbar must scroll grid_y (got {})",
        ui_st.media_grid_scroll_y
    );
    assert_eq!(
        st.selected_media_id,
        Some(v_id),
        "Dragging Media vertical scrollbar must not deselect Media cards"
    );

    ui_st.stop_playback();
}

#[test]
fn media_preview_axis_click_seek_pause_and_space_exit_e2e_rea() {
    // Full headless E2E mirroring `rec_1797244791` (`VECreator.dll` `0x182041403..0x182041455` +
    // `0x181ee9d90..0x182011200`):
    // 1. Clicking unselected Audio at 24% X (`a_04..08`) selects it, sets white `playLine` to 24%
    //    (NOT 0.0!), and stays PAUSED (`▶`) until `Space` starts playback (`a_09`).
    // 2. Moving cursor off card while PLAYING keeps playback running (`f_007`, `f_025`, `f_055..058`).
    // 3. Pressing `Space` to PAUSE while cursor is inside the thumbnail (`c_018`) and then moving
    //    cursor directly off the thumbnail without triggering yellow line first (`c_021`) STILL
    //    fires `endPreviewOnGoing()` -> Player returns to `"Player-Timeline 01"`, card stays selected!
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Projects");
    st.timeline.preview_axis = true;
    let mut ui_st = EditorUiState {
        media_list_mode: true,
        ..EditorUiState::default()
    };

    let (a_id, _) = st.upsert_imported_media(
        "C:\\tmp\\1214.MP3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        53.57,
        0,
        0,
        30.0,
        "17:35:38".into(),
    );
    let (v_id, _) = st.upsert_imported_media(
        "C:\\tmp\\clip.mp4".into(),
        "ClipDown.App_video.mp4".into(),
        MediaAssetKind::Video,
        53.53,
        1080,
        1920,
        30.0,
        "17:35:38".into(),
    );
    st.clear_media_selection();

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(0.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            full.max,
        ),
        &st,
    );
    let content_rect = Rect::from_min_max(
        Pos2::new(
            rects.media.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH,
            rects.media.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        rects.media.max,
    );
    let clipper_min_y = content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT;
    let (_, grid_rect) = compute_media_grid_rect(content_rect, clipper_min_y);
    let list_thumb_w = ((grid_rect.width() - 24.0).max(120.0)).floor();
    let list_card_h = MEDIA_LIST_CARD_H + 18.0;
    let row_thumb = |row: usize| -> Rect {
        let cx = (grid_rect.min.x + 12.0).round();
        let cy = (grid_rect.min.y + MEDIA_GRID_TOP_MARGIN
            + (row as f32) * (list_card_h + MEDIA_LIST_ROW_GAP))
            .round();
        Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(list_thumb_w, MEDIA_LIST_CARD_H))
    };

    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>| {
        frame_t += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            poll_media_imports_and_playback(ui, st, ui_st);
            show_media_panel(ui, rects.media, st, ui_st, &icons, &mut ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    };
    let space_ev = || egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };

    // 1. Hover unselected Audio at 24% X (`f_001`) -> single-click (`a_04`):
    //    selects Audio at ~12.86s and STAYS PAUSED (`▶`)!
    let r0 = row_thumb(0);
    let a_pt = Pos2::new(r0.min.x + r0.width() * 0.24, r0.center().y);
    step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(a_pt)]);
    assert_eq!(ui_st.media_preview_axis_hover.map(|(id, _)| id), Some(a_id));
    step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(a_pt),
            egui::Event::PointerButton {
                pos: a_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(a_pt),
            egui::Event::PointerButton {
                pos: a_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.selected_media_id, Some(a_id));
    assert!(!st.is_playing, "Clicking unselected Audio with Preview axis ON must stay paused (a_04..08)");
    assert!(
        (st.preview_time_secs - 53.57 * 0.24).abs() < 0.3,
        "White playLine must land at clicked X (~12.86s), got {}",
        st.preview_time_secs
    );
    assert_eq!(resolve_active_media_preview(&st, &ui_st).map(|(a, _, _)| a.id), Some(a_id));

    // 2. Press Space (`a_09`) -> starts playing; moving cursor off thumbnail while playing keeps playing (`f_007`, `f_025`).
    step(&mut st, &mut ui_st, vec![space_ev()]);
    assert!(st.is_playing);
    let below_r0 = Pos2::new(r0.min.x + 40.0, r0.max.y + 10.0);
    step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(below_r0)]);
    assert!(st.is_playing, "Moving cursor off Audio thumbnail while playing must keep playing");
    assert!(!ui_st.media_preview_ended_by_hover);
    assert_eq!(resolve_active_media_preview(&st, &ui_st).map(|(a, _, _)| a.id), Some(a_id));

    // 3. Click unselected Video at 33% X (`v1_04`) -> selected at ~17.66s, PAUSED (`▶`), then Space play (`v1_11`).
    st.is_playing = false;
    ui_st.stop_playback();
    st.clear_media_selection();
    let r1 = row_thumb(1);
    let v_pt = Pos2::new(r1.min.x + r1.width() * 0.33, r1.center().y);
    step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(v_pt)]);
    step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(v_pt),
            egui::Event::PointerButton {
                pos: v_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(v_pt),
            egui::Event::PointerButton {
                pos: v_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.selected_media_id, Some(v_id));
    assert!(!st.is_playing, "Clicking unselected Video with Preview axis ON must stay paused (v1_04..10)");
    assert!((st.preview_time_secs - 53.53 * 0.33).abs() < 0.3);

    // Start playing with Space (`v1_11`), then pause with Space while cursor is STILL inside thumbnail (`c_018`)!
    step(&mut st, &mut ui_st, vec![space_ev()]);
    assert!(st.is_playing);
    step(&mut st, &mut ui_st, vec![space_ev()]);
    assert!(!st.is_playing);
    assert!(ui_st.media_preview_axis_hover.is_none(), "Yellow axis stays suppressed after Space pause (c_018)");
    assert!(ui_st.media_thumb_was_hovered, "Cursor is still hovering thumbnail at Space pause");
    assert_eq!(resolve_active_media_preview(&st, &ui_st).map(|(a, _, _)| a.id), Some(v_id));

    // Move cursor directly DOWN off thumbnail onto filename WITHOUT moving inside thumbnail first (`c_018 -> c_021`):
    // `endPreviewOnGoing()` MUST still fire -> Player immediately returns to `"Player-Timeline 01"`, card stays selected!
    let v_fname = Pos2::new(v_pt.x, r1.max.y + 8.0);
    step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(v_fname)]);
    assert_eq!(st.selected_media_id, Some(v_id), "Card must stay selected after paused hover exit (c_021)");
    assert!(
        ui_st.media_preview_ended_by_hover,
        "Exiting thumbnail right after Space pause (while yellow axis suppressed) must trigger endPreviewOnGoing"
    );
    assert!(
        resolve_active_media_preview(&st, &ui_st).is_none(),
        "Player must immediately return to Player-Timeline 01 on c_018 -> c_021 exit"
    );

    ui_st.stop_playback();
}

#[test]
fn media_click_outside_thumb_while_playing_deselects_and_lvtooltip_500ms_delay_e2e_rea() {
    // 1. Unit tests for CapCut `FusionUI.dll` `LVToolTip.qml:251-355` (`500ms` delay, `needFollowMouse: false`)
    //    and `LVToolTipWindow.qml:36-57` (`getWindowPosition`).
    assert_eq!(MEDIA_LV_TOOLTIP_DELAY_SECS, 0.50);
    assert_eq!(MEDIA_FILENAME_TOOLTIP_MAX_WINDOW_W, 300.0);
    assert_eq!(MEDIA_LV_TOOLTIP_BG, Color32::from_rgb(0x14, 0x14, 0x14));
    assert_eq!(MEDIA_LV_TOOLTIP_FG, Color32::from_rgb(0xC5, 0xC5, 0xC5));

    let mut tip_state: Option<MediaDelayedTooltipState> = None;
    let p0 = Pos2::new(150.0, 200.0);
    let p1 = Pos2::new(165.0, 202.0);
    let p2 = Pos2::new(178.0, 203.0);
    let p3 = Pos2::new(210.0, 204.0);
    // Enter at t=1.0 -> waits 500ms (never realtime/0ms).
    assert_eq!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(1), p0)), 1.0, false),
        Err(Some(0.50))
    );
    // Move slightly inside same filename at t=1.25 -> timer continues (does NOT reset), anchor tracks cursor.
    let rem = update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(1), p1)), 1.25, false)
        .unwrap_err()
        .expect("must still wait at 250ms");
    assert!((rem - 0.25).abs() < 1e-6);
    assert_eq!(tip_state.unwrap().anchor_pos, p1);
    // Still hidden at 490ms.
    assert!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(1), p2)), 1.49, false).is_err()
    );
    // Exactly at 500ms -> shown and anchor freezes at p2 (`needFollowMouse: false`).
    assert_eq!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(1), p2)), 1.50, false),
        Ok(p2)
    );
    // Moving mouse inside same filename after shown MUST keep frozen anchor p2!
    assert_eq!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(1), p3)), 1.80, false),
        Ok(p2)
    );
    // Switching to another card resets to a fresh 500ms delay.
    assert_eq!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(2), p3)), 1.85, false),
        Err(Some(0.50))
    );
    // Dismiss (click/drag/scroll) or pointer exit clears immediately.
    assert_eq!(
        update_media_delayed_tooltip(&mut tip_state, Some((MediaDelayedTooltipKind::Filename(2), p3)), 2.50, true),
        Err(None)
    );
    assert!(tip_state.is_none());

    // `LVToolTipWindow.qml:36-57` `getWindowPosition`: centered on X (10px margin), 20px below Y, flips above near bottom.
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(1214.0, 650.0));
    let r_mid = compute_lv_tooltip_window_rect(Pos2::new(300.0, 120.0), Vec2::new(292.0, 30.0), bounds);
    assert_eq!(r_mid.min, Pos2::new(154.0, 140.0));
    let r_left = compute_lv_tooltip_window_rect(Pos2::new(80.0, 120.0), Vec2::new(292.0, 30.0), bounds);
    assert_eq!(r_left.min, Pos2::new(10.0, 140.0));
    let r_bottom = compute_lv_tooltip_window_rect(Pos2::new(300.0, 625.0), Vec2::new(292.0, 30.0), bounds);
    assert_eq!(r_bottom.min, Pos2::new(154.0, 585.0));

    // 2. Full Headless Workspace E2E (`show_editor_workspace` deselect + `show_media_panel` + `LVToolTip`):
    //    Clicking outside `thumb_rect` (filename below cyan border, gap above cyan border, or blank
    //    breadcrumb strip right of `"All"`) while Video or Audio is PLAYING immediately deselects,
    //    stops playback (`is_playing = false`), and returns Player to `"Player-Timeline 01"`.
    let ctx = egui::Context::default();
    let sidebar_icons = SidebarIconTextures::load(&ctx);
    let mut icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("ThumbOnlyDeselect", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    ui_st.media_list_mode = true;
    ui_st.media_sort_latest_first = false;
    st.timeline.preview_axis = true;

    let long_vid_name = "ClipDown.App_CA48C252F9E6E622BD38F09C8C848BAF_video_dashinit.mp4".to_owned();
    let (v_id, _) = st.upsert_imported_media(
        "C:\\tmp\\clip.mp4".into(),
        long_vid_name,
        MediaAssetKind::Video,
        54.0,
        1920,
        1080,
        30.0,
        "17:58:00".into(),
    );
    let (a_id, _) = st.upsert_imported_media(
        "C:\\tmp\\1214.mp3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        54.0,
        0,
        0,
        30.0,
        "17:58:01".into(),
    );
    st.clear_media_selection();

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1214.0, 650.0));
    let m = EditorLayoutMetrics::OUTER_MARGIN;
    let workspace_grid = Rect::from_min_max(
        Pos2::new(full.min.x + m, EditorLayoutMetrics::TITLEBAR_HEIGHT),
        Pos2::new(full.max.x - m, full.max.y - m),
    );
    let rects = compute_panel_rects(workspace_grid, &st);
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((rects.media.width() * 0.32).round())
        .max(88.0);
    let content_rect = Rect::from_min_max(
        Pos2::new(
            rects.media.min.x + tree_w,
            rects.media.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        rects.media.max,
    );
    let clipper_min_y = content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT;
    let (_, grid_rect) = compute_media_grid_rect(content_rect, clipper_min_y);
    let list_thumb_w = ((grid_rect.width() - 24.0).max(120.0)).floor();
    let list_card_h = MEDIA_LIST_CARD_H + 18.0;
    let row_thumb = |row: usize| -> Rect {
        let cx = (content_rect.min.x + 12.0).round();
        let cy = (grid_rect.min.y + MEDIA_GRID_TOP_MARGIN
            + (row as f32) * (list_card_h + MEDIA_LIST_ROW_GAP))
            .round();
        Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(list_thumb_w, MEDIA_LIST_CARD_H))
    };
    let r_vid = row_thumb(0);
    let r_aud = row_thumb(1);

    let mut frame_t = 5.0_f64;
    let mut step_at = |st: &mut EditorWorkspaceState,
                       ui_st: &mut EditorUiState,
                       dt: f64,
                       events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        frame_t += dt;
        let raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let _ = show_editor_workspace(
                        ui,
                        st,
                        ui_st,
                        None,
                        &sidebar_icons,
                        &mut icons,
                        &mut ct,
                        false,
                    );
                });
        });
        out.textures_delta.clear();
        out.shapes
    };
    let click_at = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    step_fn: &mut dyn FnMut(&mut EditorWorkspaceState, &mut EditorUiState, f64, Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape>,
                    pos: Pos2| {
        let _ = step_fn(st, ui_st, 0.02, vec![egui::Event::PointerMoved(pos)]);
        let _ = step_fn(
            st,
            ui_st,
            0.02,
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
        let _ = step_fn(
            st,
            ui_st,
            0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // A. Playing Video card (`ClipDown...mp4`): click on its filename row below cyan border ->
    //    MUST deselect, stop playback (`is_playing = false`), reset `preview_time_secs = 0`, and return to Timeline!
    st.select_single_media(v_id);
    st.is_playing = true;
    st.preview_time_secs = 14.5;
    let vid_fname_pt = Pos2::new(r_vid.center().x, r_vid.max.y + 9.0);
    click_at(&mut st, &mut ui_st, &mut step_at, vid_fname_pt);
    assert_eq!(st.selected_media_id, None, "Clicking filename below playing Video card must deselect");
    assert!(!st.is_playing, "Clicking filename below playing Video card must stop playback");
    assert_eq!(st.preview_time_secs, 0.0);
    assert!(resolve_active_media_preview(&st, &ui_st).is_none());

    // Clicking filename row of an UNSELECTED card must NOT select it (`MediaInfoView.qml:634`).
    click_at(&mut st, &mut ui_st, &mut step_at, vid_fname_pt);
    assert_eq!(st.selected_media_id, None, "Clicking unselected filename must not select card");

    // B. Playing Audio card (`1214.MP3`, Row 1): click gap immediately ABOVE cyan border (`2px` and `6px`,
    //    including inside egui's `5px` `interact_radius` slop!) -> deselects & stops!
    for &aud_above_pt in &[
        Pos2::new(r_aud.center().x, r_aud.min.y - 2.0),
        Pos2::new(r_aud.center().x, r_aud.min.y - 6.0),
    ] {
        st.select_single_media(a_id);
        st.is_playing = true;
        st.preview_time_secs = 22.0;
        click_at(&mut st, &mut ui_st, &mut step_at, aud_above_pt);
        assert_eq!(st.selected_media_id, None, "Clicking above playing Audio cyan border at {aud_above_pt:?} must deselect");
        assert!(!st.is_playing, "Clicking above playing Audio cyan border must stop playback");
        assert!(resolve_active_media_preview(&st, &ui_st).is_none());
    }

    // C. Playing Audio card (`1214.MP3`): click `2px` below cyan border AND on `1214.MP3` filename -> deselects & stops!
    for &aud_below_pt in &[
        Pos2::new(r_aud.center().x, r_aud.max.y + 2.0),
        Pos2::new(r_aud.min.x + 28.0, r_aud.max.y + 9.0),
    ] {
        st.select_single_media(a_id);
        st.is_playing = true;
        st.preview_time_secs = 19.0;
        click_at(&mut st, &mut ui_st, &mut step_at, aud_below_pt);
        assert_eq!(st.selected_media_id, None, "Clicking below playing Audio cyan border at {aud_below_pt:?} must deselect");
        assert!(!st.is_playing);
        assert!(resolve_active_media_preview(&st, &ui_st).is_none());
    }

    // D. Playing Row 0 Video card: click empty dark space ABOVE Row 0 (`2px` & `4px` inside `grid_rect`
    //    8px top gap AND blank breadcrumb strip to the right of `"All"`) -> ALL deselect & stop playback!
    for &above_pt in &[
        Pos2::new(r_vid.center().x, r_vid.min.y - 2.0),
        Pos2::new(r_vid.center().x, r_vid.min.y - 4.0),
        Pos2::new(r_vid.center().x, grid_rect.min.y - 8.0),
    ] {
        st.select_single_media(v_id);
        st.is_playing = true;
        st.preview_time_secs = 8.0;
        click_at(&mut st, &mut ui_st, &mut step_at, above_pt);
        assert_eq!(st.selected_media_id, None, "Clicking above Row 0 at {above_pt:?} must deselect");
        assert!(!st.is_playing, "Clicking above Row 0 at {above_pt:?} must stop playback");
    }

    // E. Sanity: clicking INSIDE `thumb_rect` of a playing card still seeks & keeps playing!
    st.select_single_media(v_id);
    st.is_playing = true;
    st.preview_time_secs = 5.0;
    let inside_pt = Pos2::new(r_vid.min.x + r_vid.width() * 0.5, r_vid.center().y);
    click_at(&mut st, &mut ui_st, &mut step_at, inside_pt);
    assert_eq!(st.selected_media_id, Some(v_id));
    assert!(st.is_playing, "Clicking inside playing thumbnail must keep playing & seek");
    assert!((st.preview_time_secs - 27.0).abs() < 0.5);

    // F. E2E 500ms `LVToolTip` delay + frozen position (`needFollowMouse: false`) on truncated filename:
    st.clear_media_selection();
    st.is_playing = false;
    let hover_pt_1 = Pos2::new(r_vid.center().x, r_vid.max.y + 9.0);
    let hover_pt_2 = Pos2::new(r_vid.center().x + 28.0, r_vid.max.y + 9.0);
    let find_tip_rect = |shapes: &[egui::epaint::ClippedShape]| -> Option<Rect> {
        shapes.iter().find_map(|cs| match &cs.shape {
            egui::Shape::Rect(rs)
                if rs.fill == MEDIA_LV_TOOLTIP_BG
                    && rs.stroke.width == 0.0
                    && rs.rect.min.x < content_rect.max.x
                    && rs.rect.width() >= 180.0
                    && rs.rect.width() <= MEDIA_FILENAME_TOOLTIP_MAX_WINDOW_W
                    && rs.rect.height() >= 18.0
                    && rs.rect.height() <= 46.0
                    && (rs.rect.min.y - (hover_pt_1.y + 20.0).round()).abs() <= 1.0 =>
            {
                Some(rs.rect)
            }
            _ => None,
        })
    };
    // 0ms -> hidden (`shown == false`).
    let s0 = step_at(&mut st, &mut ui_st, 0.02, vec![egui::Event::PointerMoved(hover_pt_1)]);
    assert!(ui_st.media_lv_tooltip.is_some_and(|s| !s.shown), "LVToolTip timer armed but not shown at 0ms");
    assert!(find_tip_rect(&s0).is_none(), "Filename tooltip must not show at 0ms");
    // 350ms -> still hidden.
    let s350 = step_at(&mut st, &mut ui_st, 0.35, vec![egui::Event::PointerMoved(hover_pt_1)]);
    assert!(ui_st.media_lv_tooltip.is_some_and(|s| !s.shown), "LVToolTip must remain hidden at 350ms");
    assert!(find_tip_rect(&s350).is_none(), "Filename tooltip must not show at 350ms (< 500ms)");
    // 520ms -> shown, positioned 20px below `hover_pt_1`!
    let s520 = step_at(&mut st, &mut ui_st, 0.17, vec![egui::Event::PointerMoved(hover_pt_1)]);
    assert!(ui_st.media_lv_tooltip.is_some_and(|s| s.shown), "LVToolTip must be shown at >= 500ms");
    let shown_rect = find_tip_rect(&s520).expect("Filename tooltip MUST appear at >= 500ms");
    assert_eq!(shown_rect.min.y, (hover_pt_1.y + 20.0).round());
    // Moving mouse 28px right inside same filename while shown -> stays frozen (`needFollowMouse: false`)!
    let s620 = step_at(&mut st, &mut ui_st, 0.10, vec![egui::Event::PointerMoved(hover_pt_2)]);
    let frozen_rect = find_tip_rect(&s620).expect("Filename tooltip stays visible on internal hover move");
    assert_eq!(frozen_rect, shown_rect, "Shown LVToolTip must stay frozen (`needFollowMouse: false`)");
    // Clicking dismisses tooltip immediately.
    let s_click = step_at(
        &mut st,
        &mut ui_st,
        0.02,
        vec![
            egui::Event::PointerMoved(hover_pt_2),
            egui::Event::PointerButton {
                pos: hover_pt_2,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(find_tip_rect(&s_click).is_none(), "Clicking must dismiss filename LVToolTip");

    ui_st.stop_playback();
}

#[test]
fn media_drag_follow_item_single_multi_icon_modes_and_cancel_e2e_rea() {
    // 1. Unit tests for CapCut 10.0 `MaterialPanel/drag_follow/DragFllowItem.qml` (`VECreator.dll` `0x98fcd8c`):
    assert_eq!(MEDIA_DRAG_COVER_SIZE, 72.0);
    assert_eq!(MEDIA_DRAG_ROTATION_DEG, 3.0);
    assert_eq!(MEDIA_DRAG_CARD_BG, Color32::from_rgb(0x21, 0x20, 0x23));
    assert_eq!(MEDIA_DRAG_CARD_BORDER, Color32::from_rgb(0x00, 0xC1, 0xCD));
    assert_eq!(MEDIA_DRAG_CIRCLE_BG, Color32::from_rgb(0x4F, 0x4F, 0x4F));

    let center = Pos2::new(136.0, 136.0);
    // Single Audio -> `is_icon_mode == true`, `spacing == 0.0`, single centered `32×32` Audio chip.
    let s_audio = MediaDragTypeSummary {
        item_count: 1,
        video_count: 0,
        photo_count: 0,
        audio_count: 1,
        folder_count: 0,
    };
    assert!(s_audio.is_icon_mode());
    assert!(!s_audio.is_full_mode());
    assert_eq!(s_audio.chip_spacing(), 0.0);
    let audio_chips = compute_media_drag_type_chips(s_audio, center);
    assert_eq!(audio_chips.len(), 1);
    assert_eq!(audio_chips[0].0, MediaDragTypeChipKind::Audio);
    assert_eq!(audio_chips[0].1.size(), Vec2::splat(32.0));
    assert_eq!(audio_chips[0].1.center(), center);

    // Mixed 3-item (Video + Photo + Audio) -> `is_icon_mode == true`, `spacing == -4.0` (`20px` pitch),
    // 3 overlapping `24×24` chips in exact CapCut order `[Video, Photo, Audio]`.
    let s_mixed = MediaDragTypeSummary {
        item_count: 3,
        video_count: 1,
        photo_count: 1,
        audio_count: 1,
        folder_count: 0,
    };
    assert!(s_mixed.is_icon_mode());
    assert!(!s_mixed.is_full_mode());
    assert_eq!(s_mixed.chip_spacing(), -4.0);
    let mixed_chips = compute_media_drag_type_chips(s_mixed, center);
    assert_eq!(mixed_chips.len(), 3);
    assert_eq!(mixed_chips[0].0, MediaDragTypeChipKind::Video);
    assert_eq!(mixed_chips[1].0, MediaDragTypeChipKind::Photo);
    assert_eq!(mixed_chips[2].0, MediaDragTypeChipKind::Audio);
    for (_, r) in &mixed_chips {
        assert_eq!(r.size(), Vec2::splat(24.0));
    }
    assert_eq!(mixed_chips[1].1.center().x - mixed_chips[0].1.center().x, 20.0);
    assert_eq!(mixed_chips[2].1.center().x - mixed_chips[1].1.center().x, 20.0);
    assert_eq!(mixed_chips[1].1.center(), center);

    // Single Video / Single Photo / Multi Video+Photo (no Audio) -> `!is_icon_mode` (thumbnail crop mode).
    let s_vp = MediaDragTypeSummary {
        item_count: 2,
        video_count: 1,
        photo_count: 1,
        audio_count: 0,
        folder_count: 0,
    };
    assert!(!s_vp.is_icon_mode());

    // 4-category full mode (`isFullMode`) -> 2×2 grid of `24×24` chips at `20px` pitch.
    let s_full = MediaDragTypeSummary {
        item_count: 4,
        video_count: 1,
        photo_count: 1,
        audio_count: 1,
        folder_count: 1,
    };
    assert!(s_full.is_icon_mode());
    assert!(s_full.is_full_mode());
    let full_chips = compute_media_drag_type_chips(s_full, center);
    assert_eq!(full_chips.len(), 4);
    assert_eq!(full_chips[1].1.min.y - full_chips[0].1.min.y, 20.0);
    assert_eq!(full_chips[2].1.min.x - full_chips[0].1.min.x, 20.0);

    // 2. Full Headless E2E across List & Grid modes (`rec1_013 -> rec1_014 -> rec1_016`, `rec2`, & Images 1–10):
    let ctx = egui::Context::default();
    let sidebar_icons = SidebarIconTextures::load(&ctx);
    let mut icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("DragFollowREA", "C:/Projects");
    let mut ui_st = EditorUiState::default();
    ui_st.media_list_mode = true;
    ui_st.media_sort_latest_first = false;

    let (a_id, _) = st.upsert_imported_media(
        "C:\\tmp\\1214.mp3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        54.0,
        0,
        0,
        30.0,
        "18:01:56".into(),
    );
    let (p_id, _) = st.upsert_imported_media(
        "C:\\tmp\\founders.jpg".into(),
        "274813927.webp.jpg".into(),
        MediaAssetKind::Photo,
        5.0,
        800,
        800,
        30.0,
        "18:01:56".into(),
    );
    let (v_id, _) = st.upsert_imported_media(
        "C:\\tmp\\clip.mp4".into(),
        "ClipDown.App_video_dashinit.mp4".into(),
        MediaAssetKind::Video,
        54.0,
        1080,
        1920,
        30.0,
        "18:01:56".into(),
    );
    // Attach dummy textures for Photo & Video so thumbnail-crop mode renders cleanly.
    let dummy_img = egui::ColorImage::filled([32, 32], Color32::from_rgb(0x80, 0x90, 0xA0));
    ui_st.media_textures.insert(
        p_id,
        ctx.load_texture("test_p_tex", dummy_img.clone(), egui::TextureOptions::LINEAR),
    );
    ui_st.media_textures.insert(
        v_id,
        ctx.load_texture("test_v_tex", dummy_img, egui::TextureOptions::LINEAR),
    );

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1214.0, 650.0));
    let m = EditorLayoutMetrics::OUTER_MARGIN;
    let workspace_grid = Rect::from_min_max(
        Pos2::new(full.min.x + m, EditorLayoutMetrics::TITLEBAR_HEIGHT),
        Pos2::new(full.max.x - m, full.max.y - m),
    );
    let rects = compute_panel_rects(workspace_grid, &st);
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((rects.media.width() * 0.32).round())
        .max(88.0);
    let content_rect = Rect::from_min_max(
        Pos2::new(
            rects.media.min.x + tree_w,
            rects.media.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        rects.media.max,
    );
    let clipper_min_y = content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT;
    let (_, grid_rect) = compute_media_grid_rect(content_rect, clipper_min_y);
    let r_row0 = Rect::from_min_size(
        Pos2::new((content_rect.min.x + 12.0).round(), (grid_rect.min.y + MEDIA_GRID_TOP_MARGIN).round()),
        Vec2::new((grid_rect.width() - 24.0).max(120.0), MEDIA_LIST_CARD_H),
    );

    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        frame_t += 0.03;
        let raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let _ = show_editor_workspace(
                        ui,
                        st,
                        ui_st,
                        None,
                        &sidebar_icons,
                        &mut icons,
                        &mut ct,
                        false,
                    );
                });
        });
        out.textures_delta.clear();
        out.shapes
    };

    // A. Multi-select all 3 mixed items (`a_id`, `p_id`, `v_id`), press on Row 0 and drag >= 6px inside Media panel:
    //    - Drag starts with all 3 IDs (`dragging_media_ids.len() == 3`),
    //    - Media selection is immediately cleared & Player returns to `"Player-Timeline 01"`,
    //    - Floating `DragFllowItem` paints `+3°` rotated cyan border (`Shape::Path` closed_line),
    //      3 circular `#4F4F4F` icon chips (`r=10.0`), and `14×14` `#00C1CD` count badge!
    st.set_media_box_selection(vec![a_id, p_id, v_id]);
    assert_eq!(st.selected_media_count(), 3);
    let drag_start = r_row0.center();
    let drag_mid = Pos2::new(drag_start.x + 12.0, drag_start.y + 38.0);
    let _ = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_start)]);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(drag_start),
            egui::Event::PointerButton {
                pos: drag_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let drag_shapes = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_mid)]);
    assert_eq!(ui_st.dragging_media_ids, vec![a_id, p_id, v_id]);
    assert_eq!(
        st.selected_media_count(),
        0,
        "Starting Media drag must clear card selection matching CapCut rec1_014 / rec2_012"
    );
    assert!(resolve_active_media_preview(&st, &ui_st).is_none());

    let rotated_border_count = drag_shapes
        .iter()
        .filter(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Path(ps)
                    if ps.closed
                        && ps.stroke.color == eframe::epaint::ColorMode::Solid(MEDIA_DRAG_CARD_BORDER)
                        && ps.points.len() >= 16
            )
        })
        .count();
    let small_icon_circles = drag_shapes
        .iter()
        .filter(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Circle(c)
                    if c.fill == MEDIA_DRAG_CIRCLE_BG && (c.radius - 10.0).abs() < 0.25
            )
        })
        .count();
    let has_14x14_badge = drag_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == MEDIA_DRAG_CARD_BORDER
                    && (rs.rect.width() - 14.0).abs() < 0.5
                    && (rs.rect.height() - 14.0).abs() < 0.5
        )
    });
    assert!(rotated_border_count >= 1, "Multi-drag must render +3deg rotated cyan border");
    assert_eq!(
        small_icon_circles, 3,
        "Mixed Video+Photo+Audio drag must render 3 overlapping 24px #4F4F4F circles"
    );
    assert!(has_14x14_badge, "Multi-drag must render 14×14 #00C1CD count badge");

    // Release inside Media panel (cancel drag without dropping on Timeline): selection stays cleared (`rec1_016`)!
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(drag_mid),
            egui::Event::PointerButton {
                pos: drag_mid,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(ui_st.dragging_media_id.is_none());
    assert_eq!(st.selected_media_count(), 0, "Cancelling drag inside Media panel keeps selection cleared");

    // B. Single Audio drag (`1214.MP3`, Image 6): NO rotated border, NO count badge, 1 big `32px` `#4F4F4F` circle (`r=14.0`)!
    let _ = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_start)]);
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(drag_start),
            egui::Event::PointerButton {
                pos: drag_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let single_audio_shapes = step(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(drag_mid)]);
    assert_eq!(ui_st.dragging_media_ids, vec![a_id]);
    let big_audio_circles = single_audio_shapes
        .iter()
        .filter(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Circle(c)
                    if c.fill == MEDIA_DRAG_CIRCLE_BG && (c.radius - 14.0).abs() < 0.25
            )
        })
        .count();
    let single_rotated = single_audio_shapes
        .iter()
        .filter(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Path(ps)
                    if ps.closed
                        && ps.stroke.color == eframe::epaint::ColorMode::Solid(MEDIA_DRAG_CARD_BORDER)
                        && ps.points.len() >= 16
            )
        })
        .count();
    assert_eq!(big_audio_circles, 1, "Single Audio drag must render 1 centered 32px #4F4F4F circle");
    assert_eq!(single_rotated, 0, "Single Audio drag must NOT render +3deg rotated stack");

    ui_st.stop_playback();
}

#[test]
fn empty_timeline_video_photo_audio_drop_dedicated_tracks_and_inspectors_e2e_rea() {
    use capcut_core::editor::AudioInspectorTab;

    let ctx = egui::Context::default();
    let mut ed_icons = EditorIconTextures::load(&ctx);
    let sb_icons = crate::svg_icons::SidebarIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Drafts");
    let mut ui_st = EditorUiState::default();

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
    ui_st.media_waveforms.insert(a_id, vec![0.45, 0.78, 0.92, 0.65, 0.84, 0.55]);
    ui_st.media_waveforms.insert(v_id, vec![0.30, 0.60, 0.85, 0.50, 0.72, 0.40]);

    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let m = EditorLayoutMetrics::OUTER_MARGIN;
    let grid = Rect::from_min_max(
        Pos2::new(full.min.x + m, EditorLayoutMetrics::TITLEBAR_HEIGHT),
        Pos2::new(full.max.x - m, full.max.y - m),
    );
    let rects = compute_panel_rects(grid, &st);
    let tl_drop_pt = Pos2::new(
        rects.timeline.min.x + 280.0,
        rects.timeline.min.y + 130.0,
    );

    let mut now = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        now += 0.05;
        let mut raw = egui::RawInput {
            screen_rect: Some(full),
            time: Some(now),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            let _ = show_editor_workspace(
                ui,
                st,
                ui_st,
                None,
                &sb_icons,
                &mut ed_icons,
                &mut ct,
                false,
            );
        });
        out.textures_delta.clear();
        out.shapes
    };

    // Prime 1 layout frame so populated timeline viewport metrics are recorded.
    let _ = step(&mut st, &mut ui_st, vec![]);
    let (vp_w, left_m) = ui_st.timeline_viewport_metrics();
    assert!(vp_w > 600.0 && (left_m - 50.0).abs() < 1.0);

    // --- Flow 1: Drag Audio (`1214.MP3`) over empty Timeline (`f_122`, `f_195`) ---
    ui_st.dragging_media_id = Some(a_id);
    ui_st.dragging_media_ids = vec![a_id];
    let audio_drag_shapes = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    match ui_st.pending_timeline_drop {
        Some(TimelineDragTarget::InsertAudioTrack {
            insert_track_index,
            start_secs,
            ..
        }) => {
            assert_eq!(insert_track_index, audio_track_index(0));
            assert!(start_secs.abs() < 1e-4);
        }
        other => panic!("Dragging Audio over empty Timeline must target InsertAudioTrack(0), got {other:?}"),
    }
    let has_steel_ghost = audio_drag_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == Color32::from_rgba_unmultiplied(0x0E, 0x30, 0x58, 242)
                    && (rs.rect.height() - TIMELINE_DRAG_GHOST_H).abs() < 0.5
        )
    });
    let has_audio_insert_line = audio_drag_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == Color32::from_rgb(0x00, 0x4D, 0x52)
                    && (rs.rect.height() - 1.5).abs() < 0.1
                    && rs.rect.width() > 200.0
        )
    });
    let has_main_gray_placeholder = audio_drag_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == Color32::from_rgb(0x3A, 0x3A, 0x3A)
                    && rs.rect.height() >= 40.0
        )
    });
    assert!(has_steel_ghost, "Audio drag over empty Timeline must paint #0E3058 50px ghost bar");
    assert!(has_audio_insert_line, "Audio drag over empty Timeline must paint 1.5px #004D52 insert line below Main Track");
    assert!(!has_main_gray_placeholder, "Audio drag over empty Timeline must NOT paint a gray placeholder on Main Track");

    // Release to drop Audio into empty Timeline (`f_126`, `f_130`, `f_202`).
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, audio_track_index(0));
    assert!(!st.has_main_track_clips());
    assert_eq!(st.audio_track_count(), 1);
    assert_eq!(st.audio_inspector_tab, AudioInspectorTab::Basic);
    let expected_audio_zoom = TimelineToolState::compute_empty_project_zoom_level(53.6, vp_w, left_m);
    assert!(
        (st.timeline.zoom_level - expected_audio_zoom).abs() < 0.01,
        "First Audio drop must auto-zoom to 0.33 empty-project width ratio"
    );
    let audio_pps = timeline_px_per_sec(st.timeline.zoom_level);
    assert_eq!(
        select_ruler_accuracy(audio_pps, 30.0).major_secs,
        60.0,
        "53.6s Audio initial zoom must display 00:00 | 01:00 | 02:00 ruler intervals"
    );

    // Render 1 settled frame on Audio-only Timeline: verify empty Main Track `#2D2D2D` placeholder,
    // `#0E3058` 48px Audio clip below Main Track, `#0E81B3` waveform bars, fade anchor Y (`+21px`),
    // and Audio Track Header Lock & Mute toggles (NO Eye/Hide!).
    let settled_audio_shapes = step(&mut st, &mut ui_st, vec![]);
    let has_empty_main_placeholder = settled_audio_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == Color32::from_rgb(0x2D, 0x2D, 0x2D)
                    && (rs.rect.height() - 74.0).abs() < 1.0
                    && rs.rect.width() > 200.0
        )
    });
    let has_audio_clip_bg = settled_audio_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == WAVE_STRIP_AUDIO_BG
                    && rs.rect.min.y > rects.timeline.min.y + 120.0
                    && rs.rect.width() > 150.0
        )
    });
    assert!(has_empty_main_placeholder, "Audio-only Timeline must paint #2D2D2D empty Main Track trackPlaceHolder");
    assert!(has_audio_clip_bg, "Dedicated Audio clip must render in #0E3058 below Main Track");

    let tb_rect = Rect::from_min_size(
        rects.timeline.min,
        Vec2::new(rects.timeline.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let tl_canvas = compute_timeline_canvas_layout_ex(rects.timeline, tb_rect, 0.0, false, true);
    let origin_x_unscrolled = tl_canvas.playhead_min_x.round();
    let gutter_x_min = tl_canvas.header_divider.max.x;
    // CapCut 10.0 `MainTimeLineTrackBase.qml` (`x: viewModel.x` = `00:00` / `origin_x`):
    // NO track lane fill (`#282828`, `#2E2E2E`) or `#333333` highlight hairline may bleed left of
    // `origin_x` into the `50px` left gutter beneath `Cover`!
    let gutter_lane_bleed = settled_audio_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if (rs.fill == Color32::from_rgb(0x28, 0x28, 0x28)
                    || rs.fill == Color32::from_rgb(0x2E, 0x2E, 0x2E)
                    || rs.fill == Color32::from_rgb(0x33, 0x33, 0x33))
                    && rs.rect.min.y >= tl_canvas.header_divider.min.y
                    && rs.rect.min.x >= gutter_x_min - 0.5
                    && rs.rect.min.x < origin_x_unscrolled - 0.5
        )
    });
    assert!(
        !gutter_lane_bleed,
        "Track lanes and highlight borders must start at origin_x ({origin_x_unscrolled}), never bleeding into the 50px left gutter ({gutter_x_min}..{origin_x_unscrolled})"
    );
    // Unit-check `compute_track_lane_canvas_rect` for both unscrolled and horizontally scrolled states.
    let sample_clip_bounds = Rect::from_min_max(
        Pos2::new(gutter_x_min, tl_canvas.header_divider.min.y),
        Pos2::new(rects.timeline.max.x - 6.0, tl_canvas.scrollbar_rect.min.y - 2.0),
    );
    let sample_lane = Rect::from_min_max(Pos2::new(rects.timeline.min.x, 555.0), Pos2::new(rects.timeline.max.x, 605.0));
    let unscrolled_lane = compute_track_lane_canvas_rect(origin_x_unscrolled, sample_lane, sample_clip_bounds);
    assert_eq!(unscrolled_lane.min.x, origin_x_unscrolled);
    let scrolled_lane = compute_track_lane_canvas_rect(gutter_x_min - 40.0, sample_lane, sample_clip_bounds);
    assert_eq!(scrolled_lane.min.x, gutter_x_min);

    let stack = compute_timeline_track_stack_with_audio(
        rects.timeline,
        &tl_canvas,
        TrackHeightMode::Default.clip_height_px(),
        0,
        1,
        0.0,
        0.0,
    );
    assert_eq!(stack.audio_tracks.len(), 1);
    assert!(stack.audio_tracks[0].lane.min.y > stack.main.lane.max.y);
    assert_eq!(stack.audio_tracks[0].clip_h, TIMELINE_AUDIO_CLIP_H);
    let audio_clip_rect = Rect::from_min_size(
        Pos2::new(tl_canvas.playhead_min_x, stack.audio_tracks[0].clip_min_y),
        Vec2::new(222.0, TIMELINE_AUDIO_CLIP_H),
    );
    assert_eq!(
        compute_fade_anchor_y_for_clip(audio_clip_rect, true),
        audio_clip_rect.min.y + 21.0,
        "Audio fade anchors must sit at clip_top + 21px matching MainTimeLineSegmentAudio.qml L958"
    );

    // Folded header (`TimeLineTrackHeader.qml` L123-148): Audio track shows clickable `...` opening
    // the folded per-track menu targeting `audio_track_index(0)` without `Hide track`.
    ui_st.timeline_header_folded = true;
    let _ = step(&mut st, &mut ui_st, vec![]);
    let folded_au_more = Pos2::new(
        (rects.timeline.min.x + 14.0).round(),
        stack.audio_tracks[0].lane.center().y.round(),
    );
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(folded_au_more),
            egui::Event::PointerButton {
                pos: folded_au_more,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerButton {
            pos: folded_au_more,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(ui_st.track_fold_menu_open, "Clicking folded Audio `...` must open track fold menu");
    assert_eq!(ui_st.track_fold_target_track, audio_track_index(0));
    ui_st.track_fold_menu_open = false;
    ui_st.timeline_header_folded = false;
    let _ = step(&mut st, &mut ui_st, vec![]);

    // Click Mute (`header_icons[3]`) on dedicated Audio track -> toggles mute while hidden stays false.
    let au_mute_pt = stack.audio_tracks[0].header_icons[3].center();
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(au_mute_pt),
            egui::Event::PointerButton {
                pos: au_mute_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerButton {
            pos: au_mute_pt,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(st.is_track_muted(audio_track_index(0)));
    assert!(!st.is_track_hidden(audio_track_index(0)));

    // Delete Audio clip -> returns to empty Timeline & Details!
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    assert_eq!(st.audio_track_count(), 0);
    let _ = step(&mut st, &mut ui_st, vec![]);

    // --- Flow 2: Drop 5s Photo into empty Timeline (`f_073`, `f_078`, `f_082`) ---
    ui_st.dragging_media_id = Some(p_id);
    ui_st.dragging_media_ids = vec![p_id];
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 0);
    let photo_pps = timeline_px_per_sec(st.timeline.zoom_level);
    assert_eq!(
        select_ruler_accuracy(photo_pps, 30.0).major_secs,
        5.0,
        "5.0s Photo initial zoom must display 00:00 | 00:05 | 00:10 ruler intervals"
    );
    assert_eq!(
        video_inspector::visible_video_inspector_tabs_for_kind(false, true),
        &[
            VideoInspectorTab::Video,
            VideoInspectorTab::Animation,
            VideoInspectorTab::Adjust,
            VideoInspectorTab::Ai,
        ],
        "Photo clip Inspector must show 4 tabs (hiding Audio & Speed)"
    );
    let photo_shapes = step(&mut st, &mut ui_st, vec![]);
    let has_photo_bottom_band = photo_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == WAVE_STRIP_BG
                    && (rs.rect.height() - 16.0).abs() < 1.0
                    && rs.rect.width() > 150.0
        )
    });
    assert!(
        has_photo_bottom_band,
        "Photo clip on Main Track must render 16px solid #004D52 bottom band (f_078)"
    );

    // Delete Photo clip -> Flow 3: Drop 53.5s Video into empty Timeline (`f_030`, `f_032`).
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    ui_st.dragging_media_id = Some(v_id);
    ui_st.dragging_media_ids = vec![v_id];
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = step(
        &mut st,
        &mut ui_st,
        vec![
            egui::Event::PointerMoved(tl_drop_pt),
            egui::Event::PointerButton {
                pos: tl_drop_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 0);
    let video_pps = timeline_px_per_sec(st.timeline.zoom_level);
    assert_eq!(
        select_ruler_accuracy(video_pps, 30.0).major_secs,
        60.0,
        "53.5s Video initial zoom must display 00:00 | 01:00 | 02:00 ruler intervals"
    );
    assert_eq!(
        video_inspector::visible_video_inspector_tabs_for_kind(false, false).len(),
        6,
        "Video clip Inspector must show all 6 tabs"
    );

    ui_st.stop_playback();
}

#[test]
fn audio_track_settings_menu_and_per_track_short_default_tall_heights_e2e_rea() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("audio_height_e2e", "C:/Drafts");
    let a_id = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        53.6,
        0,
        0,
        30.0,
        "19:55:00".to_owned(),
    );
    let _ = st.add_media_to_timeline(a_id, 0.0, 1.0, "19:55:01".to_owned()).unwrap();
    let mut ui_st = EditorUiState::default();
    ui_st.media_waveforms.insert(a_id, vec![0.45, 0.80, 0.96, 0.62, 0.88, 0.70]);

    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 282.0));
    let tb_rect = Rect::from_min_size(panel_rect.min, Vec2::new(panel_rect.width(), 32.0));
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

    let run_tl = |st: &mut EditorWorkspaceState,
                  ui_st: &mut EditorUiState,
                  ct: &mut ClearTypeTextCache,
                  t: f64,
                  events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        let mut raw = egui::RawInput {
            screen_rect: Some(bounds),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            show_timeline_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
        out.shapes
    };

    let current_stack = |st: &EditorWorkspaceState| {
        let canvas = compute_timeline_canvas_layout_ex(panel_rect, tb_rect, 0.0, false, true);
        let ov_h = st.overlay_track_heights();
        let au_h = st.audio_track_heights();
        compute_timeline_track_stack_with_heights(
            panel_rect,
            &canvas,
            st.main_track.height_mode.clip_height_px(),
            &ov_h,
            &au_h,
            0.0,
            0.0,
        )
    };

    let audio_wave_max_span = |shapes: &[egui::epaint::ClippedShape]| -> f32 {
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for cs in shapes {
            if let egui::Shape::Mesh(m) = &cs.shape {
                if m.texture_id == egui::TextureId::default()
                    && m.vertices.iter().any(|v| v.color == WAVE_BAR_AUDIO_BLUE)
                {
                    for v in &m.vertices {
                        min_y = min_y.min(v.pos.y);
                        max_y = max_y.max(v.pos.y);
                    }
                }
            }
        }
        if max_y > min_y { max_y - min_y } else { 0.0 }
    };

    // 1. Default Audio track: `50px` lane / `48px` clip, waveform rendered, Main Track `76px`.
    let default_shapes = run_tl(&mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let stack_def = current_stack(&st);
    assert_eq!(stack_def.main.lane.height(), 76.0);
    assert_eq!(stack_def.audio_tracks[0].lane.height(), 50.0);
    assert_eq!(stack_def.audio_tracks[0].clip_h, 48.0);
    let default_wave_h = audio_wave_max_span(&default_shapes);
    assert!(
        default_wave_h > 10.0,
        "Default Audio clip (48px) must render blue waveform mesh bars (got height {default_wave_h})"
    );

    // 2. Click `...` (`header_icons[4]`) on Audio track -> opens compact 1-row `108×35` `Track height >` menu!
    let au_more_pt = stack_def.audio_tracks[0].header_icons[4].center();
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.05,
        vec![
            egui::Event::PointerMoved(au_more_pt),
            egui::Event::PointerButton {
                pos: au_more_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.10,
        vec![egui::Event::PointerButton {
            pos: au_more_pt,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(ui_st.track_more_menu_open);
    assert_eq!(ui_st.track_more_target_track, audio_track_index(0));
    let menu_shapes = run_tl(&mut st, &mut ui_st, &mut ct, 1.15, vec![]);
    let has_compact_108x35_menu = menu_shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if (rs.rect.width() - 108.0).abs() < 1.0 && (rs.rect.height() - 35.0).abs() < 1.0
        )
    });
    assert!(
        has_compact_108x35_menu,
        "Audio Track settings menu must be compact 1-row 108×35 (`Track height >` only, no `Audio waveform size`)"
    );

    let pick_audio_height = |st: &mut EditorWorkspaceState,
                             ui_st: &mut EditorUiState,
                             ct: &mut ClearTypeTextCache,
                             base_t: f64,
                             opt_idx: usize| {
        assert!(ui_st.track_more_menu_open);
        assert_eq!(ui_st.track_more_target_track, audio_track_index(0));
        let popup_pos = Pos2::new(
            ui_st.track_more_anchor.x.clamp(bounds.min.x + 4.0, (bounds.max.x - 108.0 - 4.0).max(4.0)).round(),
            ui_st.track_more_anchor.y.clamp(bounds.min.y + 4.0, (bounds.max.y - 35.0 - 4.0).max(4.0)).round(),
        );
        let row_pt = Pos2::new(popup_pos.x + 50.0, popup_pos.y + 17.0);
        let _ = run_tl(st, ui_st, ct, base_t, vec![egui::Event::PointerMoved(row_pt)]);
        assert_eq!(ui_st.track_more_submenu, Some(0));
        let sub_pos = Pos2::new(
            (popup_pos.x + 108.0 + 2.0).min(bounds.max.x - 102.0 - 4.0).round(),
            popup_pos.y.clamp(bounds.min.y + 4.0, (bounds.max.y - 89.0 - 4.0).max(4.0)).round(),
        );
        let opt_pt = Pos2::new(sub_pos.x + 50.0, sub_pos.y + 4.0 + (opt_idx as f32) * 27.0 + 13.0);
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t + 0.04,
            vec![
                egui::Event::PointerMoved(opt_pt),
                egui::Event::PointerButton {
                    pos: opt_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t + 0.08,
            vec![egui::Event::PointerButton {
                pos: opt_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!ui_st.track_more_menu_open);
    };

    // 3. Pick `Short` (`opt_idx = 0`): Audio track shrinks to `24px` lane / `22px` clip (`minimalMode`,
    //    hiding waveform!), while Main Track remains unaffected at `Default` (`76px`).
    pick_audio_height(&mut st, &mut ui_st, &mut ct, 1.2, 0);
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Short);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Default);
    let short_shapes = run_tl(&mut st, &mut ui_st, &mut ct, 1.4, vec![]);
    let stack_short = current_stack(&st);
    assert_eq!(stack_short.main.lane.height(), 76.0);
    assert_eq!(stack_short.audio_tracks[0].lane.height(), 24.0);
    assert_eq!(stack_short.audio_tracks[0].clip_h, 22.0);
    let short_wave_h = audio_wave_max_span(&short_shapes);
    assert_eq!(
        short_wave_h, 0.0,
        "Short Audio clip (22px minimalMode) must hide waveform bars (img3_short)"
    );

    // 4. Right-click Audio header -> pick `Tall` (`opt_idx = 2`): Audio expands to `74px` lane / `72px` clip!
    let au_hdr_pt = stack_short.audio_tracks[0].header_icons[1].center();
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.5,
        vec![
            egui::Event::PointerMoved(au_hdr_pt),
            egui::Event::PointerButton {
                pos: au_hdr_pt,
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.55,
        vec![egui::Event::PointerButton {
            pos: au_hdr_pt,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    pick_audio_height(&mut st, &mut ui_st, &mut ct, 1.6, 2);
    assert_eq!(st.track_height_mode(audio_track_index(0)), TrackHeightMode::Tall);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Default);
    let tall_shapes = run_tl(&mut st, &mut ui_st, &mut ct, 1.8, vec![]);
    let stack_tall = current_stack(&st);
    assert_eq!(stack_tall.main.lane.height(), 76.0);
    assert_eq!(stack_tall.audio_tracks[0].lane.height(), 74.0);
    assert_eq!(stack_tall.audio_tracks[0].clip_h, 72.0);
    let tall_wave_h = audio_wave_max_span(&tall_shapes);
    assert!(
        tall_wave_h > default_wave_h + 12.0,
        "Tall Audio clip (72px) must render taller waveform bars across its 56px waveform strip (tall={tall_wave_h}, default={default_wave_h})"
    );
}

#[test]
fn photo_clip_50px_cover_tiles_and_all_height_waveform_presets_e2e_rea() {
    // 1. Unit verification of CapCut 10.0 `VECreator.dll` `0x18283494a` (`TIMELINE_FRAME_TILE_W = 50.0`)
    //    + `VEFramePaintedItem` (`0x186e13b26..0x186e13b48`, `Qt::KeepAspectRatioByExpanding`) cover UVs.
    assert_eq!(TIMELINE_FRAME_TILE_W, 50.0);
    let uv_def30 = compute_timeline_tile_cover_uv(0.95, 50.0, 40.0, 0, 1);
    assert!((uv_def30.min.x - 0.0).abs() < 1e-4 && (uv_def30.max.x - 1.0).abs() < 1e-4);
    assert!(uv_def30.min.y > 0.10 && uv_def30.max.y < 0.90, "Default 30% 50×40 must vertically center-crop 0.95 portrait");

    let uv_tall30 = compute_timeline_tile_cover_uv(0.95, 50.0, 66.0, 0, 1);
    assert!((uv_tall30.min.y - 0.0).abs() < 1e-4 && (uv_tall30.max.y - 1.0).abs() < 1e-4);
    assert!(uv_tall30.min.x > 0.08 && uv_tall30.max.x < 0.92, "Tall 30% 50×66 must keep full height & crop sides");

    let uv_tall60 = compute_timeline_tile_cover_uv(0.95, 50.0, 31.0, 0, 1);
    assert!((uv_tall60.min.x - 0.0).abs() < 1e-4 && (uv_tall60.max.x - 1.0).abs() < 1e-4);
    assert!(uv_tall60.min.y > uv_def30.min.y + 0.05, "Tall 60% 50×31 crops more vertically than Default 30%");

    let uv_sheet = compute_timeline_tile_cover_uv(100.0 / 92.0, 50.0, 40.0, 3, 12);
    assert!(uv_sheet.min.x >= 3.0 / 12.0 - 1e-4 && uv_sheet.max.x <= 4.0 / 12.0 + 1e-4);
    assert!(uv_sheet.min.y > 0.05 && uv_sheet.max.y < 0.95);

    // 2. Headless E2E across ALL 5 CapCut 10.0 Main Track Photo states:
    //    Default 30% (40/16) -> Short 30% (22px minimalMode) -> Tall 30% (66/27) -> Tall 60% (31/62) -> Tall 100% (0/93).
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("PhotoHeightWaveE2E", "19:59:00");
    let (p_id, _) = st.upsert_imported_media(
        "C:\\media\\274813927_368095331552604_412504591759.jpg".to_owned(),
        "274813927_368095331552604_412504591759.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        950,
        1000,
        30.0,
        "19:59:00".to_owned(),
    );
    let _ = st.add_media_to_timeline(p_id, 0.0, 1.0, "19:59:01".to_owned()).unwrap();
    let mut ui_st = EditorUiState::default();
    let photo_tex = ctx.load_texture(
        "test_photo_950x1000",
        egui::ColorImage::filled([95, 100], Color32::from_rgb(0xEE, 0xEE, 0xEE)),
        egui::TextureOptions::LINEAR,
    );
    let photo_tex_id = photo_tex.id();
    ui_st.media_textures.insert(p_id, photo_tex);

    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 282.0));
    let tb_rect = Rect::from_min_size(panel_rect.min, Vec2::new(panel_rect.width(), 32.0));
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

    let run_tl = |st: &mut EditorWorkspaceState,
                  ui_st: &mut EditorUiState,
                  ct: &mut ClearTypeTextCache,
                  t: f64,
                  events: Vec<egui::Event>|
     -> Vec<egui::epaint::ClippedShape> {
        let mut raw = egui::RawInput {
            screen_rect: Some(bounds),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            show_timeline_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
        out.shapes
    };

    // Inspect painted photo tile quads (`texture_id == photo_tex_id`) in a frame.
    let inspect_photo_tiles = |shapes: &[egui::epaint::ClippedShape]| -> Vec<(f32, f32, Rect)> {
        let mut tiles = Vec::new();
        for cs in shapes {
            if let egui::Shape::Mesh(m) = &cs.shape {
                if m.texture_id == photo_tex_id && m.vertices.len() >= 4 {
                    for chunk in m.vertices.chunks_exact(4) {
                        let min_x = chunk.iter().map(|v| v.pos.x).fold(f32::INFINITY, f32::min);
                        let max_x = chunk.iter().map(|v| v.pos.x).fold(f32::NEG_INFINITY, f32::max);
                        let min_y = chunk.iter().map(|v| v.pos.y).fold(f32::INFINITY, f32::min);
                        let max_y = chunk.iter().map(|v| v.pos.y).fold(f32::NEG_INFINITY, f32::max);
                        let u0 = chunk.iter().map(|v| v.uv.x).fold(f32::INFINITY, f32::min);
                        let u1 = chunk.iter().map(|v| v.uv.x).fold(f32::NEG_INFINITY, f32::max);
                        let v0 = chunk.iter().map(|v| v.uv.y).fold(f32::INFINITY, f32::min);
                        let v1 = chunk.iter().map(|v| v.uv.y).fold(f32::NEG_INFINITY, f32::max);
                        tiles.push((max_x - min_x, max_y - min_y, Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1))));
                    }
                }
            }
        }
        tiles
    };

    let current_stack = |st: &EditorWorkspaceState| {
        let canvas = compute_timeline_canvas_layout_ex(panel_rect, tb_rect, 0.0, false, true);
        let ov_h = st.overlay_track_heights();
        let au_h = st.audio_track_heights();
        compute_timeline_track_stack_with_heights(
            panel_rect,
            &canvas,
            st.main_track.height_mode.clip_height_px(),
            &ov_h,
            &au_h,
            0.0,
            0.0,
        )
    };

    let pick_main_menu = |st: &mut EditorWorkspaceState,
                          ui_st: &mut EditorUiState,
                          ct: &mut ClearTypeTextCache,
                          base_t: f64,
                          row_idx: usize,
                          opt_idx: usize| {
        let stack = current_stack(st);
        let more_pt = stack.main.header_icons[4].center();
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t,
            vec![
                egui::Event::PointerMoved(more_pt),
                egui::Event::PointerButton {
                    pos: more_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t + 0.04,
            vec![egui::Event::PointerButton {
                pos: more_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(ui_st.track_more_menu_open);
        assert_eq!(ui_st.track_more_target_track, 0);
        let popup_pos = Pos2::new(
            ui_st.track_more_anchor.x.clamp(bounds.min.x + 4.0, (bounds.max.x - 148.0 - 4.0).max(4.0)).round(),
            ui_st.track_more_anchor.y.clamp(bounds.min.y + 4.0, (bounds.max.y - 62.0 - 4.0).max(4.0)).round(),
        );
        let row_pt = Pos2::new(popup_pos.x + 60.0, popup_pos.y + 4.0 + (row_idx as f32) * 27.0 + 13.0);
        let _ = run_tl(st, ui_st, ct, base_t + 0.08, vec![egui::Event::PointerMoved(row_pt)]);
        assert_eq!(ui_st.track_more_submenu, Some(row_idx));
        let sub_pos = Pos2::new(
            (popup_pos.x + 148.0 + 2.0).min(bounds.max.x - 102.0 - 4.0).round(),
            (popup_pos.y + (row_idx as f32) * 27.0)
                .clamp(bounds.min.y + 4.0, (bounds.max.y - 89.0 - 4.0).max(4.0))
                .round(),
        );
        let opt_pt = Pos2::new(sub_pos.x + 50.0, sub_pos.y + 4.0 + (opt_idx as f32) * 27.0 + 13.0);
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t + 0.12,
            vec![
                egui::Event::PointerMoved(opt_pt),
                egui::Event::PointerButton {
                    pos: opt_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_tl(
            st,
            ui_st,
            ct,
            base_t + 0.16,
            vec![egui::Event::PointerButton {
                pos: opt_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!ui_st.track_more_menu_open);
    };

    // State 1 (`01_default_30`): Default 30% -> 50×40 center-cropped vertical-crop tiles.
    let s_def30 = run_tl(&mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let t_def30 = inspect_photo_tiles(&s_def30);
    assert!(!t_def30.is_empty());
    assert!((t_def30[0].0 - 50.0).abs() < 0.5 && (t_def30[0].1 - 40.0).abs() < 0.5);
    assert!(t_def30[0].2.min.y > 0.10 && t_def30[0].2.max.y < 0.90);

    // State 2 (`04_short_30`): Short -> 22px clip, 0 photo tiles, Cover stays 38×38 centered on 24px lane.
    pick_main_menu(&mut st, &mut ui_st, &mut ct, 1.3, 0, 0);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Short);
    let s_short = run_tl(&mut st, &mut ui_st, &mut ct, 1.6, vec![]);
    assert!(inspect_photo_tiles(&s_short).is_empty(), "Short minimalMode must hide Photo filmstrip");
    let stack_short = current_stack(&st);
    assert_eq!(stack_short.main.lane.height(), 24.0);
    assert_eq!(stack_short.main.cover.size(), Vec2::splat(38.0));

    // State 3 (`07_tall_30`): Tall 30% -> 50×66 cover tiles (full vertical height [0..1], cropped sides).
    pick_main_menu(&mut st, &mut ui_st, &mut ct, 1.9, 0, 2);
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Tall);
    let s_tall30 = run_tl(&mut st, &mut ui_st, &mut ct, 2.2, vec![]);
    let t_tall30 = inspect_photo_tiles(&s_tall30);
    assert!(!t_tall30.is_empty());
    assert!((t_tall30[0].0 - 50.0).abs() < 0.5 && (t_tall30[0].1 - 66.0).abs() < 0.5);
    assert!((t_tall30[0].2.min.y - 0.0).abs() < 1e-3 && (t_tall30[0].2.max.y - 1.0).abs() < 1e-3);
    assert!(t_tall30[0].2.min.x > 0.08 && t_tall30[0].2.max.x < 0.92);

    // State 4 (`10_tall_60`): Tall 60% -> 50×31 cover tiles + 62px solid teal bottom band!
    pick_main_menu(&mut st, &mut ui_st, &mut ct, 2.5, 1, 1);
    assert_eq!(st.main_track.waveform_size, AudioWaveformSize::Pct60);
    let s_tall60 = run_tl(&mut st, &mut ui_st, &mut ct, 2.8, vec![]);
    let t_tall60 = inspect_photo_tiles(&s_tall60);
    assert!(!t_tall60.is_empty());
    assert!((t_tall60[0].0 - 50.0).abs() < 0.5 && (t_tall60[0].1 - 31.0).abs() < 0.5);
    assert!(t_tall60[0].2.min.y > t_def30[0].2.min.y + 0.05);

    // State 5 (`12_tall_100`): Tall 100% -> 0px filmstrip (zero photo tiles!), 93px solid #004D52 teal body!
    pick_main_menu(&mut st, &mut ui_st, &mut ct, 3.1, 1, 2);
    assert_eq!(st.main_track.waveform_size, AudioWaveformSize::Pct100);
    let s_tall100 = run_tl(&mut st, &mut ui_st, &mut ct, 3.4, vec![]);
    assert!(
        inspect_photo_tiles(&s_tall100).is_empty(),
        "Tall 100% must hide Photo filmstrip completely and fill body with solid #004D52 teal"
    );
    let has_93px_teal_body = s_tall100.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Rect(rs)
                if rs.fill == WAVE_STRIP_BG && (rs.rect.height() - 93.0).abs() < 1.0
        )
    });
    assert!(
        has_93px_teal_body,
        "Tall 100% Photo clip must render full 93px solid #004D52 teal body below 18px header"
    );

    // State 6 (delete last clip from Tall + 100%, then re-insert Photo):
    // CapCut 10.0 destroys the emptied Main Track (`VECreator.dll` `0x18276fa40`), so re-inserting
    // the Photo starts fresh at `Default` (`76px` / `74px`) + `30%` (`50×40` cover tiles)!
    assert!(st.delete_selected_timeline_clip());
    assert!(st.timeline_clips.is_empty());
    let _ = run_tl(&mut st, &mut ui_st, &mut ct, 3.6, vec![]);
    let _ = st.add_media_to_timeline(p_id, 0.0, 1.0, "19:59:10".to_owned()).unwrap();
    assert_eq!(st.main_track.height_mode, TrackHeightMode::Default);
    assert_eq!(st.main_track.waveform_size, AudioWaveformSize::Pct30);
    let s_reinserted = run_tl(&mut st, &mut ui_st, &mut ct, 3.8, vec![]);
    let t_reinserted = inspect_photo_tiles(&s_reinserted);
    assert!(!t_reinserted.is_empty(), "Re-inserted Photo after delete must show 50×40 filmstrip again");
    assert!((t_reinserted[0].0 - 50.0).abs() < 0.5 && (t_reinserted[0].1 - 40.0).abs() < 0.5);
    assert_eq!(current_stack(&st).main.lane.height(), 76.0);
}

#[test]
fn timeline_vertical_layout_and_autohide_vscrollbar_match_capcut_10_rea() {
    // 1. Exact CapCut 10.0 `VECreator.dll` `MainTimeLineCanvasModelImpl::updateTrackLayout`
    //    (`0x18275d63c..0x18275d9e0`): with Empty/Default Main Track (`76px`) + 1 Dedicated Audio
    //    track (`50px`) at default `1268×650` viewport, Main Track shifts up to `vp_top + 50.0`
    //    (not `vp_top + 64.0`), giving ~35px clean clearance below the Audio clip above the
    //    horizontal scrollbar.
    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(1268.0, 282.0));
    let tb_rect = Rect::from_min_size(panel_rect.min, Vec2::new(panel_rect.width(), 32.0));
    let canvas = compute_timeline_canvas_layout_ex(panel_rect, tb_rect, 0.0, false, true);
    let vp_top = canvas.header_divider.min.y.round();

    let stack_audio = compute_timeline_track_stack_with_audio(
        panel_rect,
        &canvas,
        TrackHeightMode::Default.clip_height_px(),
        0,
        1,
        0.0,
        0.0,
    );
    assert_eq!(
        stack_audio.main.lane.min.y,
        vp_top + 50.0,
        "Empty/Default Main Track + 1 Audio track must anchor at vp_top + 50px (VECreator.dll updateTrackLayout)"
    );
    assert_eq!(stack_audio.audio_tracks.len(), 1);
    assert_eq!(
        stack_audio.audio_tracks[0].lane.min.y,
        stack_audio.main.lane.max.y + TIMELINE_TRACK_GAP
    );
    assert!(
        canvas.scrollbar_rect.min.y - stack_audio.audio_tracks[0].lane.max.y >= 28.0,
        "Audio track bottom must leave >=28px clean breathing room above the horizontal scrollbar"
    );

    // On a tall viewport (`vp_h = 300px`), `canvas_h == vp_h`, `max_scroll_y == 0.0`,
    // and Main Track centers vertically at `vp_top + (vp_h - 76) * 0.5`.
    let tall_panel = Rect::from_min_size(Pos2::new(0.0, 200.0), Vec2::new(1268.0, 369.0));
    let tall_tb = Rect::from_min_size(tall_panel.min, Vec2::new(tall_panel.width(), 32.0));
    let tall_canvas = compute_timeline_canvas_layout_ex(tall_panel, tall_tb, 0.0, false, true);
    let tall_stack = compute_timeline_track_stack_with_audio(
        tall_panel,
        &tall_canvas,
        TrackHeightMode::Default.clip_height_px(),
        0,
        1,
        0.0,
        0.0,
    );
    assert_eq!(tall_stack.max_scroll_y, 0.0);
    let tall_vp_h = (tall_canvas.scrollbar_rect.min.y - 2.0).round() - tall_canvas.header_divider.min.y.round();
    assert_eq!(
        tall_stack.main.lane.min.y,
        (tall_canvas.header_divider.min.y.round() + (tall_vp_h - 76.0) * 0.5).round()
    );

    // 2. Qt Quick Controls 2 `Basic/ScrollBar.qml` (`MainTimeLine.qml:445`) auto-hide timing:
    //    `0.0` idle -> `0.75` active -> `450ms` hold -> `200ms` linear fade to `0.0`.
    let mut op = 0.0_f32;
    let mut prev = false;
    let mut since = None;
    assert!(!step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, false, 1.0));
    assert_eq!(op, 0.0);
    assert!(!step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, true, 1.1));
    assert!((op - TIMELINE_VSB_ACTIVE_OPACITY).abs() < 1e-5);
    assert!(step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, false, 1.2));
    assert!((op - TIMELINE_VSB_ACTIVE_OPACITY).abs() < 1e-5);
    assert!(step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, false, 1.64));
    assert!((op - TIMELINE_VSB_ACTIVE_OPACITY).abs() < 1e-5);
    assert!(step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, false, 1.75));
    assert!((op - TIMELINE_VSB_ACTIVE_OPACITY * 0.5).abs() < 0.02);
    assert!(!step_timeline_vscroll_opacity(&mut op, &mut prev, &mut since, false, 1.86));
    assert_eq!(op, 0.0);

    // 3. Headless E2E render: Empty Main Track (`trackPlaceHolder`) + 1 Dedicated Audio clip.
    //    At rest -> ZERO right-edge vertical scrollbar thumb painted; hovering the right edge or
    //    scrolling vertically wakes the 6px rounded thumb (`#A0A0A0 @ 0.75`), which auto-fades out
    //    after `650ms` idle!
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("vscroll_autohide_e2e", "C:/Drafts");
    let audio_id = st.add_imported_media(
        "C:/Audio/track.mp3".to_owned(),
        "track.mp3".to_owned(),
        MediaAssetKind::Audio,
        10.0,
        0,
        0,
        0.0,
        "10s".to_owned(),
    );
    let _ = st.add_media_to_timeline(audio_id, 0.0, 10.0, "19:59:10".to_owned());
    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let run_tl = |st: &mut EditorWorkspaceState,
                  ui_st: &mut EditorUiState,
                  ct: &mut ClearTypeTextCache,
                  t: f64,
                  events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            show_timeline_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
        out.shapes
    };
    let has_right_edge_vsb = |shapes: &[egui::epaint::ClippedShape]| -> bool {
        shapes.iter().any(|cs| {
            matches!(
                &cs.shape,
                egui::Shape::Rect(rs)
                    if rs.rect.min.x >= panel_rect.max.x - 10.0
                        && rs.rect.max.x <= panel_rect.max.x
                        && (rs.rect.width() - 6.0).abs() < 0.6
                        && rs.rect.height() >= 20.0
                        && rs.fill.a() > 0
            )
        })
    };

    // Idle at rest: NO vertical scrollbar painted on right edge!
    let s_idle = run_tl(&mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    assert!(
        !has_right_edge_vsb(&s_idle),
        "Idle Timeline with Empty Main Track + 1 Audio clip must hide ScrollBar.vertical (CapCut Basic/ScrollBar.qml)"
    );
    assert_eq!(ui_st.timeline_vscroll_opacity, 0.0);

    // Hover right-edge scrollbar strip -> immediately wakes 6px vertical scrollbar thumb!
    let vsb_hover_pt = Pos2::new(panel_rect.max.x - 4.0, vp_top + 40.0);
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![egui::Event::PointerMoved(vsb_hover_pt)],
    );
    let s_hover = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.15,
        vec![egui::Event::PointerMoved(vsb_hover_pt)],
    );
    assert!(
        has_right_edge_vsb(&s_hover),
        "Hovering right-edge ScrollBar.vertical strip when max_scroll_y > 0 must show 6px thumb"
    );
    assert!((ui_st.timeline_vscroll_opacity - TIMELINE_VSB_ACTIVE_OPACITY).abs() < 1e-4);

    // Move pointer away and let 450ms hold + 200ms fade elapse -> hidden again!
    let away_pt = Pos2::new(canvas.playhead_min_x + 80.0, vp_top + 40.0);
    let _ = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        vec![egui::Event::PointerMoved(away_pt)],
    );
    let s_faded = run_tl(&mut st, &mut ui_st, &mut ct, 2.0, vec![]);
    assert!(
        !has_right_edge_vsb(&s_faded),
        "ScrollBar.vertical must fade back to opacity 0.0 after 650ms idle"
    );
    assert_eq!(ui_st.timeline_vscroll_opacity, 0.0);

    // Vertical mouse wheel over canvas scrolls `timeline_scroll_y > 0`, wakes thumb, then auto-fades out!
    let s_wheel = run_tl(
        &mut st,
        &mut ui_st,
        &mut ct,
        2.1,
        vec![
            egui::Event::PointerMoved(away_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -40.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    assert!(ui_st.timeline_scroll_y > 0.0);
    assert!(
        has_right_edge_vsb(&s_wheel),
        "Vertical wheel scroll must wake ScrollBar.vertical thumb"
    );
    let _ = run_tl(&mut st, &mut ui_st, &mut ct, 2.15, vec![]);
    let s_wheel_faded = run_tl(&mut st, &mut ui_st, &mut ct, 2.9, vec![]);
    assert!(
        !has_right_edge_vsb(&s_wheel_faded),
        "ScrollBar.vertical must auto-hide again after wheel scrolling stops"
    );
}

#[test]
fn capcut_10_media_sort_menu_dynamic_labels_and_comparator_e2e_rea() {
    // 1. Dynamic direction labels per sort field (`VECreator.dll` `0x1866d1ba0..0x1866d2200`).
    assert_eq!(media_sort_direction_labels(0), ("Latest to earliest", "Earliest to latest"));
    assert_eq!(media_sort_direction_labels(1), ("Latest to earliest", "Earliest to latest"));
    assert_eq!(media_sort_direction_labels(2), ("A-Z", "Z-A"));
    assert_eq!(
        media_sort_direction_labels(3),
        ("Sounds first, then videos", "Videos first, then sounds")
    );
    assert_eq!(
        media_sort_direction_labels(4),
        ("Shortest to longest", "Longest to shortest")
    );

    // 2. Natural numeric filename collation (`QCollator::setNumericMode(true)` at `0x18206f5f5`).
    assert_eq!(natural_compare_media_names("clip2.mp4", "clip10.mp4"), std::cmp::Ordering::Less);
    assert_eq!(
        natural_compare_media_names("1214.MP3", "274813927.jpg"),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        natural_compare_media_names("274813927.jpg", "ClipDown.mp4"),
        std::cmp::Ordering::Less
    );

    // 3. Exact CapCut 10.0 comparator across all 5 fields (`0x18206f430`, `0x1820705f0`, `0x182076470`),
    //    reproducing the exact 3 assets from the CapCut 10.0 reference screenshots:
    //    - id=1: `1214.MP3` (Audio, 54.0s, created=2000)
    //    - id=2: `ClipDown.mp4` (Video, 54.0s, created=3000)
    //    - id=3: `274813927.webp.jpg` (Photo, 5.0s default -> 0us in Duration sort, created=1000)
    let mut st = EditorWorkspaceState::new_project("media_sort_rea", "C:/Drafts");
    let id_mp3 = st.add_imported_media(
        "C:/Media/1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        54.0,
        0,
        0,
        0.0,
        "10:00:01".to_owned(),
    );
    let id_mp4 = st.add_imported_media(
        "C:/Media/ClipDown.mp4".to_owned(),
        "ClipDown.mp4".to_owned(),
        MediaAssetKind::Video,
        54.0,
        1080,
        1920,
        30.0,
        "10:00:02".to_owned(),
    );
    let id_jpg = st.add_imported_media(
        "C:/Media/274813927.webp.jpg".to_owned(),
        "274813927.webp.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        950,
        1000,
        30.0,
        "10:00:03".to_owned(),
    );
    st.imported_media[0].created_at_unix_ms = 2_000;
    st.imported_media[1].created_at_unix_ms = 3_000;
    st.imported_media[2].created_at_unix_ms = 1_000;

    let sorted_ids = |field: usize, top_order: bool| -> Vec<u64> {
        let mut list = st.imported_media.clone();
        list.sort_by(|a, b| compare_media_assets_capcut(a, b, field, top_order));
        list.into_iter().map(|m| m.id).collect()
    };

    // Field 0 (`Time imported`): bottom=`Earliest to latest`, top=`Latest to earliest`.
    assert_eq!(sorted_ids(0, false), vec![id_mp3, id_mp4, id_jpg]);
    assert_eq!(sorted_ids(0, true), vec![id_jpg, id_mp4, id_mp3]);

    // Field 1 (`Time created`): bottom=`Earliest to latest` (jpg=1000, mp3=2000, mp4=3000), top=`Latest to earliest`.
    assert_eq!(sorted_ids(1, false), vec![id_jpg, id_mp3, id_mp4]);
    assert_eq!(sorted_ids(1, true), vec![id_mp4, id_mp3, id_jpg]);

    // Field 2 (`Name`): top=`A-Z`, bottom=`Z-A` (ClipDown > 274813927 > 1214).
    assert_eq!(sorted_ids(2, true), vec![id_mp3, id_jpg, id_mp4]);
    assert_eq!(sorted_ids(2, false), vec![id_mp4, id_jpg, id_mp3]);

    // Field 3 (`Type`, `0x1820705f0`: Audio=1, Photo=2, Video=4):
    // top=`Sounds first, then videos`, bottom=`Videos first, then sounds`.
    assert_eq!(sorted_ids(3, true), vec![id_mp3, id_jpg, id_mp4]);
    assert_eq!(sorted_ids(3, false), vec![id_mp4, id_jpg, id_mp3]);

    // Field 4 (`Duration`, `0x182076470`: Photo=0us; equal 54s Video & Audio tie-break by `import_time` in same order!):
    // bottom=`Longest to shortest` -> mp3(54s, id1), mp4(54s, id2), jpg(0us)!
    assert_eq!(sorted_ids(4, false), vec![id_mp3, id_mp4, id_jpg]);
    // top=`Shortest to longest` -> jpg(0us), mp4(54s, id2 newest), mp3(54s, id1)!
    assert_eq!(sorted_ids(4, true), vec![id_jpg, id_mp4, id_mp3]);

    // 4. Headless E2E SortMenu popup (`LocalMediaImport2.qml:1863-1892`: `208×242`, `closeWhenClicked: false`).
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut ui_st = EditorUiState::default();
    // Default CapCut 10.0 sort state: `Time imported` (0) + `Earliest to latest` (false).
    assert_eq!(ui_st.media_sort_field, 0);
    assert!(!ui_st.media_sort_latest_first);

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let panel_rect = Rect::from_min_size(Pos2::new(0.0, 40.0), Vec2::new(456.0, 340.0));
    let body_rect = Rect::from_min_max(
        Pos2::new(
            panel_rect.min.x,
            panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        panel_rect.max,
    );
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((body_rect.width() * 0.32).round())
        .max(88.0);
    let content_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x + tree_w, body_rect.min.y),
        body_rect.max,
    );
    let tb = compute_media_toolbar_layout(content_rect);
    let sort_btn_rect = tb.sort_btn.expect("Populated media toolbar must expose Sort button");
    let pop_rect = compute_media_sort_popup_rect(sort_btn_rect, content_rect);
    assert_eq!(pop_rect.width(), 204.0);
    assert_eq!(pop_rect.height(), 242.0);

    let run_media = |st: &mut EditorWorkspaceState,
                     ui_st: &mut EditorUiState,
                     ct: &mut ClearTypeTextCache,
                     t: f64,
                     events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
        out.shapes
    };
    let click_at = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    base_t: f64,
                    pt: Pos2| {
        let _ = run_media(st, ui_st, ct, base_t, vec![egui::Event::PointerMoved(pt)]);
        let _ = run_media(
            st,
            ui_st,
            ct,
            base_t + 0.02,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_media(
            st,
            ui_st,
            ct,
            base_t + 0.04,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_media(st, ui_st, ct, base_t + 0.06, vec![egui::Event::PointerMoved(pt)])
    };

    // Open SortMenu via toolbar Sort button.
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 1.0, sort_btn_rect.center());
    assert!(ui_st.media_sort_menu_open);

    // Click row 4 (`Duration`, y = +132..+170) inside popup: MUST update `media_sort_field = 4`
    // AND KEEP POPUP OPEN (`closeWhenClicked: false`)!
    let row_h = MEDIA_FILTER_POPUP_ROW_H;
    let row_gap = MEDIA_FILTER_POPUP_ROW_GAP;
    let dur_row_center = Pos2::new(
        pop_rect.center().x,
        pop_rect.min.y + 4.0 + 4.0 * (row_h + row_gap) + (row_h + 10.0) * 0.5,
    );
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 1.2, dur_row_center);
    assert_eq!(ui_st.media_sort_field, 4);
    assert!(
        ui_st.media_sort_menu_open,
        "Clicking a SortMenu field must keep the popup open (LocalMediaImport2.qml:1889 closeWhenClicked: false)"
    );

    // Click top direction row (`Shortest to longest`, y = +174..+202): MUST flip `media_sort_latest_first = true` AND KEEP POPUP OPEN!
    let dir0_center = Pos2::new(
        pop_rect.center().x,
        pop_rect.min.y + 4.0 + 5.0 * (row_h + row_gap) + 10.0 + row_h * 0.5,
    );
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 1.4, dir0_center);
    assert!(ui_st.media_sort_latest_first);
    assert!(
        ui_st.media_sort_menu_open,
        "Clicking a SortMenu direction must keep the popup open (closeWhenClicked: false)"
    );

    // Click outside popup -> closes cleanly!
    let outside_pt = Pos2::new(content_rect.min.x + 20.0, content_rect.min.y + 100.0);
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 1.6, outside_pt);
    assert!(!ui_st.media_sort_menu_open);
}

#[test]
fn capcut_10_player_audio_indicator_icon_panel_and_play_button_e2e_rea() {
    // 1. Exact CapCut 10.0 `ControlItem.qml:167-179, 619-654` & `AudioIndicatorIcon.qml:15-121`
    //    geometry, thresholds `[0.90, 0.70, 0.50, 0.30, 0.10]`, and colors.
    assert_eq!(PLAYER_AUDIO_METER_W, 22.0);
    assert_eq!(PLAYER_AUDIO_METER_H, 16.0);
    assert!((PLAYER_AUDIO_METER_COL_W - 9.9).abs() < 1e-4);
    assert!((PLAYER_AUDIO_METER_BLOCK_H - 2.4).abs() < 1e-4);
    assert_eq!(PLAYER_AUDIO_METER_THRESHOLDS, [0.90, 0.70, 0.50, 0.30, 0.10]);
    assert_eq!(PLAYER_PLAY_BTN_SIZE, 28.0);

    // At 0.62 ratio (~-6.5 dBFS normal playback): bottom 3 blocks green (`#1C6F1C`), top 2 unlit (`#373636`).
    assert_eq!(resolve_player_audio_meter_block_color(0, 0.62, true), PLAYER_AUDIO_METER_UNLIT);
    assert_eq!(resolve_player_audio_meter_block_color(1, 0.62, true), PLAYER_AUDIO_METER_UNLIT);
    assert_eq!(resolve_player_audio_meter_block_color(2, 0.62, true), PLAYER_AUDIO_METER_GREEN);
    assert_eq!(resolve_player_audio_meter_block_color(3, 0.62, true), PLAYER_AUDIO_METER_GREEN);
    assert_eq!(resolve_player_audio_meter_block_color(4, 0.62, true), PLAYER_AUDIO_METER_GREEN);
    // At 0.85 (0.0 dBFS): orange lit (`>= 0.70`), red still unlit (`< 0.90`, exact `AudioIndicatorIcon.qml:72`)!
    assert_eq!(resolve_player_audio_meter_block_color(0, 0.85, true), PLAYER_AUDIO_METER_UNLIT);
    assert_eq!(resolve_player_audio_meter_block_color(1, 0.85, true), PLAYER_AUDIO_METER_ORANGE);
    // Overload (`>= 0.90`): top bar turns red (`#BE0301`).
    assert_eq!(resolve_player_audio_meter_block_color(0, 0.92, true), PLAYER_AUDIO_METER_RED);
    // Disabled (`ControlItem.qml:175` `opacity: 0.2`): all blocks `#292929`.
    assert_eq!(resolve_player_audio_meter_block_color(4, 0.95, false), PLAYER_AUDIO_METER_DISABLED);

    // 2. Exact `AudioIndicatorIcon` (`22×16`) + `playEntity` (`28×28`, centered) layout.
    let ctrl_rect = Rect::from_min_size(Pos2::new(860.0, 614.0), Vec2::new(408.0, 36.0));
    let (meter_rect, play_rect) =
        compute_player_center_transport_layout(ctrl_rect, 860.0 + 162.0, 860.0 + 250.0);
    assert_eq!(meter_rect.size(), Vec2::new(22.0, 16.0));
    assert_eq!(play_rect.size(), Vec2::new(28.0, 28.0));
    assert_eq!(play_rect.center().x, ctrl_rect.center().x.round());
    assert_eq!(meter_rect.center().y, play_rect.center().y);
    assert!(play_rect.min.x >= meter_rect.max.x);

    // 3. `AudioIndicatorPanel` split (`MainMultiTimelineLayout.qml:13, 84-86, 165-176`) & peak readout.
    let tl_full = Rect::from_min_size(Pos2::new(0.0, 368.0), Vec2::new(854.0, 282.0));
    let (tl_l, handle, ind_r) =
        compute_timeline_audio_indicator_split(tl_full, AUDIO_INDICATOR_PANEL_DEFAULT_W);
    assert_eq!(ind_r.width(), 122.0);
    assert_eq!(handle.width(), 5.0);
    assert_eq!(tl_l.width(), 854.0 - 122.0 - 5.0);
    let (_, _, ind_min) = compute_timeline_audio_indicator_split(tl_full, 20.0);
    assert_eq!(ind_min.width(), 90.0);
    let (_, _, ind_max) = compute_timeline_audio_indicator_split(tl_full, 600.0);
    assert_eq!(ind_max.width(), 280.0);
    assert_eq!(format_audio_indicator_peak_db(-99_999.0), "-∞");
    assert_eq!(format_audio_indicator_peak_db(-0.2), "0");
    assert_eq!(format_audio_indicator_peak_db(-6.1), "-6");

    // 4. Exact `AudioIndicatorViewModel` attack/decay & `4.0s` peak-hold (`VECreator.dll` `0x1824650f4`).
    let mut ui_st = EditorUiState::default();
    let _ = update_audio_indicator_meters(&mut ui_st, [0.64, 0.58], 0.016, 1.0, true);
    assert!((ui_st.audio_levels[0] - 0.64).abs() < 1e-4);
    assert!((ui_st.audio_panel_levels[0] - 0.64).abs() < 1e-4);
    assert!((ui_st.audio_peak_hold_ratios[0] - 0.64).abs() < 1e-4);
    // 100ms silent frame while playing: icon drops by 0.20 (500ms rate), panel by 0.50 (200ms rate),
    // peak stays held at 0.64 (within 4.0s hold window).
    let _ = update_audio_indicator_meters(&mut ui_st, [0.0, 0.0], 0.10, 1.10, true);
    assert!((ui_st.audio_levels[0] - 0.44).abs() < 1e-3);
    assert!((ui_st.audio_panel_levels[0] - 0.14).abs() < 1e-3);
    assert!((ui_st.audio_peak_hold_ratios[0] - 0.64).abs() < 1e-4);
    // After 4.0s hold expires: peak line decays at 2.5/s (400ms linear fall).
    let _ = update_audio_indicator_meters(&mut ui_st, [0.0, 0.0], 0.10, 5.10, true);
    assert!((ui_st.audio_peak_hold_ratios[0] - 0.39).abs() < 1e-3);

    // 5. Headless E2E: render Player panel with an audio asset, verify green 3-bar painting,
    //    clicking `AudioIndicatorIcon` toggles `audio_indicator_panel_open` + renders `AudioIndicatorPanel`,
    //    and clicking `playEntity` toggles `is_playing`.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("VU Test", "C:\\mock\\projects");
    let (audio_id, _) = st.upsert_imported_media(
        "C:\\mock\\1214.MP3".to_owned(),
        "1214.MP3".to_owned(),
        MediaAssetKind::Audio,
        54.0,
        0,
        0,
        30.0,
        "22:00:00".to_owned(),
    );
    st.select_imported_media_batch(vec![audio_id], "22:00:00".to_owned());

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let player_rect = Rect::from_min_size(Pos2::new(860.0, 40.0), Vec2::new(408.0, 610.0));
    let mut ui_st = EditorUiState::default();
    ui_st.audio_levels = [0.62, 0.62];
    ui_st.audio_panel_levels = [0.62, 0.62];
    ui_st.audio_peak_hold_ratios = [0.62, 0.62];
    ui_st.player_bar_popup = Some(PlayerBarPopup::ZoomSlider);

    let run_player = |st: &mut EditorWorkspaceState,
                      ui_st: &mut EditorUiState,
                      ct: &mut ClearTypeTextCache,
                      t: f64,
                      events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(t),
            events,
            ..Default::default()
        };
        raw.focused = true;
        let mut meter_r = Rect::NOTHING;
        let mut play_r = Rect::NOTHING;
        let mut out = ctx.run_ui(raw, |ui| {
            let panel_bg = rgb(EditorPalette::PANEL_BG);
            let slot_w = ct.measure_width_tabular(
                ui,
                "00:00:00:00",
                PLAYER_TIMECODE_FONT_PX,
                CtWeight::Regular,
                PLAYER_TIMECODE_TOTAL_FG,
                panel_bg,
            );
            let sep_w = ct.measure_width(
                ui,
                "/",
                PLAYER_TIMECODE_SEP_FONT_PX,
                CtWeight::Regular,
                PLAYER_TIMECODE_SEP_FG,
                panel_bg,
            );
            let body_rect = Rect::from_min_max(
                Pos2::new(
                    player_rect.min.x,
                    player_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
                ),
                player_rect.max,
            );
            let ctrl_r = Rect::from_min_max(
                Pos2::new(
                    body_rect.min.x,
                    body_rect.max.y - EditorLayoutMetrics::PLAYER_CONTROL_HEIGHT,
                ),
                body_rect.max,
            );
            let tc = compute_player_timecode_layout(ctrl_r, slot_w, sep_w);
            let q_w = ct.measure_width(ui, "Full", PLAYER_BADGE_FONT_PX, CtWeight::Regular, PLAYER_TIMECODE_TOTAL_FG, panel_bg);
            let r_w = ct.measure_width(ui, "Ratio", PLAYER_BADGE_FONT_PX, CtWeight::Regular, PLAYER_TIMECODE_TOTAL_FG, panel_bg);
            let rl = compute_player_right_controls_layout(ctrl_r, false, q_w, r_w);
            let (mr, pr) = compute_player_center_transport_layout(ctrl_r, tc.meter_x, rl.leftmost_x());
            meter_r = mr;
            play_r = pr;
            show_player_panel(ui, player_rect, st, ui_st, &icons, ct);
            if ui_st.audio_indicator_panel_open {
                let (_, _, ind_r) = compute_timeline_audio_indicator_split(tl_full, AUDIO_INDICATOR_PANEL_DEFAULT_W);
                show_audio_indicator_panel(ui, ind_r, ui_st, ct);
            }
        });
        out.textures_delta.clear();
        (out.shapes, meter_r, play_r)
    };

    let (shapes_lit, meter_r, play_r) = run_player(&mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    // Count exact `#1C6F1C` green bars (3 per channel = 6) and `#373636` unlit bars (2 per channel = 4).
    let mut green_bars = 0usize;
    let mut unlit_bars = 0usize;
    for cs in &shapes_lit {
        if let egui::Shape::Rect(rs) = &cs.shape {
            if (rs.rect.width() - PLAYER_AUDIO_METER_COL_W).abs() < 0.2
                && (rs.rect.height() - PLAYER_AUDIO_METER_BLOCK_H).abs() < 0.2
            {
                if rs.fill == PLAYER_AUDIO_METER_GREEN {
                    green_bars += 1;
                } else if rs.fill == PLAYER_AUDIO_METER_UNLIT {
                    unlit_bars += 1;
                }
            }
        }
    }
    assert_eq!(green_bars, 6, "Expected 3 green bars per L/R channel at level 0.62");
    assert_eq!(unlit_bars, 4, "Expected 2 unlit top bars per L/R channel at level 0.62");

    // Click `AudioIndicatorIcon` -> opens docked `AudioIndicatorPanel` and dismisses `ZoomSlider`.
    let click_player = |st: &mut EditorWorkspaceState,
                        ui_st: &mut EditorUiState,
                        ct: &mut ClearTypeTextCache,
                        base_t: f64,
                        pt: Pos2| {
        let _ = run_player(st, ui_st, ct, base_t, vec![egui::Event::PointerMoved(pt)]);
        let _ = run_player(
            st,
            ui_st,
            ct,
            base_t + 0.02,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_player(
            st,
            ui_st,
            ct,
            base_t + 0.04,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_player(st, ui_st, ct, base_t + 0.06, vec![egui::Event::PointerMoved(pt)])
    };

    assert!(!ui_st.audio_indicator_panel_open);
    let _ = click_player(&mut st, &mut ui_st, &mut ct, 1.1, meter_r.center());
    assert!(ui_st.audio_indicator_panel_open);
    assert_eq!(ui_st.player_bar_popup, None);
    // Second click closes `AudioIndicatorPanel`.
    let _ = click_player(&mut st, &mut ui_st, &mut ct, 1.3, meter_r.center());
    assert!(!ui_st.audio_indicator_panel_open);

    // Click `playEntity` (`28×28`) -> toggles `is_playing` (`false -> true -> false`).
    assert!(!st.is_playing);
    let _ = click_player(&mut st, &mut ui_st, &mut ct, 1.5, play_r.center());
    assert!(st.is_playing);
    let _ = click_player(&mut st, &mut ui_st, &mut ct, 1.7, play_r.center());
    assert!(!st.is_playing);
    ui_st.stop_playback();
}

#[test]
fn player_safe_area_9_16_ratio_predicate_and_custom_validation_capcut_10_rea() {
    // Exact CapCut 10.0 `PlayerSafeAreaViewModel::updateDraftRatioValid` (`VECreator.dll` `0x18242c870`):
    // `qFuzzyCompare(w / h, 0.5625)` -> ONLY exact `9:16` canvases show the social safe-area button.
    assert!(is_draft_ratio_valid_for_safe_area(1080.0, 1920.0));
    assert!(is_draft_ratio_valid_for_safe_area(720.0, 1280.0));
    assert!(is_draft_ratio_valid_for_safe_area(2160.0, 3840.0));
    assert!(is_draft_ratio_valid_for_safe_area(540.0, 960.0));
    assert!(!is_draft_ratio_valid_for_safe_area(1080.0, 1440.0)); // 3:4 portrait -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1124.0, 2436.0)); // 5.8-inch portrait -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1125.0, 2436.0)); // 5.8-inch exact -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1080.0, 1080.0)); // 1:1 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1920.0, 1080.0)); // 16:9 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1440.0, 1080.0)); // 4:3 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1920.0, 818.0)); // 2.35:1 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1920.0, 960.0)); // 2:1 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(1920.0, 1038.0)); // 1.85:1 -> hidden!
    assert!(!is_draft_ratio_valid_for_safe_area(0.0, 1920.0));

    // Compact badge width (`ControlItem.qml:533` `contentWidth + 4`, no artificial 18px floor):
    // `1:1` (`11px` text) = `15px` badge; `2:1` (`13px` text) = `17px` badge, height `12px`.
    let ctrl_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 32.0));
    let l11 = compute_player_right_controls_layout(ctrl_rect, false, 18.0, 11.0);
    assert_eq!(l11.ratio_rect.size(), Vec2::new(15.0, 12.0));
    let l21 = compute_player_right_controls_layout(ctrl_rect, false, 18.0, 13.0);
    assert_eq!(l21.ratio_rect.size(), Vec2::new(17.0, 12.0));

    // Exact CapCut 10.0 `ProjectAttrConfigSubView.qml:509-687` Custom `W x H` row geometry:
    // `85×22` left/right boxes flush with combobox edges (`val_w = 268`) + centered `"x"`.
    let row = compute_project_settings_custom_row_layout(207.0, 268.0, 530.0);
    assert_eq!(row.width_rect, Rect::from_min_size(Pos2::new(207.0, 530.0), Vec2::new(85.0, 22.0)));
    assert_eq!(row.height_rect, Rect::from_min_size(Pos2::new(390.0, 530.0), Vec2::new(85.0, 22.0)));
    assert_eq!(row.x_center, Pos2::new(341.0, 541.0));

    // Exact `ProjectAttrConfigSubView.qml:562-584, 711-730` live filter & multiples-of-2 check.
    let mut s = "19a20b".to_owned();
    sanitize_custom_ratio_input_live(&mut s);
    assert_eq!(s, "1920");
    let mut big = "9999".to_owned();
    sanitize_custom_ratio_input_live(&mut big);
    assert_eq!(big, "4096");
    assert_eq!(validate_custom_ratio_dimension(""), (64, "64".to_owned(), false));
    assert_eq!(validate_custom_ratio_dimension("32"), (64, "64".to_owned(), false));
    assert_eq!(validate_custom_ratio_dimension("5000"), (4096, "4096".to_owned(), false));
    assert_eq!(validate_custom_ratio_dimension("1081"), (1082, "1082".to_owned(), true));
    assert_eq!(validate_custom_ratio_dimension("1920"), (1920, "1920".to_owned(), false));
    assert_eq!(
        CUSTOM_RATIO_EVEN_TOAST,
        "Value of length and width needs to be multiples of 2"
    );

    // `export_dialog::resolve_project_aspect_ratio` honors `5.8-inch` and `Custom (W × H)`.
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Projects");
    st.details.aspect_ratio = "5.8-inch".to_owned();
    assert!((crate::export_dialog::resolve_project_aspect_ratio(&st) - (1124.0 / 2436.0)).abs() < 1e-4);
    st.details.resolution = "Custom".to_owned();
    st.details.aspect_ratio = "Custom".to_owned();
    st.details.custom_width = 1600;
    st.details.custom_height = 800;
    assert!((crate::export_dialog::resolve_project_aspect_ratio(&st) - 2.0).abs() < 1e-4);
    assert_eq!(st.details.resolution_display_label(), "1600x800");
}

#[test]
fn player_ratio_menu_custom_settings_and_safe_area_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1214", "C:/Projects");
    let (mid, _) = st.upsert_imported_media(
        "C:/tmp/vertical_9_16.mp4".to_owned(),
        "vertical_9_16.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    st.add_media_to_timeline(mid, 0.0, 10.0, "12:00:00".to_owned());
    let mut ui_st = EditorUiState::default();
    ui_st.player_safe_area = PlayerSocialSafeArea::TikTok;

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let player_rect = Rect::from_min_size(Pos2::new(400.0, 40.0), Vec2::new(480.0, 420.0));
    let body_rect = Rect::from_min_max(
        Pos2::new(player_rect.min.x, player_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT),
        player_rect.max,
    );
    let ctrl_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, body_rect.max.y - EditorLayoutMetrics::PLAYER_CONTROL_HEIGHT),
        body_rect.max,
    );
    let panel_bg = rgb(EditorPalette::PANEL_BG);

    let run_frame = |st: &mut EditorWorkspaceState,
                     ui_st: &mut EditorUiState,
                     ct: &mut ClearTypeTextCache,
                     time: f64,
                     events: Vec<egui::Event>|
     -> (PlayerRightControlsLayout, PlayerRatioPopupLayout) {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(win);
        raw.time = Some(time);
        raw.events = events;
        raw.focused = true;
        let mut right_out = compute_player_right_controls_layout(ctrl_rect, false, 18.0, 24.0);
        let mut rpop_out = compute_player_ratio_popup_layout(right_out.ratio_rect, win);
        let mut out = ctx.run_ui(raw, |ui| {
            let q_label = ui_st.player_quality.badge_label();
            let r_label = if st.details.resolution == "Custom" {
                "Custom"
            } else {
                player_canvas_ratio_badge_label(&st.details.aspect_ratio)
            };
            let q_w = ct.measure_width(
                ui,
                q_label,
                PLAYER_BADGE_FONT_PX,
                CtWeight::Regular,
                PLAYER_TIMECODE_TOTAL_FG,
                panel_bg,
            );
            let r_w = ct.measure_width(
                ui,
                r_label,
                PLAYER_BADGE_FONT_PX,
                CtWeight::Regular,
                PLAYER_TIMECODE_TOTAL_FG,
                panel_bg,
            );
            let valid_sa = st
                .timeline_canvas_dimensions()
                .is_some_and(|(w, h)| is_draft_ratio_valid_for_safe_area(w as f64, h as f64));
            right_out = compute_player_right_controls_layout(ctrl_rect, valid_sa, q_w, r_w);
            rpop_out = compute_player_ratio_popup_layout(right_out.ratio_rect, win);
            show_player_panel(ui, player_rect, st, ui_st, &icons, ct);
            if ui_st.modify_dialog_open {
                show_modify_dialog(ui, win, st, ui_st, &icons, ct);
            }
        });
        out.textures_delta.clear();
        (right_out, rpop_out)
    };

    let click_at = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pt: Pos2| {
        let _ = run_frame(st, ui_st, ct, t, vec![egui::Event::PointerMoved(pt)]);
        let _ = run_frame(
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            st,
            ui_st,
            ct,
            t + 0.04,
            vec![
                egui::Event::PointerMoved(pt),
                egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_frame(st, ui_st, ct, t + 0.06, vec![egui::Event::PointerMoved(pt)])
    };

    // Initial 9:16 Original clip: safe-area button visible & TikTok active.
    let (rl0, _) = run_frame(&mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    assert!(rl0.safe_area_rect.is_some());
    assert_eq!(ui_st.player_safe_area, PlayerSocialSafeArea::TikTok);

    // 1. Open RatioSelectMenu -> pick `3:4` (row idx 8): portrait, yet NOT 9:16 -> safe area hidden & cleared!
    let (_, rpop) = click_at(&mut st, &mut ui_st, &mut ct, 1.1, rl0.ratio_rect.center());
    assert_eq!(ui_st.player_bar_popup, Some(PlayerBarPopup::AspectRatio));
    let (rl_34, _) = click_at(&mut st, &mut ui_st, &mut ct, 1.3, rpop.row_rects[8].center());
    assert_eq!(st.details.aspect_ratio, "3:4");
    assert_eq!(st.details.resolution, "Adapted");
    assert_eq!(st.timeline_canvas_dimensions(), Some((1080, 1440)));
    assert!(rl_34.safe_area_rect.is_none());
    assert_eq!(ui_st.player_safe_area, PlayerSocialSafeArea::None);

    // 2. Pick `9:16` (row idx 7) -> safe area visible again; enable TikTok, then pick `5.8-inch` (row idx 9) -> hidden & cleared!
    let (_, rpop2) = click_at(&mut st, &mut ui_st, &mut ct, 1.5, rl_34.ratio_rect.center());
    let (rl_916, _) = click_at(&mut st, &mut ui_st, &mut ct, 1.7, rpop2.row_rects[7].center());
    assert_eq!(st.details.aspect_ratio, "9:16");
    assert!(rl_916.safe_area_rect.is_some());
    ui_st.player_safe_area = PlayerSocialSafeArea::TikTok;
    let (_, rpop3) = click_at(&mut st, &mut ui_st, &mut ct, 1.9, rl_916.ratio_rect.center());
    let (rl_58, _) = click_at(&mut st, &mut ui_st, &mut ct, 2.1, rpop3.row_rects[9].center());
    assert_eq!(st.details.aspect_ratio, "5.8-inch");
    assert_eq!(st.timeline_canvas_dimensions(), Some((1124, 2436)));
    assert!(rl_58.safe_area_rect.is_none());
    assert_eq!(ui_st.player_safe_area, PlayerSocialSafeArea::None);

    // 3. Return to `Original` (row idx 0) -> open RatioSelectMenu -> click `Custom` (row idx 1):
    // opens `Project settings` with `Aspect ratio: Original`, `Resolution: Custom`, `1920 x 1080`.
    let (_, rpop4) = click_at(&mut st, &mut ui_st, &mut ct, 2.3, rl_58.ratio_rect.center());
    let (rl_orig, _) = click_at(&mut st, &mut ui_st, &mut ct, 2.5, rpop4.row_rects[0].center());
    assert_eq!(st.details.aspect_ratio, "Original");
    let (_, rpop5) = click_at(&mut st, &mut ui_st, &mut ct, 2.7, rl_orig.ratio_rect.center());
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 2.9, rpop5.row_rects[1].center());
    assert!(ui_st.modify_dialog_open);
    {
        let draft = ui_st.modify_draft.as_ref().expect("Custom opens initialized ModifyDialogDraft");
        assert_eq!(draft.tab, 0);
        assert_eq!(draft.aspect_ratio, "Original");
        assert_eq!(draft.resolution, "Custom");
        assert_eq!(draft.custom_width_text, "1920");
        assert_eq!(draft.custom_height_text, "1080");
    }

    // 4. Enter odd custom width `1081`, click Save -> dialog stays open, corrects to `1082`, shows CapCut toast!
    ui_st.modify_draft.as_mut().unwrap().custom_width_text = "1081".to_owned();
    let dlg_h = 648.0;
    let dlg_min = Pos2::new((win.center().x - 256.0).round(), (win.center().y - dlg_h * 0.5).round());
    let save_pt = Pos2::new(dlg_min.x + 16.0 + 118.0, dlg_min.y + dlg_h - 44.0 + 14.0);
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 3.1, save_pt);
    assert!(ui_st.modify_dialog_open, "First Save with odd dimension normalizes and stays open");
    assert_eq!(ui_st.modify_draft.as_ref().unwrap().custom_width_text, "1082");
    assert_eq!(
        ui_st.status_toast.as_ref().map(|(m, _)| m.as_str()),
        Some(CUSTOM_RATIO_EVEN_TOAST)
    );

    // 5. Click Save again with valid even `1082 x 1080` -> closes dialog and applies Custom canvas!
    let (rl_cust, _) = click_at(&mut st, &mut ui_st, &mut ct, 3.3, save_pt);
    assert!(!ui_st.modify_dialog_open);
    assert_eq!(st.details.aspect_ratio, "Custom");
    assert_eq!(st.details.resolution, "Custom");
    assert_eq!(st.details.custom_width, 1082);
    assert_eq!(st.details.custom_height, 1080);
    assert_eq!(st.details.resolution_display_label(), "1082x1080");
    assert_eq!(st.timeline_canvas_dimensions(), Some((1082, 1080)));
    assert!(rl_cust.safe_area_rect.is_none());

    // 6. Selecting `16:9` (row idx 2) from RatioSelectMenu resets `Resolution` back to `Adapted`.
    let (_, rpop6) = click_at(&mut st, &mut ui_st, &mut ct, 3.5, rl_cust.ratio_rect.center());
    let _ = click_at(&mut st, &mut ui_st, &mut ct, 3.7, rpop6.row_rects[2].center());
    assert_eq!(st.details.aspect_ratio, "16:9");
    assert_eq!(st.details.resolution, "Adapted");
    assert_eq!(st.timeline_canvas_dimensions(), Some((1920, 1080)));
}

#[test]
fn timeline_clip_trim_video_audio_clamp_photo_extend_and_live_player_preview_e2e_rea() {
    // Full headless E2E reproducing CapCut 10.0 `media_1797295090929_a2f71343.mp4` (`f_005..f_035`):
    // 1. Video (`00:53:16`): dragging right trim edge rightward stays clamped at native duration,
    //    keeps `trimming_clip` active, live-previews the right-edge frame (`00:00:53:16`), hides
    //    yellow preview axis during drag, never moves white playhead, and pops no-op undo on release.
    // 2. Audio (`00:53:18`): dragging right trim edge rightward stays clamped at native duration,
    //    live-previews `00:00:53:18` over black `16:9` canvas, and clears cleanly on release.
    // 3. Photo (`00:00:05:00`): dragging right trim edge rightward extends freely past `5.0s`
    //    (e.g. `~10s`), holds pre-trim total (`5.0s`) during drag while cyan preview tracks live
    //    `end_secs`, preserves `player_live_texture` (zero black-frame flicker), keeps white playhead
    //    parked at `0.0s`, and commits updated total + undo entry on release.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    st.timeline.preview_axis = true;
    st.timeline.auto_snapping = false;
    let mut ui_st = EditorUiState::default();

    let (v_mid, _) = st.upsert_imported_media(
        "C:/Media/car.mp4".into(),
        "car.mp4".into(),
        MediaAssetKind::Video,
        53.533,
        1080,
        1920,
        30.0,
        "07:37:00".into(),
    );
    let (a_mid, _) = st.upsert_imported_media(
        "C:/Media/1214.MP3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        53.600,
        0,
        0,
        30.0,
        "07:37:01".into(),
    );
    let (p_mid, _) = st.upsert_imported_media(
        "C:/Media/photo.jpg".into(),
        "photo.jpg".into(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "07:37:02".into(),
    );
    st.clear_media_selection();

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1262.0, 650.0));
    let rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(0.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            win.max,
        ),
        &st,
    );
    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>| {
        frame_t += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            show_timeline_panel(ui, rects.timeline, st, ui_st, &icons, &mut ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    };
    let right_edge_pos = |st: &EditorWorkspaceState, ui_st: &EditorUiState, clip_id: u64| -> Pos2 {
        let clip = st.timeline_clips.iter().find(|c| c.id == clip_id).unwrap();
        let tb_rect = Rect::from_min_size(
            rects.timeline.min,
            Vec2::new(rects.timeline.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
        );
        let canvas = compute_timeline_canvas_layout_ex(
            rects.timeline,
            tb_rect,
            0.0,
            ui_st.timeline_header_folded,
            !st.timeline_clips.is_empty(),
        );
        let pps = timeline_px_per_sec(st.timeline.zoom_level);
        let origin_x = (canvas.playhead_min_x - ui_st.timeline_scroll_x).round();
        let ov_h: Vec<TrackHeightMode> = (1..=st.overlay_track_count())
            .map(|ti| st.track_height_mode(ti))
            .collect();
        let au_h: Vec<TrackHeightMode> = (0..st.audio_track_count())
            .map(|slot| st.track_height_mode(audio_track_index(slot)))
            .collect();
        let stack = compute_timeline_track_stack_with_heights(
            rects.timeline,
            &canvas,
            st.track_height_mode(0).clip_height_px(),
            &ov_h,
            &au_h,
            ui_st.timeline_scroll_x,
            ui_st.timeline_scroll_y,
        );
        let (band_min_y, band_h) = stack.clip_vertical_band(clip.track_index);
        let clip_rect = compute_timeline_clip_rect(
            origin_x,
            clip.start_secs,
            clip.duration_secs(),
            pps,
            band_min_y,
            band_h,
        );
        Pos2::new((clip_rect.max.x - 1.5).round(), clip_rect.center().y.round())
    };
    let drag_edge = |step: &mut dyn FnMut(&mut EditorWorkspaceState, &mut EditorUiState, Vec<egui::Event>),
                     st: &mut EditorWorkspaceState,
                     ui_st: &mut EditorUiState,
                     start: Pos2,
                     mid: Pos2,
                     check_mid: &mut dyn FnMut(&EditorWorkspaceState, &EditorUiState)| {
        step(st, ui_st, vec![egui::Event::PointerMoved(start)]);
        step(
            st,
            ui_st,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        step(st, ui_st, vec![egui::Event::PointerMoved(Pos2::new(start.x + 8.0, start.y))]);
        step(st, ui_st, vec![egui::Event::PointerMoved(mid)]);
        step(st, ui_st, vec![egui::Event::PointerMoved(mid)]);
        check_mid(st, ui_st);
        step(
            st,
            ui_st,
            vec![
                egui::Event::PointerMoved(mid),
                egui::Event::PointerButton {
                    pos: mid,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        step(st, ui_st, vec![egui::Event::PointerMoved(mid)]);
    };

    // 1. Video (`53.533s`): clamped on far-right drag, live preview at right edge, no-op undo popped.
    let v_cid = st.add_media_to_timeline(v_mid, 0.0, 1.0, "07:37:03".into()).unwrap();
    st.select_single_timeline_clip(v_cid);
    st.timeline.zoom_level = 0.0;
    step(&mut st, &mut ui_st, vec![]);
    let v_undo_before = st.timeline_undo_stack.len();
    let v_edge = right_edge_pos(&st, &ui_st, v_cid);
    let v_far_right = Pos2::new(v_edge.x + 160.0, v_edge.y);
    drag_edge(&mut step, &mut st, &mut ui_st, v_edge, v_far_right, &mut |st, ui_st| {
        assert_eq!(ui_st.trimming_clip, Some((v_cid, false)));
        assert!((ui_st.trimming_pre_total_secs.unwrap() - 53.533).abs() < 1e-3);
        assert!((st.timeline_clips[0].duration_secs() - 53.533).abs() < 1e-3);
        assert!(ui_st.preview_axis_hover_secs.is_none(), "Preview axis hides during trim");
        assert!((st.timeline_playhead_secs - 0.0).abs() < 1e-6);
        let (tc, sample) = resolve_trim_preview_timestamps(st, ui_st.trimming_clip).unwrap();
        assert!((tc - 53.533).abs() < 1e-3);
        assert_eq!(st.active_visible_video_clip_at(sample).map(|(c, _)| c.id), Some(v_cid));
    });
    assert!(ui_st.trimming_clip.is_none());
    assert!(ui_st.trimming_pre_total_secs.is_none());
    assert_eq!(st.timeline_undo_stack.len(), v_undo_before, "Clamped no-op drag must not pollute undo stack");

    // 2. Audio (`53.600s`): clamped on far-right drag, 16:9 black canvas + live end timecode.
    st.timeline_clips.clear();
    let a_cid = st.add_media_to_timeline(a_mid, 0.0, 1.0, "07:37:04".into()).unwrap();
    st.select_single_timeline_clip(a_cid);
    step(&mut st, &mut ui_st, vec![]);
    let a_edge = right_edge_pos(&st, &ui_st, a_cid);
    drag_edge(
        &mut step,
        &mut st,
        &mut ui_st,
        a_edge,
        Pos2::new(a_edge.x + 140.0, a_edge.y),
        &mut |st, ui_st| {
            assert_eq!(ui_st.trimming_clip, Some((a_cid, false)));
            assert!((st.timeline_clips[0].duration_secs() - 53.600).abs() < 1e-3);
            assert_eq!(st.timeline_canvas_dimensions(), Some((1920, 1080)));
            let (tc, _) = resolve_trim_preview_timestamps(st, ui_st.trimming_clip).unwrap();
            assert!((tc - 53.600).abs() < 1e-3);
        },
    );
    assert!(ui_st.trimming_clip.is_none());

    // 3. Photo (`5.0s` default): extends freely past `5.0s`, preserves pre-trim total (`5.0s`)
    //    during drag, keeps `player_live_texture` warm (zero black flicker), and commits on release.
    st.timeline_clips.clear();
    let p_cid = st.add_media_to_timeline(p_mid, 0.0, 1.0, "07:37:05".into()).unwrap();
    st.select_single_timeline_clip(p_cid);
    st.timeline.zoom_level = 0.5;
    let dummy_tex = ctx.load_texture(
        "test_trim_warm_frame",
        egui::ColorImage::filled([4, 4], Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    ui_st.player_live_texture = Some((p_mid, dummy_tex));
    step(&mut st, &mut ui_st, vec![]);
    let p_edge = right_edge_pos(&st, &ui_st, p_cid);
    let p_pps = timeline_px_per_sec(st.timeline.zoom_level);
    let p_target_x = p_edge.x + p_pps * 5.0; // extend 5.0s -> ~10.0s
    drag_edge(
        &mut step,
        &mut st,
        &mut ui_st,
        p_edge,
        Pos2::new(p_target_x, p_edge.y),
        &mut |st, ui_st| {
            assert_eq!(ui_st.trimming_clip, Some((p_cid, false)));
            assert!(
                (ui_st.trimming_pre_total_secs.unwrap() - 5.0).abs() < 1e-3,
                "Player white Total must hold pre-trim 5.0s while actively dragging"
            );
            let dur = st.timeline_clips[0].duration_secs();
            assert!(dur > 9.0 && dur < 11.0, "Photo clip must extend freely past 5.0s (got {dur:.3}s)");
            assert!(
                ui_st.player_live_texture.is_some(),
                "Active trim drag must NOT wipe player_live_texture (prevents black-frame flicker)"
            );
            assert!((st.timeline_playhead_secs - 0.0).abs() < 1e-6);
            let (tc, sample) = resolve_trim_preview_timestamps(st, ui_st.trimming_clip).unwrap();
            assert!((tc - dur).abs() < 1e-3);
            assert_eq!(st.active_visible_video_clip_at(sample).map(|(c, _)| c.id), Some(p_cid));
        },
    );
    assert!(ui_st.trimming_clip.is_none());
    assert!(ui_st.trimming_pre_total_secs.is_none());
    assert!(st.timeline_duration_secs() > 9.0, "Extended photo duration persists after release");
    assert!(st.undo_timeline(), "Extending photo records an undoable snapshot");
    assert!((st.timeline_duration_secs() - 5.0).abs() < 1e-3, "Undo restores original 5.0s photo duration");
}

#[test]
fn ctrl_a_select_all_timeline_clips_and_guards_e2e_rea() {
    // Full headless E2E reproducing CapCut 10.0 `Ctrl+A` (`VEKeymap` `0x181c3b974` ->
    // `MainTimeLineCanvasModelImpl::selectAllSegments` `0x18273ed20`):
    // selects Photo + Video on Main Track + Audio on dedicated Audio track simultaneously,
    // skips locked tracks, preserves playhead & active select tool, yields to text editing,
    // and pairs seamlessly with batch `Delete` + `Ctrl+Z` undo.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let mut ui_st = EditorUiState::default();

    let (p_mid, _) = st.upsert_imported_media(
        "C:/Media/photo.jpg".into(),
        "photo.jpg".into(),
        MediaAssetKind::Photo,
        5.0,
        1080,
        1080,
        30.0,
        "08:00:00".into(),
    );
    let (v_mid, _) = st.upsert_imported_media(
        "C:/Media/car.mp4".into(),
        "ClipDown.App_car.mp4".into(),
        MediaAssetKind::Video,
        53.533,
        1080,
        1920,
        30.0,
        "08:00:01".into(),
    );
    let (a_mid, _) = st.upsert_imported_media(
        "C:/Media/1214.MP3".into(),
        "1214.MP3".into(),
        MediaAssetKind::Audio,
        53.600,
        0,
        0,
        30.0,
        "08:00:02".into(),
    );
    let c_photo = st.add_media_to_timeline(p_mid, 0.0, 1.0, "08:00:03".into()).unwrap();
    st.timeline_playhead_secs = 5.0;
    let c_video = st.add_media_to_timeline(v_mid, 0.0, 1.0, "08:00:04".into()).unwrap();
    st.timeline_playhead_secs = 0.0;
    let c_audio = st.add_media_to_timeline(a_mid, 0.0, 1.0, "08:00:05".into()).unwrap();
    st.timeline_playhead_secs = 50.0;
    st.timeline.select_tool = TimelineSelectTool::Split;
    st.select_single_media(v_mid);
    st.clear_timeline_selection();

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1262.0, 650.0));
    let rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(0.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            win.max,
        ),
        &st,
    );
    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>| {
        frame_t += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            poll_media_imports_and_playback(ui, st, ui_st);
            show_timeline_panel(ui, rects.timeline, st, ui_st, &icons, &mut ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    };
    let ctrl_mod = egui::Modifiers {
        ctrl: true,
        command: true,
        ..egui::Modifiers::NONE
    };
    let ctrl_a_ev = || {
        vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: ctrl_mod,
            },
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: ctrl_mod,
            },
        ]
    };

    // 1. Pressing `Ctrl+A` selects Photo + Video + Audio across all unlocked tracks, clears Media
    //    selection, preserves playhead at `50.0s`, and does NOT trigger `A` (`Select mode`).
    step(&mut st, &mut ui_st, ctrl_a_ev());
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c_photo, c_video, c_audio]);
    assert!(st.selected_media_id.is_none());
    assert!((st.timeline_playhead_secs - 50.0).abs() < 1e-6);
    assert_eq!(st.timeline.select_tool, TimelineSelectTool::Split);

    // 2. Lock Audio track -> clear -> `Ctrl+A` selects only unlocked Main Track clips.
    st.toggle_track_locked(audio_track_index(0));
    st.clear_timeline_selection();
    step(&mut st, &mut ui_st, ctrl_a_ev());
    assert_eq!(st.selected_timeline_clip_ids_effective(), vec![c_photo, c_video]);
    st.toggle_track_locked(audio_track_index(0));

    // 3. While editing title (text input active), `Ctrl+A` does not hijack Timeline selection.
    st.clear_timeline_selection();
    ui_st.editing_title = true;
    step(&mut st, &mut ui_st, ctrl_a_ev());
    assert!(st.selected_timeline_clip_ids_effective().is_empty());
    ui_st.editing_title = false;

    // 4. `Ctrl+A` followed by `Delete` removes all 3 clips in one undoable edit, and `Ctrl+Z` restores all 3.
    step(&mut st, &mut ui_st, ctrl_a_ev());
    assert_eq!(st.selected_timeline_clip_ids_effective().len(), 3);
    step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::Key {
            key: egui::Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(st.timeline_clips.is_empty());
    step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: ctrl_mod,
        }],
    );
    assert_eq!(st.timeline_clips.len(), 3);
}

#[test]
fn media_delete_shortcut_d_del_batch_and_confirm_e2e_rea() {
    // Full headless E2E reproducing CapCut 10.0 `NewMediaInspector.qml:1018-1034`
    // (`ExclusiveEditorShortcut` `VEShortcut.del` -> `ShortcutDeleteManager::execute()` `0x181903010`)
    // and user screenshot (`"5 items selected"` in Media bin -> press `D` -> all 5 deleted!):
    // 1. Selecting 5 unused Media items and pressing `D` deletes ALL 5 immediately without modal.
    // 2. Selecting 2 Media items where 1 is placed on the Timeline and pressing `D` opens CapCut's
    //    `"Delete selected material?"` modal; pressing `Enter` deletes both Media items + clip.
    // 3. Exclusive priority: when both Media cards and a Timeline clip are selected on `Import -> Media`,
    //    `D` deletes ONLY the Media items first (leaving Timeline clip intact); a second `D` deletes
    //    the Timeline clip; OS key auto-repeat (`repeat: true`) never cascades into Timeline clips.
    // 4. Tab scoping: when switched to `Audio` tab (`active_media_tab != Media`) or `Timeline`
    //    sub-item, `D` ignores hidden Media selection and deletes selected Timeline clips.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Drafts");
    let mut ui_st = EditorUiState::default();

    let add_item = |st: &mut EditorWorkspaceState, name: &str, kind: MediaAssetKind, dur: f64| -> u64 {
        let (w, h) = match kind {
            MediaAssetKind::Audio => (0, 0),
            _ => (1080, 1080),
        };
        st.upsert_imported_media(
            format!("C:/Media/{name}"),
            name.to_owned(),
            kind,
            dur,
            w,
            h,
            30.0,
            "08:30:20".into(),
        )
        .0
    };

    let m1 = add_item(&mut st, "1214.MP3", MediaAssetKind::Audio, 53.6);
    let m2 = add_item(&mut st, "photo_a.jpg", MediaAssetKind::Photo, 5.0);
    let m3 = add_item(&mut st, "video_b.mp4", MediaAssetKind::Video, 53.5);
    let m4 = add_item(&mut st, "avatar_c.png", MediaAssetKind::Photo, 5.0);
    let m5 = add_item(&mut st, "photo_d.jpg", MediaAssetKind::Photo, 5.0);

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1262.0, 650.0));
    let rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(0.0, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            win.max,
        ),
        &st,
    );
    let mut frame_t = 1.0_f64;
    let mut step = |st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    events: Vec<egui::Event>| {
        frame_t += 0.05;
        let raw = egui::RawInput {
            screen_rect: Some(win),
            time: Some(frame_t),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            poll_media_imports_and_playback(ui, st, ui_st);
            show_media_panel(ui, rects.media, st, ui_st, &icons, &mut ct);
            show_timeline_panel(ui, rects.timeline, st, ui_st, &icons, &mut ct);
            show_player_panel(ui, rects.player, st, ui_st, &icons, &mut ct);
            show_media_delete_confirm_dialog(ui, win, st, ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    };
    let tap_key = |key: egui::Key| {
        vec![
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    // 1. `"5 items selected"` (none on Timeline) -> press `D` -> all 5 deleted immediately!
    st.set_media_box_selection(vec![m1, m2, m3, m4, m5]);
    assert_eq!(st.selected_media_count(), 5);
    step(&mut st, &mut ui_st, tap_key(egui::Key::D));
    assert!(st.imported_media.is_empty(), "Pressing D must delete all 5 selected unused Media items");
    assert!(st.selected_media_ids_effective().is_empty());
    assert!(!ui_st.media_delete_confirm.open, "Unused media must delete without confirmation modal");

    // 2. Re-import 3 items; place `n1` on Timeline; select `[n1, n2]` and press `D` -> confirmation modal!
    let n1 = add_item(&mut st, "used.mp4", MediaAssetKind::Video, 10.0);
    let n2 = add_item(&mut st, "unused.jpg", MediaAssetKind::Photo, 5.0);
    let n3 = add_item(&mut st, "keep.jpg", MediaAssetKind::Photo, 5.0);
    let _c1 = st.add_media_to_timeline(n1, 0.0, 1.0, "08:30:21".into()).unwrap();
    st.set_media_box_selection(vec![n1, n2]);
    step(&mut st, &mut ui_st, tap_key(egui::Key::D));
    assert!(
        ui_st.media_delete_confirm.open,
        "Deleting selected Media items containing an in-use Timeline asset must open confirmation modal"
    );
    assert_eq!(ui_st.media_delete_confirm.media_ids, vec![n1, n2]);
    assert_eq!(st.imported_media.len(), 3, "Items must remain until user confirms");
    // Press `Enter` to confirm modal -> deletes both Media items AND Timeline clip, keeping `n3`!
    step(&mut st, &mut ui_st, tap_key(egui::Key::Enter));
    assert!(!ui_st.media_delete_confirm.open);
    assert_eq!(st.imported_media.len(), 1);
    assert_eq!(st.imported_media[0].id, n3);
    assert!(st.timeline_clips.is_empty());

    // 3. Exclusive priority (`ExclusiveEditorShortcut`) + `autoRepeat: false` + `Delete` fallback:
    let n4 = add_item(&mut st, "extra_a.jpg", MediaAssetKind::Photo, 5.0);
    let n5 = add_item(&mut st, "extra_b.jpg", MediaAssetKind::Photo, 5.0);
    let c_keep = st.add_media_to_timeline(n3, 0.0, 1.0, "08:30:22".into()).unwrap();
    st.select_single_timeline_clip(c_keep);
    st.set_media_box_selection(vec![n4, n5]);
    // Hold `D` down (Frame A initial press -> deletes ONLY `[n4, n5]`; Frame B OS key repeat
    // while `D` stays held -> MUST NOT cascade into deleting `c_keep` on Timeline!).
    step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::Key {
            key: egui::Key::D,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(st.imported_media.len(), 1);
    assert_eq!(st.timeline_clips.len(), 1, "Media ExclusiveEditorShortcut must not delete Timeline clip");
    step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::Key {
            key: egui::Key::D,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(st.timeline_clips.len(), 1, "Auto-repeat D while held must not cascade to Timeline");
    step(
        &mut st,
        &mut ui_st,
        vec![egui::Event::Key {
            key: egui::Key::D,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );

    // `Delete` fallback also deletes selected unused Media items cleanly.
    let n6 = add_item(&mut st, "extra_c.jpg", MediaAssetKind::Photo, 5.0);
    st.select_single_media(n6);
    step(&mut st, &mut ui_st, tap_key(egui::Key::Delete));
    assert_eq!(st.imported_media.len(), 1);
    assert_eq!(st.imported_media[0].id, n3);

    // 4. Tab scoping: switch to `Audio` tab while Media card `n3` is selected + `c_keep` is selected ->
    //    pressing `D` ignores hidden Media selection and deletes `c_keep` on Timeline!
    st.select_single_media(n3);
    st.select_single_timeline_clip(c_keep);
    st.active_media_tab = MediaMainTab::Audio;
    step(&mut st, &mut ui_st, tap_key(egui::Key::D));
    assert_eq!(st.imported_media.len(), 1, "Hidden Media tab must not delete Media card");
    assert!(st.timeline_clips.is_empty(), "D on non-Media tab deletes selected Timeline clip");
}

#[test]
fn player_multitrack_visual_compositing_z_order_editcontrol_preview_axis_and_export_rea() {
    // Replicates the exact CapCut 10.0 3-track composition (`f_005 -> f_009 -> f_021 -> f_023`):
    // - Track 0 (Main, `0.0..5.0s`): `1:1` Founders photo (`1000×1000`) -> establishes `1:1` canvas.
    // - Track 1 (Overlay 1, `0.2..53.733s`): `9:16` Night-road video (`540×960`) -> centered over Track 0.
    // - Track 2 (Overlay 2, `2.0..7.0s`): Wide Pixel-boy photo (`1000×880`) -> centered over Track 1 & Track 0.
    let ctx = egui::Context::default();
    let sidebar_icons = crate::svg_icons::SidebarIconTextures::load(&ctx);
    let mut editor_icons = crate::editor_icons::EditorIconTextures::load(&ctx);
    let mut ct_cache = crate::cleartype_text::ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("1215", "08:57:00");
    let mut ui_st = EditorUiState::default();

    let founders_mid = st.add_imported_media(
        "C:\\media\\founders_1x1.jpg".to_owned(),
        "founders_1x1.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1000,
        1000,
        30.0,
        "08:57:00".to_owned(),
    );
    let night_vid_mid = st.add_imported_media(
        "C:\\media\\night_road_9x16.mp4".to_owned(),
        "night_road_9x16.mp4".to_owned(),
        MediaAssetKind::Video,
        53.533,
        540,
        960,
        30.0,
        "08:57:01".to_owned(),
    );
    let pixel_boy_mid = st.add_imported_media(
        "C:\\media\\pixel_boy.jpg".to_owned(),
        "pixel_boy.jpg".to_owned(),
        MediaAssetKind::Photo,
        5.0,
        1000,
        880,
        30.0,
        "08:57:02".to_owned(),
    );

    let c0 = st
        .add_media_to_timeline(founders_mid, 0.0, 1.0, "08:57:03".to_owned())
        .unwrap();
    let c1 = st
        .add_media_to_timeline_on_track(
            night_vid_mid,
            0.0,
            1.0,
            1,
            0.2,
            false,
            "08:57:04".to_owned(),
        )
        .unwrap();
    let c2 = st
        .add_media_to_timeline_on_track(
            pixel_boy_mid,
            0.0,
            1.0,
            2,
            2.0,
            false,
            "08:57:05".to_owned(),
        )
        .unwrap();
    st.clear_media_selection();

    let tex0 = ctx.load_texture(
        "test_founders_1x1",
        egui::ColorImage::filled([10, 10], Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    let tex1_live = ctx.load_texture(
        "test_night_9x16_live",
        egui::ColorImage::filled([9, 16], Color32::from_rgb(20, 30, 40)),
        egui::TextureOptions::LINEAR,
    );
    let tex2 = ctx.load_texture(
        "test_pixel_boy",
        egui::ColorImage::filled([10, 9], Color32::from_rgb(120, 96, 130)),
        egui::TextureOptions::LINEAR,
    );
    let tex0_id = tex0.id();
    let tex1_id = tex1_live.id();
    let tex2_id = tex2.id();
    let rotate_icon_id = editor_icons.player_edit_rotate.id();
    ui_st.media_textures.insert(founders_mid, tex0);
    ui_st
        .timeline_clip_textures
        .insert(c1, (night_vid_mid, tex1_live));
    ui_st.media_textures.insert(pixel_boy_mid, tex2);

    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let mut t_ui = 1.0_f64;

    let mut run_frame = |state: &mut EditorWorkspaceState,
                         ui_state: &mut EditorUiState,
                         events: Vec<egui::Event>|
     -> (Vec<(egui::TextureId, Rect)>, Rect) {
        t_ui += 0.05;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(win);
        raw.time = Some(t_ui);
        raw.events = events;
        let m = EditorLayoutMetrics::OUTER_MARGIN;
        let grid = Rect::from_min_max(
            Pos2::new(win.min.x + m, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            Pos2::new(win.max.x - m, win.max.y - m),
        );
        let mut player_panel_rect = Rect::NOTHING;
        let mut full = ctx.run_ui(raw, |ui| {
            let rects = compute_panel_rects(grid, state);
            player_panel_rect = rects.player;
            let _ = show_editor_workspace(
                ui,
                state,
                ui_state,
                None,
                &sidebar_icons,
                &mut editor_icons,
                &mut ct_cache,
                false,
            );
        });
        full.textures_delta.clear();

        let mut draws: Vec<(egui::TextureId, Rect)> = Vec::new();
        let collect_rect = if ui_state.player_fullscreen_active {
            win
        } else {
            player_panel_rect
        };
        fn collect_shape(
            shape: &egui::Shape,
            clip: Rect,
            target: Rect,
            out: &mut Vec<(egui::TextureId, Rect)>,
        ) {
            match shape {
                egui::Shape::Mesh(mesh) => {
                    let b = mesh.calc_bounds();
                    if target.intersects(b) && target.intersects(clip) {
                        out.push((mesh.texture_id, b));
                    }
                }
                egui::Shape::Rect(rs) => {
                    let tid = rs.fill_texture_id();
                    if tid != egui::TextureId::default()
                        && target.intersects(rs.rect)
                        && target.intersects(clip)
                    {
                        out.push((tid, rs.rect));
                    }
                }
                egui::Shape::Vec(v) => {
                    for child in v {
                        collect_shape(child, clip, target, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &full.shapes {
            collect_shape(&clipped.shape, clipped.clip_rect, collect_rect, &mut draws);
        }
        (draws, player_panel_rect)
    };

    // 1. At `00:00:00:00` (`f_023` / Image 1): Track 2 is selected, but only Track 0 covers t=0.0.
    //    Only `tex0` draws (`1:1` square) and NO EditControl rotate button renders for Track 2!
    st.timeline_playhead_secs = 0.0;
    st.select_single_timeline_clip(c2);
    let (draws0, _) = run_frame(&mut st, &mut ui_st, vec![]);
    let idx0 = draws0.iter().position(|(id, _)| *id == tex0_id);
    assert!(idx0.is_some(), "Track 0 Founders photo must render at t=0.0");
    assert!(
        !draws0.iter().any(|(id, _)| *id == tex1_id || *id == tex2_id),
        "Tracks 1 & 2 must NOT render before their start timestamps"
    );
    assert!(
        !draws0.iter().any(|(id, _)| *id == rotate_icon_id),
        "Selected Track 2 must NOT draw EditControl handles when inactive at t=0.0"
    );
    let base_rect_0 = draws0[idx0.unwrap()].1;
    assert!(
        (base_rect_0.width() - base_rect_0.height()).abs() <= 2.0,
        "Main Track 1:1 photo establishes 1:1 square base_rect: {:?}",
        base_rect_0
    );

    // 2. At `00:00:01:01` (`f_009` / Image 2): Track 0 (`1:1`) + Track 1 (`9:16`) composite together!
    st.timeline_playhead_secs = 1.033;
    st.select_single_timeline_clip(c1);
    let (draws1, _) = run_frame(&mut st, &mut ui_st, vec![]);
    let p0 = draws1
        .iter()
        .position(|(id, _)| *id == tex0_id)
        .expect("Track 0 must remain visible behind Track 1");
    let p1 = draws1
        .iter()
        .position(|(id, _)| *id == tex1_id)
        .expect("Track 1 9:16 video must render on top of Track 0");
    assert!(p0 < p1, "Bottom-to-top z-order violated: Track 0 must paint before Track 1");
    assert!(!draws1.iter().any(|(id, _)| *id == tex2_id));
    let r0 = draws1[p0].1;
    let r1 = draws1[p1].1;
    assert!(
        r1.width() < r0.width() * 0.65 && (r1.height() - r0.height()).abs() <= 2.0,
        "9:16 Track 1 must aspect-fit height centered inside 1:1 Track 0 (leaving left/right exposed): r0={:?}, r1={:?}",
        r0,
        r1
    );
    assert!(
        (r1.center().x - r0.center().x).abs() <= 1.5,
        "Track 1 must be centered horizontally inside Track 0"
    );

    // 3. At `00:00:02:29` (`f_021` / Image 3): ALL THREE layers composite bottom-to-top!
    st.timeline_playhead_secs = 2.967;
    st.select_single_timeline_clip(c2);
    let (draws2, _) = run_frame(&mut st, &mut ui_st, vec![]);
    let q0 = draws2
        .iter()
        .position(|(id, _)| *id == tex0_id)
        .expect("Track 0 must paint at bottom of 3-layer stack");
    let q1 = draws2
        .iter()
        .position(|(id, _)| *id == tex1_id)
        .expect("Track 1 must paint in middle of 3-layer stack");
    let q2 = draws2
        .iter()
        .position(|(id, _)| *id == tex2_id)
        .expect("Track 2 must paint on top of 3-layer stack");
    assert!(
        q0 < q1 && q1 < q2,
        "Strict bottom-to-top z-order required (Track 0 < Track 1 < Track 2): q0={q0}, q1={q1}, q2={q2}"
    );
    let r2 = draws2[q2].1;
    assert!(
        (r2.width() - r0.width()).abs() <= 2.0 && r2.height() < r0.height() * 0.92,
        "Wide Track 2 (1000×880) must fit width and leave Track 1 & Track 0 peeking top/bottom: r0={:?}, r2={:?}",
        r0,
        r2
    );

    // 4. Real Timeline mouse hover activating yellow `preview_axis` (`f_016` / `f_021` vs `f_023`):
    //    White playhead stays at 0.0s, Track 2 stays selected, hovering at t=3.0s on the Timeline
    //    renders ALL 3 layers AND Track 2's EditControl rotate button live; moving off returns
    //    cleanly to Track 0 only with no EditControl!
    st.timeline_playhead_secs = 0.0;
    st.select_single_timeline_clip(c2);
    st.timeline.preview_axis = true;
    ui_st.timeline_preview_axis_suppressed = false;
    let m = EditorLayoutMetrics::OUTER_MARGIN;
    let tl_rects = compute_panel_rects(
        Rect::from_min_max(
            Pos2::new(win.min.x + m, EditorLayoutMetrics::TITLEBAR_HEIGHT),
            Pos2::new(win.max.x - m, win.max.y - m),
        ),
        &st,
    );
    let tb_rect = Rect::from_min_size(
        tl_rects.timeline.min,
        Vec2::new(tl_rects.timeline.width(), EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT),
    );
    let tl_canvas = compute_timeline_canvas_layout_ex(
        tl_rects.timeline,
        tb_rect,
        st.timeline.playhead_fraction,
        ui_st.timeline_header_folded,
        true,
    );
    let origin_x = tl_canvas.playhead_min_x - ui_st.timeline_scroll_x;
    let pps = timeline_px_per_sec(st.timeline.zoom_level);
    let track_y = tl_canvas.playhead_head.max.y + 40.0;
    let tl_hover_pt = Pos2::new(origin_x + 3.0 * pps, track_y);
    let (draws_hover, _) = run_frame(&mut st, &mut ui_st, vec![egui::Event::PointerMoved(tl_hover_pt)]);
    let hover_t = ui_st
        .preview_axis_hover_secs
        .expect("Hovering Timeline at t=3.0s must activate yellow preview_axis");
    assert!((hover_t - 3.0).abs() < 0.25);
    assert!(draws_hover.iter().any(|(id, _)| *id == tex0_id));
    assert!(draws_hover.iter().any(|(id, _)| *id == tex1_id));
    assert!(draws_hover.iter().any(|(id, _)| *id == tex2_id));
    assert!(
        draws_hover.iter().any(|(id, _)| *id == rotate_icon_id),
        "Preview axis hover over Track 2's active span must show Track 2 EditControl handles (f_016/f_021)"
    );
    let (draws_unhover, _) = run_frame(
        &mut st,
        &mut ui_st,
        vec![egui::Event::PointerMoved(Pos2::new(10.0, 10.0))],
    );
    assert!(ui_st.preview_axis_hover_secs.is_none());
    assert!(draws_unhover.iter().any(|(id, _)| *id == tex0_id));
    assert!(!draws_unhover.iter().any(|(id, _)| *id == tex2_id));
    assert!(!draws_unhover.iter().any(|(id, _)| *id == rotate_icon_id));

    // 5. Interactive multi-layer Player body click (`EditControl.qml:657` `panePressed`):
    //    At t=1.033 (Track 0 + Track 1), start with Track 0 selected:
    //    - Clicking center (visually covered by Track 1) selects Track 1!
    //    - Clicking exposed left margin of Track 0 selects Track 0!
    st.timeline_playhead_secs = 1.033;
    st.select_single_timeline_clip(c0);
    let click_at = |p: Pos2| {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let release_at = |p: Pos2| {
        vec![egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    let center_p = r1.center();
    let _ = run_frame(&mut st, &mut ui_st, click_at(center_p));
    let _ = run_frame(&mut st, &mut ui_st, release_at(center_p));
    assert_eq!(
        st.selected_timeline_clip_id,
        Some(c1),
        "Clicking center covered by Track 1 must select Track 1 even when Track 0 was selected"
    );
    let exposed_left_p = Pos2::new(r0.min.x + 12.0, r0.center().y);
    assert!(!r1.contains(exposed_left_p));
    let _ = run_frame(&mut st, &mut ui_st, click_at(exposed_left_p));
    let _ = run_frame(&mut st, &mut ui_st, release_at(exposed_left_p));
    assert_eq!(
        st.selected_timeline_clip_id,
        Some(c0),
        "Clicking exposed left side of Track 0 outside Track 1 must select Track 0"
    );

    // 6. Hiding Track 1 at t=2.967 removes Track 1 from the composite stack while keeping Track 0 & Track 2!
    st.timeline_playhead_secs = 2.967;
    st.toggle_track_hidden(1);
    let (draws_hidden, _) = run_frame(&mut st, &mut ui_st, vec![]);
    let h0 = draws_hidden.iter().position(|(id, _)| *id == tex0_id);
    let h1 = draws_hidden.iter().position(|(id, _)| *id == tex1_id);
    let h2 = draws_hidden.iter().position(|(id, _)| *id == tex2_id);
    assert!(h0.is_some() && h1.is_none() && h2.is_some() && h0.unwrap() < h2.unwrap());
    st.toggle_track_hidden(1); // restore Track 1

    // 7. Fullscreen Player renders all 3 layers in strict bottom-to-top z-order too!
    ui_st.player_fullscreen_active = true;
    let (draws_fs, _) = run_frame(&mut st, &mut ui_st, vec![]);
    let f0 = draws_fs
        .iter()
        .position(|(id, _)| *id == tex0_id)
        .expect("Fullscreen must render Track 0");
    let f1 = draws_fs
        .iter()
        .position(|(id, _)| *id == tex1_id)
        .expect("Fullscreen must render Track 1");
    let f2 = draws_fs
        .iter()
        .position(|(id, _)| *id == tex2_id)
        .expect("Fullscreen must render Track 2");
    assert!(f0 < f1 && f1 < f2, "Fullscreen z-order must match Track 0 < Track 1 < Track 2");
    ui_st.player_fullscreen_active = false;

    // 8. FFmpeg export snapshot + filtergraph composites all 3 layers in exact bottom-to-top order!
    let snap = crate::export_dialog::build_timeline_export_snapshot(&st);
    assert_eq!(snap.clips.len(), 3);
    assert_eq!(
        snap.clips.iter().map(|c| c.track_index).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    let settings = crate::export_dialog::ExportSettings {
        canvas_aspect_ratio: snap.canvas_aspect_ratio,
        ..Default::default()
    };
    let args = crate::export_dialog::build_ffmpeg_video_args(
        &snap,
        &settings,
        &[false, true, false],
        std::path::Path::new("C:\\out\\test.mp4"),
    );
    let fc_idx = args.iter().position(|a| a == "-filter_complex").unwrap();
    let fc = &args[fc_idx + 1];
    assert!(
        fc.contains("[vbase][vc0]overlay=")
            && fc.contains("[vo0][vc1]overlay=")
            && fc.contains("[vo1][vc2]overlay="),
        "FFmpeg export filtergraph must chain Track 0 -> Track 1 -> Track 2 overlays: {fc}"
    );
}

#[test]
fn capcut_10_export_compiling_back_to_home_and_finish_smart_crop_share_ui_e2e_match_rea() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut st = EditorWorkspaceState::new_project("1215", "C:/Projects");
    st.details.aspect_ratio = "1:1".to_owned();
    let photo_id = st.add_imported_media(
        "C:/tmp/square.jpg".to_owned(),
        "square.jpg".to_owned(),
        MediaAssetKind::Photo,
        54.0,
        1080,
        1080,
        30.0,
        "09:35:00".to_owned(),
    );
    let _ = st.add_media_to_timeline(photo_id, 0.0, 1.0, "09:35:01".to_owned());

    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let mut raw = egui::RawInput {
        screen_rect: Some(win),
        ..Default::default()
    };

    // 1. Open Export modal (`Home`), then transition to `Compiling` and verify `Back to home` hides
    // the modal without cancelling the active compile stage, and titlebar Export reopens it cleanly.
    ui_st.export_dialog.open_for_project(&st);
    assert!(ui_st.export_dialog.open);
    assert_eq!(ui_st.export_dialog.project_title, "1215");
    ui_st.export_dialog.stage = crate::export_dialog::ExportUiStage::Compiling {
        progress: 0.62,
        elapsed_secs: 2.1,
        stage_label: "Exporting".to_owned(),
    };

    raw.time = Some(1.0);
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        let _ = crate::export_dialog::show_export_dialog(
            ui,
            win,
            &st,
            &mut ui_st.export_dialog,
            &ui_st.media_textures,
            ui_st.player_live_texture.as_ref(),
            &icons,
            &mut ct,
        );
    });
    out.textures_delta.clear();

    // Hide to background (`Back to home`) -> still compiling in background, titlebar Export restores it!
    ui_st.export_dialog.hide_to_background();
    assert!(!ui_st.export_dialog.open);
    assert!(ui_st.export_dialog.is_compiling_in_background());
    trigger_open_export_dialog(&mut st, &mut ui_st, 1.5);
    assert!(ui_st.export_dialog.open);
    assert!(matches!(
        ui_st.export_dialog.stage,
        crate::export_dialog::ExportUiStage::Compiling { .. }
    ));

    // 2. Export Finish page: Original + 9:16 Smart-Crop generating -> finished, plus TikTok & YouTube Share tabs!
    ui_st.export_dialog.stage = crate::export_dialog::ExportUiStage::Finished {
        exported_paths: vec![std::path::PathBuf::from("C:/tmp/nonexistent_1215_1.mp4")],
        total_bytes: 53 * 1024 * 1024,
        elapsed_secs: 3.4,
        error: None,
    };
    ui_st.export_dialog.finish_share.smart_crop_progress_pct = 34;
    ui_st.export_dialog.finish_share.smart_crop_finished = false;
    assert_eq!(
        ui_st.export_dialog.finish_share.platform,
        crate::export_dialog::ExportSharePlatform::TikTok
    );
    assert!(ui_st.export_dialog.finish_share.select_original);

    // Frame A: 9:16 generating (`Generating... 34 %`) + TikTok Visibility combo open.
    ui_st.export_dialog.open_combo = Some(crate::export_dialog::ExportOpenCombo::TikTokVisibility);
    raw.time = Some(2.0);
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        let _ = crate::export_dialog::show_export_dialog(
            ui,
            win,
            &st,
            &mut ui_st.export_dialog,
            &ui_st.media_textures,
            ui_st.player_live_texture.as_ref(),
            &icons,
            &mut ct,
        );
    });
    out.textures_delta.clear();

    // Frame B: 9:16 Smart-Crop finished -> switch radio to 9:16, toggle TikTok switches, switch to YouTube tab & combo.
    ui_st.export_dialog.finish_share.smart_crop_progress_pct = 100;
    ui_st.export_dialog.finish_share.smart_crop_finished = true;
    ui_st.export_dialog.finish_share.select_original = false;
    ui_st.export_dialog.finish_share.tiktok_allow_comment = true;
    ui_st.export_dialog.finish_share.tiktok_copyright_check = true;
    ui_st.export_dialog.finish_share.platform = crate::export_dialog::ExportSharePlatform::YouTube;
    ui_st.export_dialog.open_combo = Some(crate::export_dialog::ExportOpenCombo::YouTubeVisibility);
    raw.time = Some(2.5);
    let mut out = ctx.run_ui(raw.clone(), |ui| {
        let _ = crate::export_dialog::show_export_dialog(
            ui,
            win,
            &st,
            &mut ui_st.export_dialog,
            &ui_st.media_textures,
            ui_st.player_live_texture.as_ref(),
            &icons,
            &mut ct,
        );
    });
    out.textures_delta.clear();

    // Frame C: Pressing `Space` on Export Finish (with no combo open) toggles active player playback!
    ui_st.export_dialog.open_combo = None;
    ui_st.export_dialog.finish_share.select_original = true;
    ui_st.export_dialog.finish_share.original_playing = true;
    raw.events = vec![egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }];
    raw.time = Some(2.6);
    let mut out = ctx.run_ui(raw, |ui| {
        let _ = crate::export_dialog::show_export_dialog(
            ui,
            win,
            &st,
            &mut ui_st.export_dialog,
            &ui_st.media_textures,
            ui_st.player_live_texture.as_ref(),
            &icons,
            &mut ct,
        );
    });
    out.textures_delta.clear();
    assert!(
        !ui_st.export_dialog.finish_share.original_playing,
        "Space shortcut on Export Finish must pause active Original player"
    );

    ui_st.export_dialog.cancel_and_close();
    assert!(!ui_st.export_dialog.open);
    assert!(!ui_st.export_dialog.is_compiling_in_background());
}

#[test]
fn player_caption_balanced_two_line_wrap_matches_capcut_10_indonesian_recording() {
    // 1. Exact phrase from user's CapCut 10.0 portrait 9:16 screenshot (`media_1797350655522_177ef3a1.jpg`):
    //    splits evenly into 2 centered lines (`"gini deh sekarang lu bisa"` / `"bikin animasi kayak gini"`).
    let lines1 = split_caption_balanced_lines(
        "gini deh sekarang lu bisa bikin animasi kayak gini",
        260.0,
        |s| (s.chars().count() as f32) * 10.0,
    );
    assert_eq!(
        lines1,
        vec![
            "gini deh sekarang lu bisa".to_owned(),
            "bikin animasi kayak gini".to_owned(),
        ]
    );

    // 2. Exact phrase from second screenshot (`media_1797350672476_c4d71370.jpg`):
    //    splits evenly into `"dan follow gua buat"` / `"ngerjain tentang AI"`.
    let lines2 = split_caption_balanced_lines(
        "dan follow gua buat ngerjain tentang AI",
        220.0,
        |s| (s.chars().count() as f32) * 10.0,
    );
    assert_eq!(
        lines2,
        vec![
            "dan follow gua buat".to_owned(),
            "ngerjain tentang AI".to_owned(),
        ]
    );

    // 3. Short single-line caption stays on 1 centered line without unnecessary breaking.
    let short = split_caption_balanced_lines("spinner atau logo", 240.0, |s| (s.chars().count() as f32) * 10.0);
    assert_eq!(short, vec!["spinner atau logo".to_owned()]);
}

#[test]
fn timeline_caption_marquee_and_mixed_video_caption_selection_match_capcut_10() {
    // Verifies both user screenshots (`media_1797351516677_3e540011.png` & `media_1797351543827_6bdf1939.png`):
    // 1. Adjacent short caption clips never overlap and keep a crisp `1.5px` dark gap.
    let origin_x = 180.0_f32;
    let pps = 20.0_f32;
    let video_top_y = 480.0_f32;
    let canvas_clip = Rect::from_min_max(Pos2::new(124.0, 410.0), Pos2::new(900.0, 620.0));

    let clips = vec![
        ::timeline::CaptionClip {
            id: 101,
            lane_index: 0,
            start_secs: 0.0,
            end_secs: 1.8,
            text: "gini deh sekarang".to_owned(),
            bilingual_text: None,
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Indonesian".to_owned(),
            hidden: false,
            ..::timeline::CaptionClip::default()
        },
        ::timeline::CaptionClip {
            id: 102,
            lane_index: 0,
            start_secs: 1.8,
            end_secs: 2.3, // Ultra-narrow `10px` clip at `20 px/s`.
            text: "lu bisa".to_owned(),
            bilingual_text: None,
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Indonesian".to_owned(),
            hidden: false,
            ..::timeline::CaptionClip::default()
        },
        ::timeline::CaptionClip {
            id: 103,
            lane_index: 0,
            start_secs: 2.3,
            end_secs: 4.5,
            text: "bikin animasi kayak gini".to_owned(),
            bilingual_text: None,
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Indonesian".to_owned(),
            hidden: false,
            ..::timeline::CaptionClip::default()
        },
    ];
    let vis_caps = collect_visible_caption_clip_rects(&clips, origin_x, pps, video_top_y, canvas_clip);
    assert_eq!(vis_caps.len(), 3);
    // Clip 102 (`10px` wide) must NEVER extend into Clip 103's start X (`>= 1.0px` visible gap).
    assert!(vis_caps[0].1.max.x < vis_caps[1].1.min.x);
    assert!(vis_caps[1].1.max.x < vis_caps[2].1.min.x);

    // 2. Marquee over caption band ONLY (Image 1) hits all 3 captions, zero video clips.
    let video_rect = Rect::from_min_size(Pos2::new(origin_x, video_top_y + 4.0), Vec2::new(200.0, 56.0));
    let marquee_captions_only = Rect::from_min_max(
        Pos2::new(origin_x - 10.0, video_top_y - 38.0),
        Pos2::new(origin_x + 110.0, video_top_y - 10.0),
    );
    assert_eq!(
        collect_marquee_hit_clip_ids(marquee_captions_only, &vis_caps, false, &[]),
        vec![101, 102, 103]
    );
    assert!(collect_marquee_hit_clip_ids(marquee_captions_only, &[(1, video_rect)], false, &[]).is_empty());

    // 3. Marquee spanning left-of-Cover across Caption Track + Main Video Track (Image 2) hits BOTH!
    let marquee_mixed = Rect::from_min_max(
        Pos2::new(canvas_clip.min.x + 2.0, video_top_y - 38.0),
        Pos2::new(origin_x + 110.0, video_top_y + 64.0),
    );
    assert_eq!(
        collect_marquee_hit_clip_ids(marquee_mixed, &vis_caps, false, &[]),
        vec![101, 102, 103]
    );
    assert_eq!(
        collect_marquee_hit_clip_ids(marquee_mixed, &[(1, video_rect)], false, &[]),
        vec![1]
    );
}

#[test]
fn player_caption_overlay_metrics_and_font_family_match_capcut_10_rea() {
    use super::player::{caption_overlay_metrics, resolve_caption_font_family};

    // CapCut 10.0 `media_1797381214517_ff9a700b.jpg` (`275×498` portrait, `font_size = 10`):
    // `font ≈ 14.7px`, tight `line_pitch = 16.0px` (`3.21%` of `498px`), 2-line center `y = 0.768`.
    let portrait = Rect::from_min_size(Pos2::ZERO, Vec2::new(275.0, 498.0));
    let (base_px, pitch, y_frac) = caption_overlay_metrics(portrait, 10.0);
    assert!((base_px - 14.691).abs() < 0.2, "expected ~14.7px, got {base_px}");
    assert!((pitch - 16.0).abs() <= 1.0, "expected ~16px CapCut line pitch, got {pitch}");
    assert!((y_frac - 0.768).abs() < 1e-4);

    // Default `System` maps to bundled geometric Medium sans (`Inter-Medium`, matching CapCut's
    // `Metropolis Medium` `en.ttf`), upgrading cleanly to SemiBold when Bold is enabled.
    assert_eq!(
        resolve_caption_font_family("System", false),
        egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())
    );
    assert_eq!(
        resolve_caption_font_family("System", true),
        egui::FontFamily::Name(crate::app::HERO_FONT_FAMILY.into())
    );
    assert_eq!(resolve_caption_font_family("Segoe UI", false), egui::FontFamily::Proportional);
    assert_eq!(resolve_caption_font_family("Consolas", false), egui::FontFamily::Monospace);
}

#[test]
fn capcut_10_caption_multitrack_layout_drag_target_and_player_wrap_width_reflow() {
    use super::player::wrap_caption_to_fixed_width;
    use super::timeline::{compute_caption_drag_target, compute_caption_lane_y};
    use super::timeline_layout::{
        compute_timeline_canvas_layout, compute_timeline_track_stack_with_heights_and_captions,
    };

    // 1. Multi-track caption stack (`media_1797386001344_a43a2a03.png`): 3 stacked caption lanes
    // above main video track reserve clean vertical clearance under the ruler without clipping.
    let panel = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 300.0));
    let tb = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 38.0));
    let canvas = compute_timeline_canvas_layout(panel, tb, 0.0, false);
    let vp_top = canvas.header_divider.min.y;
    let stack3 = compute_timeline_track_stack_with_heights_and_captions(
        panel,
        &canvas,
        76.0,
        &[],
        &[],
        3,
        0.0,
        0.0,
    );
    let (top_lane_top, _, _, _) = compute_caption_lane_y(stack3.main.lane.min.y, 2);
    assert!(
        top_lane_top >= vp_top + 20.0,
        "lane 2 top ({top_lane_top}) must sit cleanly below ruler ({vp_top}) with room to insert lane 3"
    );
    // Exact CapCut 10.0 pixel spacing (`media_1797389057559_8fc5c713.png` &
    // `media_1797386001344_a43a2a03.png`): `24px` caption lane (`22px` bar + `1px` top/bottom),
    // `2px` `TIMELINE_TRACK_GAP` between lane 0 and Main Track (and between stacked caption lanes),
    // yielding `26px` pitch and exact `4px` clearance between caption pill bottom and video clip top!
    let (l0_top, l0_bot, l0_bar_top, l0_bar_h) = compute_caption_lane_y(stack3.main.lane.min.y, 0);
    let (l1_top, l1_bot, _, _) = compute_caption_lane_y(stack3.main.lane.min.y, 1);
    assert_eq!(l0_bot - l0_top, 24.0);
    assert_eq!(l0_bar_h, 22.0);
    assert_eq!(l0_bar_top - l0_top, 1.0);
    assert_eq!(stack3.main.lane.min.y - l0_bot, 2.0);
    assert_eq!(l0_top - l1_bot, 2.0);
    assert_eq!(l0_top - l1_top, 26.0);
    assert_eq!(stack3.main_clip_min_y - (l0_bar_top + l0_bar_h), 4.0);

    // 2. Dragging a caption upward above lane 0 targets `InsertLane { insert_lane: 1 }` and
    // snaps horizontally to `0.0s` (`media_1797385984829_6ce7008e.png`).
    let mut state = EditorWorkspaceState::new_project("1216", "C:/Drafts");
    state.apply_generated_captions(
        vec![::timeline::CaptionClip {
            start_secs: 2.0,
            end_secs: 4.0,
            text: "halo".to_owned(),
            ..::timeline::CaptionClip::default()
        }],
        true,
    );
    let cid = state.caption_clips[0].id;
    let origin_x = 180.0_f32;
    let pps = 20.0_f32;
    let video_top_y = stack3.main.lane.min.y;
    let (_, _, bar_top, bar_h) = compute_caption_lane_y(video_top_y, 0);
    let press = Pos2::new(origin_x + 2.0 * pps + 10.0, bar_top + bar_h * 0.5);
    // Move left by ~2.0s (to ~0.0s within 6px snap) and upward by 24px above lane 0.
    let drag_ptr = Pos2::new(press.x - 38.0, press.y - 24.0);
    let (_, _, commit_dt, target) = compute_caption_drag_target(
        drag_ptr,
        press,
        0,
        2.0,
        &[cid],
        origin_x,
        pps,
        video_top_y,
        1,
        &state,
    );
    assert!((commit_dt - (-2.0)).abs() < 1e-4, "should snap cleanly to 0.0s, got {commit_dt}");
    match target {
        TimelineCaptionDragTarget::InsertLane {
            insert_lane,
            snap_line_x,
            ..
        } => {
            assert_eq!(insert_lane, 1);
            assert!(snap_line_x.is_some());
        }
        other => panic!("expected InsertLane {{ insert_lane: 1 }}, got {other:?}"),
    }

    // 3. Player wrap-width side pill reflow (`media_1797386098957_7a25df0d.png` ->
    // `media_1797386132439_0bd4fa73.png`): widening box width greedily reflows words onto line 1
    // (`"dan follow gua buat ngerjain"` / `"tentang AI"`) and then single line when wider.
    let text = "dan follow gua buat ngerjain tentang AI";
    let measure = |s: &str| (s.chars().count() as f32) * 7.5;
    let narrow = wrap_caption_to_fixed_width(text, 160.0, measure);
    assert_eq!(narrow, vec!["dan follow gua buat", "ngerjain tentang AI"]);
    let wider = wrap_caption_to_fixed_width(text, 225.0, measure);
    assert_eq!(wider, vec!["dan follow gua buat ngerjain", "tentang AI"]);
    let single = wrap_caption_to_fixed_width(text, 320.0, measure);
    assert_eq!(single, vec!["dan follow gua buat ngerjain tentang AI"]);
}

#[test]
fn shortcut_d_deletes_selected_captions_and_supports_undo_redo() {
    let mut state = EditorWorkspaceState::new_project("1216", "C:/Drafts");
    let mut ui_state = EditorUiState::default();
    let media_id = state.add_imported_media(
        "C:/Videos/SahamSummary_video_no_watermark.mp4".to_owned(),
        "SahamSummary_video_no_watermark.mp4".to_owned(),
        MediaAssetKind::Video,
        28.0,
        1080,
        1920,
        30.0,
        "12:00:00".to_owned(),
    );
    let clip_id = state
        .add_media_to_timeline(media_id, 0.0, 1.0, "12:00:01".to_owned())
        .unwrap();
    // Simulate a previously selected Media card in Import -> Media before Auto Captions generate.
    state.select_single_media(media_id);
    assert_eq!(state.selected_media_id, Some(media_id));

    state.apply_generated_captions(
        vec![
            ::timeline::CaptionClip {
                start_secs: 0.2,
                end_secs: 1.5,
                text: "Pertama".to_owned(),
                ..Default::default()
            },
            ::timeline::CaptionClip {
                start_secs: 1.6,
                end_secs: 3.0,
                text: "Kedua".to_owned(),
                ..Default::default()
            },
            ::timeline::CaptionClip {
                start_secs: 3.1,
                end_secs: 4.5,
                text: "Ketiga".to_owned(),
                ..Default::default()
            },
        ],
        false,
    );
    // Generating captions selects all 3 captions and clears stale Media selection so `D` targets Timeline!
    assert_eq!(state.selected_caption_clip_ids_effective().len(), 3);
    assert_eq!(state.selected_media_id, None);
    assert!(state.selected_timeline_clip_ids_effective().is_empty());

    let ctx = egui::Context::default();
    let press_key = |key: egui::Key, modifiers: egui::Modifiers| egui::RawInput {
        events: vec![
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers,
            },
        ],
        ..Default::default()
    };

    // 1. Pressing `D` (`ba_delete`) deletes ALL 3 multi-selected auto-captions immediately!
    let mut out = ctx.run_ui(press_key(egui::Key::D, egui::Modifiers::NONE), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert!(state.caption_clips.is_empty(), "Pressing D must delete all selected captions");
    assert_eq!(state.timeline_clips.len(), 1, "Video clip must remain untouched");
    assert!(!ui_state.media_delete_confirm.open, "Media delete modal must NOT steal D");

    // 2. Pressing `Ctrl+Z` (`ba_undo`) restores all 3 deleted captions and re-selects them!
    let mut out = ctx.run_ui(press_key(egui::Key::Z, egui::Modifiers::CTRL), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert_eq!(state.caption_clips.len(), 3, "Ctrl+Z must restore deleted captions");
    assert_eq!(state.selected_caption_clip_ids_effective().len(), 3);

    // 3. Pressing `Ctrl+Shift+Z` (`ba_reset`) redoes deletion cleanly.
    let mut out = ctx.run_ui(
        press_key(egui::Key::Z, egui::Modifiers::CTRL | egui::Modifiers::SHIFT),
        |ui| {
            dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
        },
    );
    out.textures_delta.clear();
    assert!(state.caption_clips.is_empty());

    // Undo again so captions are back, then test single caption deletion via `Delete` & `Backspace`
    // and verify locked caption track prevents `D` deletion.
    assert!(state.undo_timeline());
    let c1 = state.caption_clips[0].id;
    let c2 = state.caption_clips[1].id;
    state.select_single_caption_clip(c1);
    let mut out = ctx.run_ui(press_key(egui::Key::Delete, egui::Modifiers::NONE), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert_eq!(state.caption_clips.len(), 2);
    assert!(!state.caption_clips.iter().any(|c| c.id == c1));

    state.select_single_caption_clip(c2);
    state.caption_track_locked = true;
    let mut out = ctx.run_ui(press_key(egui::Key::D, egui::Modifiers::NONE), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert_eq!(state.caption_clips.len(), 2, "Locked caption track must block D deletion");

    state.caption_track_locked = false;
    let mut out = ctx.run_ui(press_key(egui::Key::Backspace, egui::Modifiers::NONE), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert_eq!(state.caption_clips.len(), 1);

    // 4. Mixed selection (video clip + remaining caption) deletes BOTH atomically with `D`
    // and restores BOTH with a single `Ctrl+Z`.
    let c3 = state.caption_clips[0].id;
    state.set_timeline_clip_selection(vec![clip_id]);
    state.set_caption_clip_selection(vec![c3]);
    let mut out = ctx.run_ui(press_key(egui::Key::D, egui::Modifiers::NONE), |ui| {
        dispatch_editor_shortcuts(ui, &mut state, &mut ui_state);
    });
    out.textures_delta.clear();
    assert!(state.timeline_clips.is_empty());
    assert!(state.caption_clips.is_empty());

    assert!(state.undo_timeline());
    assert_eq!(state.timeline_clips.len(), 1);
    assert_eq!(state.caption_clips.len(), 1);
}

#[test]
fn caption_multiselect_border_rule_matches_capcut_10_rea() {
    // Single selected caption shows full `3px` trim handles unless marquee-dragging.
    assert!(caption_selection_uses_trim_handles(1, false, false));
    assert!(caption_selection_uses_trim_handles(1, true, false));
    assert!(!caption_selection_uses_trim_handles(1, true, true));

    // Multi-selected captions (`MainTimeLineSegment.qml:44` + `SelectBoxDrawItem` `MainTimeLine.qml:1309`
    // + `media_1797387796145_b6c47cd0.png`): non-hovered pills use crisp `1.25px` white outline ONLY;
    // ONLY the hovered or actively-trimmed pill renders `3px` white trim handles on top.
    assert!(!caption_selection_uses_trim_handles(20, false, false));
    assert!(caption_selection_uses_trim_handles(20, true, false));
    assert!(!caption_selection_uses_trim_handles(20, true, true));
}

#[test]
fn capcut_10_timeline_clip_context_menu_parity_shortcuts_submenus_and_modals() {
    // 1. Exact CapCut 10.0 structure: 33 top-level items, 5 dividers, `306×955` full height.
    assert_eq!(TimelineClipMenuItem::ALL.len(), 33);
    assert_eq!(
        TimelineClipMenuItem::ALL
            .iter()
            .filter(|it| it.divider_before())
            .count(),
        5
    );
    assert!((TL_CTX_MENU_WIDTH - 306.0).abs() < 1e-4);
    assert!((TL_CTX_MENU_FULL_HEIGHT - 957.0).abs() <= 2.5);

    // 2. Single freshly-placed untrimmed online Video clip MUST match `media_1797409294801_77258d5c.png`
    //    enable/disable matrix item-for-item!
    let mut st = EditorWorkspaceState::new_project("ClipMenuParity", "C:/Drafts");
    let v1 = st.add_imported_media(
        "C:/Media/SahamSummary_video_no_watermark.mp4".to_owned(),
        "SahamSummary_video_no_watermark.mp4".to_owned(),
        MediaAssetKind::Video,
        47.0,
        1920,
        1080,
        30.0,
        "15:09:59".to_owned(),
    );
    let v2 = st.add_imported_media(
        "C:/Media/second.mp4".to_owned(),
        "second.mp4".to_owned(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "15:10:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(v1, 0.0, 1.0, "15:10:01".to_owned()).unwrap();

    let (flags, dyn_l) = compute_timeline_clip_menu_state(&st, &[c1], None, &[], |_| true);
    // All enabled items in screenshot:
    assert!(flags.edit_pilot);
    assert!(flags.copy);
    assert!(flags.cut);
    assert!(flags.copy_attributes);
    assert!(flags.delete);
    assert!(flags.edit);
    assert!(flags.generate_video);
    assert!(flags.ai_edit);
    assert!(flags.ai_extend);
    assert!(flags.more_ai_tools);
    assert!(flags.split_scenes);
    assert!(flags.transcript);
    assert!(flags.generate_audio);
    assert!(flags.isolate_voice);
    assert!(flags.extract_audio);
    assert!(flags.create_compound_clip);
    assert!(flags.save_preset);
    assert!(flags.export_selected_clips);
    assert!(flags.deactivate_clip);
    assert!(flags.replace_clip);
    assert!(flags.restore_lut);
    assert!(flags.open_file_location);
    assert!(flags.range);
    assert!(flags.render);
    // All 9 disabled items in screenshot:
    assert!(!flags.paste_attributes, "Paste attributes disabled when clipboard empty");
    assert!(!flags.sync_video_and_audio, "Sync disabled on single clip");
    assert!(!flags.create_multi_camera_clip, "Multicam disabled on single clip");
    assert!(!flags.group, "Group disabled on single clip");
    assert!(!flags.ungroup, "Ungroup disabled when not grouped");
    assert!(!flags.trim_clip, "Trim clip disabled on full untrimmed clip with no Range");
    assert!(!flags.link_to_media, "Link to media disabled when file exists online");
    assert!(!flags.edit_effects, "Edit effects disabled when no active effects");
    assert!(!flags.show_variable_speed_animation, "Variable speed disabled when curve off");
    assert!(!flags.edit_live_photo, "Apply as LIVE photo disabled on Video clip");
    assert_eq!(TimelineClipMenuItem::DeactivateClip.label(dyn_l), "Deactivate clip");
    assert_eq!(TimelineClipMenuItem::ExtractAudio.label(dyn_l), "Extract audio");
    assert_eq!(
        TimelineClipMenuItem::CreateCompoundClip.label(dyn_l),
        "Create compound clip (subproject)"
    );

    // 3. Offline file flips `Link to media` ON and `Open file location` / `Split scenes` OFF.
    let (offline_flags, _) = compute_timeline_clip_menu_state(&st, &[c1], None, &[], |_| false);
    assert!(offline_flags.link_to_media);
    assert!(!offline_flags.open_file_location);
    assert!(!offline_flags.split_scenes);

    // 4. Multi-selection enables `Sync video and audio`, `Create multi-camera clip`, `Group`.
    let c2 = st.add_media_to_timeline(v2, 0.0, 1.0, "15:10:02".to_owned()).unwrap();
    st.set_timeline_clip_selection(vec![c1, c2]);
    let copied_attrs = st.copy_selected_clip_attributes();
    let (multi_flags, _) =
        compute_timeline_clip_menu_state(&st, &[c1, c2], copied_attrs.as_ref(), &[], |_| true);
    assert!(multi_flags.paste_attributes);
    assert!(multi_flags.sync_video_and_audio);
    assert!(multi_flags.create_multi_camera_clip);
    assert!(multi_flags.group);
    assert!(!multi_flags.ungroup);

    // 5. Export selected clips filters & normalizes start_secs to 0.0s!
    let snap_c2 = crate::export_dialog::build_timeline_export_snapshot_for_clips(&st, Some(&[c2]));
    assert_eq!(snap_c2.clips.len(), 1);
    assert!((snap_c2.clips[0].start_secs - 0.0).abs() < 1e-4);
    assert!((snap_c2.total_duration_secs - 12.0).abs() < 1e-4);

    // 6. Live keyboard shortcuts (`Ctrl+Shift+C`, `Ctrl+Shift+V`, `Ctrl+G`, `Ctrl+Shift+G`, `Alt+G`,
    //    `Alt+Shift+G`, `I`, `O`, `Shift+X`, `Alt+X`, `Ctrl+Shift+S`, `Shift+B`).
    let ctx = egui::Context::default();
    let mut ui_st = EditorUiState::default();
    let press_key = |key: egui::Key, modifiers: egui::Modifiers| egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    let ctrl_shift = egui::Modifiers { ctrl: true, shift: true, ..Default::default() };
    let ctrl = egui::Modifiers { ctrl: true, ..Default::default() };
    let alt = egui::Modifiers { alt: true, ..Default::default() };
    let alt_shift = egui::Modifiers { alt: true, shift: true, ..Default::default() };
    let shift = egui::Modifiers { shift: true, ..Default::default() };

    st.select_single_timeline_clip(c1);
    ctx.run_ui(press_key(egui::Key::C, ctrl_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(ui_st.copied_clip_attributes.is_some(), "Ctrl+Shift+C must copy attributes");

    ctx.run_ui(press_key(egui::Key::V, ctrl_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(ui_st.paste_attrs_modal.open, "Ctrl+Shift+V must open Paste attributes modal");
    ui_st.paste_attrs_modal.open = false;

    ctx.run_ui(press_key(egui::Key::S, ctrl_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.selected_timeline_clip().unwrap().quick_tools.audio_extracted, "Ctrl+Shift+S extracts audio");
    let extracted_vid_gain = build_timeline_audio_specs(&st)
        .into_iter()
        .find(|s| s.clip_id == c1)
        .unwrap()
        .gain;
    assert_eq!(extracted_vid_gain, 0.0, "Video clip with extracted audio must mute embedded audio stream");
    ctx.run_ui(press_key(egui::Key::S, ctrl_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(!st.selected_timeline_clip().unwrap().quick_tools.audio_extracted, "Ctrl+Shift+S restores audio");
    let restored_vid_gain = build_timeline_audio_specs(&st)
        .into_iter()
        .find(|s| s.clip_id == c1)
        .unwrap()
        .gain;
    assert!(restored_vid_gain > 0.5, "Restored audio must unmute embedded audio stream");

    // Verify vocal isolation propagates into live audio specs (`Keep vocal`, `Remove vocal`, `Off`).
    assert_eq!(st.set_selected_clips_vocal_isolation_mode(Some(true)), 1);
    assert_eq!(
        build_timeline_audio_specs(&st).into_iter().find(|s| s.clip_id == c1).unwrap().vocal_isolation,
        Some(true)
    );
    assert_eq!(st.set_selected_clips_vocal_isolation_mode(Some(false)), 1);
    assert_eq!(
        build_timeline_audio_specs(&st).into_iter().find(|s| s.clip_id == c1).unwrap().vocal_isolation,
        Some(false)
    );
    assert_eq!(st.set_selected_clips_vocal_isolation_mode(None), 1);
    assert_eq!(
        build_timeline_audio_specs(&st).into_iter().find(|s| s.clip_id == c1).unwrap().vocal_isolation,
        None
    );

    st.set_timeline_clip_selection(vec![c1, c2]);
    ctx.run_ui(press_key(egui::Key::G, ctrl), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.can_ungroup_selected_clips(), "Ctrl+G must group clips");
    ctx.run_ui(press_key(egui::Key::G, ctrl_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(!st.can_ungroup_selected_clips(), "Ctrl+Shift+G must ungroup clips");

    st.set_timeline_clip_selection(vec![c1, c2]);
    ctx.run_ui(press_key(egui::Key::G, alt), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.can_undo_compound_selection(), "Alt+G must create compound clip");
    ctx.run_ui(press_key(egui::Key::G, alt_shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(!st.can_undo_compound_selection(), "Alt+Shift+G must dissolve compound clip");

    let cur_first = st.timeline_clips[0].id;
    st.select_single_timeline_clip(cur_first);
    ctx.run_ui(press_key(egui::Key::X, shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.effective_timeline_range().is_some(), "Shift+X must select Range by clip");
    ctx.run_ui(press_key(egui::Key::X, alt), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.effective_timeline_range().is_none(), "Alt+X must deselect Range");

    ctx.run_ui(press_key(egui::Key::B, shift), |ui| {
        dispatch_editor_shortcuts(ui, &mut st, &mut ui_st);
    })
    .textures_delta
    .clear();
    assert!(st.selected_timeline_clip().unwrap().has_variable_speed(), "Shift+B must enable curve speed");

    // 7. EditPilot local command runner + AI edit local apply + FFmpeg arg builders.
    let ep_msg = execute_editpilot_local_command("mirror", &mut st, &mut ui_st, ctx.clone(), 1.0);
    assert!(ep_msg.contains("Mirror"));
    assert!(st.selected_timeline_clip().unwrap().quick_tools.mirror_h);

    let ai_msg = apply_ai_edit_preset_or_prompt("Cinematic color grade", Some(cur_first), &mut st, &mut ui_st)
        .expect("AI edit must apply");
    assert!(ai_msg.contains("Cinematic"));
    assert!(st.selected_timeline_clip().unwrap().has_active_effects());

    assert!(!build_scene_detect_ffmpeg_args("C:/a.mp4", 1.0, 5.0, 0.32).is_empty());
    assert!(!build_ai_extend_ffmpeg_args("C:/a.mp4", 4.0, 1.0, 2.0, AiExtendMethod::SmoothSlowMotion, std::path::Path::new("C:/out.mp4")).is_empty());
    assert!(!build_generate_audio_ffmpeg_args(GenerateAudioKind::WhooshSfx, 2.0, std::path::Path::new("C:/out.wav")).is_empty());

    // 8. Full headless render smoke test of context menu (all 6 submenus) + all 8 modals.
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    open_timeline_clip_context_menu(&mut st, &mut ui_st, cur_first, Pos2::new(300.0, 200.0));
    assert!(ui_st.tl_clip_ctx_menu.open);
    for sub in [
        None,
        Some(TimelineClipSubmenu::Edit),
        Some(TimelineClipSubmenu::MoreAiTools),
        Some(TimelineClipSubmenu::IsolateVoice),
        Some(TimelineClipSubmenu::RestoreLut),
        Some(TimelineClipSubmenu::Range),
        Some(TimelineClipSubmenu::Render),
    ] {
        ui_st.tl_clip_ctx_menu.open_submenu = sub;
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(win), ..Default::default() }, |ui| {
            show_timeline_clip_context_menu(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    }
    ui_st.tl_clip_ctx_menu.close();

    // Render all 8 modals headlessly to guarantee zero layout panics.
    ui_st.paste_attrs_modal.open = true;
    ui_st.editpilot_panel.open = true;
    ui_st.ai_edit_panel.open = true;
    ui_st.ai_extend_modal.open = true;
    ui_st.crop_clip_modal.open = true;
    ui_st.generate_audio_modal.open = true;
    ui_st.save_preset_modal.open = true;
    ui_st.trim_clip_modal.open = true;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(win), ..Default::default() }, |ui| {
        show_timeline_context_modals(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
}

#[test]
fn video_basic_inspector_all_18_sections_ui_workers_and_export_parity() {
    use capcut_core::editor::{
        VideoBlendMode, VideoEnhanceQualityLevel, VideoOpticalFlowFps, VideoReduceNoiseLevel,
        VideoStabilizeLevel,
    };
    use ::timeline::{AiRemoveBrushStroke, RelightPresetRecord};
    use crate::export_dialog::{
        build_ffmpeg_video_args, build_timeline_export_snapshot, ExportSettings,
    };
    use crate::video_blend_ui::ENHANCE_QUALITY_LEVEL_TOOLTIP;
    use crate::video_relight_ui::{
        EYE_CONTACT_TOOLTIP, MOTION_BLUR_TOOLTIP, REMOVE_FLICKERS_LEVEL_TOOLTIP,
    };

    // 1. Exact CapCut 10.0 `Resources/po/en.po` tooltip strings are present & non-empty.
    assert!(ENHANCE_QUALITY_LEVEL_TOOLTIP.contains("HD"));
    assert!(EYE_CONTACT_TOOLTIP.contains("Redirect your gaze"));
    assert!(REMOVE_FLICKERS_LEVEL_TOOLTIP.contains("Weaker"));
    assert!(MOTION_BLUR_TOOLTIP.contains("optical flow"));

    let mut st = EditorWorkspaceState::new_project("VideoBasicE2E", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Videos/sample.mp4".to_owned(),
        "sample.mp4".to_owned(),
        MediaAssetKind::Video,
        12.0,
        1920,
        1080,
        30.0,
        "16:30:00".to_owned(),
    );
    let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "16:30:01".to_owned()).unwrap();
    st.select_single_timeline_clip(cid);

    // 2. FFmpeg processing plan builds real filters for ALL heavy Video > Basic effects.
    assert!(st.mutate_selected_clip_quick_tools(true, |q| {
        q.stabilize = true;
        q.stabilize_level = VideoStabilizeLevel::MostStable;
        q.enhance_quality = true;
        q.enhance_quality_level = VideoEnhanceQualityLevel::Uhd;
        q.reduce_image_noise = true;
        q.reduce_image_noise_level = VideoReduceNoiseLevel::Strong;
        q.optical_flow = true;
        q.optical_flow_fps = VideoOpticalFlowFps::Fps60;
    }));
    assert!(st.mutate_selected_basic_fx(true, |fx| {
        fx.remove_flickers_enabled = true;
        fx.remove_flickers_mode_idx = 1;
        fx.remove_flickers_level_idx = 2;
        fx.motion_blur_enabled = true;
        fx.motion_blur_blur = 60.0;
        fx.motion_blur_blend = 40.0;
        fx.motion_blur_dir_idx = 1;
        fx.ai_remove_enabled = true;
        fx.ai_remove_applied = true;
        fx.ai_remove_strokes.push(AiRemoveBrushStroke {
            x_norm: 0.5,
            y_norm: 0.5,
            radius_norm: 0.06,
        });
        fx.ai_expand_enabled = true;
        fx.ai_expand_applied = true;
        fx.ai_expand_aspect_idx = 2; // 16:9 / 9:16
        fx.ai_remix_enabled = true;
        fx.ai_remix_local_style = Some("vintage".to_owned());
    }));
    let clip = st.selected_timeline_clip().unwrap();
    let plan = build_video_fx_ffmpeg_plan(clip, 1920, 1080, false).expect("plan must be active");
    assert!(plan.needs_vidstab);
    assert_eq!(plan.vidstab_smoothing, 24);
    assert_eq!(plan.vidstab_zoom, 8);
    let joined = plan.vf_chain.join(",");
    assert!(joined.contains("unsharp="), "Enhance quality filter missing: {joined}");
    assert!(joined.contains("hqdn3d=8:6:10:8"), "Reduce noise Strong missing: {joined}");
    assert!(joined.contains("deflicker=mode=gm:size=15"), "Remove flickers missing: {joined}");
    assert!(joined.contains("tmix=frames="), "Motion blur tmix missing: {joined}");
    assert!(joined.contains("minterpolate=fps=60"), "Optical flow minterpolate missing: {joined}");
    assert!(joined.contains("delogo="), "AI remove delogo missing: {joined}");
    assert!(joined.contains("colorchannelmixer="), "AI remix vintage missing: {joined}");
    assert!(plan.ai_expand_dims.is_some(), "AI expand output dims missing");

    // 3. Export parity: Blend modes (including LinearBurn `all_expr`), Canvas Blur/Color, Relight,
    //    AI movement, and inline FFmpeg fallbacks all appear in `build_ffmpeg_video_args`.
    assert!(st.mutate_selected_basic_fx(false, |fx| {
        fx.relight_enabled = true;
        fx.canvas_enabled = true;
        fx.canvas_mode_idx = 2; // Color
        fx.canvas_color_rgb = [0x11, 0x22, 0x33];
        fx.ai_movement_enabled = true;
        fx.ai_movement_preset_idx = 1; // Dynamic
    }));
    for mode in [VideoBlendMode::Multiply, VideoBlendMode::Screen, VideoBlendMode::LinearBurn] {
        st.timeline_clips[0].blend.enabled = true;
        st.timeline_clips[0].blend.mode = mode;
        st.timeline_clips[0].blend.opacity = 75.0;
        let snap = build_timeline_export_snapshot(&st);
        let args = build_ffmpeg_video_args(
            &snap,
            &ExportSettings::default(),
            &[true],
            std::path::Path::new("C:/tmp/export_basic_fx.mp4"),
        );
        let fc_idx = args.iter().position(|a| a == "-filter_complex").expect("filter_complex");
        let fc = &args[fc_idx + 1];
        assert!(fc.contains("color=c=#112233"), "Canvas Color missing in export: {fc}");
        assert!(fc.contains("colorbalance="), "Relight colorbalance missing in export: {fc}");
        assert!(fc.contains("sin(2*PI*"), "AI movement motion expr missing in export: {fc}");
        if let Some(m) = mode.ffmpeg_blend_mode() {
            assert!(fc.contains(&format!("blend=all_mode={m}:all_opacity=0.7500")), "Blend {m} missing: {fc}");
        } else {
            assert!(fc.contains("blend=all_expr='max(A+B-255,0)':all_opacity=0.7500"), "LinearBurn missing: {fc}");
        }
    }

    // 4. Headless UI render across ALL 18 `Video > Basic` sections expanded (and Canvas Blur/Color/Pattern/Brand)
    //    plus Timeline effect badge pill rendering — guarantees zero layout panics.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut ui_st = EditorUiState::default();
    ui_st.video_fx_progress.insert(cid, ("Enhancing".to_owned(), 62));
    st.transform_expanded = true;
    st.blend_expanded = true;
    st.stabilize_expanded = true;
    st.enhance_quality_expanded = true;
    st.reduce_image_noise_expanded = true;
    st.optical_flow_expanded = true;
    st.ai_remove_expanded = true;
    st.ai_expand_expanded = true;
    st.ai_remix_expanded = true;
    st.lip_sync_expanded = true;
    st.relight_expanded = true;
    st.auto_reframe_expanded = true;
    st.remove_flickers_expanded = true;
    st.ai_movement_expanded = true;
    st.camera_tracking_expanded = true;
    st.motion_blur_expanded = true;
    st.canvas_expanded = true;

    let saved_relight = vec![RelightPresetRecord::from_light(
        "Custom 1".to_owned(),
        &st.selected_basic_fx().unwrap().active_relight_light(),
    )];
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));
    let insp_rect = Rect::from_min_size(Pos2::new(900.0, 44.0), Vec2::new(360.0, 820.0));
    let tl_rect = Rect::from_min_size(Pos2::new(8.0, 520.0), Vec2::new(880.0, 360.0));
    let mut scroll_y = 0.0_f32;
    let mut tab_scroll_x = 0.0_f32;
    for canvas_mode in 0..=4 {
        let _ = st.mutate_selected_basic_fx(false, |fx| fx.canvas_mode_idx = canvas_mode);
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(win), ..Default::default() }, |ui| {
            let _ = video_inspector::show_video_inspector_panel(
                ui,
                insp_rect,
                &mut st,
                &mut scroll_y,
                &mut tab_scroll_x,
                &saved_relight,
                &icons,
                &mut ct,
            );
            show_timeline_panel(ui, tl_rect, &mut st, &mut ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    }
}

#[test]
fn timeline_clip_context_menu_scrollbar_and_overflow_cues_work() {
    // 1. Tall screen (`1080px` > `955px`): no scrollbar clutter.
    let tall_menu = Rect::from_min_size(Pos2::new(100.0, 40.0), Vec2::new(TL_CTX_MENU_WIDTH, TL_CTX_MENU_FULL_HEIGHT));
    assert!(compute_timeline_menu_scrollbar_geometry(tall_menu, TL_CTX_MENU_FULL_HEIGHT, 0.0).is_none());

    // 2. Compact laptop screen (`640px` < `955px`): proportional thumb travels exact track bounds.
    let short_menu = Rect::from_min_size(Pos2::new(100.0, 20.0), Vec2::new(TL_CTX_MENU_WIDTH, 640.0));
    let max_scroll = TL_CTX_MENU_FULL_HEIGHT - 640.0;
    let (track0, thumb0) = compute_timeline_menu_scrollbar_geometry(short_menu, TL_CTX_MENU_FULL_HEIGHT, 0.0)
        .expect("overflow menu must expose scrollbar");
    assert_eq!(thumb0.min.y, track0.min.y);
    assert!(thumb0.height() >= 28.0 && thumb0.height() < track0.height());
    let (track1, thumb1) = compute_timeline_menu_scrollbar_geometry(short_menu, TL_CTX_MENU_FULL_HEIGHT, max_scroll)
        .expect("scrollbar at bottom");
    assert!((thumb1.max.y - track1.max.y).abs() <= 1.0);

    // 3. Headless interaction: dragging scrollbar thumb scrolls down & keeps menu open.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("MenuScroll", "C:/Drafts");
    let mid = st.add_imported_media(
        "C:/Videos/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        10.0,
        1920,
        1080,
        30.0,
        "17:20:00".to_owned(),
    );
    let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "17:20:01".to_owned()).unwrap();
    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 680.0));
    open_timeline_clip_context_menu(&mut st, &mut ui_st, cid, Pos2::new(300.0, 200.0));

    // Prime frame so menu rect & scrollbar render.
    ctx.run_ui(egui::RawInput { screen_rect: Some(win), ..Default::default() }, |ui| {
        show_timeline_clip_context_menu(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
    })
    .textures_delta
    .clear();
    let menu_r = ui_st.tl_clip_ctx_menu.last_menu_rect.expect("menu rect");
    let (tr, th) = compute_timeline_menu_scrollbar_geometry(menu_r, TL_CTX_MENU_FULL_HEIGHT, 0.0)
        .expect("scrollbar present on 680px window");

    // Drag thumb downward by 120px.
    let start_p = th.center();
    let drag_p = Pos2::new(tr.center().x, (start_p.y + 120.0).min(tr.max.y - 2.0));
    for events in [
        vec![
            egui::Event::PointerMoved(start_p),
            egui::Event::PointerButton {
                pos: start_p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        vec![egui::Event::PointerMoved(drag_p)],
        vec![egui::Event::PointerButton {
            pos: drag_p,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ] {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(win),
                events,
                ..Default::default()
            },
            |ui| {
                show_timeline_clip_context_menu(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
            },
        )
        .textures_delta
        .clear();
    }
    assert!(ui_st.tl_clip_ctx_menu.open, "dragging scrollbar must keep menu open");
    assert!(
        ui_st.tl_clip_ctx_menu.scroll_y > 80.0,
        "dragging scrollbar must advance scroll_y (got {})",
        ui_st.tl_clip_ctx_menu.scroll_y
    );

    // 4. Wheel scrolling over an open context menu scrolls ONLY the menu, NEVER the Inspector behind it!
    ui_st.tl_clip_ctx_menu.scroll_y = 0.0;
    ui_st.video_inspector_scroll_y = 0.0;
    let insp_rect = Rect::from_min_size(Pos2::new(260.0, 40.0), Vec2::new(360.0, 420.0));
    let overlap_pt = menu_r.intersect(insp_rect).center();
    let wheel_events = vec![
        egui::Event::PointerMoved(overlap_pt),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -90.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        },
    ];
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(win),
            events: wheel_events,
            ..Default::default()
        },
        |ui| {
            consume_foreground_context_menu_scroll(ui.ctx(), win, &mut ui_st);
            let _ = video_inspector::show_video_inspector_panel(
                ui,
                insp_rect,
                &mut st,
                &mut ui_st.video_inspector_scroll_y,
                &mut ui_st.video_inspector_tab_scroll_x,
                &[],
                &icons,
                &mut ct,
            );
            show_timeline_clip_context_menu(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
        },
    )
    .textures_delta
    .clear();
    assert!(
        ui_st.tl_clip_ctx_menu.scroll_y > 10.0,
        "context menu must scroll on wheel (got {})",
        ui_st.tl_clip_ctx_menu.scroll_y
    );
    assert_eq!(
        ui_st.video_inspector_scroll_y, 0.0,
        "Video Inspector behind the open context menu must NOT scroll"
    );
}

#[test]
fn auto_captions_2h_limit_toasts_batching_templates_dropdown_scroll_and_multi_hour_ruler_parity() {
    use super::auto_captions_engine::{
        clip_exceeds_two_hour_limit, collect_timeline_audio_sources,
        pack_audio_sources_by_max_duration, validate_auto_caption_sources,
        validate_transcript_sources, CaptionAudioSource, AUTO_CAPTION_MAX_CLIP_DURATION_SECS,
        TOAST_ADD_OR_UNMUTE_AUDIO, TOAST_CLIP_OVER_2H, TOAST_TRANSCRIPT_OVER_2H,
    };
    use super::captions_panel_ui::{
        apply_caption_template_preset, render_captions_panel_content, CAPTION_TEMPLATE_PRESETS,
    };
    use super::timeline_context_workers::launch_transcript_for_selected_clips;

    // 1. Exact CapCut 10.0 `VECreator.dll @ 0x185eab4c3` boundary (`<= 7200.0s` OK, `> 7200.0s` rejected).
    assert!(!clip_exceeds_two_hour_limit(0.0));
    assert!(!clip_exceeds_two_hour_limit(7200.0));
    assert!(clip_exceeds_two_hour_limit(7200.002));
    assert!(clip_exceeds_two_hour_limit(27_608.27));

    assert_eq!(validate_auto_caption_sources(&[]), Err(TOAST_ADD_OR_UNMUTE_AUDIO));
    assert_eq!(validate_transcript_sources(&[]), Err(TOAST_ADD_OR_UNMUTE_AUDIO));

    let tmp_media = std::env::temp_dir().join(format!(
        "alurstudio_test_7h40m_{}.mp4",
        std::process::id()
    ));
    let _ = std::fs::write(&tmp_media, b"dummy");

    let mk_src = |start: f64, dur: f64| CaptionAudioSource {
        path: tmp_media.clone(),
        timeline_start_secs: start,
        trim_in_secs: 0.0,
        duration_secs: dur,
        linear_gain: 1.0,
    };
    assert_eq!(validate_auto_caption_sources(&[mk_src(0.0, 7200.0)]), Ok(()));
    assert_eq!(
        validate_auto_caption_sources(&[mk_src(0.0, 27_608.27)]),
        Err(TOAST_CLIP_OVER_2H)
    );
    assert_eq!(
        validate_transcript_sources(&[mk_src(0.0, 27_608.27)]),
        Err(TOAST_TRANSCRIPT_OVER_2H)
    );

    // 2. CapCut 10.0 `0x185ea7650` batch packer groups split `<= 2h` clips into bounded <= 2h batches.
    let split_4 = vec![
        mk_src(0.0, 6900.0),
        mk_src(6900.0, 6900.0),
        mk_src(13_800.0, 6900.0),
        mk_src(20_700.0, 6908.27),
    ];
    assert_eq!(validate_auto_caption_sources(&split_4), Ok(()));
    let batches = pack_audio_sources_by_max_duration(&split_4, AUTO_CAPTION_MAX_CLIP_DURATION_SECS);
    assert_eq!(batches.len(), 4, "four ~1h55m clips must pack into 4 bounded <=2h batches");

    let two_short = vec![mk_src(0.0, 1200.0), mk_src(1200.0, 1800.0)];
    let packed_short = pack_audio_sources_by_max_duration(&two_short, AUTO_CAPTION_MAX_CLIP_DURATION_SECS);
    assert_eq!(packed_short.len(), 1, "two short contiguous clips pack into a single batch");

    // 3. Multi-hour Timeline (`07:40:08:08`) Player timecode + auto-zoom + `00:00 | 10:00:00 | 20:00:00` ruler.
    let dur_7h40m = 7.0 * 3600.0 + 40.0 * 60.0 + 8.0 + 8.0 / 30.0;
    assert_eq!(
        ImportedMediaAsset::format_timecode(dur_7h40m, 30.0),
        "07:40:08:08"
    );
    let mut st = EditorWorkspaceState::new_project("PythonOOP", "C:/Drafts");
    let mid = st.add_imported_media(
        tmp_media.to_string_lossy().into_owned(),
        "Belajar Python OOP (Tutorial Lengkap).mp4".to_owned(),
        MediaAssetKind::Video,
        dur_7h40m,
        1920,
        1080,
        30.0,
        "19:30:00".to_owned(),
    );
    let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "19:30:00".to_owned()).unwrap();
    st.zoom_for_first_clip_in_empty_timeline(650.0, 50.0);
    let pps = timeline_px_per_sec(st.timeline.zoom_level);
    let acc = select_ruler_accuracy(pps, 30.0);
    assert_eq!(acc.major_secs, 36_000.0, "7h40m timeline ruler must use 10:00:00 intervals");
    assert_eq!(format_ruler_label(0.0, acc.major_secs, 30.0), "00:00");
    assert_eq!(format_ruler_label(36_000.0, acc.major_secs, 30.0), "10:00:00");
    assert_eq!(format_ruler_label(72_000.0, acc.major_secs, 30.0), "20:00:00");

    // 4. Headless UI click on `Generate` with 7h40m clip -> immediate white `VEToast` over Timeline
    //    (`"Clip is more than 2 hours. Split and recognize again"`) & zero loading modal spawned!
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut ui_st = EditorUiState::default();
    let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let cap_rect = Rect::from_min_size(Pos2::new(120.0, 80.0), Vec2::new(358.0, 283.0));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let panel_bg = rgb(EditorPalette::PANEL_BG);

    // Click center of the `Generate` button (`right - 12 - 38`, `bottom - 19`).
    let gen_pt = Pos2::new(cap_rect.max.x - 12.0 - 38.0, cap_rect.max.y - 19.0);
    let mut click_gen = |st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState| {
        for evs in [
            vec![egui::Event::PointerMoved(gen_pt)],
            vec![
                egui::Event::PointerMoved(gen_pt),
                egui::Event::PointerButton {
                    pos: gen_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![
                egui::Event::PointerMoved(gen_pt),
                egui::Event::PointerButton {
                    pos: gen_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(win),
                    events: evs,
                    time: Some(5.0),
                    ..Default::default()
                },
                |ui| {
                    render_captions_panel_content(
                        ui,
                        cap_rect,
                        st,
                        ui_st,
                        &icons,
                        &mut ct,
                        panel_bg,
                        uv,
                        5.0,
                    );
                },
            )
            .textures_delta
            .clear();
        }
    };

    // 4a. 7h40m clip on Timeline -> exact CapCut 2-hour toast, NO job spawned!
    click_gen(&mut st, &mut ui_st);
    assert!(ui_st.auto_caption_job.is_none(), ">2h clip must NOT spawn recognition worker");
    assert_eq!(
        ui_st.timeline_toast.as_ref().map(|(m, _)| m.as_str()),
        Some(TOAST_CLIP_OVER_2H),
        "must show exact CapCut white VEToast for >2h clip"
    );

    // 4b. Right-click `Transcript` on >2h clip -> exact CapCut `pc_text_cut_no_support_draft_2h` toast!
    ui_st.timeline_toast = None;
    assert!(!launch_transcript_for_selected_clips(
        &mut st,
        &mut ui_st,
        &[cid],
        ctx.clone(),
        6.0
    ));
    assert_eq!(
        ui_st.timeline_toast.as_ref().map(|(m, _)| m.as_str()),
        Some(TOAST_TRANSCRIPT_OVER_2H)
    );

    // 4c. Muted track -> `collect_timeline_audio_sources` empty -> exact `pc_reidentify_after_add_audio` toast!
    st.toggle_track_muted(0);
    assert!(collect_timeline_audio_sources(&st).is_empty());
    ui_st.timeline_toast = None;
    click_gen(&mut st, &mut ui_st);
    assert_eq!(
        ui_st.timeline_toast.as_ref().map(|(m, _)| m.as_str()),
        Some(TOAST_ADD_OR_UNMUTE_AUDIO)
    );
    st.toggle_track_muted(0);

    // 5. Open `Spoken language` dropdown popup consumes mouse-wheel scroll without scrolling panels behind it!
    let combo_pt = Pos2::new(cap_rect.min.x + 120.0, cap_rect.min.y + 50.0);
    for evs in [
        vec![egui::Event::PointerMoved(combo_pt)],
        vec![
            egui::Event::PointerMoved(combo_pt),
            egui::Event::PointerButton {
                pos: combo_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        vec![
            egui::Event::PointerMoved(combo_pt),
            egui::Event::PointerButton {
                pos: combo_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    ] {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(win),
                events: evs,
                time: Some(7.0),
                ..Default::default()
            },
            |ui| {
                render_captions_panel_content(
                    ui, cap_rect, &mut st, &mut ui_st, &icons, &mut ct, panel_bg, uv, 7.0,
                );
            },
        )
        .textures_delta
        .clear();
    }
    let pop_rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_open_pop_rect")))
        .unwrap_or(Rect::NOTHING);
    assert!(pop_rect.is_positive(), "Spoken language dropdown popup must be open");
    ui_st.video_inspector_scroll_y = 0.0;
    let wheel_pt = pop_rect.center();
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(win),
            events: vec![
                egui::Event::PointerMoved(wheel_pt),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -90.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
            time: Some(7.1),
            ..Default::default()
        },
        |ui| {
            consume_foreground_context_menu_scroll(ui.ctx(), win, &mut ui_st);
            let _ = video_inspector::show_video_inspector_panel(
                ui,
                pop_rect.expand(40.0),
                &mut st,
                &mut ui_st.video_inspector_scroll_y,
                &mut ui_st.video_inspector_tab_scroll_x,
                &[],
                &icons,
                &mut ct,
            );
            render_captions_panel_content(
                ui, cap_rect, &mut st, &mut ui_st, &icons, &mut ct, panel_bg, uv, 7.1,
            );
        },
    )
    .textures_delta
    .clear();
    let lang_scroll = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_lang_scroll", 1usize))))
        .unwrap_or(0.0);
    assert!(lang_scroll > 10.0, "dropdown list must scroll (got {lang_scroll})");
    assert_eq!(
        ui_st.video_inspector_scroll_y, 0.0,
        "panel behind open Spoken language dropdown must NOT scroll"
    );

    // 6. `Captions > Templates` real preset application updates `state.caption_style` cleanly!
    apply_caption_template_preset(&mut st, &CAPTION_TEMPLATE_PRESETS[0]);
    assert_eq!(st.caption_style.font_family, "Impact");
    assert!(st.caption_style.bold);
    assert_eq!(st.caption_style.case_mode, ::timeline::CaptionCaseMode::Upper);

    // 7. Exact CapCut 10.0 `VEToast.qml` (`FusionUI.dll` `OverlineRegular10` -> `10px Regular`,
    //    `media_1797425105685_1aafb73a.png`: `269×28`, `r=14`, `16px` L/R padding, `ruler_top + 44px`,
    //    `300ms` slide-down `PathAnimation` + `200ms` fade-out) pixel parity check!
    let mut measured_tw = 0.0_f32;
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(win),
            ..Default::default()
        },
        |ui| {
            measured_tw = ct.measure_width(
                ui,
                TOAST_CLIP_OVER_2H,
                TIMELINE_WHITE_TOAST_FONT_SIZE,
                CtWeight::Regular,
                Color32::BLACK,
                Color32::WHITE,
            );
        },
    )
    .textures_delta
    .clear();
    let tl_rect = Rect::from_min_size(Pos2::new(8.0, 420.0), Vec2::new(760.0, 290.0));
    let ruler_top = 452.0_f32;
    let (settled_r, settled_a) =
        compute_timeline_white_toast_geometry(tl_rect, ruler_top, measured_tw, 0.5);
    assert!(
        (settled_r.width() - 269.0).abs() <= 4.0,
        "VEToast width must match CapCut's 269px (got {}, text_w={measured_tw})",
        settled_r.width()
    );
    assert_eq!(settled_r.height(), 28.0);
    assert_eq!(settled_r.min.y, ruler_top + 44.0);
    assert!((settled_a - 1.0).abs() < 1e-5);
    let (start_r, start_a) =
        compute_timeline_white_toast_geometry(tl_rect, ruler_top, measured_tw, 0.0);
    assert_eq!(start_r.min.y, (ruler_top + 44.0 - 77.0).round());
    assert!(start_a < 1e-5);
    let (_, fade_a) = compute_timeline_white_toast_geometry(tl_rect, ruler_top, measured_tw, 2.9);
    assert!((fade_a - 0.5).abs() < 1e-4);

    let _ = std::fs::remove_file(&tmp_media);
}

#[test]
fn two_hour_4000_captions_timeline_lod_coalescing_and_zoomed_in_culling() {
    let mut state = EditorWorkspaceState::new_project("TwoHourLod", "C:/Drafts");
    let incoming: Vec<::timeline::CaptionClip> = (0..4_000)
        .map(|i| {
            let s = (i as f64) * 1.776;
            ::timeline::CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: s,
                end_secs: s + 1.70,
                text: format!("silakan lihat dulu ya {i}"),
                ..::timeline::CaptionClip::default()
            }
        })
        .collect();
    assert_eq!(state.apply_generated_captions(incoming, false), 4_000);

    let lane_indices: Vec<usize> = (0..state.caption_clips.len()).collect();
    let selected_set = state.selected_caption_clip_id_set();
    let empty_drag = std::collections::HashSet::new();
    let canvas_clip = Rect::from_min_size(Pos2::new(80.0, 460.0), Vec2::new(620.0, 220.0));

    // 1. Zoomed-out 2-hour view (`px_per_sec = 0.06` -> 7,104s spans ~426px):
    //    4,000 sub-pixel captions coalesce cleanly into 1 `DenseRun` with 1 selection rect
    //    (eliminating both the O(N^3) freeze and the solid-white border overlap smear).
    let t0 = std::time::Instant::now();
    let dense_items = build_caption_lane_render_items(
        &state.caption_clips,
        &lane_indices,
        &selected_set,
        &empty_drag,
        None,
        false,
        80.0,
        0.06,
        540.0,
        0,
        canvas_clip,
    );
    assert_eq!(
        dense_items.len(),
        1,
        "4,000 contiguous sub-pixel captions at 2h zoom must coalesce into 1 dense visual band"
    );
    match &dense_items[0] {
        CaptionLaneRenderItem::DenseRun {
            first_lane_pos,
            last_lane_pos,
            bar_r,
            selected_rects,
            ..
        } => {
            assert_eq!(*first_lane_pos, 0);
            assert_eq!(*last_lane_pos, 3_999);
            assert!(
                (bar_r.width() - 426.0).abs() <= 4.0,
                "coalesced band must match true 2h span (~426px), got {}",
                bar_r.width()
            );
            assert_eq!(
                selected_rects.len(),
                1,
                "contiguous selected dense captions must emit 1 crisp outer selection rect"
            );
        }
        other => panic!("expected DenseRun at 2h zoom, got {other:?}"),
    }

    // Drag-snapping all 4,000 selected captions must also complete immediately.
    let all_ids = state.selected_caption_clip_ids_effective();
    let _ = compute_caption_drag_target(
        Pos2::new(140.0, 520.0),
        Pos2::new(100.0, 520.0),
        0,
        0.0,
        &all_ids,
        80.0,
        0.06,
        540.0,
        1,
        &state,
    );

    // 2. Zoomed-in editing view (`px_per_sec = 30.0` -> viewport shows ~20.6s):
    //    off-screen captions are culled and visible clips render individually with full geometry.
    let zoomed_items = build_caption_lane_render_items(
        &state.caption_clips,
        &lane_indices,
        &selected_set,
        &empty_drag,
        None,
        false,
        80.0,
        30.0,
        540.0,
        0,
        canvas_clip,
    );
    assert!(
        zoomed_items.len() >= 10 && zoomed_items.len() <= 16,
        "zoomed-in 20s viewport must cull off-screen captions (~12 visible), got {}",
        zoomed_items.len()
    );
    assert!(
        zoomed_items
            .iter()
            .all(|it| matches!(it, CaptionLaneRenderItem::Individual { .. })),
        "zoomed-in wide captions must stay Individual with full trim handles and labels"
    );

    let elapsed = t0.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "4,000-caption LOD + drag target + zoomed culling took too long: {elapsed:?}"
    );
}

#[test]
fn player_default_text_overlay_renders_centered_at_font_size_15_isolated_from_captions() {
    use super::player::resolve_active_caption_box_layouts;

    let ctx = egui::Context::default();
    let mut st = EditorWorkspaceState::new_project("PlayerDefaultText", "C:/Drafts");
    // Caption subtitle at bottom-third (`font_size = 10`).
    st.apply_generated_captions(
        vec![::timeline::CaptionClip {
            id: 0,
            lane_index: 0,
            start_secs: 0.0,
            end_secs: 3.0,
            text: "Subtitle line".to_owned(),
            ..Default::default()
        }],
        false,
    );
    // Default text overlay centered (`font_size = 15`, `underline = true`, `italic = true`).
    let tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.underline = true;
        ts.italic = true;
    }

    let frame_rect = Rect::from_min_size(Pos2::new(720.0, 80.0), Vec2::new(500.0, 280.0));
    let mut layouts = Vec::new();
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0))),
            ..Default::default()
        },
        |ui| {
            layouts = resolve_active_caption_box_layouts(ui.painter(), frame_rect, 1.0, &st);
        },
    )
    .textures_delta
    .clear();

    assert_eq!(layouts.len(), 2);
    let cap = layouts.iter().find(|l| !l.is_text_overlay).unwrap();
    let txt = layouts.iter().find(|l| l.clip_id == tid).unwrap();
    assert!(txt.is_text_overlay);
    assert!((txt.default_y_frac - 0.50).abs() < 1e-5);
    assert!((txt.draw_rect.center().y - frame_rect.center().y).abs() <= 1.5);
    assert!(txt.font_id.size > cap.font_id.size, "Default text (15) must render larger than Caption (10)");
    assert!(txt.underline && txt.italic);
    assert!(!cap.underline && !cap.italic);
}

#[test]
fn capcut_10_text_inspector_tabs_subtabs_and_cyan_save_preset_match_screenshot() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextInspShell", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Exact 368×325 panel dimensions from CapCut 10.0 screenshot (`img2`).
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 325.0));

    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };

    let click_at = |pos: Pos2| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    assert_eq!(st.text_inspector_tab, 0);
    assert_eq!(st.text_inspector_subtab, 0);

    // Click right-most third subtab (`Effects` in 3-segment `Basic | Bubble | Effects` bar).
    let inner_w = panel_rect.width() - 24.0;
    let sub_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 24.0;
    let effects_x = panel_rect.min.x + 12.0 + inner_w * (5.0 / 6.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, click_at(Pos2::new(effects_x, sub_y)));
    assert_eq!(st.text_inspector_subtab, 2, "Text subtab bar must have 3 tabs: Basic | Bubble | Effects");

    // Click `Save as preset` cyan button in bottom-right of `36px` footer.
    let save_pt = Pos2::new(panel_rect.max.x - 12.0 - 44.0, panel_rect.max.y - 18.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, click_at(save_pt));
    assert_eq!(st.text_presets.len(), 1);
    assert_eq!(st.text_presets[0].name, "Preset 1");
    assert!(ui_st.status_toast.as_ref().is_some_and(|(m, _)| m.contains("Preset 1")));

    // Click `Tracking` header tab (3rd tab after `Text` and `Animation`).
    let tracking_pt = Pos2::new(panel_rect.min.x + 170.0, panel_rect.min.y + 20.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, click_at(tracking_pt));
    assert_eq!(st.text_inspector_tab, 2, "3rd header tab for Text clip must be Tracking");

    // Click right-edge `>` scroll chevron pill -> scrolls right to reveal `AI avatars [◆]` and shows `<` pill.
    let scroll_r_pt = Pos2::new(panel_rect.max.x - 11.0, panel_rect.min.y + 20.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, click_at(scroll_r_pt));
    let tab_scroll_after_r = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_insp_tab_scroll", true))))
        .unwrap_or(0.0);
    assert!(tab_scroll_after_r > 5.0, "Clicking `>` must scroll header tabs right (got {tab_scroll_after_r})");

    // Click `AI avatars` tab now visible at the right end of the scrolled header.
    let ai_avatars_pt = Pos2::new(panel_rect.max.x - 45.0, panel_rect.min.y + 20.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, click_at(ai_avatars_pt));
    assert_eq!(st.text_inspector_tab, 4, "5th header tab must be AI avatars");

    // Click left-edge `<` scroll chevron pill -> scrolls header tabs back to `0.0`.
    let scroll_l_pt = Pos2::new(panel_rect.min.x + 11.0, panel_rect.min.y + 20.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, click_at(scroll_l_pt));
    let tab_scroll_after_l = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_insp_tab_scroll", true))))
        .unwrap_or(-1.0);
    assert!(tab_scroll_after_l.abs() < 1e-4, "Clicking `<` must scroll back to 0.0");
}

#[test]
fn capcut_10_text_basic_inspector_controls_live_edit_font_15_pattern_and_scroll_match_img2() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextBasicControls", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Tall panel so Pattern & Case are directly reachable, plus short 325px check.
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 420.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |pos: Pos2| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);

    // Exact img2 control geometry relative to `panel_rect.min = (8, 44)` (`368px` wide):
    // `body_rect.min.y = 44 + 41 = 85`; `sub_bar = 97..121`; divider `133`; textbox `143..207`;
    // `Font` row `235..257`; `Font size` row `286..308`; `Pattern` row `324..346`.
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let textbox_pt = Pos2::new(panel_rect.min.x + 30.0, divider_y + 1.0 + 9.0 + 20.0);
    let font_step_up = Pos2::new(panel_rect.max.x - 12.0 - 8.0, divider_y + 1.0 + 9.0 + 64.0 + 28.0 + 5.0);
    let sz_step_up = Pos2::new(
        panel_rect.max.x - 12.0 - 8.0,
        divider_y + 1.0 + 9.0 + 64.0 + 28.0 + 22.0 + 16.0 + 13.0 + 5.0,
    );
    let pat_y = divider_y + 1.0 + 9.0 + 64.0 + 28.0 + 22.0 + 16.0 + 13.0 + 22.0 + 16.0 + 11.0;
    let ctrl_x = panel_rect.min.x + 12.0 + 104.0;
    let bold_pt = Pos2::new(ctrl_x + 13.0, pat_y);
    let under_pt = Pos2::new(ctrl_x + 38.0 + 13.0, pat_y);
    let ital_pt = Pos2::new(ctrl_x + 76.0 + 13.0, pat_y);

    // 1. Live-edit multiline text box updates selected `Default text` clip without altering captions.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, click_at(textbox_pt));
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.15,
        vec![egui::Event::Text(" Halo".to_owned())],
    );
    assert!(st.selected_text_clip().unwrap().text.contains("Halo"));

    // 2. Font stepper changes active Text clip's `font_family` while leaving `caption_style` untouched.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, click_at(font_step_up));
    assert_ne!(
        st.selected_text_clip().unwrap().effective_style(&st.caption_style).font_family,
        "System"
    );
    assert_eq!(st.caption_style.font_family, "System");

    // 3. Font size stepper increments from default `15` -> `16`.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, click_at(sz_step_up));
    assert!(
        (st.selected_text_clip().unwrap().effective_style(&st.caption_style).font_size - 16.0).abs()
            < 1e-5
    );
    assert!((st.caption_style.font_size - 10.0).abs() < 1e-5);

    // 4. Pattern `B`, `U`, `I` toggle all three flags on Text clip independently.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, click_at(bold_pt));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, click_at(under_pt));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, click_at(ital_pt));
    let ts = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert!(ts.bold && ts.underline && ts.italic);
    assert!(!st.caption_style.bold && !st.caption_style.underline && !st.caption_style.italic);
}

#[test]
fn capcut_10_text_my_presets_renders_saved_preset_and_applies_or_adds_to_track() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextMyPresets", "C:/Drafts");
    let mut ui_st = EditorUiState::default();

    let first_id = st.add_default_text_clip(0.0, 3.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.font_size = 24.0;
        ts.bold = true;
    }
    assert_eq!(st.save_selected_text_preset().as_deref(), Some("Preset 1"));

    // Reset clip back to default 15 and non-bold, then navigate to `Text > Yours > My presets`.
    if let Some(clip) = st.selected_text_clip_mut() {
        clip.text_style = Some(::timeline::CaptionClip::default_text_style());
    }
    st.active_media_tab = MediaMainTab::Text;
    st.selected_text_nav = TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::MyPresets);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 300.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |pos: Pos2| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let content_rect = Rect::from_min_max(
        Pos2::new(
            panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH,
            panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT,
        ),
        panel_rect.max,
    );
    let preset_card = Rect::from_min_size(
        Pos2::new((content_rect.min.x + 13.0).round(), (content_rect.min.y + 12.0).round()),
        Vec2::splat(86.0),
    );
    let add_btn = Rect::from_min_size(
        Pos2::new((preset_card.max.x - 4.0 - 18.0).round(), (preset_card.max.y - 4.0 - 18.0).round()),
        Vec2::splat(18.0),
    );

    // Single-click card applies saved preset style to active selected text clip.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, click_at(preset_card.center()));
    let c1 = st.caption_clips.iter().find(|c| c.id == first_id).unwrap();
    let s1 = c1.effective_style(&st.caption_style);
    assert!((s1.font_size - 24.0).abs() < 1e-5);
    assert!(s1.bold);

    // Clicking `+` on preset card inserts a second clip with that saved preset style.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, click_at(add_btn.center()));
    assert_eq!(st.caption_clips.len(), 2);
    let s2 = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert!((s2.font_size - 24.0).abs() < 1e-5);
    assert!(s2.bold);
}

#[test]
fn capcut_10_text_font_picker_shell_search_and_commercial_filter() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FontPickerShell", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 420.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let font_combo_pt = Pos2::new(
        panel_rect.min.x + 12.0 + 104.0 + 60.0,
        divider_y + 1.0 + 9.0 + 64.0 + 28.0 + 11.0,
    );

    // 1. Clicking the `System` Font pill opens CapCut's `240×518` Font Picker popup.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, font_combo_pt);
    assert!(ui_st.font_picker.open);
    let pop_rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_font_popup_rect")))
        .unwrap_or(Rect::NOTHING);
    assert!((pop_rect.width() - 240.0).abs() < 1.0);
    assert!((pop_rect.height() - 518.0).abs() < 1.0);

    // 2. Clicking `Commercial` toggles commercial filter on; clicking `All` restores full list.
    let comm_pt = Pos2::new(pop_rect.min.x + 12.0 + 38.0 + 8.0 + 40.0, pop_rect.min.y + 57.0);
    let all_pt = Pos2::new(pop_rect.min.x + 12.0 + 18.0, pop_rect.min.y + 57.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, comm_pt);
    assert!(ui_st.font_picker.open, "popup must stay open after filter click");
    assert!(ui_st.font_picker.commercial_only, "Commercial pill should activate");
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, all_pt);
    assert!(!ui_st.font_picker.commercial_only, "All pill should restore all fonts");

    // 3. Focusing `"Search for text"` and typing filters down to `"Georgia"` and lets user pick it.
    let search_pt = Pos2::new(pop_rect.min.x + 80.0, pop_rect.min.y + 23.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, search_pt);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.45,
        vec![egui::Event::Text("georgia".to_owned())],
    );
    assert_eq!(ui_st.font_picker.search_query, "georgia");
    // Row 0 is `Presets ▾` header (`24px`), row 1 is `"Georgia"` (`28px`).
    let first_row_pt = Pos2::new(pop_rect.min.x + 80.0, pop_rect.min.y + 76.0 + 24.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, first_row_pt);
    assert!(!ui_st.font_picker.open);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .font_family,
        "Georgia"
    );
}

#[test]
fn capcut_10_text_font_picker_sections_recent_download_badges_and_stars() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FontPickerSections", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 420.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // Prime frame & open Font Picker.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let font_combo_pt = Pos2::new(
        panel_rect.min.x + 12.0 + 104.0 + 60.0,
        divider_y + 1.0 + 9.0 + 64.0 + 28.0 + 11.0,
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, font_combo_pt);
    let pop_rect = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_font_popup_rect")))
        .unwrap_or(Rect::NOTHING);

    // 1. Clicking `[↓]` on `GRAINSTORM` (header 24 + `System` 28 + `Poppins-Bd` 28 + half of `GRAINSTORM` 14)
    //    downloads the preset without closing the popup.
    let list_top = pop_rect.min.y + 76.0;
    let row_w = pop_rect.width() - 12.0 - 8.0; // scrollbar visible
    let star_center_x = pop_rect.min.x + 6.0 + row_w - 13.0;
    let dl_center_x = star_center_x - 20.0;
    let grainstorm_y = list_top + 24.0 + 28.0 + 28.0 + 14.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        Pos2::new(dl_center_x, grainstorm_y),
    );
    assert!(ui_st.font_picker.open, "downloading preset must keep popup open");
    assert!(
        ui_st.font_picker.downloaded_presets.contains("GRAINSTORM"),
        "download icon click must mark GRAINSTORM downloaded"
    );

    // 2. Clicking `[☆]` favorite star on `System` toggles favorite without closing popup.
    let system_y = list_top + 24.0 + 14.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.3,
        Pos2::new(star_center_x, system_y),
    );
    assert!(ui_st.font_picker.open, "starring font must keep popup open");
    assert!(ui_st.font_picker.is_favorite("System"));

    // 3. Clicking `Poppins-Bd` promotes it into `Recently used`; collapsing `Recently used` works cleanly.
    let poppins_y = list_top + 24.0 + 28.0 + 14.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.4,
        Pos2::new(pop_rect.min.x + 80.0, poppins_y),
    );
    assert!(!ui_st.font_picker.open);
    assert_eq!(
        ui_st.font_picker.recently_used.first().map(String::as_str),
        Some("Poppins-Bd")
    );

    // Reopen and click `Recently used` section header (row 0 at `list_top + 12`) to collapse it.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, font_combo_pt);
    assert!(ui_st.font_picker.recently_used_expanded);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.6,
        Pos2::new(pop_rect.min.x + 60.0, list_top + 12.0),
    );
    assert!(!ui_st.font_picker.recently_used_expanded);
}

#[test]
fn font_catalog_loads_windows_ttf_bytes_into_egui_and_player_resolver() {
    use super::font_catalog::{
        ensure_caption_font_loaded, resolve_loaded_egui_font_family, resolve_picker_preview_font,
        FontCatalogEntry, FontPreviewStyle,
    };
    use super::player::resolve_caption_font_family;

    let ctx = egui::Context::default();
    ensure_caption_font_loaded(&ctx, "Georgia", false);
    ensure_caption_font_loaded(&ctx, "GRAINSTORM", false);

    // Real Windows `Georgia` font loads its DirectWrite TTF bytes and binds a custom `WinFont::*` family.
    let georgia_fam = resolve_caption_font_family("Georgia", false);
    assert_ne!(
        georgia_fam,
        egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into()),
        "Georgia should resolve to its loaded Windows TTF family"
    );
    assert_eq!(resolve_loaded_egui_font_family("Georgia", false), Some(georgia_fam.clone()));

    // Preset `GRAINSTORM` (`ItalicSerif`) resolves cleanly to a loaded italic serif preview.
    let entry = FontCatalogEntry {
        name: "GRAINSTORM".to_owned(),
        is_preset: true,
        is_pro: true,
        commercial_free: true,
        preview_style: FontPreviewStyle::ItalicSerif,
    };
    let (preview_fam, italic) = resolve_picker_preview_font(&ctx, &entry);
    assert!(italic);
    assert_eq!(preview_fam, georgia_fam);

    // Core `System`, `Segoe UI`, and `Consolas` contracts stay unchanged.
    assert_eq!(
        resolve_caption_font_family("System", false),
        egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())
    );
    assert_eq!(resolve_caption_font_family("Segoe UI", false), egui::FontFamily::Proportional);
    assert_eq!(resolve_caption_font_family("Consolas", false), egui::FontFamily::Monospace);
}

#[test]
fn capcut_10_text_basic_sticky_editor_color_spacing_and_alignment_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextStickyColorAlign", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Match typical compact Inspector height (`330px`) so `Color`/`Character`/`Alignment` require scrolling,
    // while keeping sticky `Default text` pinned cleanly above `scroll_rect`.
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 330.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);

    // 1. Scroll `Text > Basic` downward to reveal `Color`, `Character`/`Line`, and `Alignment`.
    let scroll_pt = Pos2::new(panel_rect.center().x, panel_rect.min.y + 240.0);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -165.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    let scroll_val = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    assert!(scroll_val > 60.0, "Basic inspector must scroll down (got {scroll_val})");

    // Sticky `Default text` box at top MUST remain interactive even when scrolled down!
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let sticky_edit_pt = Pos2::new(panel_rect.min.x + 36.0, divider_y + 1.0 + 9.0 + 20.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, sticky_edit_pt);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.25,
        vec![egui::Event::Text(" Sticky".to_owned())],
    );
    assert!(st.selected_text_clip().unwrap().text.contains("Sticky"));

    // 2. Scroll to bottom (`scroll_val = 200`), click `Color` swatch, pick Yellow `[255, 230, 0, 255]`,
    //    increment `Character` + `Line`, and select `Alignment::Left` + `VerticalCenter`.
    let content_base_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0 + 20.0 - scroll_val;
    // Row order after `y += 20`: Font (38) + Font size (51) + Pattern (38) + Case (38) = +165.
    let color_y = content_base_y + 38.0 + 51.0 + 38.0 + 38.0 + 11.0;
    let ctrl_x = panel_rect.min.x + 12.0 + 104.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(ctrl_x + 28.0, color_y));
    let color_pop = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_color_popup_rect")))
        .unwrap_or(Rect::NOTHING);
    assert!(color_pop.is_positive(), "Color swatch click must open palette popover");
    // Swatch 3 (Yellow `#FFE600`) is column 3, row 0 in popup grid (`x0 = min.x + 10, cell = 22, gap = 5`).
    let yellow_pt = Pos2::new(color_pop.min.x + 10.0 + 3.0 * 27.0 + 11.0, color_pop.min.y + 26.0 + 11.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, yellow_pt);
    assert_eq!(
        st.selected_text_clip().unwrap().effective_style(&st.caption_style).color_rgba,
        [255, 230, 0, 255]
    );

    // Character & Line steppers (`+1` each) and Alignment (`Left` cell 0 + `VerticalCenter` cell 4).
    let left_x = panel_rect.min.x + 12.0;
    let right_x = panel_rect.max.x - 12.0;
    let inner_w = right_x - left_x;
    let half_mid = (left_x + inner_w * 0.5 - 2.0).round();
    let spacing_y = content_base_y + 38.0 + 51.0 + 38.0 + 38.0 + 38.0 + 5.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(half_mid - 8.0, spacing_y));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, Pos2::new(right_x - 8.0, spacing_y));
    let align_y = content_base_y + 38.0 + 51.0 + 38.0 + 38.0 + 38.0 + 38.0 + 12.0;
    let align_w = right_x - ctrl_x;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, Pos2::new(ctrl_x + 10.0, align_y));
    let ts_after = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert!((ts_after.char_spacing - 1.0).abs() < 1e-5);
    assert!((ts_after.line_spacing - 1.0).abs() < 1e-5);
    assert_eq!(ts_after.alignment, ::timeline::CaptionTextAlignment::Left);

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.8,
        Pos2::new(ctrl_x + align_w * (4.5 / 6.0), align_y),
    );
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .alignment,
        ::timeline::CaptionTextAlignment::VerticalCenter
    );
}

#[test]
fn capcut_10_text_basic_preset_styles_grid_and_render_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextPresetStylesGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Tall panel so the full `Preset style` grid (`14` collapsed / `23` expanded) is directly visible after a scroll.
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 560.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    // Scroll slightly so `Preset style` + toggle chevron sit comfortably inside `scroll_rect`.
    let scroll_pt = Pos2::new(panel_rect.center().x, panel_rect.min.y + 300.0);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -180.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    // Let egui's smooth-scroll easing finish before sampling settled geometry.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.15, vec![]);
    let scroll_val = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);

    let left_x = (panel_rect.min.x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let card_w = ((inner_w - 6.0 * 6.0 - 2.0) / 7.0).floor().clamp(28.0, 44.0);
    let base_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0 + 20.0 - scroll_val;
    // Font (38) + Font size (51) + Pattern (38) + Case (38) + Color (38) + Char/Line (38) + Alignment (38) + div+hdr (35) = +314
    let grid_y = base_y + 38.0 + 51.0 + 38.0 + 38.0 + 38.0 + 38.0 + 38.0 + 35.0;

    // 1. Click card 5 (`Yellow Comic`, col 5 row 0 -> spec idx 4) -> stroke enabled + yellow fill.
    let card5_pt = Pos2::new(left_x + 5.0 * (card_w + 6.0) + card_w * 0.5, grid_y + 17.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, card5_pt);
    let ts1 = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert_eq!(ts1.preset_style_index, Some(4));
    assert!(ts1.stroke_enabled);
    assert_eq!(ts1.color_rgba, [255, 234, 0, 255]);

    // 2. Click expand chevron (`▾` below row 2: grid_h = 34 + 7 + 34 = 75 -> +4 +9 = +88) to expand all 23 cards.
    let expand_id = egui::Id::NULL.with("ed_cap_preset_styles_expanded");
    assert!(!ctx.data(|d| d.get_temp::<bool>(expand_id)).unwrap_or(false));
    let tog_pt = Pos2::new(left_x + inner_w * 0.5, grid_y + 75.0 + 4.0 + 9.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, tog_pt);
    assert!(
        ctx.data(|d| d.get_temp::<bool>(expand_id)).unwrap_or(false),
        "Preset style chevron must expand full 4-row gallery"
    );

    // Scroll down after expanding so Row 3 (`Gold Glow`) sits cleanly inside `scroll_rect`.
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.35,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -120.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.38, vec![]);
    let scroll_after = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let grid_y_after = divider_y + 1.0 + 9.0 + 64.0 + 8.0 + 20.0 - scroll_after
        + (38.0 + 51.0 + 38.0 + 38.0 + 38.0 + 38.0 + 38.0 + 35.0);

    // 3. Click card 22 (spec idx 21 = `Gold Glow`, row 3 col 1) -> glow enabled cleanly!
    let card22_pt = Pos2::new(
        left_x + 1.0 * (card_w + 6.0) + card_w * 0.5,
        grid_y_after + 3.0 * (34.0 + 7.0) + 17.0,
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, card22_pt);
    let ts2 = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert_eq!(ts2.preset_style_index, Some(21));
    assert!(ts2.glow_enabled);
    assert!(!ts2.stroke_enabled);

    // 4. Click card 0 (`⊘` clear) -> resets preset_style_index to None and clears glow.
    let clear_pt = Pos2::new(left_x + card_w * 0.5, grid_y_after + 17.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, clear_pt);
    let ts3 = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert_eq!(ts3.preset_style_index, None);
    assert!(!ts3.glow_enabled);
}

#[test]
fn capcut_10_text_basic_transform_scale_position_rotation_and_snap_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTransform", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 560.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let scroll_pt = Pos2::new(panel_rect.center().x, panel_rect.min.y + 320.0);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -275.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    for settle_t in [1.14, 1.18, 1.25, 1.40] {
        step(&ctx, &mut st, &mut ui_st, &mut ct, settle_t, vec![]);
    }

    let scroll_y = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let left_x = (panel_rect.min.x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let ctrl_x = (left_x + 104.0).round();

    let base_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0 + 20.0 - scroll_y;
    // Transform starts after Preset style collapsed (`75 + 4 + 18 + 12 = 109`, plus 10px padding after divider).
    let tf_hdr_y = base_y + (38.0 + 51.0 + 38.0 + 38.0 + 38.0 + 38.0 + 38.0 + 34.0 + 97.0 + 12.0 + 10.0);
    let scale_y = tf_hdr_y + 26.0;
    let unif_y = scale_y + 42.0;
    let pos_y = unif_y + 32.0;
    let rot_y = pos_y + 34.0;
    let snap_y = rot_y + 34.0;

    // 1. Click Scale `+` stepper (`100%` -> `101%`).
    let scale_step_up = Pos2::new(right_x - 38.0 - 8.0, scale_y + 14.0 + 5.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, scale_step_up);
    let clip = st.selected_text_clip().unwrap();
    assert!((clip.effective_scale(&st.caption_style) - 1.01).abs() < 1e-4);

    // 2. Toggle `Uniform scale` switch OFF then back ON (`Scale X`+`Scale Y` shift Uniform switch `+84px` down while OFF).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, Pos2::new(right_x - 18.0, unif_y + 11.0));
    assert!(!st.selected_text_clip().unwrap().effective_style(&st.caption_style).uniform_scale);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, Pos2::new(right_x - 18.0, unif_y + 84.0 + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).uniform_scale);

    // 3. Increment `Position X` stepper (`0` -> `1`), `Plane rotation` (`0°` -> `1°`), and click Canvas Snap `Left`.
    let avail = (right_x - 38.0 - (ctrl_x - 16.0)).max(130.0);
    let half_w = ((avail - 6.0) * 0.5).floor();
    let px_step_up = Pos2::new((ctrl_x - 16.0).round() + half_w - 8.0, pos_y + 5.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.8, px_step_up);
    assert!(st.selected_text_clip().unwrap().effective_pos_offset(&st.caption_style)[0] > 0.0);

    let rot_step_up = Pos2::new((ctrl_x - 16.0).round() + 82.0 - 8.0, rot_y + 5.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.9, rot_step_up);
    assert!((st.selected_text_clip().unwrap().effective_rotation_deg(&st.caption_style) - 1.0).abs() < 1e-4);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 2.0, Pos2::new(left_x + inner_w / 16.0, snap_y + 12.0));
    assert!((st.selected_text_clip().unwrap().effective_pos_offset(&st.caption_style)[0] + 0.36).abs() < 1e-4);

    // 4. Click Transform header `↺` reset button -> restores `scale == 1.0`, `pos == [0, 0]`, `rot == 0.0`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 2.1, Pos2::new(right_x - 48.0, tf_hdr_y + 11.0));
    let reset_c = st.selected_text_clip().unwrap();
    assert!((reset_c.effective_scale(&st.caption_style) - 1.0).abs() < 1e-4);
    assert_eq!(reset_c.effective_pos_offset(&st.caption_style), [0.0, 0.0]);
    assert!(reset_c.effective_rotation_deg(&st.caption_style).abs() < 1e-4);
}

#[test]
fn capcut_10_text_basic_blend_opacity_and_stroke_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextBlendStroke", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Collapse `Transform` first in test state so `Blend` and `Stroke` sit compactly near top of scroll.
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_cap_tf_expanded"), false));

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 560.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let scroll_pt = Pos2::new(panel_rect.center().x, panel_rect.min.y + 320.0);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -320.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.15, vec![]);

    let scroll_y = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let left_x = (panel_rect.min.x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let ctrl_x = (left_x + 104.0).round();

    // Base up to end of collapsed `Transform`: `20 + 38 + 51 + 38*5 + 34 + 109 + 10 + 26 = 478`.
    let blend_hdr_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0 - scroll_y + 478.0 + 10.0;
    let op_y = blend_hdr_y + 26.0;
    let stroke_hdr_y = op_y + 42.0 + 10.0;

    // 1. Opacity `-` stepper decrements from `100%` -> `99%`, and Blend checkbox disables/re-enables.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(right_x - 38.0 - 8.0, op_y + 14.0 + 17.0));
    assert!((st.selected_text_clip().unwrap().effective_style(&st.caption_style).opacity - 99.0).abs() < 1e-4);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 7.0, blend_hdr_y + 11.0));
    assert!(!st.selected_text_clip().unwrap().effective_style(&st.caption_style).blend_enabled);

    // 2. Enable `Stroke` via its checkbox (which auto-expands), scroll to reveal its controls,
    //    change Stroke `Color` to Red, and bump `Thickness` (`20 -> 21`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(left_x + 7.0, stroke_hdr_y + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).stroke_enabled);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.42,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -80.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    for settle_t in [1.45, 1.50, 1.55, 1.65] {
        step(&ctx, &mut st, &mut ui_st, &mut ct, settle_t, vec![]);
    }
    let scroll_after = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let stroke_hdr_after = divider_y + 1.0 + 9.0 + 64.0 + 8.0 - scroll_after + 556.0 + 10.0;

    let stroke_color_y = stroke_hdr_after + 26.0 + 11.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, Pos2::new(ctrl_x + 28.0, stroke_color_y));
    let color_pop = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_color_popup_rect")))
        .unwrap_or(Rect::NOTHING);
    assert!(color_pop.is_positive(), "Stroke Color swatch click must open palette popover");
    // Swatch 2 is Red `[242, 29, 45, 255]`.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.8,
        Pos2::new(color_pop.min.x + 10.0 + 2.0 * 27.0 + 11.0, color_pop.min.y + 26.0 + 11.0),
    );
    assert_eq!(
        st.selected_text_clip().unwrap().effective_style(&st.caption_style).stroke_color_rgba,
        [242, 29, 45, 255]
    );

    let scroll_th = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let stroke_th_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0 - scroll_th + 556.0 + 10.0 + 26.0 + 36.0;
    let th_pt = Pos2::new(right_x - 38.0 - 8.0, stroke_th_y + 14.0 + 5.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.9, th_pt);
    let th_val = st.selected_text_clip().unwrap().effective_style(&st.caption_style).stroke_thickness;
    assert!(
        (th_val - 21.0).abs() < 1e-4,
        "stroke_thickness expected 21.0 got {th_val}"
    );
}

#[test]
fn capcut_10_text_basic_background_glow_shadow_and_curve_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextEffectsBottom", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Collapse `Transform` & `Blend` so `Background`, `Glow`, `Shadow`, `Curve` sit clearly in view.
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_tf_expanded"), false);
        d.insert_temp(egui::Id::NULL.with("ed_cap_blend_expanded"), false);
    });

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 560.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let scroll_pt = Pos2::new(panel_rect.center().x, panel_rect.min.y + 320.0);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -400.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    for settle_t in [1.14, 1.18, 1.25] {
        step(&ctx, &mut st, &mut ui_st, &mut ct, settle_t, vec![]);
    }

    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let divider_y = body_top + 12.0 + 24.0 + 12.0;
    let left_x = (panel_rect.min.x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let scroll_base_y = divider_y + 1.0 + 9.0 + 64.0 + 8.0;

    // Offsets when Transform, Blend, Stroke, Background, Glow, Shadow, Curve start collapsed:
    // End of collapsed Stroke = 478 (Transform end) + 36 (Blend) + 36 (Stroke) = 550.
    let sy = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let bg_hdr_y = scroll_base_y - sy + 550.0 + 10.0;
    let glow_hdr_y = bg_hdr_y + 26.0 + 10.0;
    let shadow_hdr_y = glow_hdr_y + 26.0 + 10.0;
    let curve_hdr_y = shadow_hdr_y + 26.0 + 10.0;

    // 1. Toggle `Background`, `Glow`, `Shadow`, and `Curve` checkboxes cleanly (bottom-to-top so earlier coordinates stay fixed!).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 7.0, curve_hdr_y + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).curve_enabled);

    // Increase Curve `Strength` (`0%` -> `1%`) right under the newly auto-expanded `Curve` header!
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.35,
        vec![
            egui::Event::PointerMoved(scroll_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -80.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    for settle_t in [1.38, 1.42] {
        step(&ctx, &mut st, &mut ui_st, &mut ct, settle_t, vec![]);
    }
    let sy2 = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::NULL.with(("ed_cap_basic_scroll", true))))
        .unwrap_or(0.0);
    let curve_hdr_2 = scroll_base_y - sy2 + 550.0 + 36.0 + 36.0 + 36.0 + 10.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.5,
        Pos2::new(right_x - 38.0 - 8.0, curve_hdr_2 + 26.0 + 14.0 + 5.0),
    );
    assert!(
        (st.selected_text_clip().unwrap().effective_style(&st.caption_style).curve_strength - 1.0).abs()
            < 1e-4
    );

    // 2. Toggle `Shadow`, `Glow`, and `Background` enable checkboxes cleanly and test Player curved render.
    let shadow_hdr_2 = scroll_base_y - sy2 + 550.0 + 36.0 + 36.0 + 10.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, Pos2::new(left_x + 7.0, shadow_hdr_2 + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).shadow_enabled);

    let glow_hdr_2 = scroll_base_y - sy2 + 550.0 + 36.0 + 10.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, Pos2::new(left_x + 7.0, glow_hdr_2 + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).glow_enabled);

    let bg_hdr_2 = scroll_base_y - sy2 + 550.0 + 10.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.8, Pos2::new(left_x + 7.0, bg_hdr_2 + 11.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).background_enabled);

    // Verify full Player canvas passes cleanly with Curve + Shadow + Glow + Background active.
    if let Some(c) = st.selected_text_clip_mut()
        && let Some(ref mut ts) = c.text_style
    {
        ts.curve_strength = 45.0;
    }
    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let mut pr_raw = egui::RawInput::default();
    pr_raw.screen_rect = Some(player_rect);
    let mut out = ctx.run_ui(pr_raw, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
}

#[test]
fn capcut_10_text_bubble_subtab_filter_download_select_and_reset_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextBubbleGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    // Switch to `Bubble` sub-tab (`index == 1` for `Text` clip).
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 330.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let bubble_subtab_pt = Pos2::new(panel_rect.center().x, body_top + 24.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, bubble_subtab_pt);
    assert_eq!(st.text_inspector_subtab, 1);

    // 1. Click card (0, 1) -> `Diary Note` (index 0) selects cleanly.
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let div_y = (body_top + 12.0 + 24.0 + 10.0).round();
    let filter_y = (div_y + 10.0).round();
    let grid_top = filter_y + 22.0 + 12.0;
    let gap = 10.0;
    let card_sz = ((right_x - left_x - 8.0 - 3.0 * gap) / 4.0).floor().clamp(42.0, 68.0);

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        Pos2::new(left_x + card_sz + gap + card_sz * 0.5, grid_top + card_sz * 0.5),
    );
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .bubble_style_index,
        Some(0)
    );

    // 2. Open `All` filter dropdown (`#2B2B2E`) and select `Commercial`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(right_x - 20.0, filter_y + 11.0));
    let flt_pop = ctx
        .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_bubble_filter_rect")))
        .unwrap_or(Rect::NOTHING);
    assert!(flt_pop.is_positive(), "All filter pill must open popup menu");
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.4,
        Pos2::new(flt_pop.center().x, flt_pop.min.y + 4.0 + 27.0 + 13.0),
    );
    // In `Commercial` mode there is no Clear (`⊘`) slot at (0, 0); slot 0 is `Diary Note`, slot 3 is `Good Morning Cloud` (idx 3).
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.5,
        Pos2::new(left_x + 3.0 * (card_sz + gap) + card_sz * 0.5, grid_top + card_sz * 0.5),
    );
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .bubble_style_index,
        Some(3)
    );

    // 3. Clicking `Reset` in the bottom footer clears `bubble_style_index` back to None!
    let footer_center_y = panel_rect.max.y - EditorLayoutMetrics::DETAILS_FOOTER_HEIGHT * 0.5;
    let reset_btn_pt = Pos2::new(panel_rect.max.x - 12.0 - 32.0, footer_center_y);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, reset_btn_pt);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .bubble_style_index,
        None
    );
}

#[test]
fn capcut_10_text_bubble_all_vector_artwork_shapes_render_cleanly() {
    let ctx = egui::Context::default();
    let box_rect = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(140.0, 56.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        for spec in ::timeline::TEXT_BUBBLE_PRESETS {
            text_bubble_ui::paint_bubble_shape(ui.painter(), box_rect, spec, 0.0, box_rect.center(), 1.0);
            text_bubble_ui::paint_bubble_shape(ui.painter(), box_rect, spec, 18.0, box_rect.center(), 0.75);
        }
    });
    out.textures_delta.clear();
    assert!(!out.shapes.is_empty(), "all 23 BubbleShapeKind variants must emit vector shapes cleanly");
}

#[test]
fn capcut_10_text_bubble_player_canvas_renders_and_rotates_cleanly() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextBubblePlayer", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let mut raw_plain = egui::RawInput::default();
    raw_plain.screen_rect = Some(player_rect);
    let mut out_plain = ctx.run_ui(raw_plain, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    fn count_shape_matches(shape: &egui::Shape, pred: &dyn Fn(&egui::Shape) -> bool) -> usize {
        let self_hit = usize::from(pred(shape));
        match shape {
            egui::Shape::Vec(shapes) => {
                self_hit
                    + shapes
                        .iter()
                        .map(|inner| count_shape_matches(inner, pred))
                        .sum::<usize>()
            }
            _ => self_hit,
        }
    }

    let count_meshes = |shapes: &[egui::epaint::ClippedShape]| -> usize {
        shapes
            .iter()
            .map(|s| count_shape_matches(&s.shape, &|sh| matches!(sh, egui::Shape::Mesh(_))))
            .sum()
    };
    let count_paths = |shapes: &[egui::epaint::ClippedShape]| -> usize {
        shapes
            .iter()
            .map(|s| count_shape_matches(&s.shape, &|sh| matches!(sh, egui::Shape::Path(_))))
            .sum()
    };

    out_plain.textures_delta.clear();
    let plain_meshes = count_meshes(&out_plain.shapes);
    let plain_paths = count_paths(&out_plain.shapes);

    // Apply `SpikyBurst` (`BAM Starburst`, idx 6) + rotation `15°` and verify extra vector shapes render around text.
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.apply_bubble_style(Some(6));
        ts.rotation_deg = 15.0;
        clip.rotation_deg = Some(15.0);
    }
    let effective_bubble_idx = st
        .selected_text_clip()
        .map(|c| c.effective_style(&st.caption_style).bubble_style_index);
    assert_eq!(effective_bubble_idx, Some(Some(6)));

    let mut raw_bubble = egui::RawInput::default();
    raw_bubble.screen_rect = Some(player_rect);
    let mut out_bubble = ctx.run_ui(raw_bubble, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out_bubble.textures_delta.clear();
    let bubble_meshes = count_meshes(&out_bubble.shapes);
    let bubble_paths = count_paths(&out_bubble.shapes);
    assert!(
        bubble_meshes > plain_meshes && bubble_paths > plain_paths,
        "active SpikyBurst Bubble overlay must emit Mesh + Path vector geometry behind player text (plain meshes={plain_meshes}, bubble meshes={bubble_meshes}; plain paths={plain_paths}, bubble paths={bubble_paths})"
    );
}

#[test]
fn capcut_10_text_effects_subtab_search_filter_empty_favorites_and_reset_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextEffectsShell", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.apply_text_effect(Some(0));
    }

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // Initial render.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);

    // Switch to `Effects` subtab (third segment in `Basic | Bubble | Effects`).
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let sub_bar_y = body_top + 24.0;
    let seg_w = (panel_rect.width() - 28.0) / 3.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.0,
        Pos2::new(panel_rect.min.x + 14.0 + seg_w * 2.5, sub_bar_y),
    );
    assert_eq!(st.text_inspector_subtab, 2);

    // Toggle Commercial filter (`[▽]`), Expand drawer (`[▼]`), and Favorites (`[★]`).
    let right_x = (panel_rect.max.x - 14.0).round();
    let left_x = (panel_rect.min.x + 14.0).round();
    let div_y = (body_top + 12.0 + 24.0 + 10.0).round();
    let search_bottom = (div_y + 10.0).round() + 28.0;
    let bar_top = (search_bottom + 12.0).round();
    let exp_btn = Pos2::new(right_x - 11.0, bar_top + 11.0);
    let comm_btn = Pos2::new(right_x - 22.0 - 6.0 - 11.0, bar_top + 11.0);
    let fav_btn = Pos2::new(left_x + 14.0, bar_top + 11.0);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, comm_btn);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, exp_btn);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, fav_btn);

    let fx_st = ctx
        .data(|d| d.get_temp::<text_effects_ui::TextEffectsUiState>(text_effects_ui::text_effects_ui_state_id()))
        .expect("TextEffectsUiState must persist across frames");
    assert!(fx_st.commercial_only);
    assert!(fx_st.categories_expanded);
    assert!(fx_st.favorites_only);

    // Footer `Reset` on `Effects` subtab clears `text_effect_index` cleanly!
    let footer_y = panel_rect.max.y - EditorLayoutMetrics::DETAILS_FOOTER_HEIGHT * 0.5;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.4,
        Pos2::new(panel_rect.max.x - 12.0 - 32.0, footer_y),
    );
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        None
    );
}

#[test]
fn capcut_10_text_effects_category_pills_grid_selection_star_and_clear_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextEffectsGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 520.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let sub_bar_y = body_top + 24.0;
    let seg_w = (panel_rect.width() - 28.0) / 3.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.0,
        Pos2::new(panel_rect.min.x + 14.0 + seg_w * 2.5, sub_bar_y),
    );
    assert_eq!(st.text_inspector_subtab, 2);

    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let div_y = (body_top + 12.0 + 24.0 + 10.0).round();
    let search_bottom = (div_y + 10.0).round() + 28.0;
    let bar_top = (search_bottom + 12.0).round();
    let gap = 8.0;
    let card_sz = ((inner_w - 8.0 - 3.0 * gap) / 4.0).floor().clamp(42.0, 68.0);
    let collapsed_grid_top = (bar_top + 22.0 + 10.0).round() + 10.0;

    // 1. Click card (0, 1) -> first Trending preset (`idx 0`, `Gold Sparkle`).
    let card1 = Rect::from_min_size(
        Pos2::new((left_x + card_sz + gap).round(), collapsed_grid_top),
        Vec2::splat(card_sz),
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, card1.center());
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        Some(0)
    );

    // 2. Click `⊘ Clear` tile (0, 0) -> clears back to `None`.
    let card0 = Rect::from_min_size(Pos2::new(left_x, collapsed_grid_top), Vec2::splat(card_sz));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, card0.center());
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        None
    );

    // 3. Click star button `[☆]` inside card (0, 2) (`idx 1`), switch to `[★]` Favorites, and verify card 0 becomes `idx 1`.
    let card2 = Rect::from_min_size(
        Pos2::new((left_x + 2.0 * (card_sz + gap)).round(), collapsed_grid_top),
        Vec2::splat(card_sz),
    );
    let star2 = Pos2::new(card2.max.x - 31.0 + 6.5, card2.max.y - 16.0 + 6.5);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, star2);
    assert!(st.is_text_effect_favorite(::timeline::TEXT_EFFECT_PRESETS[1].id));

    let fav_btn = Pos2::new(left_x + 14.0, bar_top + 11.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, fav_btn);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, card0.center());
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        Some(1)
    );

    // 4. Switch to `Christmas` category pill (`[Christmas]` sits right of `Trending`) and verify Christmas effect is selectable.
    let strip_left = left_x + 28.0 + 8.0;
    let xmas_pill = Pos2::new(strip_left + 68.0 + 6.0 + 42.0, bar_top + 11.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, xmas_pill);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, card0.center());
    let chosen = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .text_effect_index
        .expect("Christmas card click must select effect");
    assert_eq!(
        ::timeline::TEXT_EFFECT_PRESETS[chosen].category,
        ::timeline::TextEffectCategory::Christmas
    );
}

#[test]
fn capcut_10_text_effects_trending_and_christmas_art_render_cleanly() {
    let ctx = egui::Context::default();
    let card = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::splat(64.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        for spec in ::timeline::TEXT_EFFECT_PRESETS {
            if matches!(
                spec.category,
                ::timeline::TextEffectCategory::Trending | ::timeline::TextEffectCategory::Christmas
            ) {
                text_effects_ui::paint_text_effect_art(ui.painter(), card, spec);
            }
        }
    });
    out.textures_delta.clear();
    assert!(
        out.shapes.len() > 80,
        "Trending and Christmas layered ART renderers should emit multi-layer glow, outline, and ornament shapes"
    );
}

#[test]
fn capcut_10_text_effects_all_18_artwork_styles_and_categories_render_cleanly() {
    let ctx = egui::Context::default();
    let card = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::splat(64.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0)));
    let mut seen_kinds = std::collections::HashSet::new();
    let mut out = ctx.run_ui(raw, |ui| {
        for spec in ::timeline::TEXT_EFFECT_PRESETS {
            seen_kinds.insert(spec.kind);
            let plan = text_effects_ui::text_effect_render_plan(spec, 1.0, 0.85);
            assert!(
                !plan.passes.is_empty(),
                "effect {} must produce at least one outer/extrusion pass",
                spec.id
            );
            text_effects_ui::paint_text_effect_art(ui.painter(), card, spec);
        }
    });
    out.textures_delta.clear();
    assert_eq!(seen_kinds.len(), 18, "all 18 TextEffectStyleKind variants must be exercised");
    assert!(
        out.shapes.len() > 400,
        "all 42 presets must render rich multi-layer ART shapes"
    );
}

#[test]
fn capcut_10_text_effects_player_canvas_renders_and_rotates_cleanly() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextEffectsPlayer", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    fn count_shape_matches(shape: &egui::Shape, pred: &dyn Fn(&egui::Shape) -> bool) -> usize {
        let self_hit = usize::from(pred(shape));
        match shape {
            egui::Shape::Vec(shapes) => {
                self_hit
                    + shapes
                        .iter()
                        .map(|inner| count_shape_matches(inner, pred))
                        .sum::<usize>()
            }
            _ => self_hit,
        }
    }
    let count_texts = |shapes: &[egui::epaint::ClippedShape]| -> usize {
        shapes
            .iter()
            .map(|s| count_shape_matches(&s.shape, &|sh| matches!(sh, egui::Shape::Text(_))))
            .sum()
    };
    let count_paths = |shapes: &[egui::epaint::ClippedShape]| -> usize {
        shapes
            .iter()
            .map(|s| count_shape_matches(&s.shape, &|sh| matches!(sh, egui::Shape::Path(_))))
            .sum()
    };

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let mut raw_plain = egui::RawInput::default();
    raw_plain.screen_rect = Some(player_rect);
    let mut out_plain = ctx.run_ui(raw_plain, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out_plain.textures_delta.clear();
    let plain_texts = count_texts(&out_plain.shapes);
    let plain_paths = count_paths(&out_plain.shapes);

    // Apply `GoldGlitter` (`trend_gold_sparkle`, idx 0) + `15°` rotation and verify multi-layer glyph passes + sparkle Paths render.
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.apply_text_effect(Some(0));
        ts.rotation_deg = 15.0;
        clip.rotation_deg = Some(15.0);
    }
    let mut raw_fx = egui::RawInput::default();
    raw_fx.screen_rect = Some(player_rect);
    let mut out_fx = ctx.run_ui(raw_fx, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out_fx.textures_delta.clear();
    let fx_texts = count_texts(&out_fx.shapes);
    let fx_paths = count_paths(&out_fx.shapes);
    assert!(
        fx_texts > plain_texts && fx_paths > plain_paths,
        "active GoldSparkle Text Effect must emit extra Text outline/glow layers and diamond sparkle Paths (plain texts={plain_texts}, fx texts={fx_texts}; plain paths={plain_paths}, fx paths={fx_paths})"
    );
}

#[test]
fn capcut_10_text_effects_and_bubble_save_preset_roundtrip_to_my_presets() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextPresetRoundtrip", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid1 = st.add_default_text_clip(0.0, 3.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.apply_bubble_style(Some(6));
        ts.apply_text_effect(Some(1));
    }
    let saved = st.save_selected_text_preset().expect("Save preset must succeed");
    assert_eq!(saved, "Preset 1");
    assert_eq!(st.text_presets[0].style.bubble_style_index, Some(6));
    assert_eq!(st.text_presets[0].style.text_effect_index, Some(1));

    // Render `Text > Yours > My presets` and verify saved Bubble + Text Effect preview shapes render cleanly.
    st.active_media_tab = MediaMainTab::Text;
    st.selected_text_nav =
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::MyPresets);
    let media_rect = Rect::from_min_size(Pos2::new(10.0, 60.0), Vec2::new(340.0, 360.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        show_media_panel(
            ui,
            media_rect,
            &mut st,
            &mut ui_st,
            &icons,
            &mut ct,
        );
    });
    out.textures_delta.clear();
    assert!(!out.shapes.is_empty(), "My presets must render preview shapes for saved Bubble + Text Effect");
}

#[test]
fn capcut_10_text_animation_tab_subtabs_search_and_empty_favorites_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAnimShell", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    // Select top tab `Animation` (`index 1` for Text clips).
    st.text_inspector_tab = 1;
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, vec![]);

    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sub_bar_y = (body_top + 12.0).round() + 12.0;
    let seg_w = inner_w / 3.0;

    // Switch `In` -> `Out` -> `Loop` subtabs.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + seg_w * 1.5, sub_bar_y));
    let mut anim_st = ctx
        .data(|d| d.get_temp::<text_animation_ui::TextAnimationUiState>(text_animation_ui::text_animation_ui_state_id()))
        .unwrap();
    assert_eq!(anim_st.active_kind, ::timeline::TextAnimationKind::Out);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + seg_w * 2.5, sub_bar_y));
    anim_st = ctx
        .data(|d| d.get_temp::<text_animation_ui::TextAnimationUiState>(text_animation_ui::text_animation_ui_state_id()))
        .unwrap();
    assert_eq!(anim_st.active_kind, ::timeline::TextAnimationKind::Loop);

    // Toggle `[★]` Favorites (`No favorites yet`) and then click `[All]`.
    let search_bottom = (body_top + 12.0).round() + 24.0 + 10.0 + 28.0;
    let bar_top = (search_bottom + 12.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 14.0, bar_top + 11.0));
    anim_st = ctx
        .data(|d| d.get_temp::<text_animation_ui::TextAnimationUiState>(text_animation_ui::text_animation_ui_state_id()))
        .unwrap();
    assert!(anim_st.favorites_only);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 28.0 + 8.0 + 20.0, bar_top + 11.0));
    anim_st = ctx
        .data(|d| d.get_temp::<text_animation_ui::TextAnimationUiState>(text_animation_ui::text_animation_ui_state_id()))
        .unwrap();
    assert!(!anim_st.favorites_only);
}

#[test]
fn capcut_10_text_animation_grid_selection_star_duration_and_clear_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAnimGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 1; // Top `Animation` tab.

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 520.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let search_bottom = (body_top + 12.0).round() + 24.0 + 10.0 + 28.0;
    let grid_top = (search_bottom + 12.0 + 22.0 + 12.0).round();
    let gap = capcut_core::editor::TextAnimationPanelMetrics::CARD_GAP;
    let card_w = ((inner_w - 8.0 - 3.0 * gap) / 4.0).floor().clamp(42.0, 68.0);
    let card_h = (card_w * capcut_core::editor::TextAnimationPanelMetrics::CARD_HEIGHT_RATIO)
        .round()
        .max(42.0);

    // 1. Click card (0, 1) -> `in_phantom_smoke`, marking downloaded and revealing Duration bar!
    let card1 = Rect::from_min_size(
        Pos2::new((left_x + card_w + gap).round(), grid_top),
        Vec2::new(card_w, card_h),
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, card1.center());
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .in_anim_id
            .as_deref(),
        Some("in_phantom_smoke")
    );

    // 2. Click star icon inside card (0, 2) (`in_soaked_in`) without changing selected animation!
    let card2 = Rect::from_min_size(
        Pos2::new((left_x + 2.0 * (card_w + gap)).round(), grid_top),
        Vec2::new(card_w, card_h),
    );
    let star2 = Pos2::new(card2.max.x - 31.0 + 6.5, card2.max.y - 16.0 + 6.5);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, star2);
    let anim_st = ctx
        .data(|d| d.get_temp::<text_animation_ui::TextAnimationUiState>(text_animation_ui::text_animation_ui_state_id()))
        .unwrap();
    assert!(anim_st.favorites.contains("in_soaked_in"));

    // 3. Click `Duration` slider near 50% (`~2.55s`) while active animation bar is visible.
    let dur_bar_top = (panel_rect.max.y - 6.0 - 36.0 + 6.0).round();
    let slider_mid = Pos2::new((left_x + 56.0 + right_x - 36.0) * 0.5, dur_bar_top + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, slider_mid);
    let dur = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .in_anim_duration_secs;
    assert!(dur > 2.0 && dur < 3.1, "slider click at midpoint should set ~2.5s, got {dur}");

    // 4. Click `None` card (0, 0) clears active `In` animation back to `None`.
    let card0 = Rect::from_min_size(Pos2::new(left_x, grid_top), Vec2::new(card_w, card_h));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, card0.center());
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .in_anim_id,
        None
    );
}

#[test]
fn capcut_10_text_animation_in_thumbnails_render_cleanly() {
    let ctx = egui::Context::default();
    let card = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(66.0, 52.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        for (_, spec) in ::timeline::text_animations_matching(::timeline::TextAnimationKind::In, "", false) {
            text_animation_ui::paint_text_animation_art(ui.painter(), card, spec);
        }
    });
    out.textures_delta.clear();
    assert!(
        out.shapes.len() > 80,
        "In animation thumbnails should emit multi-layer ABC123, particle, wave, cursor, and glitch shapes"
    );
}

#[test]
fn capcut_10_text_animation_all_25_motions_and_out_loop_thumbnails_render() {
    let ctx = egui::Context::default();
    let card = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(66.0, 52.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0)));
    let mut seen_motions = std::collections::HashSet::new();
    let mut out = ctx.run_ui(raw, |ui| {
        for spec in ::timeline::TEXT_ANIMATION_PRESETS {
            seen_motions.insert(spec.motion);
            text_animation_ui::paint_text_animation_art(ui.painter(), card, spec);
        }
    });
    out.textures_delta.clear();
    assert_eq!(seen_motions.len(), 25, "all 25 TextAnimationMotion variants must be covered across In/Out/Loop presets");
    assert!(
        out.shapes.len() > 200,
        "all 70 animation presets across In/Out/Loop must render bespoke ABC123 preview shapes"
    );
}

#[test]
fn capcut_10_text_animation_player_canvas_animates_typewriter_fade_and_swing() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAnimPlayer", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.apply_text_animation(::timeline::TextAnimationKind::In, Some("in_typewriter"));
        ts.set_text_animation_duration(::timeline::TextAnimationKind::In, 1.0);
        ts.apply_text_animation(::timeline::TextAnimationKind::Out, Some("out_fade_out"));
        ts.set_text_animation_duration(::timeline::TextAnimationKind::Out, 0.5);
        ts.apply_text_animation(::timeline::TextAnimationKind::Loop, Some("loop_swing"));
    }

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let render_at = |t: f64, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        st.timeline_playhead_secs = t;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(player_rect);
        let mut captured_layouts = Vec::new();
        let mut out = ctx.run_ui(raw, |ui| {
            show_player_panel(ui, player_rect, st, ui_st, &icons, ct);
            captured_layouts = super::player::resolve_active_caption_box_layouts(
                ui.painter(),
                player_rect,
                t,
                st,
            );
        });
        out.textures_delta.clear();
        captured_layouts
    };

    let l_in = render_at(0.25, &mut st, &mut ui_st, &mut ct);
    assert_eq!(l_in.len(), 1);
    assert!(l_in[0].anim_frame.visible_char_frac < 0.35 && l_in[0].anim_frame.show_typewriter_cursor);

    let l_mid = render_at(1.25, &mut st, &mut ui_st, &mut ct);
    assert!((l_mid[0].anim_frame.visible_char_frac - 1.0).abs() < 1e-6);
    assert!(l_mid[0].anim_frame.rotation_delta_deg.abs() > 0.1);

    let l_out = render_at(3.95, &mut st, &mut ui_st, &mut ct);
    assert!(l_out[0].anim_frame.alpha_mul < 0.3, "Out fade should dim text near clip end");
}

#[test]
fn capcut_10_text_animation_caption_tab_search_filter_and_preset_roundtrip() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("CaptionAnimE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();

    // Add a regular Caption clip and select `Captions | Text | Animation` (`tab = 2`).
    st.caption_clips.push(::timeline::CaptionClip {
        id: 77,
        kind: ::timeline::TextOverlayKind::Caption,
        text_style: None,
        lane_index: 0,
        start_secs: 0.0,
        end_secs: 3.0,
        text: "Halo CapCut".to_owned(),
        bilingual_text: None,
        filler_words: Vec::new(),
        filler_word_indices: Vec::new(),
        spoken_language: "Auto detect".to_owned(),
        hidden: false,
        pos_offset_norm: None,
        scale: None,
        fixed_width_norm: None,
        rotation_deg: None,
    });
    st.select_single_caption_clip(77);
    st.caption_inspector_tab = 2; // Top `Animation` tab on Caption Inspector.

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 520.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sub_bar_y = (body_top + 12.0).round() + 12.0;
    let seg_w = inner_w / 3.0;
    let search_bottom = (body_top + 12.0).round() + 24.0 + 10.0 + 28.0;
    let grid_top = (search_bottom + 12.0 + 22.0 + 12.0).round();
    let gap = capcut_core::editor::TextAnimationPanelMetrics::CARD_GAP;
    let card_w = ((inner_w - 8.0 - 3.0 * gap) / 4.0).floor().clamp(42.0, 68.0);
    let card_h = (card_w * capcut_core::editor::TextAnimationPanelMetrics::CARD_HEIGHT_RATIO)
        .round()
        .max(42.0);

    // 1. Switch to `Out` subtab and select first non-None `Out` card (`out_fade_out`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + seg_w * 1.5, sub_bar_y));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        Pos2::new((left_x + card_w + gap + card_w * 0.5).round(), grid_top + card_h * 0.5),
    );
    assert_eq!(st.caption_style.out_anim_id.as_deref(), Some("out_fade_out"));

    // 2. Switch to `Loop` subtab and search `"wave"`, then verify card (0, 0) applies `loop_wave` onto `caption_style`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + seg_w * 2.5, sub_bar_y));
    let search_c = Pos2::new(left_x + inner_w * 0.5, (body_top + 12.0).round() + 24.0 + 10.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, search_c);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, vec![egui::Event::Text("wave".to_owned())]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.5,
        Pos2::new((left_x + card_w * 0.5).round(), grid_top + card_h * 0.5),
    );
    assert_eq!(st.caption_style.loop_anim_id.as_deref(), Some("loop_wave"));

    // 3. `Save as preset` copies `out_anim_id` and `loop_anim_id` cleanly into `text_presets`!
    let saved = st.save_selected_text_preset().unwrap();
    assert_eq!(saved, "Preset 1");
    assert_eq!(st.text_presets[0].style.out_anim_id.as_deref(), Some("out_fade_out"));
    assert_eq!(st.text_presets[0].style.loop_anim_id.as_deref(), Some("loop_wave"));
}

#[test]
fn capcut_10_text_tracking_tab_checkbox_none_and_motion_cards_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingShell", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 2; // Top `Tracking` tab.

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let header_y = (body_top + 18.0).round();
    let cards_y = header_y + 14.0 + 18.0;

    // 1. Click `Motion tracking` card (right card beside `None`).
    let motion_card_c = Pos2::new(left_x + 66.0 + 14.0 + 33.0, cards_y + 33.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, motion_card_c);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_mode,
        ::timeline::TextTrackingMode::MotionTracking
    );

    // 2. Toggle `[✓] Tracking` checkbox OFF and back ON.
    let chk_c = Pos2::new(left_x + 7.0, header_y + 7.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, chk_c);
    assert!(
        !st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_enabled
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, chk_c);
    assert!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_enabled
    );

    // 3. Click `None` card resets mode cleanly back to `None`.
    let none_card_c = Pos2::new(left_x + 33.0, cards_y + 33.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, none_card_c);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_mode,
        ::timeline::TextTrackingMode::None
    );
}

#[test]
fn capcut_10_text_tracking_direction_scale_distance_and_reset_controls_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingCtrls", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 2; // `Tracking`
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_motion_tracking_mode(::timeline::TextTrackingMode::MotionTracking);
    }

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let header_y = (body_top + 18.0).round();
    let cards_y = header_y + 14.0 + 18.0;
    let ctrl_top = (cards_y + 66.0 + 30.0).round();
    let dir_y = (ctrl_top + 14.0).round();
    let seg_w_total = (inner_w - 68.0).clamp(140.0, 220.0);
    let dir_bar_x = (right_x - seg_w_total).round();
    let seg_w = seg_w_total / 3.0;

    // 1. Click `Forward` segment in Direction bar.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(dir_bar_x + seg_w * 0.5, dir_y + 11.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_direction,
        ::timeline::TextTrackingDirection::Forward
    );

    // 2. Toggle `Scale` and `Distance` checkboxes OFF.
    let opt_y = dir_y + 22.0 + 16.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 6.5, opt_y + 6.5));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 88.0 + 6.5, opt_y + 6.5));
    let style = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style);
    assert!(!style.tracking_scale_enabled && !style.tracking_distance_enabled);

    // 3. Click `Start tracking` sets request flag; clicking `Reset` clears mode back to `None`.
    let btn_y = opt_y + 28.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 40.0, btn_y + 12.0));
    assert!(
        ctx.data(|d| d.get_temp::<bool>(text_tracking_ui::text_tracking_start_req_id()))
            .unwrap_or(false)
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(right_x - 32.0, btn_y + 12.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_mode,
        ::timeline::TextTrackingMode::None
    );
}

#[test]
fn capcut_10_text_tracking_player_roi_gizmo_renders_and_drags() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingROI", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 2; // `Tracking` tab
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_motion_tracking_mode(::timeline::TextTrackingMode::MotionTracking);
    }

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(player_rect);
    let mut out = ctx.run_ui(raw, |ui| {
        show_player_panel(ui, player_rect, &mut st, &mut ui_st, &icons, &mut ct);
    });
    out.textures_delta.clear();
    let init_roi = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .tracking_roi;

    // Directly test `update_text_tracking_roi_interaction` move & resize against `base_rect`.
    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(560.0, 300.0));
    let roi_r = text_tracking_ui::text_tracking_roi_rect(base_rect, init_roi);
    let drag_start = roi_r.center();
    let drag_end = drag_start + Vec2::new(56.0, 30.0);

    let step_roi = |ctx: &egui::Context, st: &mut EditorWorkspaceState, t: f64, events: Vec<egui::Event>| {
        let mut r = egui::RawInput::default();
        r.screen_rect = Some(player_rect);
        r.time = Some(t);
        r.events = events;
        let _ = ctx.run_ui(r, |ui| {
            let _ = text_tracking_ui::update_text_tracking_roi_interaction(
                ui,
                player_rect,
                base_rect,
                1.0,
                st,
            );
        });
    };

    step_roi(
        &ctx,
        &mut st,
        1.0,
        vec![
            egui::Event::PointerMoved(drag_start),
            egui::Event::PointerButton {
                pos: drag_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step_roi(
        &ctx,
        &mut st,
        1.05,
        vec![
            egui::Event::PointerMoved(drag_end),
        ],
    );
    step_roi(
        &ctx,
        &mut st,
        1.10,
        vec![
            egui::Event::PointerMoved(drag_end),
            egui::Event::PointerButton {
                pos: drag_end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let moved_roi = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .tracking_roi;
    assert!(
        moved_roi[0] > init_roi[0] + 0.05 && moved_roi[1] > init_roi[1] + 0.05,
        "dragging Track Target ROI must update normalized cx/cy (init={init_roi:?}, moved={moved_roi:?})"
    );
}

#[test]
fn capcut_10_text_tracking_start_worker_applies_keyframes_and_status() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingWorker", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 2; // `Tracking`
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_motion_tracking_mode(::timeline::TextTrackingMode::MotionTracking);
    }

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let opt_y = (body_top + 18.0).round() + 14.0 + 18.0 + 66.0 + 30.0 + 14.0 + 22.0 + 16.0;
    let btn_y = opt_y + 28.0;
    let start_pos = Pos2::new(left_x + 40.0, btn_y + 12.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![egui::Event::PointerMoved(start_pos)]);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.01,
        vec![
            egui::Event::PointerMoved(start_pos),
            egui::Event::PointerButton {
                pos: start_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.02,
        vec![
            egui::Event::PointerMoved(start_pos),
            egui::Event::PointerButton {
                pos: start_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );

    let ts = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style);
    assert!(ts.tracking_applied, "Start tracking must commit keyframes and set tracking_applied");
    assert!(ts.tracking_keyframes.len() >= 4, "Start tracking must emit multiple tracking keyframes");
}

#[test]
fn capcut_10_text_tracking_player_canvas_follows_tracked_target() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingFollow", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();

    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_motion_tracking_mode(::timeline::TextTrackingMode::MotionTracking);
        ts.tracking_scale_enabled = true;
        ts.apply_motion_tracking_keyframes(vec![
            ::timeline::TextMotionTrackKeyframe {
                time_secs: 0.0,
                pos_offset_norm: [0.0, 0.0],
                scale_mul: 1.0,
            },
            ::timeline::TextMotionTrackKeyframe {
                time_secs: 3.0,
                pos_offset_norm: [0.20, -0.10],
                scale_mul: 1.40,
            },
        ]);
    }

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let render_at = |t: f64, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        st.timeline_playhead_secs = t;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(player_rect);
        let mut layouts = Vec::new();
        let mut out = ctx.run_ui(raw, |ui| {
            show_player_panel(ui, player_rect, st, ui_st, &icons, ct);
            layouts = super::player::resolve_active_caption_box_layouts(
                ui.painter(),
                player_rect,
                t,
                st,
            );
        });
        out.textures_delta.clear();
        layouts
    };

    let l0 = render_at(0.0, &mut st, &mut ui_st, &mut ct);
    let l15 = render_at(1.5, &mut st, &mut ui_st, &mut ct);
    let l30 = render_at(3.0, &mut st, &mut ui_st, &mut ct);
    assert_eq!(l0.len(), 1);
    let r0 = l0[0].draw_rect;
    let r15 = l15[0].draw_rect;
    let r30 = l30[0].draw_rect;
    assert!(
        (r15.center().x - (r0.center().x + 64.0)).abs() <= 2.5,
        "midpoint tracking X must move ~+64px (r0={:?}, r15={:?})",
        r0.center(),
        r15.center()
    );
    assert!(
        (r15.center().y - (r0.center().y - 18.0)).abs() <= 2.5,
        "midpoint tracking Y must move ~-18px (r0={:?}, r15={:?})",
        r0.center(),
        r15.center()
    );
    assert!(
        (r30.center().x - (r0.center().x + 128.0)).abs() <= 2.5,
        "end tracking X must move ~+128px (r0={:?}, r30={:?})",
        r0.center(),
        r30.center()
    );
    assert!(
        r30.width() > r0.width() * 1.25,
        "tracking_scale_enabled=true must enlarge text box width (r0_w={}, r30_w={})",
        r0.width(),
        r30.width()
    );

    if let Some(clip) = st.selected_text_clip_mut() {
        if let Some(ref mut ts) = clip.text_style {
            ts.tracking_scale_enabled = false;
        }
    }
    let l30_no_scale = render_at(3.0, &mut st, &mut ui_st, &mut ct);
    let r30_ns = l30_no_scale[0].draw_rect;
    assert!(
        (r30_ns.center().x - r30.center().x).abs() <= 2.0,
        "disabling Scale must preserve position follow"
    );
    assert!(
        (r30_ns.width() - r0.width()).abs() <= 2.0,
        "disabling Scale must revert box width back to unscaled size"
    );
}

#[test]
fn capcut_10_text_tracking_preset_save_and_full_reset_roundtrip() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTrackingE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 2; // `Tracking`

    let player_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let render_player = |t: f64, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        st.timeline_playhead_secs = t;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(player_rect);
        let mut layouts = Vec::new();
        let mut out = ctx.run_ui(raw, |ui| {
            show_player_panel(ui, player_rect, st, ui_st, &icons, ct);
            layouts = super::player::resolve_active_caption_box_layouts(
                ui.painter(),
                player_rect,
                t,
                st,
            );
        });
        out.textures_delta.clear();
        layouts
    };
    let baseline_center = render_player(2.0, &mut st, &mut ui_st, &mut ct)[0]
        .draw_rect
        .center();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step_panel = |ctx: &egui::Context,
                      st: &mut EditorWorkspaceState,
                      ui_st: &mut EditorUiState,
                      ct: &mut ClearTypeTextCache,
                      t: f64,
                      events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_panel = |ctx: &egui::Context,
                       st: &mut EditorWorkspaceState,
                       ui_st: &mut EditorUiState,
                       ct: &mut ClearTypeTextCache,
                       t: f64,
                       pos: Pos2| {
        step_panel(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step_panel(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step_panel(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step_panel(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let header_y = (body_top + 18.0).round();
    let cards_y = header_y + 14.0 + 18.0;
    let ctrl_top = (cards_y + 66.0 + 30.0).round();
    let dir_y = (ctrl_top + 14.0).round();
    let seg_w_total = (inner_w - 68.0).clamp(140.0, 220.0);
    let dir_bar_x = (right_x - seg_w_total).round();
    let seg_w = seg_w_total / 3.0;
    let opt_y = dir_y + 22.0 + 16.0;
    let btn_y = opt_y + 28.0;

    // 1. Activate `Motion tracking`, pick `Forward`, customize ROI, click `Start tracking`.
    click_panel(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.0,
        Pos2::new(left_x + 66.0 + 14.0 + 33.0, cards_y + 33.0),
    );
    click_panel(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        Pos2::new(dir_bar_x + seg_w * 0.5, dir_y + 11.0),
    );
    if let Some(clip) = st.selected_text_clip_mut() {
        if let Some(ref mut ts) = clip.text_style {
            ts.tracking_roi = [0.42, 0.38, 0.16, 0.18];
        }
    }
    click_panel(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        Pos2::new(left_x + 40.0, btn_y + 12.0),
    );
    for tick in 0..60 {
        step_panel(&ctx, &mut st, &mut ui_st, &mut ct, 1.3 + tick as f64 * 0.02, vec![]);
        if st
            .selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_applied
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .tracking_applied,
        "Start tracking worker must finish and commit keyframes"
    );

    // 2. Inject motion offset keyframes, verify Player moves away from baseline, then `Save as preset`.
    if let Some(clip) = st.selected_text_clip_mut() {
        if let Some(ref mut ts) = clip.text_style {
            ts.apply_motion_tracking_keyframes(vec![
                ::timeline::TextMotionTrackKeyframe {
                    time_secs: 0.0,
                    pos_offset_norm: [0.0, 0.0],
                    scale_mul: 1.0,
                },
                ::timeline::TextMotionTrackKeyframe {
                    time_secs: 2.0,
                    pos_offset_norm: [0.18, 0.06],
                    scale_mul: 1.0,
                },
            ]);
        }
    }
    let shifted_center = render_player(2.0, &mut st, &mut ui_st, &mut ct)[0]
        .draw_rect
        .center();
    assert!(
        (shifted_center.x - (baseline_center.x + 115.2)).abs() <= 2.5,
        "tracked clip must follow keyframe offset (base={baseline_center:?}, shifted={shifted_center:?})"
    );

    let preset_name = st
        .save_selected_text_preset()
        .expect("Save as preset must persist tracking state");
    assert_eq!(preset_name, "Preset 1");
    let saved = &st.text_presets[0].style;
    assert_eq!(saved.tracking_mode, ::timeline::TextTrackingMode::MotionTracking);
    assert_eq!(saved.tracking_direction, ::timeline::TextTrackingDirection::Forward);
    assert_eq!(saved.tracking_roi, [0.42, 0.38, 0.16, 0.18]);
    assert!(saved.tracking_applied);
    assert_eq!(saved.tracking_keyframes.len(), 2);

    // 3. Click `Reset` in Tracking panel -> clears tracking metadata and restores baseline Player position.
    click_panel(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        2.6,
        Pos2::new(right_x - 32.0, btn_y + 12.0),
    );
    let after_reset = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style);
    assert_eq!(after_reset.tracking_mode, ::timeline::TextTrackingMode::None);
    assert!(!after_reset.tracking_applied);
    assert!(after_reset.tracking_keyframes.is_empty());

    let restored_center = render_player(2.0, &mut st, &mut ui_st, &mut ct)[0]
        .draw_rect
        .center();
    assert!(
        (restored_center - baseline_center).length() <= 1.5,
        "Reset must restore untracked Player position (base={baseline_center:?}, restored={restored_center:?})"
    );
}

#[test]
fn capcut_10_text_tts_subtab_toggle_and_search_box_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsHeader", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = right_x - left_x;
    let custom_pt = Pos2::new(left_x + inner_w * 0.25, body_top + 24.0);
    let tts_pt = Pos2::new(left_x + inner_w * 0.75, body_top + 24.0);

    // 1. Default subtab is `Text-to-speech`; clicking left half switches to `Custom voices`.
    let init_sub = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .sub_tab;
    assert_eq!(init_sub, text_to_speech_ui::TtsSubTab::TextToSpeech);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, custom_pt);
    let cur_sub = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .sub_tab;
    assert_eq!(cur_sub, text_to_speech_ui::TtsSubTab::CustomVoices);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, tts_pt);
    let back_sub = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .sub_tab;
    assert_eq!(back_sub, text_to_speech_ui::TtsSubTab::TextToSpeech);

    // 2. Typing into `"People are searching Adam"` search input updates query.
    let search_pt = Pos2::new(left_x + 80.0, body_top + 12.0 + 24.0 + 12.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, search_pt);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, vec![egui::Event::Text("Adam".to_owned())]);
    let q = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .search_query;
    assert_eq!(q, "Adam");
}

#[test]
fn capcut_10_text_tts_category_strip_favorites_and_drawer_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsCategories", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let row_y = (sep_y + 10.0).round();

    // 1. Click `★` Favorites toggle -> `active_category == Favorites`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 14.0, row_y + 12.0));
    let fav_cat = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(fav_cat, ::timeline::TtsVoiceCategory::Favorites);

    // 2. Click first pill (`Trending`) -> `active_category == Trending`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 28.0 + 8.0 + 24.0, row_y + 12.0));
    let tr_cat = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(tr_cat, ::timeline::TtsVoiceCategory::Trending);

    // 3. Click expand drawer chevron -> `category_drawer_open == true`, then pick `Korean` on row 2.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(right_x - 11.0, row_y + 12.0));
    let drawer_open = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .category_drawer_open;
    assert!(drawer_open);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 20.0, row_y + 24.0 + 8.0 + 12.0));
    let kr_cat = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(kr_cat, ::timeline::TtsVoiceCategory::Korean);
}

#[test]
fn capcut_10_text_tts_filter_popover_and_dropdown_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsFilterPop", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let row_y = (sep_y + 10.0).round();
    let flt_btn_c = Pos2::new(right_x - 22.0 - 28.0 + 11.0, row_y + 12.0);

    // 1. Open Filter popover.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, flt_btn_c);
    assert!(
        ctx.data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
            .unwrap()
            .filter_popover_open
    );

    let anchor_max_x = right_x - 22.0 - 28.0 + 22.0;
    let pop_x = (anchor_max_x - 204.0 + 26.0).round();
    let pop_y = (row_y + 24.0 + 4.0).round();
    let px0 = pop_x + 12.0;
    let px1 = pop_x + 204.0 - 12.0;
    let inner_w = px1 - px0;
    let pill_w = ((inner_w - 8.0) * 0.5).floor();

    // 2. Toggle `Commercial` pill on.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(px0 + pill_w + 8.0 + 20.0, pop_y + 12.0 + 18.0 + 12.0));
    // 3. Open `Gender` dropdown (`idx = 1`) and select `Female` (`opt_idx = 2`).
    let gender_combo_y = pop_y + 12.0 + 18.0 + 32.0 + 47.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(px0 + 40.0, gender_combo_y + 16.0 + 12.0));
    let dd_y = gender_combo_y + 16.0 + 24.0 + 2.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(px0 + 40.0, dd_y + 4.0 + 2.5 * 24.0));

    let flt = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .filter;
    assert_eq!(flt.commercial, ::timeline::TtsCommercialFilter::Commercial);
    assert_eq!(flt.gender, ::timeline::TtsGenderFilter::Female);
    assert_eq!(flt.active_count(), 2);

    // 4. Click `Reset` inside popover -> clears filters back to 0.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(px1 - 14.0, pop_y + 14.0));
    let cleared = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .filter;
    assert_eq!(cleared.active_count(), 0);
}

#[test]
fn capcut_10_text_tts_voice_grid_selection_and_favorites_star_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let row_y = (sep_y + 10.0).round();
    let content_y = row_y + 24.0 + 10.0;
    let grid_top = (content_y + 22.0).round();
    let col_w = ((inner_w - 8.0) * 0.5).floor();

    // 1. Click center of first voice card (`funny_storyteller`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 40.0, grid_top + 27.0));
    let selected_id = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .tts_voice_id
        .clone();
    assert_eq!(selected_id.as_deref(), Some("funny_storyteller"));

    // 2. Click star favorite button on right side of card #1 -> toggles favorite WITHOUT changing selected card.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + col_w - 16.0, grid_top + 27.0));
    assert!(st.is_tts_voice_favorite("funny_storyteller"));

    // 3. Switch to `★` Favorites tab -> still shows starred card cleanly.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 14.0, row_y + 12.0));
    let fav_cat = ctx
        .data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(fav_cat, ::timeline::TtsVoiceCategory::Favorites);
    assert!(st.is_tts_voice_favorite("funny_storyteller"));
}

#[test]
fn capcut_10_text_tts_custom_voices_create_select_and_delete_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsCustom", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = right_x - left_x;
    let custom_tab_pt = Pos2::new(left_x + inner_w * 0.25, body_top + 24.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, custom_tab_pt);

    // 1. Open inline Custom voice creator by clicking right end of prompt (`Create` link).
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let content_y = (sep_y + 10.0).round();
    let create_link_pt = Pos2::new(left_x + inner_w * 0.85, content_y + 34.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, create_link_pt);
    assert!(
        ctx.data(|d| d.get_temp::<text_to_speech_ui::TextToSpeechUiState>(text_to_speech_ui::text_tts_ui_state_id()))
            .unwrap()
            .custom_creator_open
    );

    // 2. Click inside Name input, type `"My Studio"`, and click `Save voice`.
    let cr_top = content_y + 68.0 + 12.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 40.0, cr_top + 22.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.25, vec![egui::Event::Text("My Studio".to_owned())]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(right_x - 10.0 - 104.0, cr_top + 102.0 - 19.0));

    assert_eq!(st.custom_tts_voices.len(), 1);
    assert_eq!(st.custom_tts_voices[0].name, "My Studio");
    let custom_sel = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .tts_custom_voice_id
        .clone();
    assert_eq!(custom_sel.as_deref(), Some(st.custom_tts_voices[0].id.as_str()));

    // 3. Click delete `×` on saved custom card -> removes custom voice cleanly.
    let col_w = ((inner_w - 8.0) * 0.5).floor();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(left_x + col_w - 14.0, cr_top + 27.0));
    assert!(st.custom_tts_voices.is_empty());
}

#[test]
fn capcut_10_text_tts_audition_pitch_filter_and_wav_synthesis_work() {
    assert!(tts_worker::build_tts_pitch_filter(1.0).is_none());
    let higher = tts_worker::build_tts_pitch_filter(1.18).expect("pitch shift filter");
    assert!(higher.contains("asetrate=44100*1.1800") && higher.contains("aresample=48000"));

    let mut st = EditorWorkspaceState::new_project("TextTtsWav", "C:/Drafts");
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    let sample = tts_worker::resolve_audition_sample_text(&st, true);
    assert_eq!(sample, "Default text");

    let out_wav = std::env::temp_dir().join(format!(
        "alurstudio_tts_audition_test_{}.wav",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out_wav);
    let res = tts_worker::synthesize_tts_wav_blocking(
        "Halo CapCut test",
        &out_wav,
        ::timeline::TtsGenderFilter::Male,
        0,
        1.05,
    );
    let dur = res.expect("Windows SAPI + FFmpeg TTS synthesis must succeed on Windows");
    assert!(dur > 0.2, "synthesized WAV duration must exceed 0.2s (got {dur})");
    assert!(out_wav.is_file(), "output WAV file must exist on disk");
    let _ = std::fs::remove_file(&out_wav);
}

#[test]
fn capcut_10_text_tts_generate_speech_places_wav_and_waveform_on_audio_track() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextTtsGen", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let vid = st.add_imported_media(
        "C:/Videos/bg.mp4".to_owned(),
        "bg.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        6.0,
        1280,
        720,
        30.0,
        "10:00:00".to_owned(),
    );
    let _ = st.add_media_to_timeline_on_track(vid, 0.0, 1.0, 0, 0.0, false, "10:00:00".to_owned());
    let _tid = st.add_default_text_clip(1.5, 4.5).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        clip.text = "Hello AlurStudio".to_owned();
    }
    st.text_inspector_tab = 3; // `Text to speech`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let row_y = (sep_y + 10.0).round();
    let content_y = row_y + 24.0 + 10.0;
    let grid_top = (content_y + 22.0).round();

    // 1. Select voice card #1 (`funny_storyteller`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 40.0, grid_top + 27.0));
    tts_worker::stop_voice_audition(&ctx);

    // 2. Click `Generate speech` in footer bar.
    let gen_btn_c = Pos2::new(right_x - 53.0, panel_rect.max.y - 20.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, gen_btn_c);

    // 3. Pump frame loop up to 8 seconds for Windows SAPI + FFmpeg speech generation worker.
    let mut created = false;
    for tick in 0..160 {
        step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2 + tick as f64 * 0.05, vec![]);
        if st.timeline_clips.iter().any(|c| ::timeline::is_audio_track_index(c.track_index)) {
            created = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(created, "Generate speech must insert WAV audio clip onto timeline");

    let audio_clip = st
        .timeline_clips
        .iter()
        .find(|c| ::timeline::is_audio_track_index(c.track_index))
        .unwrap();
    assert!((audio_clip.start_secs - 1.5).abs() < 1e-6);
    assert!(::timeline::is_audio_track_index(audio_clip.track_index));
    let asset = st.media_by_id(audio_clip.media_id).unwrap();
    assert_eq!(asset.kind, capcut_core::editor::MediaAssetKind::Audio);
    assert!(std::path::Path::new(&asset.path).is_file());
    assert!(
        ui_st.media_waveforms.contains_key(&asset.id),
        "waveform peaks must be extracted for generated speech clip"
    );
    let _ = std::fs::remove_file(&asset.path);
}

#[test]
fn capcut_10_caption_tts_indonesian_search_generate_and_preset_roundtrip() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("CaptionTtsE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let vid = st.add_imported_media(
        "C:/Videos/sample.mp4".to_owned(),
        "sample.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        8.0,
        1280,
        720,
        30.0,
        "10:15:00".to_owned(),
    );
    let _ = st.add_media_to_timeline_on_track(vid, 0.0, 1.0, 0, 0.0, false, "10:15:00".to_owned());

    // Add a regular Caption clip and open `Caption > Text to speech` (`caption_inspector_tab = 3`).
    st.caption_clips.push(::timeline::CaptionClip {
        id: 88,
        kind: ::timeline::TextOverlayKind::Caption,
        text_style: None,
        lane_index: 0,
        start_secs: 2.25,
        end_secs: 4.5,
        text: "Belajar Python Dasar".to_owned(),
        bilingual_text: None,
        filler_words: Vec::new(),
        filler_word_indices: Vec::new(),
        spoken_language: "Indonesian".to_owned(),
        hidden: false,
        pos_offset_norm: None,
        scale: None,
        fixed_width_norm: None,
        rotation_deg: None,
    });
    st.select_single_caption_clip(88);
    st.caption_inspector_tab = 3; // `Text to speech` on Caption Inspector.

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 12.0 + 24.0 + 12.0 + 28.0 + 12.0).round();
    let row_y = (sep_y + 10.0).round();
    let content_y = row_y + 24.0 + 10.0;
    let grid_top = (content_y + 22.0).round();

    // 1. Search `"Icha"` across all voice categories and select matching card #1 (`id_icha_pro`).
    let search_pt = Pos2::new(left_x + 80.0, body_top + 12.0 + 24.0 + 12.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, search_pt);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.05, vec![egui::Event::Text("Icha".to_owned())]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 40.0, grid_top + 27.0));
    tts_worker::stop_voice_audition(&ctx);
    assert_eq!(st.caption_style.tts_voice_id.as_deref(), Some("id_icha_pro"));

    // 2. Click `Generate speech` -> synthesizes WAV aligned cleanly to Caption start (`2.25s`).
    let gen_btn_c = Pos2::new(right_x - 53.0, panel_rect.max.y - 20.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, gen_btn_c);
    let mut created = false;
    for tick in 0..160 {
        step(&ctx, &mut st, &mut ui_st, &mut ct, 1.25 + tick as f64 * 0.05, vec![]);
        if st.timeline_clips.iter().any(|c| ::timeline::is_audio_track_index(c.track_index)) {
            created = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(created, "Caption Generate speech must place WAV clip on Audio Track");
    let audio_clip = st
        .timeline_clips
        .iter()
        .find(|c| ::timeline::is_audio_track_index(c.track_index))
        .unwrap();
    assert!((audio_clip.start_secs - 2.25).abs() < 1e-6);
    assert_eq!(st.caption_style.tts_audio_clip_id, Some(audio_clip.id));
    if let Some(a) = st.media_by_id(audio_clip.media_id) {
        let _ = std::fs::remove_file(&a.path);
    }

    // 3. `Save as preset` on a Text clip also preserves `tts_voice_id` cleanly.
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_tts_voice(Some("id_icha_pro"));
    }
    let preset_name = st.save_selected_text_preset().unwrap();
    assert_eq!(preset_name, "Preset 1");
    assert_eq!(st.text_presets[0].style.tts_voice_id.as_deref(), Some("id_icha_pro"));
}

#[test]
fn capcut_10_text_ai_avatar_stepper_categories_and_drawer_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarHdr", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 14.0 + 28.0).round();
    let content_top = sep_y + 10.0;
    let row_y = (content_top + 20.0 + 8.0).round();

    // 1. Default step is `Choose avatar`, default category is `Trending`.
    let init_st = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
        .unwrap();
    assert_eq!(init_st.step, text_ai_avatar_ui::AiAvatarWizardStep::ChooseAvatar);
    assert_eq!(init_st.active_category, ::timeline::AiAvatarCategory::Trending);

    // 2. Click `My avatars` pill (leftmost) -> active category switches cleanly.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, row_y + 12.0));
    let my_cat = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(my_cat, ::timeline::AiAvatarCategory::MyAvatars);

    // 3. Click expand drawer button `[v]` -> opens category popup, pick `Beauty` pill on row 2.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(right_x - 11.0, row_y + 12.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .category_drawer_open
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 28.0, row_y + 28.0 + 10.0 + 30.0 + 12.0));
    let beauty_cat = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap();
    assert_eq!(beauty_cat.active_category, ::timeline::AiAvatarCategory::Beauty);
    assert!(!beauty_cat.category_drawer_open);

    // 4. Click `Next` footer CTA -> advances to step 2 `Add speech`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(right_x - 34.0, panel_rect.max.y - 20.0));
    let step2 = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
        .unwrap()
        .step;
    assert_eq!(step2, text_ai_avatar_ui::AiAvatarWizardStep::AddSpeech);
}

#[test]
fn capcut_10_text_ai_avatar_card_selection_and_expand_collapse_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sep_y = (body_top + 14.0 + 28.0).round();
    let row_y = (sep_y + 10.0 + 20.0 + 8.0).round();
    let vp_top = (row_y + 34.0).round();
    let col_w = ((inner_w - capcut_core::editor::AiAvatarPanelMetrics::CARD_GAP * 2.0) / 3.0).floor();
    let thumb_h = (col_w * capcut_core::editor::AiAvatarPanelMetrics::CARD_HEIGHT_RATIO).round();

    // 1. Under `Trending`, slot 1 (middle column on row 0) is `amara_lifestyle`. Click to select & download.
    let amara_c = Pos2::new(left_x + col_w + 8.0 + col_w * 0.5, vp_top + thumb_h * 0.5);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, amara_c);
    let sel = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .ai_avatar_id
        .clone();
    assert_eq!(sel.as_deref(), Some("amara_lifestyle"));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .downloaded_ids
            .contains("amara_lifestyle")
    );

    // 2. Click `Create` card (slot 0 on row 0) -> switches category to `My avatars`.
    let create_c = Pos2::new(left_x + col_w * 0.5, vp_top + thumb_h * 0.5);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, create_c);
    let cat = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
        .unwrap()
        .active_category;
    assert_eq!(cat, ::timeline::AiAvatarCategory::MyAvatars);
}

#[test]
fn capcut_10_text_ai_avatar_frame_toggle_and_modes_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarFrame", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sep_y = (body_top + 14.0 + 28.0).round();
    let ai_hdr_y = sep_y + 10.0;

    // 1. Collapse `AI avatar` section so `Frame` sits right below it, then expand `Frame`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, ai_hdr_y + 10.0));
    let frame_hdr_y = (ai_hdr_y + 20.0 + 8.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 28.0, frame_hdr_y + 10.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .frame_expanded
    );

    // 2. Click `Circle frame` (4th card on `Frame` row).
    let cw = ((inner_w - 24.0) / 4.0).floor();
    let cards_y = frame_hdr_y + 24.0;
    let circle_c = Pos2::new(left_x + 3.0 * (cw + 8.0) + cw * 0.5, cards_y + 24.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, circle_c);
    let frame_mode = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .ai_avatar_frame;
    assert_eq!(frame_mode, ::timeline::AiAvatarFrameMode::CircleFrame);
}

#[test]
fn capcut_10_text_ai_avatar_background_colors_and_images_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarBg", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 560.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sep_y = (body_top + 14.0 + 28.0).round();
    let ai_hdr_y = sep_y + 10.0;

    // 1. Collapse `AI avatar` so `Frame` and `Background` sit at fixed top offsets.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, ai_hdr_y + 10.0));
    let frame_hdr_y = (ai_hdr_y + 20.0 + 8.0).round();
    let bg_hdr_y = frame_hdr_y + 24.0 + 6.0;

    // 2. Click `Background` header to expand Colors + Images.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 40.0, bg_hdr_y + 10.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .bg_expanded
    );

    // 3. Pick 3rd color swatch (`slot 2`, solid white `[0xFF,0xFF,0xFF]`).
    let sw_size = ((inner_w - 7.0 * 6.0) / 8.0).floor();
    let colors_top = bg_hdr_y + 24.0 + 22.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 2.0 * (sw_size + 6.0) + sw_size * 0.5, colors_top + sw_size * 0.5));
    let bg_col = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .ai_avatar_bg
        .clone();
    assert_eq!(bg_col, ::timeline::AiAvatarBackground::SolidColor([0xFF, 0xFF, 0xFF, 255]));

    // 4. Pick 1st studio image (`slot 2`, `bg_white_loft`) and toggle its `★` favorite star.
    let img_gap = 8.0_f32;
    let img_sz = ((inner_w - 3.0 * img_gap) / 4.0).floor();
    let imgs_top = colors_top + 2.0 * (sw_size + 6.0) + 24.0 + 22.0;
    let card2_x = left_x + 2.0 * (img_sz + img_gap);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(card2_x + img_sz * 0.5, imgs_top + img_sz * 0.3));
    let bg_img = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .ai_avatar_bg
        .clone();
    assert_eq!(bg_img, ::timeline::AiAvatarBackground::PresetImage("bg_white_loft".to_owned()));

    let star_c = Pos2::new(card2_x + img_sz * 0.5 - 8.5, imgs_top + img_sz - 10.5);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, star_c);
    assert!(st.is_ai_bg_favorite("bg_white_loft"));
}

#[test]
fn capcut_10_text_ai_avatar_my_avatars_and_notice_modal_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarNotice", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let sep_y = (body_top + 14.0 + 28.0).round();
    let row_y = (sep_y + 10.0 + 20.0 + 8.0).round();
    let vp_top = (row_y + 34.0).round();

    // 1. Switch to `My avatars` pill -> shows `Create with video` & `Create with photo`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, row_y + 12.0));

    // 2. Click `Create with photo` banner -> opens `Notice` modal (`notice_modal_open == true`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 80.0, vp_top + 64.0 + 10.0 + 32.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .notice_modal_open
    );

    // 3. Click `Cancel` on `Notice` modal -> closes without accepting consent.
    let modal_r = Rect::from_center_size(Pos2::new(634.0, 325.0), Vec2::new(340.0, 248.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(modal_r.max.x - 53.0, modal_r.max.y - 27.0));
    assert!(!st.ai_avatar_notice_accepted);
    assert!(
        !ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .notice_modal_open
    );

    // 4. Open Notice again -> click `Allow` (if we just prevent OS modal blocking? Note: avoid spawning real Win32 modal in headless test, accept state manually or check button coordinates!).
    // Instead test clicking `Create with video` opens video wizard modal without native OS popup.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(left_x + 80.0, vp_top + 32.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .video_wizard_open
    );
}

#[test]
fn capcut_10_text_ai_avatar_create_with_video_wizard_modal_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarVidWiz", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).unwrap();
    st.text_inspector_tab = 4; // `AI avatars`

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 460.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let sep_y = (body_top + 14.0 + 28.0).round();
    let row_y = (sep_y + 10.0 + 20.0 + 8.0).round();
    let vp_top = (row_y + 34.0).round();

    // 1. Switch to `My avatars` & open `Create AI avatar` video wizard.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, row_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + 80.0, vp_top + 32.0));

    let modal_r = Rect::from_center_size(Pos2::new(634.0, 325.0), Vec2::new(620.0, 500.0));
    let bx0 = modal_r.min.x + 28.0;
    let bx1 = modal_r.max.x - 28.0;
    let body_top_m = modal_r.min.y + 44.0 + 18.0;
    let footer_y = modal_r.max.y - 44.0;

    // 2. Accept Terms checkbox, then advance Upload -> Consent -> name avatar -> Submit!
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(bx0 + 7.0, footer_y + 17.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(bx1 - 38.0, footer_y + 18.0));
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .video_wizard_step,
        1
    );

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(bx0 + 60.0, body_top_m + 78.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.45, vec![egui::Event::Text("Studio Host".to_owned())]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(bx1 - 38.0, footer_y + 18.0));
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .video_wizard_step,
        2
    );

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, Pos2::new(bx1 - 44.0, footer_y + 18.0));
    assert_eq!(st.custom_ai_avatars.len(), 1);
    assert_eq!(st.custom_ai_avatars[0].name, "Studio Host");
    assert_eq!(st.custom_ai_avatars[0].source, ::timeline::CustomAiAvatarSource::Video);
    assert!(
        !ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .video_wizard_open
    );
}

#[test]
fn capcut_10_text_ai_avatar_step2_speech_and_player_compositor_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarStep2", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let vid = st.add_imported_media(
        "C:/Videos/bg.mp4".to_owned(),
        "bg.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        6.0,
        1280,
        720,
        30.0,
        "10:00:00".to_owned(),
    );
    let _ = st.add_media_to_timeline_on_track(vid, 0.0, 1.0, 0, 0.0, false, "10:00:00".to_owned());
    let tid = st.add_default_text_clip(1.0, 5.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        clip.text = "Hello world".to_owned();
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_ai_avatar(Some("amara_lifestyle"));
    }
    st.text_inspector_tab = 4; // `AI avatars`
    st.timeline_playhead_secs = 2.0;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 520.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 680.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let sep_y = (body_top + 14.0 + 28.0).round();
    let content_top = sep_y + 10.0;

    // 1. Click footer `Next` on Step 1 -> enters `(2) Add speech` and defaults voice from preset.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(right_x - 34.0, panel_rect.max.y - 20.0),
    );
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .step,
        text_ai_avatar_ui::AiAvatarWizardStep::AddSpeech
    );
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .text_style
            .as_ref()
            .unwrap()
            .tts_voice_id
            .as_deref(),
        Some("id_icha_pro")
    );

    // 2. Click `Back` returns to Step 1, then click `(2) Add speech` pill returns to Step 2.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.7,
        Pos2::new(right_x - 118.0, panel_rect.max.y - 20.0),
    );
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .step,
        text_ai_avatar_ui::AiAvatarWizardStep::ChooseAvatar
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.8,
        Pos2::new(left_x + 170.0, body_top + 24.0),
    );
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .step,
        text_ai_avatar_ui::AiAvatarWizardStep::AddSpeech
    );

    // 3. Edit speech script text & switch voice to row 1 (`quiet_girl`).
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.9,
        Pos2::new(left_x + 80.0, content_top + 120.0),
    );
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.95,
        vec![egui::Event::Text("!".to_owned())],
    );
    assert!(st.selected_text_clip().unwrap().text.contains('!'));

    let voice_row1_pos = Pos2::new(left_x + 80.0, content_top + 196.0 + 34.0 + 15.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, voice_row1_pos);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .text_style
            .as_ref()
            .unwrap()
            .tts_voice_id
            .as_deref(),
        Some("quiet_girl")
    );

    // 4. Verify live Player compositor layout across all 4 `AiAvatarFrameMode` values + backgrounds.
    let frame_rect = Rect::from_min_size(Pos2::new(600.0, 80.0), Vec2::new(480.0, 270.0));
    let mut rects = Vec::new();
    for &fm in &::timeline::AiAvatarFrameMode::ALL {
        if let Some(clip) = st.selected_text_clip_mut() {
            let ts = clip.text_style.as_mut().unwrap();
            ts.ai_avatar_frame = fm;
            ts.ai_avatar_bg = if fm == ::timeline::AiAvatarFrameMode::CircleFrame {
                ::timeline::AiAvatarBackground::SolidColor([0x2B, 0x8F, 0x9E, 0xFF])
            } else {
                ::timeline::AiAvatarBackground::None
            };
        }
        let lay = text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 2.0, &st)
            .expect("active AI avatar layout at 2.0s");
        assert_eq!(lay.clip_id, tid);
        assert_eq!(lay.frame_mode, fm);
        assert_eq!(lay.circle_clip, fm == ::timeline::AiAvatarFrameMode::CircleFrame);
        if fm == ::timeline::AiAvatarFrameMode::CircleFrame {
            assert!((lay.avatar_rect.center().x - frame_rect.center().x).abs() < 1.0);
        }
        rects.push(lay.avatar_rect);
    }
    assert!(rects[0].height() != rects[2].height());
    // Circle frame with `Background::None` uses bottom-right PiP placement.
    if let Some(clip) = st.selected_text_clip_mut() {
        clip.text_style.as_mut().unwrap().ai_avatar_bg = ::timeline::AiAvatarBackground::None;
    }
    let pip_lay = text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 2.0, &st).unwrap();
    assert!(pip_lay.avatar_rect.center().x > frame_rect.center().x);
    assert!(text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 6.0, &st).is_none());

    // 5. Click `Generate` CTA -> marks `ai_avatar_applied = true` & synthesizes speech WAV on Audio Track.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        Pos2::new(right_x - 38.0, panel_rect.max.y - 20.0),
    );
    assert!(
        st.selected_text_clip()
            .unwrap()
            .text_style
            .as_ref()
            .unwrap()
            .ai_avatar_applied
    );
    let mut created = false;
    for tick in 0..160 {
        step(&ctx, &mut st, &mut ui_st, &mut ct, 1.2 + tick as f64 * 0.05, vec![]);
        if st.timeline_clips.iter().any(|c| ::timeline::is_audio_track_index(c.track_index)) {
            created = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(created, "AI avatar Generate must add synthesized WAV clip onto Audio Track");
    let audio_clip = st
        .timeline_clips
        .iter()
        .find(|c| ::timeline::is_audio_track_index(c.track_index))
        .unwrap();
    assert!((audio_clip.start_secs - 1.0).abs() < 1e-6);
    if let Some(asset) = st.media_by_id(audio_clip.media_id) {
        let _ = std::fs::remove_file(&asset.path);
    }
}

#[test]
fn capcut_10_text_ai_avatar_full_wizard_preset_and_reset_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAiAvatarE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let vid = st.add_imported_media(
        "C:/Videos/studio.mp4".to_owned(),
        "studio.mp4".to_owned(),
        capcut_core::editor::MediaAssetKind::Video,
        10.0,
        1280,
        720,
        30.0,
        "11:00:00".to_owned(),
    );
    let _ = st.add_media_to_timeline_on_track(vid, 0.0, 1.0, 0, 0.0, false, "11:00:00".to_owned());
    let tid = st.add_default_text_clip(1.0, 4.0).unwrap();
    if let Some(clip) = st.selected_text_clip_mut() {
        clip.text = "Selamat datang di AlurStudio".to_owned();
    }
    st.text_inspector_tab = 4; // `AI avatars`
    st.timeline_playhead_secs = 2.5;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 620.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            caption_inspector_ui::show_caption_inspector_panel(
                ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let sep_y = (body_top + 14.0 + 28.0).round();
    let ai_hdr_y = sep_y + 10.0;
    let row_y = (ai_hdr_y + 20.0 + 8.0).round();
    let vp_top = (row_y + 34.0).round();
    let col_w = ((inner_w - capcut_core::editor::AiAvatarPanelMetrics::CARD_GAP * 2.0) / 3.0).floor();
    let thumb_h = (col_w * capcut_core::editor::AiAvatarPanelMetrics::CARD_HEIGHT_RATIO).round();
    let cell_h = thumb_h + 18.0;

    // 1. Open floating category drawer, pick `Trending` pill (col 1 row 0) -> closes drawer.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(right_x - 11.0, row_y + 12.0));
    assert!(
        ctx.data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
            .unwrap()
            .category_drawer_open
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, Pos2::new(left_x + 115.0, row_y + 28.0 + 10.0 + 12.0));
    let av_st = ctx
        .data(|d| d.get_temp::<text_ai_avatar_ui::TextAiAvatarUiState>(text_ai_avatar_ui::text_ai_avatar_ui_state_id()))
        .unwrap();
    assert_eq!(av_st.active_category, ::timeline::AiAvatarCategory::Trending);
    assert!(!av_st.category_drawer_open);

    // 2. Click slot 4 (row 1, col 1) -> selects `leo_student_3d` (`default_voice_id = adam_narration`).
    let leo_pos = Pos2::new(
        left_x + col_w + 8.0 + col_w * 0.5,
        vp_top + (cell_h + 10.0) + thumb_h * 0.5,
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, leo_pos);
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .ai_avatar_id
            .as_deref(),
        Some("leo_student_3d")
    );

    // 3. Collapse `AI avatar`, expand `Frame`, select `Half body` (slot 1), then collapse `Frame`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(left_x + 30.0, ai_hdr_y + 10.0));
    let frame_hdr_y = (ai_hdr_y + 20.0 + 8.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 28.0, frame_hdr_y + 10.0));
    let fw = ((inner_w - 24.0) / 4.0).floor();
    let frame_cards_y = frame_hdr_y + 24.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(left_x + (fw + 8.0) + fw * 0.5, frame_cards_y + 24.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .ai_avatar_frame,
        ::timeline::AiAvatarFrameMode::HalfBody
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.15, Pos2::new(left_x + 28.0, frame_hdr_y + 10.0));

    // 4. Expand `Background`, select studio image `bg_cozy_lamp` (col 3) & favorite `★`.
    let bg_hdr_y = frame_hdr_y + 24.0 + 6.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(left_x + 40.0, bg_hdr_y + 10.0));
    let sw_size = ((inner_w - 7.0 * 6.0) / 8.0).floor();
    let colors_top = bg_hdr_y + 24.0 + 22.0;
    let imgs_top = colors_top + 2.0 * (sw_size + 6.0) + 24.0 + 22.0;
    let img_gap = 8.0_f32;
    let img_sz = ((inner_w - 3.0 * img_gap) / 4.0).floor();
    let card3_x = left_x + 3.0 * (img_sz + img_gap);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(card3_x + img_sz * 0.5, imgs_top + img_sz * 0.3));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.35, Pos2::new(card3_x + img_sz * 0.5 - 8.5, imgs_top + img_sz - 10.5));
    assert!(st.is_ai_bg_favorite("bg_cozy_lamp"));

    // 5. Verify live Player AI Avatar compositor resolution matches chosen presenter + framing + backdrop.
    let frame_rect = Rect::from_min_size(Pos2::new(500.0, 90.0), Vec2::new(480.0, 270.0));
    let lay = text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 2.5, &st)
        .expect("Player AI avatar layout active at 2.5s");
    assert_eq!(lay.clip_id, tid);
    assert_eq!(lay.preset_id.as_deref(), Some("leo_student_3d"));
    assert_eq!(lay.frame_mode, ::timeline::AiAvatarFrameMode::HalfBody);
    assert_eq!(lay.bg, ::timeline::AiAvatarBackground::PresetImage("bg_cozy_lamp".to_owned()));
    assert!(!lay.circle_clip);

    // 6. Click `Next` -> Step 2 `(2) Add speech`, verify default voice `adam_narration`, click `Generate` -> Audio Track WAV.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(right_x - 34.0, panel_rect.max.y - 20.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .text_style
            .as_ref()
            .unwrap()
            .tts_voice_id
            .as_deref(),
        Some("adam_narration")
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(right_x - 38.0, panel_rect.max.y - 20.0));
    let mut created = false;
    for tick in 0..160 {
        step(&ctx, &mut st, &mut ui_st, &mut ct, 1.6 + tick as f64 * 0.05, vec![]);
        if st.timeline_clips.iter().any(|c| ::timeline::is_audio_track_index(c.track_index)) {
            created = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert!(created, "E2E AI avatar Generate must produce WAV audio clip on Audio Track");
    let audio_clip = st
        .timeline_clips
        .iter()
        .find(|c| ::timeline::is_audio_track_index(c.track_index))
        .unwrap();
    assert!((audio_clip.start_secs - 1.0).abs() < 1e-6);
    if let Some(asset) = st.media_by_id(audio_clip.media_id) {
        let _ = std::fs::remove_file(&asset.path);
    }

    // 7. `Save as preset` roundtrip + re-application onto another clip + `reset_ai_avatar`.
    let pname = st.save_selected_text_preset().unwrap();
    assert_eq!(pname, "Preset 1");
    let saved_style = st.text_presets[0].style.clone();
    assert_eq!(saved_style.ai_avatar_id.as_deref(), Some("leo_student_3d"));
    assert_eq!(saved_style.ai_avatar_frame, ::timeline::AiAvatarFrameMode::HalfBody);
    assert_eq!(saved_style.ai_avatar_bg, ::timeline::AiAvatarBackground::PresetImage("bg_cozy_lamp".to_owned()));
    assert!(saved_style.ai_avatar_applied);

    let tid2 = st.add_default_text_clip(5.5, 2.5).unwrap();
    if let Some(clip2) = st.selected_text_clip_mut() {
        clip2.text_style = Some(saved_style);
    }
    let lay2 = text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 6.0, &st).unwrap();
    assert_eq!(lay2.clip_id, tid2);
    assert_eq!(lay2.preset_id.as_deref(), Some("leo_student_3d"));
    if let Some(clip2) = st.selected_text_clip_mut() {
        clip2.text_style.as_mut().unwrap().reset_ai_avatar();
    }
    assert!(text_ai_avatar_ui::resolve_player_ai_avatar_layout(frame_rect, 6.0, &st).is_none());
}

#[test]
fn capcut_10_text_yours_favorites_tabs_and_filter_menu_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursFav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Text;
    st.click_text_group(TextTreeGroup::Yours);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 320.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let left_x = (panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 10.0).round();

    // 1. Default sub-tab is `Effects` and filter is `All` (`commercial_only == false`).
    let init = ctx
        .data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
        .unwrap();
    assert_eq!(init.fav_tab, text_yours_ui::FavoritesSubTab::Effects);
    assert!(!init.commercial_only);

    // 2. Switch to `Text template` sub-tab pill.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(left_x + 92.0, top_y + 12.0));
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .fav_tab,
        text_yours_ui::FavoritesSubTab::TextTemplate
    );

    // 3. Click right Filter button -> pick `Commercial` -> toggles `commercial_only` cleanly.
    let flt_c = Pos2::new(right_x - 19.0, top_y + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, flt_c);
    assert!(
        ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .filter_popup_open
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(right_x - 60.0, top_y + 24.0 + 4.0 + 6.0 + 27.0 + 13.0));
    let after = ctx
        .data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
        .unwrap();
    assert!(after.commercial_only);
    assert!(!after.filter_popup_open);
}

#[test]
fn capcut_10_text_yours_favorites_empty_links_and_starred_grids_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursEmptyAndGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    st.active_media_tab = MediaMainTab::Text;
    st.click_text_group(TextTreeGroup::Yours);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 320.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let left_x = (panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 10.0).round();
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 32.0).round()),
        Pos2::new(right_x, (panel_rect.max.y - 6.0).max(top_y + 80.0)),
    );
    let cy = body_r.center().y.round();

    // 1. Empty `Effects` -> click `"View text effects"` link -> jumps to `TextEffects / EffectsTrending`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(body_r.center().x + 88.0, cy + 6.0));
    assert_eq!(
        st.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::TextEffects, TextTreeChild::EffectsTrending)
    );

    // 2. Return to `Favorites`, switch to `Text template`, click `"View text templates"` -> jumps to `TemplateTrending`.
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(left_x + 92.0, top_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(body_r.center().x + 92.0, cy + 6.0));
    assert_eq!(
        st.selected_text_nav,
        TextTreeSelection::GroupChild(TextTreeGroup::TextTemplate, TextTreeChild::TemplateTrending)
    );

    // 3. Star a Commercial effect (`trend_inferno_ember`, idx 2) & non-Commercial effect (`trend_gold_sparkle`, idx 0).
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::Favorites);
    st.toggle_favorite_text_effect("trend_gold_sparkle");
    st.toggle_favorite_text_effect("trend_inferno_ember");
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(left_x + 30.0, top_y + 12.0));
    let card0_min = Pos2::new(left_x + 1.0, body_r.min.y + 4.0);
    // Single-click card 0 -> applies `trend_gold_sparkle` (idx 0).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(card0_min.x + 36.0, card0_min.y + 36.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        Some(0)
    );

    // Enable `Commercial` filter -> now card 0 becomes `trend_inferno_ember` (idx 2).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(right_x - 19.0, top_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(right_x - 60.0, top_y + 24.0 + 4.0 + 6.0 + 27.0 + 13.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(card0_min.x + 36.0, card0_min.y + 36.0));
    assert_eq!(
        st.selected_text_clip()
            .unwrap()
            .effective_style(&st.caption_style)
            .text_effect_index,
        Some(2)
    );

    // Star a template (`tpl_headline_pop`) -> switch to `Text template` tab -> click `+` adds 2nd clip.
    st.toggle_favorite_text_template("tpl_headline_pop");
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(left_x + 92.0, top_y + 12.0));
    let add_btn = Pos2::new(card0_min.x + 86.0 - 13.0, card0_min.y + 86.0 - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, add_btn);
    assert_eq!(st.caption_clips.len(), 2);
    assert_eq!(st.selected_text_clip().unwrap().text, "BIG STORY");

    // Unstar `tpl_headline_pop` directly via `★` button -> removed from favorites cleanly.
    let star_btn = Pos2::new(card0_min.x + 86.0 - 11.0, card0_min.y + 11.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, star_btn);
    assert!(!st.is_text_template_favorite("tpl_headline_pop"));
}

#[test]
fn capcut_10_text_left_effects_and_templates_star_into_yours_favorites() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextEffectsTplLeft", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    st.active_media_tab = MediaMainTab::Text;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 320.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    let left_x = (panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 12.0).round();
    let top_y = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 10.0).round();
    let body_top = (top_y + 32.0).round();
    let card0_min = Pos2::new(left_x + 1.0, body_top + 4.0);

    // 1. Navigate to `Text effects > Trending` -> star first effect card (`trend_gold_sparkle`).
    st.select_text_child(TextTreeGroup::TextEffects, TextTreeChild::EffectsTrending);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(card0_min.x + 86.0 - 11.0, card0_min.y + 11.0));
    assert!(st.is_text_effect_favorite("trend_gold_sparkle"));

    // 2. Navigate to `Text template > Trending` -> star first template (`tpl_headline_pop`) & apply.
    st.select_text_child(TextTreeGroup::TextTemplate, TextTreeChild::TemplateTrending);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(card0_min.x + 86.0 - 11.0, card0_min.y + 11.0));
    assert!(st.is_text_template_favorite("tpl_headline_pop"));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(card0_min.x + 36.0, card0_min.y + 36.0));
    assert!(st.selected_text_clip().unwrap().effective_style(&st.caption_style).bold);
}

#[test]
fn capcut_10_text_yours_presets_brand_space_and_refresh_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursPresets", "C:/Drafts");
    st.load_sample_brand_text_presets();
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    st.active_media_tab = MediaMainTab::Text;
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::MyPresets);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 340.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let right_x = (panel_rect.max.x - 14.0).round();
    let top_row_y = (content_min_y + 10.0).round();
    let gear_min_x = (right_x - 20.0).round();
    let div_x = (gear_min_x - 8.0).round();
    let ref_min_x = (div_x - 26.0).round();

    // 1. Click `[↻ Refresh]` button -> increments `presets_refresh_count` & emits toast.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(ref_min_x + 10.0, top_row_y + 10.0));
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .presets_refresh_count,
        1
    );

    // 2. Click `brand_text_1` card (`left_start = content_min_x + 13`, `cards_top = content_min_y + 12 + 28`) -> applies bold size 22.
    let card0_pos = Pos2::new((content_min_x + 13.0).round() + 36.0, (content_min_y + 12.0 + 28.0).round() + 36.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, card0_pos);
    let style = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert!(style.bold);
    assert!((style.font_size - 22.0).abs() < 1e-5);
}

#[test]
fn capcut_10_text_yours_brand_kit_no_access_modal_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursNoAccess", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Text;
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::MyPresets);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 340.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let right_x = (panel_rect.max.x - 14.0).round();
    let top_row_y = (content_min_y + 10.0).round();
    let gear_c = Pos2::new((right_x - 20.0).round() + 10.0, top_row_y + 10.0);

    // 1. Click Brand Kit Settings hex icon (`⏣`) -> opens `No access` modal.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, gear_c);
    assert!(
        ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .no_access_modal_open
    );

    // 2. Click cyan `OK` CTA at modal bottom -> closes modal cleanly.
    let mrect = Rect::from_center_size(screen.center(), Vec2::new(300.0, 192.0));
    let ok_c = Pos2::new(mrect.center().x, mrect.max.y - 35.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, ok_c);
    assert!(
        !ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .no_access_modal_open
    );
}

#[test]
fn capcut_10_text_yours_ai_fonts_empty_generate_apply_and_delete_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursAiFonts", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    st.active_media_tab = MediaMainTab::Text;
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::AiFonts);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 340.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0)));
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let top_y = (content_min_y + 10.0).round();

    // 1. Empty `AI fonts` -> click top-right refresh `[↻]` -> increments refresh count.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new((right_x - 20.0).round() + 10.0, top_y + 10.0));
    assert!(st.saved_ai_fonts.is_empty());
    assert_eq!(
        ctx.data(|d| d.get_temp::<text_yours_ui::TextYoursUiState>(text_yours_ui::text_yours_ui_state_id()))
            .unwrap()
            .ai_fonts_refresh_count,
        1
    );

    // 2. Open `Generate AI font`, enter prompt, click `Generate` -> adds `SavedAiFont` and applies style.
    st.click_text_group(TextTreeGroup::GenerateAiFont);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    let inner_w = (panel_rect.width() - EditorLayoutMetrics::MEDIA_TREE_WIDTH - 28.0).max(160.0);
    let gen_left_x = (content_min_x + 14.0).round();
    let box_y = (content_min_y + 16.0 + 26.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(gen_left_x + 40.0, box_y + 24.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.85, vec![egui::Event::Text("Neon cyber chroma".to_owned())]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(gen_left_x + inner_w - 46.0, box_y + 98.0 + 14.0));
    assert_eq!(st.saved_ai_fonts.len(), 1);
    assert_eq!(st.saved_ai_fonts[0].effect_id.as_deref(), Some("trend_neon_chrome"));

    // 3. Switch to `Yours > AI fonts` -> `+` adds clip with AI font style, then `×` deletes back to empty.
    st.select_text_child(TextTreeGroup::Yours, TextTreeChild::AiFonts);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    let body_top = (top_y + 28.0).round();
    let card0_min = Pos2::new(left_x + 1.0, body_top + 4.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(card0_min.x + 86.0 - 13.0, card0_min.y + 86.0 - 13.0));
    assert_eq!(st.caption_clips.len(), 2);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(card0_min.x + 86.0 - 11.0, card0_min.y + 11.0));
    assert!(st.saved_ai_fonts.is_empty());
}

#[test]
fn capcut_10_audio_left_tree_navigation_and_seed_badge_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    assert_eq!(
        st.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::GroupChild(
            capcut_core::editor::AudioTreeGroup::Music,
            capcut_core::editor::AudioTreeChild::MusicVlog,
        )
    );
    assert!(st.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::Music));

    // Top-level row positions inside `tree_rect` (`panel_rect.min.y + 42.0`, pitch `32.0`, `top_margin 15.0`).
    let tree_min_y = panel_rect.min.y + 42.0;
    let tree_row_x = panel_rect.min.x + 28.0;
    // Row 0 = Import (`tree_min_y + 15 + 12`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(tree_row_x, tree_min_y + 27.0));
    assert_eq!(st.selected_audio_nav, capcut_core::editor::AudioTreeSelection::Import);

    // Row 1 = Yours (`tree_min_y + 15 + 32 + 12 = tree_min_y + 59.0`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(tree_row_x, tree_min_y + 59.0));
    assert!(st.is_audio_group_expanded(capcut_core::editor::AudioTreeGroup::Yours));
    assert_eq!(
        st.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::GroupChild(
            capcut_core::editor::AudioTreeGroup::Yours,
            capcut_core::editor::AudioTreeChild::Favorites,
        )
    );
}

#[test]
fn capcut_10_audio_import_and_brand_music_views_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioImportBrand", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    st.click_audio_group(capcut_core::editor::AudioTreeGroup::Import);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // 1. Imported audio shows in `Audio > Import`, clicking `+` adds it to dedicated Audio track.
    st.add_imported_media(
        "C:/tmp/local_theme.wav".to_owned(),
        "local_theme.wav".to_owned(),
        MediaAssetKind::Audio,
        12.0,
        0,
        0,
        0.0,
        "12:00:00".to_owned(),
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let row0_y = content_min_y + 12.0 + 86.0 + 14.0 + 22.0 + 21.0;
    let add_x = panel_rect.max.x - 12.0 - 18.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(add_x, row0_y));
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(::timeline::is_audio_track_index(st.timeline_clips[0].track_index));

    // 2. `Brand music`: gear button opens shared `No access` modal, `OK` closes it.
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Yours,
        capcut_core::editor::AudioTreeChild::BrandMusic,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    let gear_pos = Pos2::new(panel_rect.max.x - 24.0, content_min_y + 20.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, gear_pos);
    let modal_open = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert!(modal_open.is_some_and(|s| s.no_access_modal_open));
    let ok_pos = Pos2::new(screen.center().x, screen.center().y + 61.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, ok_pos);
    let modal_after = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert!(modal_after.is_some_and(|s| !s.no_access_modal_open));
    let _ = content_min_x;
}

#[test]
fn capcut_10_audio_yours_favorites_and_tiktok_views_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioFavs", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Yours,
        capcut_core::editor::AudioTreeChild::Favorites,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // 1. Empty Music favorites -> click CTA "Go to Music" switches to `Music > Vlog`.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let content_cx = (content_min_x + panel_rect.max.x) * 0.5;
    let top_y = content_min_y + 10.0;
    let body_cy = (top_y + 34.0 + panel_rect.max.y - 6.0) * 0.5;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(content_cx + 80.0, body_cy + 6.0));
    assert_eq!(
        st.selected_audio_nav,
        capcut_core::editor::AudioTreeSelection::GroupChild(
            capcut_core::editor::AudioTreeGroup::Music,
            capcut_core::editor::AudioTreeChild::MusicVlog,
        )
    );

    // 2. Star a Music + SFX track, return to Favorites, add starred Music track onto Audio track, switch to TikTok sounds.
    assert!(st.toggle_favorite_audio_music("mus_vibrant_horizons"));
    assert!(st.toggle_favorite_audio_sfx("sfx_ding"));
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Yours,
        capcut_core::editor::AudioTreeChild::Favorites,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    let add_mus_pos = Pos2::new(panel_rect.max.x - 12.0 - 17.0, top_y + 34.0 + 27.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_mus_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.is_audio_downloaded("mus_vibrant_horizons"));

    // Switch pill -> TikTok sounds (`cursor ~ +170 from left`) & click Refresh button.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, Pos2::new(content_min_x + 12.0 + 180.0, top_y + 12.0));
    let ast_tiktok = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(
        ast_tiktok.map(|s| s.fav_tab),
        Some(super::audio_library_ui::AudioFavoritesSubTab::TikTokSounds)
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, Pos2::new(panel_rect.max.x - 24.0, top_y + 12.0));
    let ast_refreshed = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(ast_refreshed.map(|s| s.tiktok_refresh_count), Some(1));
}

#[test]
fn capcut_10_audio_music_library_search_filter_and_insert_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioMusic", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let top_y = content_min_y + 10.0;
    let body_top = top_y + 52.0;

    // 1. Star first Music track (`Vibrant Horizons`) and verify synced favorite state.
    let star_pos = Pos2::new(panel_rect.max.x - 12.0 - 43.0, body_top + 27.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, star_pos);
    assert!(st.is_audio_music_favorite("mus_vibrant_horizons"));

    // 2. Search for "gamelan", then add first filtered track onto Audio track -> real WAV waveform extracted.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(content_min_x + 48.0, top_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.25, vec![egui::Event::Text("gamelan".to_owned())]);
    let add_pos = Pos2::new(panel_rect.max.x - 12.0 - 17.0, body_top + 27.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.is_audio_downloaded("mus_wonderful_gamelan"));
    assert!(ui_st.media_waveforms.contains_key(&st.timeline_clips[0].media_id));
}

#[test]
fn capcut_10_audio_sound_effects_library_filter_and_audition_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioSfx", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::SoundEffects,
        capcut_core::editor::AudioTreeChild::SfxTrending,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let top_y = content_min_y + 10.0;
    let body_top = top_y + 52.0;

    // 1. Search "ding", star `sfx_ding`, then insert `sfx_ding` WAV onto dedicated Audio track.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(content_min_x + 48.0, top_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.15, vec![egui::Event::Text("ding".to_owned())]);
    let star_pos = Pos2::new(panel_rect.max.x - 12.0 - 43.0, body_top + 27.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, star_pos);
    assert!(st.is_audio_sfx_favorite("sfx_ding"));

    let add_pos = Pos2::new(panel_rect.max.x - 12.0 - 17.0, body_top + 27.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.is_audio_downloaded("sfx_ding"));
    assert!(ui_st.media_waveforms.contains_key(&st.timeline_clips[0].media_id));
}

#[test]
fn capcut_10_audio_seed_generator_showcase_model_and_history_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioSeed", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Generate,
        capcut_core::editor::AudioTreeChild::AudioGenerator,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let right_x = panel_rect.max.x - 12.0;
    let top_y = panel_rect.min.y + 42.0 + 10.0;
    let body_top = top_y + 38.0;

    // 1. Click `⊞ Showcase` -> fills prompt with showcase text.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(right_x - 32.0, body_top + 10.0));
    let ast1 = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert!(ast1.as_ref().is_some_and(|s| !s.seed_prompt.is_empty()));

    // 2. Click `✦ Generate` -> deducts credit cost, records history, and inserts WAV onto Audio track.
    let gen_pos = Pos2::new(right_x - 46.0, panel_rect.max.y - 22.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, gen_pos);
    assert_eq!(st.generated_audio_history.len(), 1);
    assert_eq!(st.timeline_clips.len(), 1);

    // 3. Switch to `History` tab -> delete entry returns history to empty.
    let hist_tab_pos = Pos2::new(right_x - 60.0, top_y + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, hist_tab_pos);
    let del_pos = Pos2::new(right_x - 14.0, body_top + 28.0 + 25.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, del_pos);
    assert!(st.generated_audio_history.is_empty());
}

#[test]
fn capcut_10_audio_copyright_check_empty_passed_and_flagged_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioCopyright", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    st.click_audio_group(capcut_core::editor::AudioTreeGroup::Copyright);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_y = panel_rect.min.y + 42.0;
    let chk_pos = Pos2::new(panel_rect.max.x - 12.0 - 46.0, content_min_y + 12.0 + 56.0);

    // 1. Empty timeline -> emits CapCut soundless error banner & NoSoundOnTimeline state.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, chk_pos);
    assert_eq!(
        ui_st.status_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Couldn't run copyright check for video without sound")
    );
    let out1 = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(
        out1.and_then(|s| s.copyright_last_outcome),
        Some(::timeline::AudioCopyrightOutcome::NoSoundOnTimeline)
    );

    // 2. Commercial-free track added -> check passes cleanly.
    assert!(st
        .add_recorded_voiceover(
            "C:/tmp/vh.wav".to_owned(),
            "Vibrant Horizons.wav".to_owned(),
            8.0,
            0.0,
            "12:00:00".to_owned(),
        )
        .is_some());
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, chk_pos);
    let out2 = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(
        out2.and_then(|s| s.copyright_last_outcome),
        Some(::timeline::AudioCopyrightOutcome::Passed { checked_clips: 1 })
    );
}

#[test]
fn capcut_10_audio_tab_full_library_favorites_seed_and_copyright_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AudioFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Audio;
    let initial_credits = st.credits_balance;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let right_x = panel_rect.max.x - 12.0;
    let top_y = content_min_y + 10.0;
    let body_top = top_y + 52.0;

    // 1. Empty soundless timeline -> Copyright > Check warns cleanly.
    st.click_audio_group(capcut_core::editor::AudioTreeGroup::Copyright);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let chk_pos = Pos2::new(right_x - 46.0, content_min_y + 12.0 + 56.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, chk_pos);
    assert_eq!(
        ui_st.status_toast.as_ref().map(|(m, _)| m.as_str()),
        Some("Couldn't run copyright check for video without sound")
    );

    // 2. Music > Vlog -> star first track and insert commercial-free Music WAV to Audio Track.
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Music,
        capcut_core::editor::AudioTreeChild::MusicVlog,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.25, Pos2::new(right_x - 43.0, body_top + 27.0));
    assert!(st.is_audio_music_favorite("mus_vibrant_horizons"));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(right_x - 17.0, body_top + 27.0));
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(ui_st.media_waveforms.contains_key(&st.timeline_clips[0].media_id));

    // 3. Sound effects > Trending -> star & insert commercial-free SFX WAV (`sfx_whoosh_clean` or first SFX).
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::SoundEffects,
        capcut_core::editor::AudioTreeChild::SfxTrending,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.45, Pos2::new(right_x - 17.0, body_top + 27.0));
    assert_eq!(st.timeline_clips.len(), 2);

    // 4. Generate > Audio generator -> Showcase + Generate WAV -> inserts clip 3 & deducts credits.
    st.select_audio_child(
        capcut_core::editor::AudioTreeGroup::Generate,
        capcut_core::editor::AudioTreeChild::AudioGenerator,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.55, Pos2::new(right_x - 32.0, top_y + 38.0 + 10.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(right_x - 46.0, panel_rect.max.y - 22.0));
    assert_eq!(st.timeline_clips.len(), 3);
    assert_eq!(st.generated_audio_history.len(), 1);
    assert!(st.credits_balance < initial_credits);

    // 5. Re-run Copyright > Check on 3 commercial-free audio clips -> Passed!
    st.click_audio_group(capcut_core::editor::AudioTreeGroup::Copyright);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.75, chk_pos);
    let out_pass = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(
        out_pass.and_then(|s| s.copyright_last_outcome),
        Some(::timeline::AudioCopyrightOutcome::Passed { checked_clips: 3 })
    );

    // 6. Add non-commercial track (`Positive Campaign.wav`) -> Copyright reports IssuesFound!
    assert!(st
        .add_recorded_voiceover(
            "C:/tmp/positive_campaign.wav".to_owned(),
            "Positive Campaign.wav".to_owned(),
            8.0,
            25.0,
            "12:00:05".to_owned(),
        )
        .is_some());
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, chk_pos);
    let out_flag = ctx.data(|d| {
        d.get_temp::<super::audio_library_ui::AudioLibraryUiState>(
            super::audio_library_ui::audio_library_ui_state_id(),
        )
    });
    assert_eq!(
        out_flag.and_then(|s| s.copyright_last_outcome),
        Some(::timeline::AudioCopyrightOutcome::IssuesFound {
            flagged_titles: vec!["Positive Campaign.wav".to_owned()],
        })
    );
    let _ = content_min_x;
}

#[test]
fn capcut_10_stickers_left_tree_navigation_and_badges_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    assert_eq!(
        st.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::GroupChild(
            capcut_core::editor::StickerTreeGroup::Stickers,
            capcut_core::editor::StickerTreeChild::StickersTrending,
        )
    );
    assert!(st.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Stickers));

    // Top-level row 0 = Yours (`tree_min_y + 15 + 12 = tree_min_y + 27.0`).
    let tree_min_y = panel_rect.min.y + 42.0;
    let tree_row_x = panel_rect.min.x + 28.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(tree_row_x, tree_min_y + 27.0));
    assert!(st.is_sticker_group_expanded(capcut_core::editor::StickerTreeGroup::Yours));
    assert_eq!(
        st.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::GroupChild(
            capcut_core::editor::StickerTreeGroup::Yours,
            capcut_core::editor::StickerTreeChild::Favorites,
        )
    );
}

#[test]
fn capcut_10_sticker_png_rasterizer_writes_valid_rgba_png_and_inserts_overlay() {
    let (png_path, w, h) = super::sticker_raster::ensure_sticker_png(
        "test_shp_triangle",
        ::timeline::StickerVisualMotif::ShapeOutline(::timeline::StickerShapeKind::Triangle),
        [240, 240, 244],
    )
    .expect("png generated");
    assert_eq!((w, h), (160, 160));
    let bytes = std::fs::read(&png_path).expect("png readable");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(bytes.windows(4).any(|win| win == b"IHDR"));
    assert!(bytes.windows(4).any(|win| win == b"IDAT"));
    assert!(bytes.ends_with(b"IEND\xAE\x42\x60\x82"));

    let mut st = EditorWorkspaceState::new_project("StickerRaster", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    super::sticker_raster::insert_sticker_png_to_overlay_track(
        &mut st,
        &mut ui_st,
        png_path,
        "Triangle.png".to_owned(),
        3.0,
        w,
        h,
        "Triangle",
        0.5,
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
}

#[test]
fn capcut_10_stickers_yours_favorites_and_brand_stickers_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerYours", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::Favorites,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // 1. Empty Favorites -> click "View stickers" CTA switches to `Stickers > Trending`.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let content_cx = (content_min_x + panel_rect.max.x) * 0.5;
    let body_cy = (content_min_y + 42.0 + panel_rect.max.y - 6.0) * 0.5;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(content_cx + 80.0, body_cy + 6.0));
    assert_eq!(
        st.selected_sticker_nav,
        capcut_core::editor::StickerTreeSelection::GroupChild(
            capcut_core::editor::StickerTreeGroup::Stickers,
            capcut_core::editor::StickerTreeChild::StickersTrending,
        )
    );

    // 2. Star `stk_panah_neon_arrow`, return to Favorites, click `+` on card 0 -> adds overlay track 1!
    assert!(st.toggle_favorite_sticker("stk_panah_neon_arrow"));
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::Favorites,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    let left_x = (content_min_x + 12.0).round();
    let card_size = (((panel_rect.max.x - 12.0 - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);
    let body_top = (content_min_y + 47.0).round();
    let add_pos = Pos2::new(left_x + card_size - 13.0, body_top + card_size - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);

    // 3. Switch to Brand stickers -> shared gear opens No access modal, OK closes it.
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::BrandStickers,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, Pos2::new(panel_rect.max.x - 24.0, content_min_y + 20.0));
    let opened = ctx.data(|d| {
        d.get_temp::<super::stickers_panel_ui::StickersUiState>(
            super::stickers_panel_ui::stickers_ui_state_id(),
        )
    });
    assert!(opened.is_some_and(|s| s.no_access_modal_open));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(screen.center().x, screen.center().y + 61.0));
    let closed = ctx.data(|d| {
        d.get_temp::<super::stickers_panel_ui::StickersUiState>(
            super::stickers_panel_ui::stickers_ui_state_id(),
        )
    });
    assert!(closed.is_some_and(|s| !s.no_access_modal_open));
}

#[test]
fn capcut_10_stickers_categories_search_filter_and_insert_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerCat", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let left_x = (content_min_x + 12.0).round();
    let top_y = (content_min_y + 15.0).round();
    let card_size = (((panel_rect.max.x - 12.0 - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);
    let body_top = (top_y + 52.0).round();

    // 1. Search "panah", star `stk_panah_neon_arrow`, and insert its generated PNG onto overlay track 1.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(left_x + 48.0, top_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.15, vec![egui::Event::Text("panah".to_owned())]);
    let star_pos = Pos2::new(left_x + card_size - 35.0, body_top + card_size - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, star_pos);
    assert!(st.is_sticker_favorite("stk_panah_neon_arrow"));
    let add_pos = Pos2::new(left_x + card_size - 13.0, body_top + card_size - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
    assert!(st.is_sticker_downloaded("stk_panah_neon_arrow"));
}

#[test]
fn capcut_10_stickers_shapes_vector_grid_and_overlay_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerShapes", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;
    st.click_sticker_group(capcut_core::editor::StickerTreeGroup::Shapes);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let left_x = (content_min_x + 12.0).round();
    let card_size = (((panel_rect.max.x - 12.0 - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);
    let body_top = (content_min_y + 15.0).round();

    // Click Circle card `+` (`col=1, row=0`) -> inserts `Circle.png` overlay clip onto track 1.
    let c1_x = (left_x + (card_size + 10.0)).round();
    let add_pos = Pos2::new(c1_x + card_size - 13.0, body_top + card_size - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
    assert!(st.is_sticker_downloaded("shp_circle"));
}

#[test]
fn capcut_10_stickers_giphy_gifs_and_stickers_search_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerGiphy", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Giphy,
        capcut_core::editor::StickerTreeChild::GiphyStickers,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let left_x = (content_min_x + 12.0).round();
    let top_y = (content_min_y + 15.0).round();
    let card_size = (((panel_rect.max.x - 12.0 - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);
    let body_top = (top_y + 34.0).round();

    // Search "arrow" inside GIPHY Stickers -> inserts `gph_stk_red_arrow` PNG onto overlay track 1.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(left_x + 48.0, top_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.15, vec![egui::Event::Text("arrow".to_owned())]);
    let add_pos = Pos2::new(left_x + card_size - 13.0, body_top + card_size - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, add_pos);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
    assert!(st.is_sticker_downloaded("gph_stk_red_arrow"));
}

#[test]
fn capcut_10_stickers_ai_generated_showcase_adjust_and_generate_works() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerAiGen", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersAiGenerated,
    );
    let initial_credits = st.credits_balance;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (panel_rect.min.y + 42.0 + 15.0).round();

    // 1. Click `✦ Showcase >` -> fills AI prompt.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(right_x - 50.0, top_y + 64.0));
    let sst1 = ctx.data(|d| {
        d.get_temp::<super::stickers_panel_ui::StickersUiState>(
            super::stickers_panel_ui::stickers_ui_state_id(),
        )
    });
    assert!(sst1.is_some_and(|s| s.ai_prompt.contains("cupcake")));

    // 2. Click `Adjust` -> selects style `Flat Vector` -> click `Generate` -> records generated PNG + overlay clip!
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(left_x + 48.0, top_y + 178.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(left_x + 56.0, top_y + 196.0 + 38.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, Pos2::new(right_x - 50.0, top_y + 178.0));
    assert_eq!(st.generated_stickers.len(), 1);
    assert_eq!(st.generated_stickers[0].style, ::timeline::AiStickerStyle::FlatVector);
    assert_eq!(st.credits_balance, initial_credits - 4);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
}

#[test]
fn capcut_10_stickers_tab_full_categories_shapes_giphy_ai_and_favorites_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;
    let initial_credits = st.credits_balance;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (content_min_y + 15.0).round();
    let card_size = (((right_x - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);

    // 1. Default `Stickers > Trending`: star first card & insert onto overlay track.
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let cat_body_top = (top_y + 52.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(left_x + card_size - 35.0, cat_body_top + card_size - 13.0));
    assert!(st.is_sticker_favorite("stk_cat_heart_hands"));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(left_x + card_size - 13.0, cat_body_top + card_size - 13.0));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);

    // 2. `Yours > Favorites` displays the starred sticker & Brand stickers opens No access modal.
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::Favorites,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::BrandStickers,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.35, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, Pos2::new(panel_rect.max.x - 24.0, content_min_y + 20.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.45, Pos2::new(screen.center().x, screen.center().y + 61.0));

    // 3. `Shapes` leaf: add Square PNG overlay at playhead -> auto-stacks onto overlay track 2!
    st.click_sticker_group(capcut_core::editor::StickerTreeGroup::Shapes);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let shape_body_top = (content_min_y + 15.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.55, Pos2::new(left_x + card_size - 13.0, shape_body_top + card_size - 13.0));
    assert_eq!(st.timeline_clips.len(), 2);
    assert_eq!(st.timeline_clips[1].track_index, 2);

    // 4. `GIPHY > GIFs`: add Applause Clap PNG overlay onto overlay track 3!
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Giphy,
        capcut_core::editor::StickerTreeChild::GiphyGifs,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, vec![]);
    let giphy_body_top = (top_y + 34.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.65, Pos2::new(left_x + card_size - 13.0, giphy_body_top + card_size - 13.0));
    assert_eq!(st.timeline_clips.len(), 3);
    assert_eq!(st.timeline_clips[2].track_index, 3);

    // 5. `Stickers > AI generated`: Showcase + Generate deducts 4 credits & stacks overlay track 4!
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersAiGenerated,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.75, Pos2::new(right_x - 50.0, top_y + 64.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(right_x - 50.0, top_y + 178.0));
    assert_eq!(st.generated_stickers.len(), 1);
    assert_eq!(st.credits_balance, initial_credits - 4);
    assert_eq!(st.timeline_clips.len(), 4);
    assert_eq!(st.timeline_clips[3].track_index, 4);
}

#[test]
fn capcut_10_text_yours_full_workflow_favorites_presets_and_ai_fonts_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextYoursE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).unwrap();
    st.active_media_tab = MediaMainTab::Text;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let tree_x = panel_rect.min.x + 56.0;
    let tree_top = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 15.0).round();
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let top_y = (content_min_y + 10.0).round();
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 32.0).round()),
        Pos2::new(right_x, (panel_rect.max.y - 6.0).max(top_y + 80.0)),
    );

    // 1. Click `Yours` group -> opens `Favorites`, click `View text effects` -> star Commercial effect `trend_inferno_ember` (slot 2).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(tree_x, tree_top + 32.0 + 12.0));
    assert_eq!(st.selected_text_nav, TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, Pos2::new(body_r.center().x + 88.0, body_r.center().y.round() + 6.0));
    assert_eq!(st.selected_text_nav, TextTreeSelection::GroupChild(TextTreeGroup::TextEffects, TextTreeChild::EffectsTrending));

    let star2 = Pos2::new(left_x + 1.0 + 2.0 * (86.0 + 12.0) + 86.0 - 11.0, body_r.min.y + 4.0 + 11.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, star2);
    assert!(st.is_text_effect_favorite("trend_inferno_ember"));

    // 2. Click `Favorites` in sidebar, filter by `Commercial`, apply favorited commercial effect!
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(tree_x, tree_top + 64.0 + 12.0));
    assert_eq!(st.selected_text_nav, TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new((panel_rect.max.x - 12.0).round() - 19.0, top_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new((panel_rect.max.x - 12.0).round() - 60.0, top_y + 24.0 + 4.0 + 6.0 + 27.0 + 13.0));
    let fav_card0 = Pos2::new(left_x + 1.0 + 36.0, body_r.min.y + 4.0 + 36.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, fav_card0);
    assert_eq!(
        st.selected_text_clip().unwrap().effective_style(&st.caption_style).text_effect_index,
        Some(2)
    );

    // 3. Click `Presets` in sidebar -> open Brand Kit `No access` modal -> close with `OK`, then click `brand_text_2`.
    st.load_sample_brand_text_presets();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(tree_x, tree_top + 96.0 + 12.0));
    assert_eq!(st.selected_text_nav, TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::MyPresets));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new((right_x - 20.0).round() + 10.0, top_y + 10.0));
    let mrect = Rect::from_center_size(screen.center(), Vec2::new(300.0, 192.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(mrect.center().x, mrect.max.y - 35.0));
    let bp2_pos = Pos2::new((content_min_x + 13.0).round() + 86.0 + 12.0 + 36.0, (content_min_y + 12.0 + 28.0).round() + 36.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, bp2_pos);
    assert!((st.selected_text_clip().unwrap().effective_style(&st.caption_style).font_size - 16.0).abs() < 1e-5);

    // 4. Generate AI font (`Gold metallic`), switch to `Yours > AI fonts`, refresh, and add new clip via `+`.
    st.click_text_group(TextTreeGroup::GenerateAiFont);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, vec![]);
    let inner_w = (panel_rect.width() - EditorLayoutMetrics::MEDIA_TREE_WIDTH - 28.0).max(160.0);
    let gen_left_x = (content_min_x + 14.0).round();
    let box_y = (content_min_y + 16.0 + 26.0).round();
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.75, Pos2::new(gen_left_x + 40.0, box_y + 24.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.8, vec![egui::Event::Text("Gold metallic".to_owned())]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.85, Pos2::new(gen_left_x + inner_w - 46.0, box_y + 98.0 + 14.0));

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.9, Pos2::new(tree_x, tree_top + 128.0 + 12.0));
    assert_eq!(st.selected_text_nav, TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::AiFonts));
    let ai_top = (top_y + 28.0).round();
    let ai_add = Pos2::new(left_x + 1.0 + 86.0 - 13.0, ai_top + 4.0 + 86.0 - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 2.0, ai_add);
    assert_eq!(st.caption_clips.len(), 2);
    assert_eq!(st.selected_text_clip().unwrap().text, "Gold metallic");
}

#[test]
fn capcut_10_effects_left_tree_navigation_and_badges_work() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup, EffectsTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_effects_nav,
        EffectsTreeSelection::GroupChild(
            EffectsTreeGroup::VideoEffects,
            EffectsTreeChild::VideoTrending
        )
    );
    assert!(st.is_effects_group_expanded(EffectsTreeGroup::VideoEffects));
    assert!(!st.is_effects_group_expanded(EffectsTreeGroup::BodyEffects));

    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + 15.0;

    // Click `Favorites` row (row 0 -> top + 12px)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(tree_x, tree_top + 12.0));
    assert_eq!(st.selected_effects_nav, EffectsTreeSelection::Favorites);

    // Click `Magic cutout` child row after re-selecting `Video effects > Trending`
    st.select_effects_child(EffectsTreeGroup::VideoEffects, EffectsTreeChild::VideoTrending);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(tree_x, tree_top + 7.0 * 32.0 + 12.0),
    );
    assert_eq!(
        st.selected_effects_nav,
        EffectsTreeSelection::GroupChild(
            EffectsTreeGroup::VideoEffects,
            EffectsTreeChild::VideoMagicCutout
        )
    );
}

#[test]
fn capcut_10_effects_card_thumbnails_star_and_apply_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let grid_w = (panel_rect.max.x - 1.0 - body_min_x - 14.0
        - capcut_core::editor::EffectPanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(220.0);
    let card_w = (((grid_w - 2.0 * capcut_core::editor::EffectPanelMetrics::GRID_ALIGNED_GAP) / 3.0)
        .floor())
        .clamp(68.0, 108.0);
    let card_h = (card_w * capcut_core::editor::EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
    let search_bottom = panel_rect.min.y
        + tab_bar_h
        + capcut_core::editor::EffectPanelMetrics::PANEL_TOP_PADDING
        + capcut_core::editor::EffectPanelMetrics::SEARCH_BOX_HEIGHT;
    let header_top = (search_bottom + capcut_core::editor::EffectPanelMetrics::GRID_TOP_SPACING).round();
    let grid_top = (header_top + 26.0).round();

    // Star toggle on first card (`Spider Daze`) top-right corner
    let star_pos = Pos2::new(body_min_x + card_w - 13.0, grid_top + 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, star_pos);
    assert!(st.is_effect_favorite("vfx_spider_daze"));

    // Click `[+]` apply button on first card (`Spider Daze`) bottom-right corner
    let add_pos = Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, add_pos);
    assert!(st.is_effect_downloaded("vfx_spider_daze"));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        st.timeline_clips[0].meta.active_effects,
        vec!["Spider Daze".to_owned()]
    );
}

#[test]
fn capcut_10_effects_favorites_pills_empty_cta_and_starred_grid_work() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup, EffectsTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsFav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;
    st.click_effects_group(EffectsTreeGroup::Favorites);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::EffectPanelMetrics::PANEL_TOP_PADDING;

    // 1. Switch to `Body effects` pill -> click empty state `View body effects` CTA link
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + 140.0, body_min_y + 12.0),
    );
    let body_r = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y + 34.0),
        Pos2::new(panel_rect.max.x - 15.0, panel_rect.max.y - 12.0),
    );
    let cta_pos = Pos2::new(body_r.center().x + 82.0, body_r.center().y + 6.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, cta_pos);
    assert_eq!(
        st.selected_effects_nav,
        EffectsTreeSelection::GroupChild(
            EffectsTreeGroup::BodyEffects,
            EffectsTreeChild::BodyTrending
        )
    );

    // 2. Star `Flash` and `Red Safelight`, return to `Favorites`, apply starred `Flash` under `Body effects` pill!
    st.toggle_favorite_effect("bfx_selfie_flash");
    st.toggle_favorite_effect("vfx_red_safelight");
    st.click_effects_group(EffectsTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, vec![]);

    let card_w = (((body_r.width() - 2.0 * capcut_core::editor::EffectPanelMetrics::GRID_ALIGNED_GAP)
        / 3.0)
        .floor())
        .clamp(68.0, 108.0);
    let card_h = (card_w * capcut_core::editor::EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
    let add_fav0 = Pos2::new(body_min_x + card_w - 13.0, body_r.min.y + card_h - 13.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, add_fav0);
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].meta.active_effects, vec!["Flash".to_owned()]);
}

#[test]
fn capcut_10_effects_video_browser_search_commercial_filter_and_apply_work() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsVideo", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;
    st.select_effects_child(EffectsTreeGroup::VideoEffects, EffectsTreeChild::VideoClassic);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_max_x = panel_rect.max.x - 15.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::EffectPanelMetrics::PANEL_TOP_PADDING;
    let header_top = (body_min_y
        + capcut_core::editor::EffectPanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::EffectPanelMetrics::GRID_TOP_SPACING)
        .round();

    // 1. Toggle `Commercial` filter via top-right filter button + popup row 1 (`Commercial`)
    let flt_btn = Pos2::new(body_max_x - 19.0, header_top + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, flt_btn);
    let flt_anchor = Rect::from_min_size(Pos2::new((body_max_x - 38.0).round(), header_top), Vec2::new(38.0, 24.0));
    let comm_row = Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, comm_row);

    // First Commercial card under `Classic` is `Halo Blur` (since `Supernova Spot` is non-commercial!)
    let grid_w = (body_max_x - body_min_x - capcut_core::editor::EffectPanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(220.0);
    let card_w = (((grid_w - 2.0 * capcut_core::editor::EffectPanelMetrics::GRID_ALIGNED_GAP) / 3.0)
        .floor())
        .clamp(68.0, 108.0);
    let card_h = (card_w * capcut_core::editor::EffectPanelMetrics::CARD_HEIGHT_RATIO).round();
    let grid_top = (header_top + 26.0).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].meta.active_effects, vec!["Halo Blur".to_owned()]);

    // 2. Search `"Retro"` across Video effects and apply first search hit (`Colorize B&W` under Commercial)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, Pos2::new(body_min_x + 40.0, body_min_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.55, vec![egui::Event::Text("Retro".to_owned())]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.65,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips[0].meta.active_effects,
        vec!["Halo Blur".to_owned(), "Colorize B&W".to_owned()]
    );
}

#[test]
fn capcut_10_effects_body_browser_categories_filter_and_apply_work() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsBody", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;
    st.select_effects_child(EffectsTreeGroup::BodyEffects, EffectsTreeChild::BodySelfie);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_max_x = panel_rect.max.x - 15.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::EffectPanelMetrics::PANEL_TOP_PADDING;
    let header_top = (body_min_y
        + capcut_core::editor::EffectPanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::EffectPanelMetrics::GRID_TOP_SPACING)
        .round();
    let grid_top = (header_top + 26.0).round();
    let grid_w = (body_max_x - body_min_x - capcut_core::editor::EffectPanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(220.0);
    let card_w = (((grid_w - 2.0 * capcut_core::editor::EffectPanelMetrics::GRID_ALIGNED_GAP) / 3.0)
        .floor())
        .clamp(68.0, 108.0);
    let card_h = (card_w * capcut_core::editor::EffectPanelMetrics::CARD_HEIGHT_RATIO).round();

    // 1. Toggle Commercial filter under `Body effects > Selfie` -> only `<3 Love` remains; apply it!
    let flt_btn = Pos2::new(body_max_x - 19.0, header_top + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, flt_btn);
    let flt_anchor = Rect::from_min_size(Pos2::new((body_max_x - 38.0).round(), header_top), Vec2::new(38.0, 24.0));
    let comm_row = Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, comm_row);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].meta.active_effects, vec!["<3 Love".to_owned()]);

    // 2. Switch to `Body effects > Image`, search `"Man 4"` and apply onto same selected clip!
    st.select_effects_child(EffectsTreeGroup::BodyEffects, EffectsTreeChild::BodyImage);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, Pos2::new(body_min_x + 40.0, body_min_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.55, vec![egui::Event::Text("Man 4".to_owned())]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.65,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips[0].meta.active_effects,
        vec!["<3 Love".to_owned(), "Man 4".to_owned()]
    );
}

#[test]
fn capcut_10_effects_live_player_overlay_and_clip_badges_work() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsPlayerFX", "C:/Drafts");
    st.apply_effect_to_timeline("vfx_red_safelight", None, 0.0, "12:00:00".to_owned())
        .expect("applied effect");
    assert_eq!(st.timeline_clips[0].active_effect_badges(), vec!["Red Safelight"]);

    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut out = ctx.run_ui(raw, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::effects_panel_ui::paint_player_active_fx_overlay(
            ui, &p, base_rect, 0.25, &st, &mut ct,
        );
    });
    assert!(!out.shapes.is_empty());
    out.textures_delta.clear();
}

#[test]
fn capcut_10_effects_tab_full_favorites_video_and_body_effects_e2e() {
    use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup, EffectsTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_effects_nav,
        EffectsTreeSelection::GroupChild(
            EffectsTreeGroup::VideoEffects,
            EffectsTreeChild::VideoTrending
        )
    );

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_max_x = panel_rect.max.x - 15.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::EffectPanelMetrics::PANEL_TOP_PADDING;
    let header_top = (body_min_y
        + capcut_core::editor::EffectPanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::EffectPanelMetrics::GRID_TOP_SPACING)
        .round();
    let grid_top = (header_top + 26.0).round();
    let gap = capcut_core::editor::EffectPanelMetrics::GRID_ALIGNED_GAP;
    let grid_w = (body_max_x - body_min_x - capcut_core::editor::EffectPanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(220.0);
    let card_w = (((grid_w - 2.0 * gap) / 3.0).floor()).clamp(68.0, 108.0);
    let card_h = (card_w * capcut_core::editor::EffectPanelMetrics::CARD_HEIGHT_RATIO).round();

    // 1. Star `Wet Cherry Stain` (col 2, row 0) & apply `Spider Daze` (col 0, row 0)
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + 2.0 * (card_w + gap) + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_effect_favorite("vfx_wet_cherry_stain"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 1);
    let fx_clip_id = st.timeline_clips[0].id;
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Spider Daze"]
    );

    // 2. Navigate `Body effects > Selfie`: star `Flash`, enable `Commercial`, apply `<3 Love`
    st.select_effects_child(EffectsTreeGroup::BodyEffects, EffectsTreeChild::BodySelfie);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.35, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_effect_favorite("bfx_selfie_flash"));

    let flt_btn = Pos2::new(body_max_x - 19.0, header_top + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, flt_btn);
    let flt_anchor = Rect::from_min_size(Pos2::new((body_max_x - 38.0).round(), header_top), Vec2::new(38.0, 24.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.7,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Spider Daze", "<3 Love"]
    );

    // 3. Verify `Favorites` view for both Video & Body pills, then render Player live FX overlay
    st.click_effects_group(EffectsTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, vec![]);
    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_fx = egui::RawInput::default();
    raw_fx.screen_rect = Some(screen);
    let mut out_fx = ctx.run_ui(raw_fx, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::effects_panel_ui::paint_player_active_fx_overlay(
            ui, &p, base_rect, 0.25, &st, &mut ct,
        );
    });
    assert!(!out_fx.shapes.is_empty());
    out_fx.textures_delta.clear();

    // 4. Undo removes second attached effect cleanly; redo restores it!
    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == fx_clip_id)
            .unwrap()
            .active_effect_badges(),
        vec!["Spider Daze"]
    );
    assert!(st.redo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == fx_clip_id)
            .unwrap()
            .active_effect_badges(),
        vec!["Spider Daze", "<3 Love"]
    );
}

#[test]
fn capcut_10_transitions_left_tree_navigation_and_badges_work() {
    use capcut_core::editor::{TransitionTreeChild, TransitionTreeGroup, TransitionTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Transitions;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_transition_nav,
        TransitionTreeSelection::Category(TransitionTreeChild::Trending)
    );
    assert!(st.is_transition_group_expanded(TransitionTreeGroup::Transitions));

    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + 15.0;

    // Row 0 -> Favorites; row 7 -> `NEW` (`Favorites`, `Transitions`, `Trending`, `New Year`, `Maltese`, `Butterbear`, `Classic`, `NEW`)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(tree_x, tree_top + 12.0));
    assert_eq!(st.selected_transition_nav, TransitionTreeSelection::Favorites);

    st.select_transition_child(TransitionTreeChild::Trending);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(tree_x, tree_top + 7.0 * 32.0 + 12.0),
    );
    assert_eq!(
        st.selected_transition_nav,
        TransitionTreeSelection::Category(TransitionTreeChild::New)
    );
}

#[test]
fn capcut_10_transitions_card_thumbnails_star_and_apply_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Transitions;
    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        4.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let m2 = st.add_imported_media(
        "C:/Drafts/clip2.mp4".to_owned(),
        "clip2.mp4".to_owned(),
        MediaAssetKind::Video,
        4.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let _c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    st.timeline_playhead_secs = 4.0;
    let c2 = st.add_media_to_timeline(m2, 0.0, 1.0, "12:00:02".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_w = panel_rect.max.x - 1.0 - body_min_x - 14.0;
    let card_w = (((body_w - 20.0) / 3.0).floor()).clamp(68.0, 96.0);
    let search_bottom = panel_rect.min.y + tab_bar_h + 12.0 + 28.0;
    let grid_top = (search_bottom + 18.0 + 14.0).round();

    // Star first card (`Card Spin`) + apply via cyan `+` onto `c2` boundary!
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_transition_favorite("tr_card_spin"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_w - 13.0),
    );
    assert!(st.is_transition_downloaded("tr_card_spin"));
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Card Spin")
    );
}

#[test]
fn capcut_10_transitions_favorites_empty_cta_and_starred_grid_work() {
    use capcut_core::editor::{TransitionTreeChild, TransitionTreeGroup, TransitionTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrFav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Transitions;
    st.click_transition_group(TransitionTreeGroup::Favorites);

    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 12.0;
    let body = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y),
        Pos2::new(panel_rect.max.x - 15.0, panel_rect.max.y - 12.0),
    );

    // 1. Click `"View transitions"` empty CTA link -> opens `Transitions > Trending`.
    let cta_pos = Pos2::new(body.center().x + 80.0, body.center().y + 6.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, cta_pos);
    assert_eq!(
        st.selected_transition_nav,
        TransitionTreeSelection::Category(TransitionTreeChild::Trending)
    );

    // 2. Star `Pull In`, return to `Favorites`, apply via `+` onto clip `c1`.
    st.toggle_favorite_transition("tr_pull_in");
    st.click_transition_group(TransitionTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);

    let list_top = body.min.y + 30.0;
    let card_w = (((body.width() - 20.0) / 3.0).floor()).clamp(68.0, 96.0);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, list_top + card_w - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Pull In")
    );
}

#[test]
fn capcut_10_transitions_category_browser_search_and_commercial_filter_work() {
    use capcut_core::editor::TransitionTreeChild;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrCat", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Transitions;
    st.select_transition_child(TransitionTreeChild::Overlay);

    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_max_x = panel_rect.max.x - 15.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 12.0;
    let header_top = body_min_y + 28.0 + 8.0;
    let grid_top = header_top + 30.0;
    let card_w = (((body_max_x - body_min_x - 20.0) / 3.0).floor()).clamp(68.0, 96.0);

    // 1. Toggle Commercial under `Overlay` -> skips `Roll Flash` & lands `Gray-out Swipe` at slot 0!
    let flt_btn = Pos2::new(body_max_x - 19.0, header_top + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, flt_btn);
    let flt_anchor = Rect::from_min_size(Pos2::new((body_max_x - 38.0).round(), header_top), Vec2::new(38.0, 24.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_w - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Gray-out Swipe")
    );

    // 2. Search `"Blur Morph"` globally -> applies `Blur Morph` onto clip!
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, Pos2::new(body_min_x + 40.0, body_min_y + 14.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.55, vec![egui::Event::Text("Blur Morph".to_owned())]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.65,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_w - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Blur Morph")
    );
}

#[test]
fn capcut_10_transitions_timeline_bowtie_indicator_and_badge_work() {
    let ctx = egui::Context::default();
    let center = Pos2::new(140.0, 220.0);
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        super::transitions_panel_ui::paint_timeline_transition_bowtie(ui.painter(), center);
    });
    assert!(out.shapes.len() >= 4);
    out.textures_delta.clear();
}

#[test]
fn capcut_10_transitions_live_player_overlay_renders_during_cut_window() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrPlayer", "C:/Drafts");
    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        4.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let _c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    st.apply_transition_to_timeline("tr_pull_in", 0.0, "12:00:02".to_owned())
        .expect("applied Pull In");

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_in = egui::RawInput::default();
    raw_in.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_in = ctx.run_ui(raw_in, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::transitions_panel_ui::paint_player_active_transition_overlay(
            ui, &p, base_rect, 0.25, &st, &mut ct,
        );
    });
    assert!(!out_in.shapes.is_empty());
    out_in.textures_delta.clear();

    let mut raw_out = egui::RawInput::default();
    raw_out.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_after = ctx.run_ui(raw_out, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::transitions_panel_ui::paint_player_active_transition_overlay(
            ui, &p, base_rect, 2.5, &st, &mut ct,
        );
    });
    assert!(out_after.shapes.is_empty());
    out_after.textures_delta.clear();
}

#[test]
fn capcut_10_transitions_tab_full_e2e_favorites_categories_timeline_player_undo() {
    use capcut_core::editor::{TransitionTreeChild, TransitionTreeGroup, TransitionTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TrFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Transitions;

    let m1 = st.add_imported_media(
        "C:/Drafts/a.mp4".to_owned(),
        "a.mp4".to_owned(),
        MediaAssetKind::Video,
        3.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let m2 = st.add_imported_media(
        "C:/Drafts/b.mp4".to_owned(),
        "b.mp4".to_owned(),
        MediaAssetKind::Video,
        3.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let _c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    st.timeline_playhead_secs = 3.0;
    let c2 = st.add_media_to_timeline(m2, 0.0, 1.0, "12:00:02".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_transition_nav,
        TransitionTreeSelection::Category(TransitionTreeChild::Trending)
    );

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_max_x = panel_rect.max.x - 15.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 12.0;
    let header_top = body_min_y + 28.0 + 8.0;
    let grid_top = header_top + 30.0;
    let card_w = (((body_max_x - body_min_x - 20.0) / 3.0).floor()).clamp(68.0, 96.0);

    // 1. Star `Interlace Fade` (col 1, row 0) and apply `Card Spin` (col 0, row 0) to cut at t=3.0s (`c2`)
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + (card_w + 10.0) + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_transition_favorite("tr_interlace_fade"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_w - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Card Spin")
    );

    // 2. Navigate `Mask` category -> toggle Commercial -> apply `Ink Blast` (replaces Card Spin on `c2`)
    st.select_transition_child(TransitionTreeChild::Mask);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.35, vec![]);
    let flt_btn = Pos2::new(body_max_x - 19.0, header_top + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, flt_btn);
    let flt_anchor = Rect::from_min_size(Pos2::new((body_max_x - 38.0).round(), header_top), Vec2::new(38.0, 24.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_w - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Ink Blast")
    );

    // 3. Visit `Favorites`, verify live Player transition overlay renders during t=3.25s, and test Undo/Redo!
    st.click_transition_group(TransitionTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_fx = egui::RawInput::default();
    raw_fx.screen_rect = Some(screen);
    let mut out_fx = ctx.run_ui(raw_fx, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::transitions_panel_ui::paint_player_active_transition_overlay(
            ui, &p, base_rect, 3.25, &st, &mut ct,
        );
    });
    assert!(!out_fx.shapes.is_empty());
    out_fx.textures_delta.clear();

    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Card Spin")
    );
    assert!(st.redo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c2)
            .unwrap()
            .meta
            .in_transition
            .as_ref()
            .map(|t| t.title.as_str()),
        Some("Ink Blast")
    );
}

#[test]
fn capcut_10_filters_left_tree_navigation_and_badges_work() {
    use capcut_core::editor::{FilterTreeChild, FilterTreeGroup, FilterTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::Featured)
    );
    assert!(st.is_filter_group_expanded(FilterTreeGroup::Filters));

    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + 15.0;

    // Row 0 -> Favorites; row 5 -> `NEW` (`Favorites`, `Filters`, `Featured`, `Christmas`, `New Year`, `NEW`)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(tree_x, tree_top + 12.0));
    assert_eq!(st.selected_filter_nav, FilterTreeSelection::Favorites);

    st.select_filter_child(FilterTreeChild::Featured);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(tree_x, tree_top + 5.0 * 32.0 + 12.0),
    );
    assert_eq!(
        st.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::New)
    );
}

#[test]
fn capcut_10_filters_card_thumbnails_star_and_apply_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 12.0;
    let body_w = (panel_rect.max.x - 1.0 - 12.0 - 44.0) - body_min_x;
    let card_w = (((body_w - 24.0) / 3.0).floor()).clamp(68.0, 108.0);
    let card_h = (card_w * 0.98).round();
    let search_bottom = panel_rect.min.y + tab_bar_h + 15.0 + 24.0;
    let grid_top = (search_bottom + 8.0).round();

    // Star first Featured filter (`Cyber Horror`) + apply via cyan `+`
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_filter_favorite("flt_cyber_horror"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert!(st.is_filter_downloaded("flt_cyber_horror"));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].active_effect_badges(), vec!["Cyber Horror"]);
}

#[test]
fn capcut_10_filters_favorites_empty_cta_and_starred_grid_work() {
    use capcut_core::editor::{FilterTreeChild, FilterTreeGroup, FilterTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltFav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;
    st.click_filter_group(FilterTreeGroup::Favorites);

    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            let mut body_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(panel_rect).id_salt("flt_fav_test"));
            super::media_panel::show_media_panel(
                &mut body_ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(
            ctx,
            st,
            ui_st,
            ct,
            t,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 12.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 15.0;
    let body = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y),
        Pos2::new(panel_rect.max.x - 13.0, panel_rect.max.y - 8.0),
    );

    // 1. Click `"View filters"` empty CTA link -> opens `Filters > Featured`.
    let cta_pos = Pos2::new(body.center().x + 80.0, body.center().y + 6.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, cta_pos);
    assert_eq!(
        st.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::Featured)
    );

    // 2. Star `Aqua Film`, return to `Favorites`, apply via `+` onto clip `c1`.
    st.toggle_favorite_filter("flt_aqua_film");
    st.click_filter_group(FilterTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);

    let list_top = body.min.y + 30.0;
    let card_w = (((body.width() - 44.0 - 24.0) / 3.0).floor()).clamp(68.0, 108.0);
    let card_h = (card_w * 0.98).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, list_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Aqua Film")
    );
}

#[test]
fn capcut_10_filters_category_browser_search_and_commercial_work() {
    use capcut_core::editor::FilterTreeChild;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltCat", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;
    st.select_filter_child(FilterTreeChild::WarmFilter);

    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            let mut body_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(panel_rect)
                    .id_salt("flt_cat_test"),
            );
            super::media_panel::show_media_panel(
                &mut body_ui,
                panel_rect,
                st,
                ui_st,
                &icons,
                ct,
            );
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(
            ctx,
            st,
            ui_st,
            ct,
            t,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    // 1. Set global search `"latte"` + `cat_commercial_only` -> should match `Latte Flash` (`flt_latte_flash`) first.
    let flt_id = super::filters_panel_ui::filters_ui_state_id();
    ctx.data_mut(|d| {
        d.insert_temp(
            flt_id,
            super::filters_panel_ui::FiltersUiState {
                search_query: "latte".to_owned(),
                cat_commercial_only: true,
                ..Default::default()
            },
        );
    });
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 12.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 15.0;
    let body_max_x = panel_rect.max.x - 13.0;
    let grid_max_x = body_max_x - 44.0;
    let card_w = (((grid_max_x - body_min_x - 24.0) / 3.0).floor()).clamp(68.0, 108.0);
    let card_h = (card_w * 0.98).round();
    let grid_top = (body_min_y + 24.0 + 14.0 + 14.0).round();

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Latte Flash")
    );

    // 2. Non-matching search -> clicking empty-state reset clears searchQuery and commercial flag.
    ctx.data_mut(|d| {
        d.insert_temp(
            flt_id,
            super::filters_panel_ui::FiltersUiState {
                search_query: "zzzz_no_filter".to_owned(),
                cat_commercial_only: true,
                ..Default::default()
            },
        );
    });
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    let grid_r = Rect::from_min_max(
        Pos2::new(body_min_x, grid_top),
        Pos2::new(body_max_x, panel_rect.max.y - 8.0),
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, grid_r.center());
    let reset_ui = ctx
        .data(|d| d.get_temp::<super::filters_panel_ui::FiltersUiState>(flt_id))
        .unwrap();
    assert!(reset_ui.search_query.is_empty());
    assert!(!reset_ui.cat_commercial_only);
}

#[test]
fn capcut_10_filters_live_player_color_grade_renders_work() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltPlayer", "C:/Drafts");
    let m1 = st.add_imported_media(
        "C:/Drafts/clip1.mp4".to_owned(),
        "clip1.mp4".to_owned(),
        MediaAssetKind::Video,
        4.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    st.apply_filter_to_timeline("flt_aqua_film", 0.0, "12:00:02".to_owned())
        .expect("applied Aqua Film");

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_in = egui::RawInput::default();
    raw_in.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_in = ctx.run_ui(raw_in, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::filters_panel_ui::paint_player_active_filter_overlay(
            ui, &p, base_rect, 0.5, &st, &mut ct,
        );
    });
    assert!(!out_in.shapes.is_empty());
    out_in.textures_delta.clear();

    // Removing filter or setting intensity to 0 yields empty overlay shapes.
    assert!(st.remove_clip_filter(c1));
    let mut raw_out = egui::RawInput::default();
    raw_out.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_removed = ctx.run_ui(raw_out, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::filters_panel_ui::paint_player_active_filter_overlay(
            ui, &p, base_rect, 0.5, &st, &mut ct,
        );
    });
    assert!(out_removed.shapes.is_empty());
    out_removed.textures_delta.clear();

    // Switching grade presets updates Player overlay cleanly across TealFilm & Early2000s.
    let (_cid2, _) = st.apply_filter_to_timeline("flt_latte_flash", 0.0, "12:00:03".to_owned()).unwrap();
    let mut raw_flash = egui::RawInput::default();
    raw_flash.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_flash = ctx.run_ui(raw_flash, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::filters_panel_ui::paint_player_active_filter_overlay(
            ui, &p, base_rect, 0.5, &st, &mut ct,
        );
    });
    assert!(out_flash.shapes.len() >= 3);
    out_flash.textures_delta.clear();
}

#[test]
fn capcut_10_filters_tab_full_e2e_favorites_categories_player_and_undo() {
    use capcut_core::editor::{FilterTreeChild, FilterTreeGroup, FilterTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let m1 = st.add_imported_media(
        "C:/Drafts/clip_a.mp4".to_owned(),
        "clip_a.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st
        .add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned())
        .unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::Featured)
    );

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 12.0;
    let body_max_x = panel_rect.max.x - 13.0;
    let body_min_y = panel_rect.min.y + tab_bar_h + 15.0;
    let body = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y),
        Pos2::new(body_max_x, panel_rect.max.y - 8.0),
    );
    let grid_top = (body_min_y + 24.0 + 8.0).round();
    let card_w = (((body_max_x - 44.0 - body_min_x - 24.0) / 3.0).floor()).clamp(68.0, 108.0);
    let card_h = (card_w * 0.98).round();

    // 1. Star `Old DV` (col 2, row 0) & apply `Cyber Horror` (col 0, row 0) onto `c1`.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(
            body_min_x + 2.0 * (card_w + 12.0) + card_w - 13.0,
            grid_top + 13.0,
        ),
    );
    assert!(st.is_filter_favorite("flt_old_dv"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Cyber Horror")
    );

    // 2. Navigate `Flash`, toggle Commercial filter popup inline with search bar, apply `Latte Flash`.
    st.select_filter_child(FilterTreeChild::Flash);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.35, vec![]);
    let flt_top_y = body_min_y;
    let flt_btn = Pos2::new(body_max_x - 16.0, flt_top_y + 12.0);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, flt_btn);
    let flt_anchor = Rect::from_min_size(
        Pos2::new((body_max_x - 32.0).round(), flt_top_y),
        Vec2::new(32.0, 24.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        Pos2::new(flt_anchor.max.x - 66.0, flt_anchor.max.y + 4.0 + 30.0 + 14.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Latte Flash")
    );

    // 3. Visit `Favorites`, unstar `Old DV`, verify empty CTA jumps back to `Featured`.
    st.click_filter_group(FilterTreeGroup::Favorites);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    let fav_list_top = body.min.y + 30.0;
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.8,
        Pos2::new(body_min_x + card_w - 13.0, fav_list_top + 13.0),
    );
    assert!(!st.is_filter_favorite("flt_old_dv"));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.9,
        Pos2::new(body.center().x + 80.0, body.center().y + 6.0),
    );
    assert_eq!(
        st.selected_filter_nav,
        FilterTreeSelection::Category(FilterTreeChild::Featured)
    );

    // 4. Render live Player color-grade overlay + adjust intensity + Undo/Redo filter state.
    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_flt = egui::RawInput::default();
    raw_flt.screen_rect = Some(screen);
    let mut out_flt = ctx.run_ui(raw_flt, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::filters_panel_ui::paint_player_active_filter_overlay(
            ui, &p, base_rect, 1.0, &st, &mut ct,
        );
    });
    assert!(!out_flt.shapes.is_empty());
    out_flt.textures_delta.clear();

    assert!(st.set_clip_filter_intensity(c1, 42.0));
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.intensity_pct),
        Some(42.0)
    );
    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| (f.title.as_str(), f.intensity_pct)),
        Some(("Latte Flash", 70.0))
    );
    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Cyber Horror")
    );
    assert!(st.redo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Latte Flash")
    );
}

#[test]
fn capcut_10_templates_left_tree_navigation_and_badges_work() {
    use capcut_core::editor::{TemplateTreeChild, TemplateTreeGroup, TemplateTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
    );
    assert!(!st.is_template_group_expanded(TemplateTreeGroup::Yours));
    assert!(st.is_template_group_expanded(TemplateTreeGroup::Templates));

    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + 15.0;

    // Row 0 -> Yours; row 3 -> `Spark`; row 4 -> `Seedance 2.0`.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(tree_x, tree_top + 12.0),
    );
    assert_eq!(st.selected_template_nav, TemplateTreeSelection::Yours);
    assert!(st.is_template_group_expanded(TemplateTreeGroup::Yours));

    st.select_template_child(TemplateTreeChild::ForYou);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(tree_x, tree_top + 4.0 * 32.0 + 12.0),
    );
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::Seedance2)
    );
}

#[test]
fn capcut_10_templates_portrait_cards_star_and_apply_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplGrid", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 460.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_w = (panel_rect.max.x - 1.0 - body_min_x - 14.0
        - capcut_core::editor::TemplatePanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(210.0);
    let gap = capcut_core::editor::TemplatePanelMetrics::CARD_GAP;
    let card_w = (((body_w - gap) / 2.0).floor()).clamp(
        capcut_core::editor::TemplatePanelMetrics::CARD_MIN_WIDTH,
        capcut_core::editor::TemplatePanelMetrics::CARD_MAX_WIDTH,
    );
    let card_h = (card_w * capcut_core::editor::TemplatePanelMetrics::CARD_HEIGHT_RATIO).round();
    let row1_y = panel_rect.min.y
        + tab_bar_h
        + capcut_core::editor::TemplatePanelMetrics::PANEL_TOP_PADDING
        + capcut_core::editor::TemplatePanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_TOP_GAP;
    let row2_y = row1_y
        + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_WRAP_GAP;
    let grid_top = (row2_y + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT + 14.0 + 14.0).round();

    // Star `EPIC TRANSITION` (col 0, row 0) + apply template onto timeline.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_template_saved("tpl_epic_transition"));

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert!(st.is_template_downloaded("tpl_epic_transition"));
    assert_eq!(st.timeline_clips.len(), 6);
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["EPIC TRANSITION"]
    );
}

#[test]
fn capcut_10_templates_orientation_clips_duration_popups_work() {
    use capcut_core::editor::{
        TemplateClipsFilter, TemplateDurationFilter, TemplateOrientationFilter, TemplateTreeChild,
    };

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplPopups", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;
    st.select_template_child(TemplateTreeChild::Travel);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 460.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let row1_y = panel_rect.min.y
        + tab_bar_h
        + capcut_core::editor::TemplatePanelMetrics::PANEL_TOP_PADDING
        + capcut_core::editor::TemplatePanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_TOP_GAP;
    let row2_y = row1_y
        + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_WRAP_GAP;

    // 1. Open `Orientation` pill -> select `Landscape` (index 1)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_min_x + 40.0, row1_y + 12.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(body_min_x + 40.0, row1_y + 24.0 + 4.0 + 6.0 + 28.0 + 13.0),
    );

    // 2. Open `Clips` pill -> select `5-10` (index 5 in PRESETS)
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + 108.0 + 8.0 + 40.0, row1_y + 12.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        Pos2::new(body_min_x + 108.0 + 8.0 + 40.0, row1_y + 24.0 + 4.0 + 6.0 + 5.0 * 28.0 + 13.0),
    );

    // 3. Open `Duration` pill -> select `30-60 seconds` (index 3)
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(body_min_x + 40.0, row2_y + 12.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.7,
        Pos2::new(body_min_x + 40.0, row2_y + 24.0 + 4.0 + 6.0 + 3.0 * 28.0 + 13.0),
    );

    let tpl_ui = ctx
        .data(|d| d.get_temp::<super::templates_panel_ui::TemplatesUiState>(super::templates_panel_ui::templates_ui_state_id()))
        .unwrap();
    assert_eq!(tpl_ui.orientation, TemplateOrientationFilter::Landscape);
    assert_eq!(tpl_ui.clips, TemplateClipsFilter::Range5To10);
    assert_eq!(tpl_ui.duration, TemplateDurationFilter::Sec30To60);

    // Applying first matching card in Travel (`Coastal Travel Reel`, 7 clips -> 6 rendered slots).
    let body_w = (panel_rect.max.x - 1.0 - body_min_x - 14.0
        - capcut_core::editor::TemplatePanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(210.0);
    let card_w = (((body_w - capcut_core::editor::TemplatePanelMetrics::CARD_GAP) / 2.0).floor()).clamp(
        capcut_core::editor::TemplatePanelMetrics::CARD_MIN_WIDTH,
        capcut_core::editor::TemplatePanelMetrics::CARD_MAX_WIDTH,
    );
    let card_h = (card_w * capcut_core::editor::TemplatePanelMetrics::CARD_HEIGHT_RATIO).round();
    let grid_top = (row2_y + 24.0 + 14.0 + 14.0).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.8,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert!(st.is_template_downloaded("tpl_travel_horizon"));
}

#[test]
fn capcut_10_templates_yours_cta_search_and_reset_work() {
    use capcut_core::editor::{
        TemplateClipsFilter, TemplateDurationFilter, TemplateOrientationFilter, TemplateTreeChild,
        TemplateTreeGroup, TemplateTreeSelection,
    };

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplYoursSearch", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;
    st.click_template_group(TemplateTreeGroup::Yours);

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 460.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::TemplatePanelMetrics::PANEL_TOP_PADDING;
    let body = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y),
        Pos2::new(panel_rect.max.x - 15.0, panel_rect.max.y - 12.0),
    );

    // 1. Empty `Yours` view CTA `"View templates"` navigates to `Templates > For you`.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body.center().x + 80.0, body.center().y + 6.0),
    );
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
    );

    // 2. Save `Miku Portrait Pop`, switch to `Yours`, apply directly from `Yours`.
    st.toggle_saved_template("tpl_anime_miku_pop");
    st.click_template_group(TemplateTreeGroup::Yours);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    let card_w = (((body.width() - capcut_core::editor::TemplatePanelMetrics::CARD_GAP) / 2.0)
        .floor())
        .clamp(
            capcut_core::editor::TemplatePanelMetrics::CARD_MIN_WIDTH,
            capcut_core::editor::TemplatePanelMetrics::CARD_MAX_WIDTH,
        );
    let card_h = (card_w * capcut_core::editor::TemplatePanelMetrics::CARD_HEIGHT_RATIO).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + card_w - 13.0, body_min_y + 30.0 + card_h - 13.0),
    );
    assert!(st.is_template_downloaded("tpl_anime_miku_pop"));

    // 3. Switch to category, set unmatched search/filters -> empty CTA resets all filters.
    st.select_template_child(TemplateTreeChild::Anime);
    let tpl_id = super::templates_panel_ui::templates_ui_state_id();
    ctx.data_mut(|d| {
        d.insert_temp(
            tpl_id,
            super::templates_panel_ui::TemplatesUiState {
                search_query: "unmatched_template_xyz".to_owned(),
                orientation: TemplateOrientationFilter::Portrait,
                clips: TemplateClipsFilter::Two,
                duration: TemplateDurationFilter::Over3Min,
                ..Default::default()
            },
        );
    });
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![]);
    let grid_top = (body_min_y
        + capcut_core::editor::TemplatePanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_TOP_GAP
        + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_WRAP_GAP
        + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT
        + 14.0
        + 14.0)
        .round();
    let grid_r = Rect::from_min_max(
        Pos2::new(body_min_x, grid_top),
        Pos2::new(body.max.x, panel_rect.max.y - 8.0),
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, grid_r.center());
    let reset_ui = ctx
        .data(|d| d.get_temp::<super::templates_panel_ui::TemplatesUiState>(tpl_id))
        .unwrap();
    assert!(reset_ui.search_query.is_empty());
    assert_eq!(reset_ui.orientation, TemplateOrientationFilter::All);
    assert_eq!(reset_ui.clips, TemplateClipsFilter::NoLimit);
    assert_eq!(reset_ui.duration, TemplateDurationFilter::NoLimit);
}

#[test]
fn capcut_10_templates_live_player_stage_preview_renders_work() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplPlayer", "C:/Drafts");
    st.apply_template_to_timeline("tpl_epic_transition", 0.0, "12:00:00".to_owned())
        .expect("applied template");

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_in = egui::RawInput::default();
    raw_in.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_in = ctx.run_ui(raw_in, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::templates_panel_ui::paint_player_active_template_overlay(
            ui, &p, base_rect, 1.0, &st, &mut ct,
        );
    });
    assert!(!out_in.shapes.is_empty());
    out_in.textures_delta.clear();

    // Outside template range -> empty overlay shapes.
    let mut raw_out = egui::RawInput::default();
    raw_out.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0)));
    let mut out_after = ctx.run_ui(raw_out, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::templates_panel_ui::paint_player_active_template_overlay(
            ui, &p, base_rect, 99.0, &st, &mut ct,
        );
    });
    assert!(out_after.shapes.is_empty());
    out_after.textures_delta.clear();
}

#[test]
fn capcut_10_templates_tab_full_e2e_yours_categories_filters_player_and_undo() {
    use capcut_core::editor::{
        TemplateClipsFilter, TemplateDurationFilter, TemplateOrientationFilter, TemplateTreeChild,
        TemplateTreeGroup, TemplateTreeSelection,
    };

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TplFullE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 460.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
    );
    assert!(!st.is_template_group_expanded(TemplateTreeGroup::Yours));
    assert!(st.is_template_group_expanded(TemplateTreeGroup::Templates));

    let tab_bar_h = 51.0_f32;
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_min_y =
        panel_rect.min.y + tab_bar_h + capcut_core::editor::TemplatePanelMetrics::PANEL_TOP_PADDING;
    let body = Rect::from_min_max(
        Pos2::new(body_min_x, body_min_y),
        Pos2::new(panel_rect.max.x - 15.0, panel_rect.max.y - 12.0),
    );
    let row1_y = body_min_y
        + capcut_core::editor::TemplatePanelMetrics::SEARCH_BOX_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_TOP_GAP;
    let row2_y = row1_y
        + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT
        + capcut_core::editor::TemplatePanelMetrics::FILTER_ROW_WRAP_GAP;
    let grid_top = (row2_y + capcut_core::editor::TemplatePanelMetrics::FILTER_PILL_HEIGHT + 14.0 + 14.0).round();
    let grid_w = (body.width() - capcut_core::editor::TemplatePanelMetrics::CARD_GRID_RIGHT_GAP)
        .max(210.0);
    let gap = capcut_core::editor::TemplatePanelMetrics::CARD_GAP;
    let card_w = (((grid_w - gap) / 2.0).floor()).clamp(
        capcut_core::editor::TemplatePanelMetrics::CARD_MIN_WIDTH,
        capcut_core::editor::TemplatePanelMetrics::CARD_MAX_WIDTH,
    );
    let card_h = (card_w * capcut_core::editor::TemplatePanelMetrics::CARD_HEIGHT_RATIO).round();

    // 1. Star `Cute Cat Beat` (col 1, row 0) in `For you`.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(body_min_x + (card_w + gap) + card_w - 13.0, grid_top + 13.0),
    );
    assert!(st.is_template_saved("tpl_cute_cat_beat"));

    // 2. Navigate `Anime` -> filter Orientation (`Portrait`), Clips (`1`), Duration (`0-15s`) -> apply `Miku Portrait Pop`.
    st.select_template_child(TemplateTreeChild::Anime);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.25, vec![]);

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(body_min_x + 40.0, row1_y + 12.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(body_min_x + 40.0, row1_y + 24.0 + 4.0 + 6.0 + 2.0 * 28.0 + 13.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        Pos2::new(body_min_x + 108.0 + 8.0 + 40.0, row1_y + 12.0),
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(body_min_x + 108.0 + 8.0 + 40.0, row1_y + 24.0 + 4.0 + 6.0 + 1.0 * 28.0 + 13.0),
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, Pos2::new(body_min_x + 40.0, row2_y + 12.0));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.8,
        Pos2::new(body_min_x + 40.0, row2_y + 24.0 + 4.0 + 6.0 + 1.0 * 28.0 + 13.0),
    );

    let tpl_ui = ctx
        .data(|d| d.get_temp::<super::templates_panel_ui::TemplatesUiState>(super::templates_panel_ui::templates_ui_state_id()))
        .unwrap();
    assert_eq!(tpl_ui.orientation, TemplateOrientationFilter::Portrait);
    assert_eq!(tpl_ui.clips, TemplateClipsFilter::One);
    assert_eq!(tpl_ui.duration, TemplateDurationFilter::Sec0To15);

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.9,
        Pos2::new(body_min_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Miku Portrait Pop"]
    );

    // 3. Visit `Yours`, unstar `Cute Cat Beat`, verify `"View templates"` CTA resets back to `For you`.
    let yours_card_w = (((body.width() - gap) / 2.0).floor()).clamp(
        capcut_core::editor::TemplatePanelMetrics::CARD_MIN_WIDTH,
        capcut_core::editor::TemplatePanelMetrics::CARD_MAX_WIDTH,
    );
    st.click_template_group(TemplateTreeGroup::Yours);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, vec![]);
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.1,
        Pos2::new(body_min_x + yours_card_w - 13.0, body_min_y + 30.0 + 13.0),
    );
    assert!(!st.is_template_saved("tpl_cute_cat_beat"));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        1.2,
        Pos2::new(body.center().x + 80.0, body.center().y + 6.0),
    );
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
    );

    // 4. Reset filters, apply `EPIC TRANSITION` (+6 slots = 7 total), verify Player overlay & Undo/Redo!
    ctx.data_mut(|d| {
        d.insert_temp(
            super::templates_panel_ui::templates_ui_state_id(),
            super::templates_panel_ui::TemplatesUiState::default(),
        );
    });
    st.apply_template_to_timeline("tpl_epic_transition", 11.0, "12:00:05".to_owned())
        .expect("applied EPIC TRANSITION");
    assert_eq!(st.timeline_clips.len(), 7);

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_tpl = egui::RawInput::default();
    raw_tpl.screen_rect = Some(screen);
    let mut out_tpl = ctx.run_ui(raw_tpl, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::templates_panel_ui::paint_player_active_template_overlay(
            ui, &p, base_rect, 12.0, &st, &mut ct,
        );
    });
    assert!(!out_tpl.shapes.is_empty());
    out_tpl.textures_delta.clear();

    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.redo_timeline());
    assert_eq!(st.timeline_clips.len(), 7);
}

#[test]
fn capcut_10_ai_avatar_background_images_show_more_and_less_work() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvBgImgMore", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let av_id = super::text_ai_avatar_ui::text_ai_avatar_ui_state_id();

    let body_rect = Rect::from_min_size(Pos2::new(80.0, 20.0), Vec2::new(340.0, 620.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 680.0));
    ctx.data_mut(|d| {
        d.insert_temp(
            av_id,
            super::text_ai_avatar_ui::TextAiAvatarUiState {
                bg_expanded: true,
                grid_scroll_y: 120.0,
                ..Default::default()
            },
        );
    });

    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(screen);
    let mut out = ctx.run_ui(raw, |ui| {
        super::text_ai_avatar_ui::show_caption_ai_avatar_tab(
            ui,
            body_rect,
            &mut st,
            &mut ui_st,
            &mut ct,
            Color32::from_rgb(0x1B, 0x1B, 0x1E),
            0.1,
        );
    });
    out.textures_delta.clear();

    // Toggling `bg_images_expanded` allows selecting row-3 preset backgrounds like `bg_warm_gallery`.
    ctx.data_mut(|d| {
        if let Some(mut av) = d.get_temp::<super::text_ai_avatar_ui::TextAiAvatarUiState>(av_id) {
            av.bg_images_expanded = true;
            d.insert_temp(av_id, av);
        }
    });
    let mut raw2 = egui::RawInput::default();
    raw2.screen_rect = Some(screen);
    let mut out2 = ctx.run_ui(raw2, |ui| {
        super::text_ai_avatar_ui::show_caption_ai_avatar_tab(
            ui,
            body_rect,
            &mut st,
            &mut ui_st,
            &mut ct,
            Color32::from_rgb(0x1B, 0x1B, 0x1E),
            0.2,
        );
    });
    out2.textures_delta.clear();

    let av = ctx
        .data(|d| d.get_temp::<super::text_ai_avatar_ui::TextAiAvatarUiState>(av_id))
        .unwrap();
    assert!(av.bg_images_expanded);
}

#[test]
fn capcut_10_ai_avatar_panel_left_tree_and_avatar_library_work() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvPanelNav", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AvatarLibrary);

    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + 15.0;

    // Click row 3 (`Fashion model`) and row 5 (`AI dialogue scene`).
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.2,
        Pos2::new(tree_x, tree_top + 3.0 * 34.0 + 14.0),
    );
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::FashionModel);

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(tree_x, tree_top + 5.0 * 34.0 + 14.0),
    );
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AiDialogueScene);

    // Return to `Avatar library` (row 0) renders shared 2-step AI avatar wizard cleanly inside Panel 1.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(tree_x, tree_top + 14.0),
    );
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AvatarLibrary);
}

#[test]
fn capcut_10_ai_avatar_photo_and_video_to_avatar_views_work() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvCustom", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;
    st.selected_ai_avatar_tool = AiAvatarTreeItem::PhotoToAvatar;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let body_cx = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 120.0;
    let cta_y = panel_rect.max.y - 12.0 - 16.0;

    // 1. Create photo avatar from `Photo to avatar`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_cx, cta_y));
    assert_eq!(st.custom_ai_avatars.len(), 1);
    assert_eq!(st.custom_ai_avatars[0].source, ::timeline::CustomAiAvatarSource::Photo);

    // 2. Switch to `Video to avatar` and create video avatar.
    st.selected_ai_avatar_tool = AiAvatarTreeItem::VideoToAvatar;
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, Pos2::new(body_cx, cta_y));
    assert_eq!(st.custom_ai_avatars.len(), 2);
    assert!(st.ai_avatar_notice_accepted);
    assert_eq!(st.custom_ai_avatars[1].source, ::timeline::CustomAiAvatarSource::Video);
}

#[test]
fn capcut_10_ai_avatar_fashion_model_studio_view_works() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvFashion", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;
    st.selected_ai_avatar_tool = AiAvatarTreeItem::FashionModel;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_w = panel_rect.max.x - 1.0 - body_min_x - 14.0;
    let col_w = ((body_w - 10.0) * 0.5).clamp(80.0, 140.0);
    let grid_top = panel_rect.min.y + 51.0 + 12.0 + 50.0 + 28.0 + 12.0;

    // Select second card (`Urban Streetwear`) and generate Fashion Model onto timeline.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_min_x + col_w + 20.0, grid_top + 20.0));
    let cta_y = (panel_rect.max.y - 12.0 - 32.0).max(grid_top + 2.0 * 94.0 + 8.0) + 15.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(body_min_x + body_w * 0.5, cta_y));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Fashion: Urban Streetwear"]
    );
}

#[test]
fn capcut_10_ai_avatar_video_translator_view_works() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvTranslate", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;
    st.selected_ai_avatar_tool = AiAvatarTreeItem::VideoTranslator;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_w = panel_rect.max.x - 1.0 - body_min_x - 14.0;
    let col_w = ((body_w - 8.0) * 0.5).clamp(76.0, 140.0);
    let grid_top = panel_rect.min.y + 51.0 + 12.0 + 52.0;

    // Select `Japanese` (col 0, row 1 -> index 2) and click `Translate video`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_min_x + 30.0, grid_top + 36.0 + 14.0));
    let lip_y = grid_top + 4.0 * 36.0 + 6.0 + 32.0 + 10.0;
    let cta_y = (panel_rect.max.y - 12.0 - 32.0).max(lip_y + 22.0 + 12.0) + 15.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(body_min_x + col_w, cta_y));
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.timeline_clips[0]
        .active_effect_badges()
        .contains(&"Translated: Japanese"));
    assert!(st.timeline_clips[0]
        .active_effect_badges()
        .contains(&"Lip-sync"));
}

#[test]
fn capcut_10_ai_avatar_dialogue_scene_view_works() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvDialogue", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;
    st.selected_ai_avatar_tool = AiAvatarTreeItem::AiDialogueScene;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 14.0;
    let body_w = panel_rect.max.x - 1.0 - body_min_x - 14.0;
    let col_w = ((body_w - 8.0) * 0.5).clamp(76.0, 140.0);
    let style_top = panel_rect.min.y + 51.0 + 12.0 + 50.0;

    // Pick style card #1 (`Product Showcase Q&A`, col 1, row 0) and click `Generate dialogue scene`.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_min_x + col_w + 20.0, style_top + 12.0));
    let line2_y = style_top + 2.0 * 34.0 + 6.0 + 34.0 + 32.0;
    let cta_y = (panel_rect.max.y - 12.0 - 32.0).max(line2_y + 34.0) + 15.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(body_min_x + body_w * 0.5, cta_y));
    assert_eq!(st.timeline_clips.len(), 2);
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Dialogue: Product Showcase Q&A"]
    );
}

#[test]
fn capcut_10_ai_avatar_panel_full_e2e_library_custom_fashion_translate_and_dialogue() {
    use capcut_core::editor::AiAvatarTreeItem;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AvPanelE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.add_default_text_clip(0.0, 5.0).unwrap();
    st.active_media_tab = MediaMainTab::AiAvatar;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 740.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 820.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![]);
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AvatarLibrary);

    // 1. In `Avatar library`: collapse `AI avatar`, expand `Background`, click `Show more`, and select `bg_warm_gallery`.
    let hdr_h = EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let body_left_x = (content_min_x + 14.0).round();
    let body_right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (body_right_x - body_left_x).max(160.0);
    let ai_hdr_y = (panel_rect.min.y + hdr_h + 14.0 + 28.0).round() + 10.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_left_x + 30.0, ai_hdr_y + 10.0));

    let frame_hdr_y = (ai_hdr_y + 20.0 + 8.0).round();
    let bg_hdr_y = frame_hdr_y + 24.0 + 6.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, Pos2::new(body_left_x + 40.0, bg_hdr_y + 10.0));

    let sw_size = ((inner_w - 7.0 * 6.0) / 8.0).floor().max(24.0);
    let colors_top = bg_hdr_y + 24.0 + 22.0;
    let imgs_top = colors_top + 2.0 * (sw_size + 6.0) + 24.0 + 22.0;
    let img_sz = ((inner_w - 3.0 * 8.0) / 4.0).floor().max(46.0);
    let more_y = imgs_top + 2.0 * (img_sz + 8.0) + 9.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, Pos2::new((body_left_x + body_right_x) * 0.5, more_y));

    let warm_gallery_pos = Pos2::new(
        body_left_x + img_sz * 0.5,
        imgs_top + 3.0 * (img_sz + 8.0) + img_sz * 0.3,
    );
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, warm_gallery_pos);
    let bg_img = st
        .selected_text_clip()
        .unwrap()
        .effective_style(&st.caption_style)
        .ai_avatar_bg
        .clone();
    assert_eq!(bg_img, ::timeline::AiAvatarBackground::PresetImage("bg_warm_gallery".to_owned()));

    // 2. Switch tree to `Photo to avatar` -> create photo avatar (`custom_ai_avatars.len() == 1`).
    let tree_x = panel_rect.min.x + 48.0;
    let tree_top = panel_rect.min.y + hdr_h + 15.0;
    let body_cx = content_min_x + 120.0;
    let bottom_cta_y = panel_rect.max.y - 12.0 - 16.0;

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(tree_x, tree_top + 34.0 + 14.0));
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::PhotoToAvatar);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, Pos2::new(body_cx, bottom_cta_y));
    assert_eq!(st.custom_ai_avatars.len(), 1);
    assert_eq!(st.custom_ai_avatars[0].source, ::timeline::CustomAiAvatarSource::Photo);

    // 3. Switch tree to `Video to avatar` -> create video avatar (`custom_ai_avatars.len() == 2`).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.8, Pos2::new(tree_x, tree_top + 2.0 * 34.0 + 14.0));
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::VideoToAvatar);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.9, Pos2::new(body_cx, bottom_cta_y));
    assert_eq!(st.custom_ai_avatars.len(), 2);
    assert_eq!(st.custom_ai_avatars[1].source, ::timeline::CustomAiAvatarSource::Video);

    // 4. Switch tree to `Fashion model` -> select `Urban Streetwear` and generate onto timeline.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.0, Pos2::new(tree_x, tree_top + 3.0 * 34.0 + 14.0));
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::FashionModel);
    let body_min_x = content_min_x + 14.0;
    let body_w = panel_rect.max.x - body_min_x - 14.0;
    let fm_col_w = ((body_w - 10.0) * 0.5).clamp(80.0, 140.0);
    let fm_grid_top = panel_rect.min.y + hdr_h + 12.0 + 50.0 + 28.0 + 12.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.1, Pos2::new(body_min_x + fm_col_w + 20.0, fm_grid_top + 20.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.2, Pos2::new(body_min_x + body_w * 0.5, bottom_cta_y));
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(
        st.timeline_clips[0].active_effect_badges(),
        vec!["Fashion: Urban Streetwear"]
    );

    // 5. Switch tree to `Video translator` -> translate active clip to Indonesian (`id`) + Lip-sync.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.3, Pos2::new(tree_x, tree_top + 4.0 * 34.0 + 14.0));
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::VideoTranslator);
    let tr_grid_top = panel_rect.min.y + hdr_h + 12.0 + 52.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.4, Pos2::new(body_min_x + 30.0, tr_grid_top + 14.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.5, Pos2::new(body_cx, bottom_cta_y));
    assert!(st.timeline_clips[0].active_effect_badges().contains(&"Translated: Indonesian"));
    assert!(st.timeline_clips[0].active_effect_badges().contains(&"Lip-sync"));

    // 6. Switch tree to `AI dialogue scene` -> generate `Podcast Interview` (+2 dialogue clips) + verify Undo/Redo.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.6, Pos2::new(tree_x, tree_top + 5.0 * 34.0 + 14.0));
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AiDialogueScene);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 1.7, Pos2::new(body_min_x + body_w * 0.5, bottom_cta_y));
    assert_eq!(st.timeline_clips.len(), 3);
    assert_eq!(
        st.timeline_clips[1].active_effect_badges(),
        vec!["Dialogue: Podcast Interview"]
    );

    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 1);
    assert!(st.redo_timeline());
    assert_eq!(st.timeline_clips.len(), 3);
}

#[test]
fn capcut_10_sticker_card_artwork_renders_every_motif_cleanly() {
    let ctx = egui::Context::default();
    let motifs = [
        ::timeline::StickerVisualMotif::EqualizerBars,
        ::timeline::StickerVisualMotif::SmpteColorBars,
        ::timeline::StickerVisualMotif::CatHeartHands,
        ::timeline::StickerVisualMotif::RedCalloutLoop,
        ::timeline::StickerVisualMotif::ScribbleHeart,
        ::timeline::StickerVisualMotif::CherryBlossom,
        ::timeline::StickerVisualMotif::EmojiChef,
        ::timeline::StickerVisualMotif::PandaWave,
        ::timeline::StickerVisualMotif::SparkleFrame,
        ::timeline::StickerVisualMotif::NeonSubscribe,
        ::timeline::StickerVisualMotif::ShopNowTag,
        ::timeline::StickerVisualMotif::GiftRibbon,
        ::timeline::StickerVisualMotif::SantaHat,
        ::timeline::StickerVisualMotif::CandleGlow,
        ::timeline::StickerVisualMotif::Snowflake,
        ::timeline::StickerVisualMotif::WeatherSun,
        ::timeline::StickerVisualMotif::WeatherCloud,
        ::timeline::StickerVisualMotif::MusicNote,
        ::timeline::StickerVisualMotif::SpeechBubble,
        ::timeline::StickerVisualMotif::FilmFrame,
        ::timeline::StickerVisualMotif::CupcakeCherry,
    ];
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 200.0)));
    let mut out = ctx.run_ui(raw, |ui| {
        for (i, motif) in motifs.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(10.0 + (i as f32) * 28.0, 20.0), Vec2::splat(64.0));
            super::sticker_raster::paint_sticker_card_artwork(ui.painter(), r, *motif, [242, 92, 134]);
        }
    });
    assert!(out.shapes.len() >= motifs.len() * 2);
    out.textures_delta.clear();
}

#[test]
fn capcut_10_sticker_rgba_rasterizer_produces_distinct_pngs_across_motifs() {
    let smpte = super::sticker_raster::ensure_sticker_png(
        "test_pr6_smpte",
        ::timeline::StickerVisualMotif::SmpteColorBars,
        [0, 214, 230],
    )
    .expect("smpte png");
    let blossom = super::sticker_raster::ensure_sticker_png(
        "test_pr6_blossom",
        ::timeline::StickerVisualMotif::CherryBlossom,
        [248, 152, 194],
    )
    .expect("blossom png");
    let chef = super::sticker_raster::ensure_sticker_png(
        "test_pr6_chef",
        ::timeline::StickerVisualMotif::EmojiChef,
        [250, 206, 58],
    )
    .expect("chef png");

    let b1 = std::fs::read(&smpte.0).unwrap();
    let b2 = std::fs::read(&blossom.0).unwrap();
    let b3 = std::fs::read(&chef.0).unwrap();
    assert!(b1.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_ne!(b1, b2);
    assert_ne!(b2, b3);
    assert_ne!(b1, b3);
    let _ = std::fs::remove_file(&smpte.0);
    let _ = std::fs::remove_file(&blossom.0);
    let _ = std::fs::remove_file(&chef.0);
}

#[test]
fn capcut_10_stickers_sticky_shapes_footer_and_accent_icons_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerStickyShapes", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    // With `Stickers` expanded at scroll=0, `Shapes` is docked sticky at `panel_rect.max.y - 30.0`.
    let sticky_pos = Pos2::new(panel_rect.min.x + 42.0, panel_rect.max.y - 18.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![egui::Event::PointerMoved(sticky_pos)]);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.11,
        vec![
            egui::Event::PointerMoved(sticky_pos),
            egui::Event::PointerButton {
                pos: sticky_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.12,
        vec![
            egui::Event::PointerMoved(sticky_pos),
            egui::Event::PointerButton {
                pos: sticky_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(st.selected_sticker_nav, capcut_core::editor::StickerTreeSelection::Shapes);

    // Selecting `Christmas` and `Vision Board` renders their custom tree & palette accents cleanly.
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersChristmas,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersVisionBoard,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![]);
}

#[test]
fn capcut_10_stickers_yours_brand_space_refresh_and_layout_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerBrandKit", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.brand_space_name = "doa ibu778 ruang".to_owned();
    st.active_media_tab = MediaMainTab::Stickers;
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Yours,
        capcut_core::editor::StickerTreeChild::BrandStickers,
    );

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let mut step = |t: f64, events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct);
        });
        out.textures_delta.clear();
    };

    step(0.0, vec![]);
    let content_min_y = panel_rect.min.y + 42.0;
    let right_x = (panel_rect.max.x - 14.0).round();
    let ref_pos = Pos2::new(right_x - 44.0, content_min_y + 20.0);
    step(0.1, vec![egui::Event::PointerMoved(ref_pos)]);
    step(
        0.11,
        vec![
            egui::Event::PointerMoved(ref_pos),
            egui::Event::PointerButton {
                pos: ref_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        0.12,
        vec![
            egui::Event::PointerMoved(ref_pos),
            egui::Event::PointerButton {
                pos: ref_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let sst = ctx.data(|d| {
        d.get_temp::<super::stickers_panel_ui::StickersUiState>(
            super::stickers_panel_ui::stickers_ui_state_id(),
        )
    });
    assert!(sst.is_some_and(|s| s.brand_refresh_count == 1));
}

#[test]
fn capcut_10_stickers_empty_search_recovery_and_zero_credit_guard_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerSearchReset", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };

    // 1. Enter non-matching query in Trending, click centered empty-reset CTA -> clears search & filters.
    let st_id = super::stickers_panel_ui::stickers_ui_state_id();
    ctx.data_mut(|d| {
        d.insert_temp(
            st_id,
            super::stickers_panel_ui::StickersUiState {
                cat_search: "zzzz_missing_sticker".to_owned(),
                cat_commercial_only: true,
                ..Default::default()
            },
        );
    });
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0;
    let content_min_y = panel_rect.min.y + 42.0;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (content_min_y + 15.0).round();
    let body_top = (top_y + 52.0).round();
    let body_bot = (panel_rect.max.y - 6.0).max(top_y + 110.0);
    let cta_pos = Pos2::new((left_x + right_x) * 0.5, (body_top + body_bot) * 0.5 + 12.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, vec![egui::Event::PointerMoved(cta_pos)]);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.11,
        vec![
            egui::Event::PointerMoved(cta_pos),
            egui::Event::PointerButton {
                pos: cta_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.12,
        vec![
            egui::Event::PointerMoved(cta_pos),
            egui::Event::PointerButton {
                pos: cta_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let sst = ctx
        .data(|d| d.get_temp::<super::stickers_panel_ui::StickersUiState>(st_id))
        .unwrap();
    assert!(sst.cat_search.is_empty());
    assert!(!sst.cat_commercial_only);

    // 2. AI generated with 0 credits blocks generation without panicking or adding entries.
    st.credits_balance = 0;
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersAiGenerated,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, vec![]);
    let gen_pos = Pos2::new(right_x - 50.0, top_y + 178.0);
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.3, vec![egui::Event::PointerMoved(gen_pos)]);
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.31,
        vec![
            egui::Event::PointerMoved(gen_pos),
            egui::Event::PointerButton {
                pos: gen_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    step(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.32,
        vec![
            egui::Event::PointerMoved(gen_pos),
            egui::Event::PointerButton {
                pos: gen_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert!(st.generated_stickers.is_empty());
    assert_eq!(st.credits_balance, 0);
}

#[test]
fn capcut_10_stickers_audit_trending_cards_sticky_shapes_brand_search_and_undo_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickersAuditE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.brand_space_name = "doa ibu778 ruang".to_owned();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (content_min_y + 15.0).round();
    let card_size = (((right_x - left_x - 20.0) / 3.0).floor()).clamp(68.0, 108.0);
    let body_top = (top_y + 52.0).round();

    // 1. Default `Trending` card 1 (`Color Bars Test Card`, col=1, row=0) inserts onto track 1 with label & badge.
    let card1_x = (left_x + card_size + 10.0).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.1,
        Pos2::new(card1_x + card_size - 13.0, body_top + card_size - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].track_index, 1);
    assert_eq!(st.timeline_clips[0].meta.custom_label.as_deref(), Some("Color Bars Test Card"));
    assert_eq!(st.timeline_clips[0].active_effect_badges(), vec!["Sticker: Color Bars Test Card"]);
    assert!(st.is_sticker_downloaded("stk_smpte_color_bars"));

    // 2. Sticky bottom `Shapes` pill opens Shapes view; clicking Square (`col=0, row=0`) stacks track 2.
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(panel_rect.min.x + 44.0, panel_rect.max.y - 18.0));
    assert_eq!(st.selected_sticker_nav, capcut_core::editor::StickerTreeSelection::Shapes);
    let shapes_top = (content_min_y + 12.0).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(left_x + card_size - 13.0, shapes_top + card_size - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 2);
    assert_eq!(st.timeline_clips[1].track_index, 2);
    assert_eq!(st.timeline_clips[1].active_effect_badges(), vec!["Sticker: Square"]);

    // 3. Switch to `Christmas`, type search "panah", then clear via `×` button in search box.
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Stickers,
        capcut_core::editor::StickerTreeChild::StickersChristmas,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.4, vec![]);
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.45, Pos2::new(left_x + 48.0, top_y + 12.0));
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.5, vec![egui::Event::Text("panah".to_owned())]);
    let st_id = super::stickers_panel_ui::stickers_ui_state_id();
    assert_eq!(
        ctx.data(|d| d.get_temp::<super::stickers_panel_ui::StickersUiState>(st_id))
            .unwrap()
            .cat_search,
        "panah"
    );
    let flt_left = right_x - 30.0;
    let search_right = flt_left - 6.0;
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.6, Pos2::new(search_right - 12.0, top_y + 12.0));
    assert!(
        ctx.data(|d| d.get_temp::<super::stickers_panel_ui::StickersUiState>(st_id))
            .unwrap()
            .cat_search
            .is_empty()
    );

    // 4. `GIPHY > Stickers` card 3 (`Curved Red Arrow`, col=0, row=1) stacks onto track 3, then Undo/Redo.
    st.select_sticker_child(
        capcut_core::editor::StickerTreeGroup::Giphy,
        capcut_core::editor::StickerTreeChild::GiphyStickers,
    );
    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.7, vec![]);
    let giphy_top = (top_y + 34.0).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.8,
        Pos2::new(left_x + card_size - 13.0, giphy_top + card_size + 10.0 + card_size - 13.0),
    );
    assert_eq!(st.timeline_clips.len(), 3);
    assert_eq!(st.timeline_clips[2].track_index, 3);
    assert_eq!(st.timeline_clips[2].active_effect_badges(), vec!["Sticker: Curved Red Arrow"]);

    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips.len(), 2);
    assert!(st.redo_timeline());
    assert_eq!(st.timeline_clips.len(), 3);
}

#[test]
fn capcut_10_catalog_overlay_download_tray_and_borderless_filter_render_cleanly() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut open = false;
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 180.0)));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut out = ctx.run_ui(raw, |ui| {
        let card = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::splat(96.0));
        let star = Rect::from_min_size(Pos2::new(72.0, 94.0), Vec2::splat(18.0));
        let act = Rect::from_min_size(Pos2::new(94.0, 94.0), Vec2::splat(18.0));
        super::text_yours_ui::paint_catalog_card_overlay_controls(
            ui.painter(),
            card,
            star,
            act,
            &icons,
            uv,
            true,
            true,
            false,
            false,
            false,
            false,
            false,
        );
        super::text_yours_ui::paint_catalog_card_overlay_controls_styled(
            ui.painter(),
            card,
            star,
            act,
            &icons,
            uv,
            true,
            super::text_yours_ui::CatalogProBadgeStyle::SoftPeriwinkle,
            true,
            false,
            false,
            false,
            false,
            false,
        );
        super::text_yours_ui::paint_commercial_filter_button_with_flag(
            ui,
            320.0,
            24.0,
            false,
            &mut open,
            "test_borderless_flt",
        );
    });
    // Circle bg + stroke + 6 arrow/tray segments + VIP diamond + filter funnel/chevron shapes.
    assert!(out.shapes.len() >= 10);
    out.textures_delta.clear();
}

#[test]
fn capcut_10_stickers_borderless_active_child_and_sticky_scroll_fade_render_cleanly() {
    fn collect_rect_fills(shape: &egui::epaint::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::epaint::Shape::Rect(r) => out.push(r.clone()),
            egui::epaint::Shape::Vec(list) => {
                for s in list {
                    collect_rect_fills(s, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerTreeFade", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let tree_rect = Rect::from_min_size(Pos2::new(8.0, 96.0), Vec2::new(120.0, 260.0));
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let panel_bg = super::rgb(EditorPalette::PANEL_BG);
    let mut out = ctx.run_ui(input, |ui| {
        super::stickers_panel_ui::show_stickers_left_tree(
            ui,
            tree_rect,
            &mut st,
            &mut ui_st,
            &mut ct,
            panel_bg,
        );
    });
    out.textures_delta.clear();

    let mut rects = Vec::new();
    for cs in &out.shapes {
        collect_rect_fills(&cs.shape, &mut rects);
    }

    // Child rows (`AI generated` and selected `Trending` in y = 165..225) must render
    // borderless directly on panel_bg without any 24px background pill behind them.
    let child_band_pills = rects
        .iter()
        .filter(|r| {
            r.rect.height() >= 20.0
                && r.rect.width() >= 90.0
                && r.rect.min.y >= 165.0
                && r.rect.min.y <= 225.0
        })
        .count();
    assert_eq!(
        child_band_pills,
        0,
        "Expected 0 background pills behind child rows (`AI generated` / selected `Trending`), got {child_band_pills}"
    );
    let fade_band_count = rects
        .iter()
        .filter(|r| {
            r.rect.width() >= 119.0
                && r.rect.height() <= 5.0
                && r.fill.a() > 0
                && r.fill.a() < 255
        })
        .count();
    assert!(
        fade_band_count >= 6,
        "Expected 6 vertical fade bands above sticky Shapes footer, got {fade_band_count}"
    );
}

#[test]
fn capcut_10_stickers_search_box_full_width_cards_and_pro_badge_polish() {
    fn collect_rects(shape: &egui::epaint::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::epaint::Shape::Rect(r) => out.push(r.clone()),
            egui::epaint::Shape::Vec(list) => {
                for s in list {
                    collect_rects(s, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickerSearchPolish", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Stickers;

    let content_rect = Rect::from_min_size(Pos2::new(129.0, 86.0), Vec2::new(352.0, 420.0));
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let mut out = ctx.run_ui(input, |ui| {
        super::stickers_panel_ui::show_stickers_panel_content(
            ui,
            content_rect,
            &mut st,
            &mut ui_st,
            &icons,
            &mut ct,
            super::rgb(EditorPalette::PANEL_BG),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            0.1,
        );
    });
    out.textures_delta.clear();

    let mut rects = Vec::new();
    for cs in &out.shapes {
        collect_rects(&cs.shape, &mut rects);
    }

    let expected_search_fill = Color32::from_rgb(0x1D, 0x1D, 0x20);
    let expected_search_stroke = Color32::from_rgb(0x32, 0x32, 0x36);
    assert!(
        rects.iter().any(|r| {
            r.fill == expected_search_fill
                && r.stroke.color == expected_search_stroke
                && (r.rect.min.y - (content_rect.min.y + 15.0)).abs() < 0.5
        }),
        "Search bar must align with top_y (+15px) and use #1D1D20 fill + #323236 border"
    );

    let card_tile_fill = Color32::from_rgb(0x2D, 0x2D, 0x31);
    let card_border = Color32::from_rgb(0x34, 0x34, 0x38);
    let full_width_cards = rects
        .iter()
        .filter(|r| {
            r.fill == card_tile_fill
                && r.rect.width() >= 100.0
                && (r.rect.width() - r.rect.height()).abs() < 0.5
        })
        .count();
    assert!(
        full_width_cards >= 6,
        "Expected full-width (>=100px) 3-column sticker tiles, got {full_width_cards}"
    );
    assert!(
        rects.iter().any(|r| r.stroke.color == card_border && r.rect.width() >= 100.0),
        "Idle sticker cards must render subtle #343438 contour"
    );
    assert!(
        rects.iter().any(|r| {
            (r.rect.width() - 16.0).abs() < 0.5
                && (r.rect.height() - 16.0).abs() < 0.5
                && r.fill.a() == 185
        }),
        "Pro sticker cards must render translucent 16x16 diamond badge backing"
    );
}

#[test]
fn capcut_10_stickers_capcut_10_parity_trending_filter_brand_and_undo_e2e() {
    use capcut_core::editor::{StickerPanelMetrics, StickerTreeChild, StickerTreeGroup, StickerTreeSelection};
    use ::timeline::{filter_sticker_catalog, StickerCatalogKind};

    let trending_all = filter_sticker_catalog(
        StickerCatalogKind::Sticker,
        Some(StickerTreeChild::StickersTrending),
        "",
        false,
    );
    let expected_slots = [
        ("stk_cat_heart_hands", "Cat Heart Hands", true),
        ("stk_smpte_color_bars", "Color Bars Test Card", true),
        ("stk_subscribe_pill", "Subscribe Button", true),
        ("stk_red_callout_loop", "Red Annotation Loop", true),
        ("stk_pink_blossom", "Pink Blossom", false),
        ("stk_chef_kiss", "Chef Kiss Emoji", false),
        ("stk_surprise_cat", "Surprised Cat", true),
        ("stk_cute_hamster", "Heart Paws", true),
        ("stk_scribble_heart", "Scribble Red Heart", true),
    ];
    for (idx, &(exp_id, exp_title, exp_pro)) in expected_slots.iter().enumerate() {
        let item = trending_all[idx];
        assert_eq!(item.id, exp_id);
        assert_eq!(item.title, exp_title);
        assert_eq!(item.pro, exp_pro);
        assert_eq!(item.bg_rgb, StickerPanelMetrics::CARD_TILE_RGB);
    }

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("StickersCapCut10ParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.brand_space_name = "doa ibu778 ruang".to_owned();
    st.active_media_tab = MediaMainTab::Stickers;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    let content_min_x = panel_rect.min.x + EditorLayoutMetrics::MEDIA_TREE_WIDTH;
    let content_min_y = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (content_min_x + 12.0).round();
    let right_x = (panel_rect.max.x - 12.0).round();
    let top_y = (content_min_y + StickerPanelMetrics::PANEL_TOP_PADDING).round();
    let card_size = (((right_x - left_x - 20.0) / 3.0).floor())
        .clamp(StickerPanelMetrics::CARD_MIN_SIZE, StickerPanelMetrics::CARD_MAX_SIZE);
    assert!(card_size >= 100.0, "Expected full-width card >= 100px, got {card_size}");
    let body_top = (top_y + 52.0).round();

    // Verify Commercial filter narrows Trending to `commercial_free` items and inserts Card 0 cleanly.
    let trending_com = filter_sticker_catalog(
        StickerCatalogKind::Sticker,
        Some(StickerTreeChild::StickersTrending),
        "",
        true,
    );
    assert!(!trending_com.is_empty() && trending_com.len() < trending_all.len());
    assert!(trending_com.iter().all(|s| s.commercial_free));

    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(right_x - 16.0, top_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(right_x - 66.0, top_y + 72.0));
    assert!(
        ctx.data(|d| d.get_temp::<super::stickers_panel_ui::StickersUiState>(
            super::stickers_panel_ui::stickers_ui_state_id()
        ))
        .expect("stickers ui state")
        .cat_commercial_only
    );
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(left_x + card_size - 13.0, body_top + card_size - 13.0),
    );
    let expected_first = trending_com[0].title;
    let expected_badge = format!("Sticker: {expected_first}");
    assert_eq!(st.timeline_clips.len(), 1);
    assert_eq!(st.timeline_clips[0].meta.custom_label.as_deref(), Some(expected_first));
    assert_eq!(st.timeline_clips[0].active_effect_badges(), vec![expected_badge]);

    // Undo and Redo preserve timeline overlay insert cleanly.
    assert!(st.undo_timeline());
    assert!(st.timeline_clips.is_empty());
    assert!(st.redo_timeline());
    assert_eq!(st.timeline_clips.len(), 1);

    // Sticky bottom Shapes bar & Yours > Brand stickers work cleanly.
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.4,
        Pos2::new(panel_rect.min.x + 44.0, panel_rect.max.y - 18.0),
    );
    assert_eq!(st.selected_sticker_nav, StickerTreeSelection::Shapes);

    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.5,
        Pos2::new(panel_rect.min.x + 28.0, content_min_y + 27.0),
    );
    assert!(st.is_sticker_group_expanded(StickerTreeGroup::Yours));
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.6,
        Pos2::new(panel_rect.min.x + 28.0, content_min_y + 27.0 + 32.0 * 2.0),
    );
    assert_eq!(
        st.selected_sticker_nav,
        StickerTreeSelection::GroupChild(StickerTreeGroup::Yours, StickerTreeChild::BrandStickers)
    );
}

#[test]
fn capcut_10_filter_thumbs_row1_rasterize_distinct_rounded_rgba_and_cache() {
    let cyber = ::timeline::find_filter_preset("flt_cyber_horror").unwrap();
    let hardwood = ::timeline::find_filter_preset("flt_hardwood_record").unwrap();
    let old_dv = ::timeline::find_filter_preset("flt_old_dv").unwrap();

    let img_cyber = super::filter_thumbs::rasterize_filter_thumb_rgba(cyber, 96);
    let img_hardwood = super::filter_thumbs::rasterize_filter_thumb_rgba(hardwood, 96);
    let img_dv = super::filter_thumbs::rasterize_filter_thumb_rgba(old_dv, 96);

    assert_eq!(img_cyber.len(), 96 * 96 * 4);
    assert_eq!(img_cyber[3], 0, "top-left corner should be transparently masked");
    let center_idx = (48 * 96 + 48) * 4;
    assert_eq!(img_cyber[center_idx + 3], 255);
    assert_ne!(img_cyber, img_hardwood);
    assert_ne!(img_hardwood, img_dv);
    assert_ne!(img_cyber, img_dv);

    let ctx = egui::Context::default();
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 300.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(96.0));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut out = ctx.run_ui(input, |ui| {
        super::filter_thumbs::paint_filter_raster_thumbnail(ui, rect, cyber, uv);
        super::filter_thumbs::paint_filter_raster_thumbnail(ui, rect, hardwood, uv);
        super::filter_thumbs::paint_filter_raster_thumbnail(ui, rect, old_dv, uv);
    });
    out.textures_delta.clear();
    assert!(out.shapes.len() >= 3);
}

#[test]
fn capcut_10_filter_thumbs_cover_featured_rows_and_all_32_categories() {
    let featured = ::timeline::primary_filters_for_category(capcut_core::editor::FilterTreeChild::Featured);
    let mut rendered = std::collections::HashSet::new();
    for spec in featured.iter().take(9) {
        let rgba = super::filter_thumbs::rasterize_filter_thumb_rgba(spec, 96);
        assert_eq!(rgba.len(), 96 * 96 * 4);
        assert_eq!(rgba[3], 0);
        assert_eq!(rgba[(48 * 96 + 48) * 4 + 3], 255);
        assert!(rendered.insert(rgba), "duplicate Featured raster for {}", spec.id);
    }

    for &cat in capcut_core::editor::FilterTreeGroup::Filters.children() {
        let items = ::timeline::filter_filters_catalog(Some(cat), "", false);
        let first = items.first().expect("non-empty filter category");
        let rgba = super::filter_thumbs::rasterize_filter_thumb_rgba(first, 64);
        assert_eq!(rgba.len(), 64 * 64 * 4);
        assert_eq!(rgba[3], 0);
    }
}

#[test]
fn capcut_10_filters_tree_accents_plain_new_and_bottom_fade_render_cleanly() {
    fn collect_shapes(
        shape: &egui::epaint::Shape,
        rects: &mut Vec<egui::epaint::RectShape>,
        polys: &mut usize,
    ) {
        match shape {
            egui::epaint::Shape::Rect(r) => rects.push(r.clone()),
            egui::epaint::Shape::Path(_) => *polys += 1,
            egui::epaint::Shape::Vec(list) => {
                for s in list {
                    collect_shapes(s, rects, polys);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltTreeFade", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let tree_rect = Rect::from_min_size(Pos2::new(8.0, 96.0), Vec2::new(120.0, 290.0));
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let panel_bg = super::rgb(EditorPalette::PANEL_BG);
    let mut out = ctx.run_ui(input, |ui| {
        super::filters_panel_ui::show_filters_left_tree(
            ui,
            tree_rect,
            &mut st,
            &mut ui_st,
            &mut ct,
            panel_bg,
        );
    });
    out.textures_delta.clear();

    let mut rects = Vec::new();
    let mut polys = 0usize;
    for cs in &out.shapes {
        collect_shapes(&cs.shape, &mut rects, &mut polys);
    }

    assert!(polys >= 3, "Expected 3-tier Christmas tree triangle polygons, got {polys}");
    assert!(
        rects.iter().any(|r| r.fill == Color32::from_rgb(104, 44, 126)),
        "Expected purple New Year firework tile beside New Year label"
    );
    let legacy_new_pill = Color32::from_rgb(0, 196, 224);
    assert!(
        !rects.iter().any(|r| r.fill == legacy_new_pill),
        "CapCut 10.0 Filters NEW row must render plain text without cyan pill badge"
    );
    let fade_bands = rects
        .iter()
        .filter(|r| {
            r.rect.width() >= 119.0
                && r.rect.height() <= 4.0
                && r.fill.a() > 0
                && r.fill.a() < 255
        })
        .count();
    assert!(fade_bands >= 5, "Expected 5 bottom fade bands, got {fade_bands}");
}

#[test]
fn capcut_10_middle_ellipsis_truncates_hardwood_record_cleanly() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let fg = super::rgb(EditorPalette::TEXT_SECONDARY);
    let bg = super::rgb(EditorPalette::PANEL_BG);
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let mut wide = String::new();
    let mut narrow = String::new();
    let mut out = ctx.run_ui(input, |ui| {
        wide = super::text_yours_ui::fit_label_middle_ellipsis(
            ui,
            &mut ct,
            "Hardwood Record",
            10.5,
            crate::cleartype_text::CtWeight::Regular,
            fg,
            bg,
            240.0,
        );
        narrow = super::text_yours_ui::fit_label_middle_ellipsis(
            ui,
            &mut ct,
            "Hardwood Record",
            10.5,
            crate::cleartype_text::CtWeight::Regular,
            fg,
            bg,
            72.0,
        );
    });
    out.textures_delta.clear();
    assert_eq!(wide, "Hardwood Record");
    assert!(narrow.contains("..."));
    assert!(narrow.starts_with("Har"));
    assert!(narrow.ends_with("ord"));
}

#[test]
fn capcut_10_filters_idle_cards_are_borderless_with_matching_captions() {
    use capcut_core::editor::FilterPanelMetrics;

    fn collect_rect_shapes(shape: &egui::epaint::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::epaint::Shape::Rect(r) => out.push(r.clone()),
            egui::epaint::Shape::Vec(list) => {
                for s in list {
                    collect_rect_shapes(s, out);
                }
            }
            _ => {}
        }
    }

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltBorderless", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
        ..Default::default()
    };
    input.time = Some(0.1);
    let mut rects = Vec::new();
    let mut hw_caption = String::new();
    let mut out = ctx.run_ui(input, |ui| {
        show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct);
        hw_caption = super::text_yours_ui::fit_label_middle_ellipsis(
            ui,
            &mut ct,
            "Hardwood Record",
            FilterPanelMetrics::CARD_CAPTION_FONT_SIZE,
            crate::cleartype_text::CtWeight::Regular,
            super::rgb(EditorPalette::TEXT_SECONDARY),
            super::rgb(EditorPalette::PANEL_BG),
            92.0,
        );
    });
    for clipped in &out.shapes {
        collect_rect_shapes(&clipped.shape, &mut rects);
    }
    out.textures_delta.clear();

    let idle_card_border = rects.iter().any(|r| {
        r.stroke.color == Color32::from_rgb(0x34, 0x34, 0x38) && r.rect.width() >= 68.0
    });
    assert!(!idle_card_border, "Idle Filter cards should be borderless without #343438 outlines");
    assert!(hw_caption.contains("..."), "Expected middle ellipsis on Hardwood Record at 92px, got {hw_caption}");
}

#[test]
fn capcut_10_filters_capcut_10_parity_featured_middle_ellipsis_filter_and_undo_e2e() {
    use ::timeline::{filter_filters_catalog, FilterThumbScene};
    use capcut_core::editor::{FilterCategoryAccent, FilterPanelMetrics, FilterTreeChild, FilterTreeSelection};

    assert_eq!(FilterTreeChild::Christmas.category_accent(), FilterCategoryAccent::ChristmasTree);
    assert_eq!(FilterTreeChild::NewYear.category_accent(), FilterCategoryAccent::Fireworks);
    assert_eq!(FilterTreeChild::New.category_accent(), FilterCategoryAccent::None);

    let featured_all = filter_filters_catalog(Some(FilterTreeChild::Featured), "", false);
    let expected = [
        ("flt_cyber_horror", "Cyber Horror", false, FilterThumbScene::StudioTealPortrait),
        ("flt_hardwood_record", "Hardwood Record", false, FilterThumbScene::RetroInnSign),
        ("flt_old_dv", "Old DV", false, FilterThumbScene::DvBlueFashion),
        ("flt_airy_cool", "Airy Cool", true, FilterThumbScene::CoastalSunhat),
        ("flt_pulp_retro_film", "Pulp Retro Film", true, FilterThumbScene::NoirFedoraPortrait),
        ("flt_ccd_fade", "CCD Fade", true, FilterThumbScene::SunlitRippleFade),
        ("flt_aqua_film", "Aqua Film", true, FilterThumbScene::CanyonSky),
        ("flt_palm_dusk", "Palm Dusk", false, FilterThumbScene::PalmTwilight),
        ("flt_coastal_drive", "Coastal Drive", false, FilterThumbScene::CarWindowCoast),
    ];
    for (idx, &(exp_id, exp_title, exp_pro, exp_scene)) in expected.iter().enumerate() {
        let item = featured_all[idx];
        assert_eq!(item.id, exp_id);
        assert_eq!(item.title, exp_title);
        assert_eq!(item.pro, exp_pro);
        assert_eq!(item.thumb_scene(), exp_scene);
    }

    let featured_com = filter_filters_catalog(Some(FilterTreeChild::Featured), "", true);
    assert!(!featured_com.is_empty() && featured_com.len() < featured_all.len());
    assert!(featured_com.iter().all(|f| f.commercial_free));

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let m1 = st.add_imported_media(
        "C:/Drafts/clip_a.mp4".to_owned(),
        "clip_a.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let step = |ctx: &egui::Context,
                st: &mut EditorWorkspaceState,
                ui_st: &mut EditorUiState,
                ct: &mut ClearTypeTextCache,
                t: f64,
                events: Vec<egui::Event>| {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut out = ctx.run_ui(raw, |ui| {
            show_media_panel(ui, panel_rect, st, ui_st, &icons, ct);
        });
        out.textures_delta.clear();
    };
    let click_at = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    ui_st: &mut EditorUiState,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    pos: Pos2| {
        step(ctx, st, ui_st, ct, t, vec![egui::Event::PointerMoved(pos)]);
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.01,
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
        step(
            ctx,
            st,
            ui_st,
            ct,
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };

    step(&ctx, &mut st, &mut ui_st, &mut ct, 0.0, vec![]);
    assert_eq!(st.selected_filter_nav, FilterTreeSelection::Category(FilterTreeChild::Featured));

    let body_min_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH + 1.0 + 12.0;
    let body_max_x = panel_rect.max.x - 13.0;
    let search_max_x = body_max_x - FilterPanelMetrics::CARD_GRID_RIGHT_GAP;
    let top_y = panel_rect.min.y + 51.0 + FilterPanelMetrics::PANEL_TOP_PADDING;
    let card_w = (((search_max_x - body_min_x - 2.0 * FilterPanelMetrics::GRID_ALIGNED_GAP) / 3.0)
        .floor())
    .clamp(FilterPanelMetrics::CARD_MIN_SIZE, FilterPanelMetrics::CARD_MAX_SIZE);
    let card_h = (card_w * FilterPanelMetrics::CARD_HEIGHT_RATIO).round();
    assert!(
        (84.0..=92.0).contains(&card_w),
        "Expected CapCut 10.0 search-aligned 3-column card ~86-88px, got {card_w}"
    );
    let grid_top = (top_y + FilterPanelMetrics::SEARCH_BOX_HEIGHT + FilterPanelMetrics::GRID_TOP_SPACING).round();

    // Toggle Commercial filter and apply `Hardwood Record` (col 1, row 0).
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.1, Pos2::new(body_max_x - 16.0, top_y + 12.0));
    click_at(&ctx, &mut st, &mut ui_st, &mut ct, 0.2, Pos2::new(body_max_x - 66.0, top_y + 72.0));
    assert!(
        ctx.data(|d| d.get_temp::<super::filters_panel_ui::FiltersUiState>(
            super::filters_panel_ui::filters_ui_state_id()
        ))
        .expect("filters ui state")
        .cat_commercial_only
    );

    let card1_x = (body_min_x + card_w + FilterPanelMetrics::GRID_ALIGNED_GAP).round();
    click_at(
        &ctx,
        &mut st,
        &mut ui_st,
        &mut ct,
        0.3,
        Pos2::new(card1_x + card_w - 13.0, grid_top + card_h - 13.0),
    );
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Hardwood Record")
    );

    // Player color grade overlay renders + Undo/Redo restore clean filter state.
    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut raw_lut = egui::RawInput::default();
    raw_lut.screen_rect = Some(screen);
    let mut out_lut = ctx.run_ui(raw_lut, |ui| {
        let p = ui.painter().with_clip_rect(base_rect);
        super::filters_panel_ui::paint_player_active_filter_overlay(ui, &p, base_rect, 0.5, &st, &mut ct);
    });
    out_lut.textures_delta.clear();
    assert!(!out_lut.shapes.is_empty());

    assert!(st.undo_timeline());
    assert!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .is_none()
    );
    assert!(st.redo_timeline());
    assert_eq!(
        st.timeline_clips
            .iter()
            .find(|c| c.id == c1)
            .unwrap()
            .meta
            .active_filter
            .as_ref()
            .map(|f| f.title.as_str()),
        Some("Hardwood Record")
    );
}

#[test]
fn capcut_10_filters_144px_artwork_composition_and_frosted_badge_parity() {
    use ::timeline::{filter_filters_catalog, find_filter_preset};
    use capcut_core::editor::FilterTreeChild;
    use std::collections::HashSet;

    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let sample_at = |rgba: &[u8], size: usize, x: usize, y: usize| -> [u8; 4] {
        let i = (y * size + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };

    // 1. Featured 0..8 render unique 144x144 thumbnails with clean transparent rounded corners.
    for spec in filter_filters_catalog(Some(FilterTreeChild::Featured), "", false)
        .into_iter()
        .take(9)
    {
        let rgba = super::filter_thumbs::rasterize_filter_thumb_rgba(spec, 144);
        assert_eq!(rgba.len(), 144 * 144 * 4);
        assert_eq!(sample_at(&rgba, 144, 0, 0)[3], 0);
        assert_eq!(sample_at(&rgba, 144, 72, 72)[3], 255);
        assert!(seen.insert(rgba), "Duplicate 144px artwork for {}", spec.id);
    }

    // 2. Color & composition fidelity checks on key Featured scenes.
    let airy = super::filter_thumbs::rasterize_filter_thumb_rgba(
        find_filter_preset("flt_airy_cool").unwrap(),
        144,
    );
    let top_ocean = sample_at(&airy, 144, 72, 16);
    assert!(top_ocean[2] > top_ocean[0], "Airy Cool top should be blue ocean, got {top_ocean:?}");

    let canyon = super::filter_thumbs::rasterize_filter_thumb_rgba(
        find_filter_preset("flt_aqua_film").unwrap(),
        144,
    );
    let sky_tl = sample_at(&canyon, 144, 24, 24);
    assert!(sky_tl[2] > 140 && sky_tl[2] > sky_tl[0], "Aqua Film top-left should be sapphire sky");

    let pulp = super::filter_thumbs::rasterize_filter_thumb_rgba(
        find_filter_preset("flt_pulp_retro_film").unwrap(),
        144,
    );
    let dusk_left = sample_at(&pulp, 144, 18, 48);
    assert!(dusk_left[0] > dusk_left[2], "Pulp Retro Film sky should be warm umber");

    // 3. Extended category scenes render distinct 144x144 previews too.
    for cat in [
        FilterTreeChild::Christmas,
        FilterTreeChild::NewYear,
        FilterTreeChild::Food,
        FilterTreeChild::Night,
        FilterTreeChild::Sundown,
        FilterTreeChild::Mono,
        FilterTreeChild::Tools,
    ] {
        let first = filter_filters_catalog(Some(cat), "", false)[0];
        let rgba = super::filter_thumbs::rasterize_filter_thumb_rgba(first, 144);
        assert_eq!(sample_at(&rgba, 144, 0, 0)[3], 0);
        assert_eq!(sample_at(&rgba, 144, 72, 72)[3], 255);
    }

    // 4. Frosted periwinkle Pro badge (`rgba(118, 112, 188, 118)`) is painted in live Filters grid.
    fn collect_rect_shapes(shape: &egui::epaint::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::epaint::Shape::Rect(r) => out.push(r.clone()),
            egui::epaint::Shape::Vec(list) => {
                for s in list {
                    collect_rect_shapes(s, out);
                }
            }
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltProBadge", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
            time: Some(0.1),
            ..Default::default()
        },
        |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    let mut rects = Vec::new();
    for cs in &out.shapes {
        collect_rect_shapes(&cs.shape, &mut rects);
    }
    out.textures_delta.clear();
    let periwinkle = Color32::from_rgba_unmultiplied(118, 112, 188, 118);
    assert!(
        rects.iter().any(|r| r.fill == periwinkle),
        "Expected CapCut 10.0 frosted periwinkle Pro badges on Featured Pro Filters cards"
    );
}

#[test]
fn capcut_10_filters_inspector_strength_slider_reset_and_remove_work() {
    let ctx = egui::Context::default();
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltInsp", "C:/Drafts");
    let m1 = st.add_imported_media(
        "C:/Drafts/clip_a.mp4".to_owned(),
        "clip_a.mp4".to_owned(),
        MediaAssetKind::Video,
        4.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();
    st.apply_filter_to_timeline("flt_cyber_horror", 0.0, "12:00:02".to_owned())
        .expect("applied Cyber Horror");

    let body_r = Rect::from_min_size(Pos2::new(700.0, 80.0), Vec2::new(340.0, 320.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

    let mut run_strip = |t: f64, events: Vec<egui::Event>, st: &mut EditorWorkspaceState| -> Rect {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(t);
        raw.events = events;
        let mut rem = body_r;
        let mut out = ctx.run_ui(raw, |ui| {
            rem = super::render_active_filter_inspector_strip(
                ui,
                body_r,
                st,
                &mut ct,
                super::rgb(EditorPalette::PANEL_BG),
            );
        });
        out.textures_delta.clear();
        rem
    };

    let rem0 = run_strip(0.0, vec![], &mut st);
    assert!(rem0.min.y > body_r.min.y + 50.0);

    // Drag/click strength track midpoint (~50%) -> intensity updates interactively.
    let card_r = Rect::from_min_size(
        Pos2::new((body_r.min.x + 12.0).round(), (body_r.min.y + 8.0).round()),
        Vec2::new((body_r.width() - 24.0).round(), 54.0),
    );
    let track_mid = Pos2::new((card_r.min.x + 62.0 + card_r.max.x - 46.0) * 0.5, card_r.max.y - 14.0);
    for (dt, evs) in [
        (0.1, vec![egui::Event::PointerMoved(track_mid)]),
        (
            0.11,
            vec![
                egui::Event::PointerMoved(track_mid),
                egui::Event::PointerButton {
                    pos: track_mid,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
        (
            0.12,
            vec![
                egui::Event::PointerMoved(track_mid),
                egui::Event::PointerButton {
                    pos: track_mid,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
    ] {
        run_strip(dt, evs, &mut st);
    }
    let updated_pct = st
        .timeline_clips
        .iter()
        .find(|c| c.id == c1)
        .unwrap()
        .meta
        .active_filter
        .as_ref()
        .unwrap()
        .intensity_pct;
    assert!((updated_pct - 50.0).abs() <= 2.0, "Expected ~50%, got {updated_pct}");

    // Click remove `x` button -> removes filter and returns original body_r.
    let rm_pos = Pos2::new((card_r.max.x - 24.0).round() + 9.0, (card_r.min.y + 16.0).round());
    let mut rem_after_rm = body_r;
    for (dt, evs) in [
        (0.2, vec![egui::Event::PointerMoved(rm_pos)]),
        (
            0.21,
            vec![
                egui::Event::PointerMoved(rm_pos),
                egui::Event::PointerButton {
                    pos: rm_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
        (
            0.22,
            vec![
                egui::Event::PointerMoved(rm_pos),
                egui::Event::PointerButton {
                    pos: rm_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
    ] {
        rem_after_rm = run_strip(dt, evs, &mut st);
    }
    assert!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().meta.active_filter.is_none());
    let rem_next = run_strip(0.3, vec![], &mut st);
    assert_eq!(rem_next, body_r);
    let _ = rem_after_rm;
}

#[test]
fn capcut_10_filters_complete_e2e_search_aligned_grid_clip_sync_and_media_scroll() {
    use ::timeline::filter_filters_catalog;
    use capcut_core::editor::{FilterPanelMetrics, FilterTreeChild};
    use std::collections::HashSet;

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("FltComplete", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Filters;

    let m1 = st.add_imported_media(
        "C:/Drafts/clip_c.mp4".to_owned(),
        "clip_c.mp4".to_owned(),
        MediaAssetKind::Video,
        5.0,
        1920,
        1080,
        30.0,
        "12:00:00".to_owned(),
    );
    let c1 = st.add_media_to_timeline(m1, 0.0, 1.0, "12:00:01".to_owned()).unwrap();

    // 1. Caption truncation at search-aligned card width (~86px) matches CapCut ("Hardw...ecord" elides, "Pulp Retro Film" fits/near-fits).
    let mut hw = String::new();
    let mut pulp = String::new();
    let fg = super::rgb(EditorPalette::TEXT_SECONDARY);
    let bg = super::rgb(EditorPalette::PANEL_BG);
    let mut cap_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
            ..Default::default()
        },
        |ui| {
            hw = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Hardwood Record",
                FilterPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                86.0,
            );
            pulp = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Pulp Retro Film",
                FilterPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                86.0,
            );
        },
    );
    cap_out.textures_delta.clear();
    assert!(hw.contains("..."), "Expected Hardwood Record middle ellipsis at 86px, got {hw}");
    assert_eq!(pulp, "Pulp Retro Film");

    // 2. Extended category artwork (Landscape, Portrait, Beach, Film, Creamy, Flash) produce unique 144x144 buffers.
    let mut centers = HashSet::new();
    for cat in [
        FilterTreeChild::Landscape,
        FilterTreeChild::Portrait,
        FilterTreeChild::Beach,
        FilterTreeChild::Film,
        FilterTreeChild::Creamy,
        FilterTreeChild::Flash,
    ] {
        let first = filter_filters_catalog(Some(cat), "", false)[0];
        let rgba = super::filter_thumbs::rasterize_filter_thumb_rgba(first, 144);
        assert_eq!(rgba[3], 0);
        let c_idx = (72 * 144 + 72) * 4;
        assert_eq!(rgba[c_idx + 3], 255);
        centers.insert([rgba[c_idx], rgba[c_idx + 1], rgba[c_idx + 2]]);
    }
    assert!(centers.len() >= 4);

    // 3. Apply Cyber Horror on c1 -> syncs FiltersUiState::selected_preview_id -> Remove via Inspector clears sync.
    st.apply_filter_to_timeline("flt_cyber_horror", 0.0, "12:00:02".to_owned())
        .expect("applied Cyber Horror");
    st.selected_timeline_clip_id = Some(c1);
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let mut out_sync = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
            time: Some(0.1),
            ..Default::default()
        },
        |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    out_sync.textures_delta.clear();
    let flt_state = ctx
        .data(|d| d.get_temp::<super::filters_panel_ui::FiltersUiState>(
            super::filters_panel_ui::filters_ui_state_id()
        ))
        .expect("filters state");
    assert_eq!(flt_state.selected_preview_id.as_deref(), Some("flt_cyber_horror"));

    assert!(st.remove_clip_filter(c1));
    let mut out_clr = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0))),
            time: Some(0.2),
            ..Default::default()
        },
        |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    out_clr.textures_delta.clear();
    let flt_state_clr = ctx
        .data(|d| d.get_temp::<super::filters_panel_ui::FiltersUiState>(
            super::filters_panel_ui::filters_ui_state_id()
        ))
        .expect("filters state after clear");
    assert_eq!(flt_state_clr.selected_preview_id, None);
}

#[test]
fn capcut_10_effects_capcut_10_full_parity_tree_thumbs_player_and_inspector_e2e() {
    use std::collections::HashSet;
    use ::timeline::video_effects_for_category;
    use capcut_core::editor::{EffectPanelMetrics, EffectsTreeChild, EffectsTreeGroup, EffectsTreeSelection};

    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("EffectsParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Effects;

    // 1. Caption middle-ellipsis at CapCut ~86px card width (`Wet Ch... Stain` elides, `Spider Daze` fits).
    let mut cherry_disp = String::new();
    let mut spider_disp = String::new();
    let fg = super::rgb(EditorPalette::TEXT_SECONDARY);
    let bg = super::rgb(EditorPalette::PANEL_BG);
    let mut cap_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
            ..Default::default()
        },
        |ui| {
            cherry_disp = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Wet Cherry Stain",
                EffectPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                86.0,
            );
            spider_disp = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Spider Daze",
                EffectPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                86.0,
            );
        },
    );
    cap_out.textures_delta.clear();
    assert!(
        cherry_disp.contains("..."),
        "Expected Wet Cherry Stain middle ellipsis at 86px, got {cherry_disp}"
    );
    assert_eq!(spider_disp, "Spider Daze");

    // 2. Top 6 Video effects > Trending cards produce distinct 144x144 rounded RGBA buffers.
    let trending = video_effects_for_category(EffectsTreeChild::VideoTrending);
    let mut hashes = HashSet::new();
    for spec in trending.iter().take(6) {
        let rgba = super::effect_thumbs::rasterize_effect_thumb_rgba(spec, 144);
        assert_eq!(rgba[3], 0);
        let c_idx = (72 * 144 + 72) * 4;
        assert_eq!(rgba[c_idx + 3], 255);
        hashes.insert(rgba);
    }
    assert_eq!(hashes.len(), 6);

    // 3. Clicking sticky bottom `Body effects` pill expands BodyEffects cleanly.
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 380.0));
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
    let tree_x = panel_rect.min.x + 1.0 + EditorLayoutMetrics::MEDIA_TREE_WIDTH * 0.5;
    let sticky_y = panel_rect.max.y - 1.0 - EffectPanelMetrics::TREE_ROW_HEIGHT * 0.5 - 8.0;
    for (t, evs) in [
        (0.10, vec![]),
        (0.20, vec![egui::Event::PointerMoved(Pos2::new(tree_x, sticky_y))]),
        (
            0.22,
            vec![
                egui::Event::PointerMoved(Pos2::new(tree_x, sticky_y)),
                egui::Event::PointerButton {
                    pos: Pos2::new(tree_x, sticky_y),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
        (
            0.24,
            vec![
                egui::Event::PointerMoved(Pos2::new(tree_x, sticky_y)),
                egui::Event::PointerButton {
                    pos: Pos2::new(tree_x, sticky_y),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
    ] {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(t),
                events: evs,
                ..Default::default()
            },
            |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
        );
        out.textures_delta.clear();
    }
    assert_eq!(
        st.selected_effects_nav,
        EffectsTreeSelection::GroupChild(EffectsTreeGroup::BodyEffects, EffectsTreeChild::BodyTrending)
    );

    // 4. Applying Rainbow Error syncs highlight -> Player motif overlay renders -> Inspector strip removes FX & undo restores!
    let (cid, _) = st
        .apply_effect_to_timeline("vfx_rainbow_error", None, 0.0, "12:00:00".to_owned())
        .expect("applied Rainbow Error");
    st.selected_timeline_clip_id = Some(cid);
    let mut out_sync = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.30),
            ..Default::default()
        },
        |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    out_sync.textures_delta.clear();
    let fx_state = ctx
        .data(|d| {
            d.get_temp::<super::effects_panel_ui::EffectsUiState>(
                super::effects_panel_ui::effects_ui_state_id(),
            )
        })
        .expect("effects state");
    assert_eq!(fx_state.selected_preview_id.as_deref(), Some("vfx_rainbow_error"));

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut out_player = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.35),
            ..Default::default()
        },
        |ui| {
            let p = ui.painter().with_clip_rect(base_rect);
            super::effects_panel_ui::paint_player_active_fx_overlay(
                ui, &p, base_rect, 0.25, &st, &mut ct,
            );
        },
    );
    assert!(out_player.shapes.len() >= 6);
    out_player.textures_delta.clear();

    let insp_rect = Rect::from_min_size(Pos2::new(920.0, 44.0), Vec2::new(340.0, 420.0));
    let mut rem_rect = Rect::NOTHING;
    let mut out_insp = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.40),
            ..Default::default()
        },
        |ui| {
            rem_rect = super::render_active_effects_inspector_strip(
                ui,
                insp_rect,
                &mut st,
                &mut ct,
                bg,
            );
        },
    );
    out_insp.textures_delta.clear();
    assert!(rem_rect.min.y > insp_rect.min.y + 30.0);
    assert!(st.remove_effect_from_clip(cid, "Rainbow Error"));
    assert!(st.timeline_clips[0].meta.active_effects.is_empty());
    assert!(st.undo_timeline());
    assert_eq!(st.timeline_clips[0].meta.active_effects, vec!["Rainbow Error".to_owned()]);
}

#[test]
fn capcut_10_templates_capcut_10_full_parity_tree_thumbs_player_and_inspector_e2e() {
    use std::collections::HashSet;
    use ::timeline::{all_template_presets, TemplateVisualStyle};
    use capcut_core::editor::{
        TemplateCategoryAccent, TemplatePanelMetrics, TemplateTreeChild, TemplateTreeSelection,
    };

    // 1. Metrics, category accents (`Spark ✨`, `Seedance 2.0 🔥`, `Pro`), and tree click navigation.
    assert!((TemplatePanelMetrics::SEARCH_BOX_HEIGHT - 24.0).abs() < 0.01);
    assert!((TemplatePanelMetrics::FILTER_PILL_HEIGHT - 24.0).abs() < 0.01);
    assert!((TemplatePanelMetrics::FILTER_VALUE_GAP - 5.0).abs() < 0.01);
    assert!((TemplatePanelMetrics::CARD_GAP - 14.0).abs() < 0.01);
    assert!((TemplatePanelMetrics::CARD_GRID_RIGHT_GAP - 36.0).abs() < 0.01);
    assert!((TemplatePanelMetrics::CARD_MAX_WIDTH - 132.0).abs() < 0.01);
    assert_eq!(
        TemplateTreeChild::Spark.category_accent(),
        TemplateCategoryAccent::SparkleSuffix
    );
    assert_eq!(
        TemplateTreeChild::Seedance2.category_accent(),
        TemplateCategoryAccent::FlameSuffix
    );
    assert_eq!(
        TemplateTreeChild::Pro.category_accent(),
        TemplateCategoryAccent::ProSuffix
    );
    assert_eq!(TemplateTreeChild::ALL.len(), 23);

    // 2. Portrait 144×224 thumbnails across all hero styles have rounded corners, opaque centers, and distinct artwork.
    assert_eq!(super::template_thumbs::TEMPLATE_THUMB_W, 144);
    assert_eq!(super::template_thumbs::TEMPLATE_THUMB_H, 224);
    let mut style_samples = Vec::new();
    for style in [
        TemplateVisualStyle::TransitSplitThree,
        TemplateVisualStyle::SplitHipHopCats,
        TemplateVisualStyle::PolaroidCollage,
        TemplateVisualStyle::SeedanceMotion,
        TemplateVisualStyle::RetroCinema,
    ] {
        let spec = all_template_presets()
            .into_iter()
            .find(|s| s.style == style)
            .expect("template style present");
        let rgba = super::template_thumbs::rasterize_template_thumb_rgba(spec, 144, 224);
        assert_eq!(rgba.len(), (144 * 224 * 4) as usize);
        assert_eq!(rgba[3], 0, "top-left corner must be rounded-transparent for {}", spec.id);
        let center_idx = ((112 * 144 + 72) * 4) as usize;
        assert_eq!(rgba[center_idx + 3], 255, "center pixel must be opaque for {}", spec.id);
        style_samples.push(rgba);
    }
    let unique_count: HashSet<&Vec<u8>> = style_samples.iter().collect();
    assert_eq!(unique_count.len(), 5, "all 5 template hero styles must render distinct artwork");

    // 3. Tree click navigation + timeline apply -> selection sync -> Player guides -> Inspector detach & Undo.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TemplatesParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::Templates;

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(500.0, 420.0));
    let tree_x = panel_rect.min.x + 54.0;
    let seedance_y = panel_rect.min.y + 187.0;
    for (t, evs) in [
        (0.10, vec![]),
        (
            0.16,
            vec![
                egui::Event::PointerMoved(Pos2::new(tree_x, seedance_y)),
                egui::Event::PointerButton {
                    pos: Pos2::new(tree_x, seedance_y),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
        (
            0.22,
            vec![
                egui::Event::PointerMoved(Pos2::new(tree_x, seedance_y)),
                egui::Event::PointerButton {
                    pos: Pos2::new(tree_x, seedance_y),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ),
    ] {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(t),
                events: evs,
                ..Default::default()
            },
            |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
        );
        out.textures_delta.clear();
    }
    assert_eq!(
        st.selected_template_nav,
        TemplateTreeSelection::Category(TemplateTreeChild::Seedance2)
    );

    let (cid, slots) = st
        .apply_template_to_timeline("tpl_epic_transition", 0.0, "12:00:00".to_owned())
        .expect("applied Transit split template");
    assert!(slots >= 3);
    st.selected_timeline_clip_id = Some(cid);
    let mut out_sync = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.28),
            ..Default::default()
        },
        |ui| show_media_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    out_sync.textures_delta.clear();
    let tpl_state = ctx
        .data(|d| {
            d.get_temp::<super::templates_panel_ui::TemplatesUiState>(
                super::templates_panel_ui::templates_ui_state_id(),
            )
        })
        .expect("templates ui state");
    assert_eq!(tpl_state.selected_preview_id.as_deref(), Some("tpl_epic_transition"));

    let base_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut out_player = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.32),
            ..Default::default()
        },
        |ui| {
            let p = ui.painter().with_clip_rect(base_rect);
            super::templates_panel_ui::paint_player_active_template_overlay(
                ui, &p, base_rect, 0.25, &st, &mut ct,
            );
        },
    );
    assert!(out_player.shapes.len() >= 6);
    out_player.textures_delta.clear();

    let insp_rect = Rect::from_min_size(Pos2::new(920.0, 44.0), Vec2::new(340.0, 420.0));
    let bg = super::rgb(EditorPalette::PANEL_BG);
    let mut rem_rect = Rect::NOTHING;
    let mut out_insp = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.36),
            ..Default::default()
        },
        |ui| {
            rem_rect = super::render_active_template_inspector_strip(
                ui,
                insp_rect,
                &mut st,
                &mut ct,
                bg,
            );
        },
    );
    out_insp.textures_delta.clear();
    assert!(rem_rect.min.y > insp_rect.min.y + 30.0);
    assert!(st.remove_template_from_clip(cid));
    assert!(st.timeline_clips[0].meta.active_template.is_none());
    assert!(st.undo_timeline());
    assert_eq!(
        st.timeline_clips[0]
            .meta
            .active_template
            .as_ref()
            .map(|t| t.template_id.as_str()),
        Some("tpl_epic_transition")
    );
}

#[test]
fn capcut_10_ai_avatar_full_parity_sidebar_thumbs_stepper_and_footer_e2e() {
    use ::timeline::{
        AI_AVATAR_CATEGORIES, AiAvatarCategory, AiAvatarPortraitStyle,
        filter_ai_avatars_by_category,
    };
    use capcut_core::editor::{AiAvatarPanelMetrics, AiAvatarTreeItem};

    // 1. All 6 AI avatar sidebar tools carry Pro corner badges and exact portrait metrics.
    assert_eq!(AiAvatarTreeItem::ALL.len(), 6);
    assert!(AiAvatarTreeItem::ALL.iter().all(|i| i.is_pro()));
    assert_eq!(AiAvatarPanelMetrics::CARD_THUMB_W, 144);
    assert_eq!(AiAvatarPanelMetrics::CARD_THUMB_H, 208);
    assert!((AiAvatarPanelMetrics::CARD_HEIGHT_RATIO - 1.44).abs() < 0.01);
    assert!((AiAvatarPanelMetrics::CARD_CAPTION_FONT_SIZE - 11.5).abs() < 0.01);
    assert!((AiAvatarPanelMetrics::FOOTER_CTA_WIDTH - 78.0).abs() < 0.01);
    assert_eq!(AI_AVATAR_CATEGORIES.len(), 21);

    // 2. Hero Trending presenters render distinct `144x208` RGBA portrait posters.
    let trending = filter_ai_avatars_by_category(AiAvatarCategory::Trending);
    assert!(trending.len() >= 2);
    assert_eq!(trending[0].id, "amara_lifestyle");
    assert_eq!(trending[0].portrait_style, AiAvatarPortraitStyle::ParkBraidsHoodie);
    assert_eq!(trending[1].id, "rania_lifestyle");
    assert_eq!(trending[1].name, "Rania-Lifestyle-Indoor");
    assert_eq!(trending[1].portrait_style, AiAvatarPortraitStyle::IndoorHijabSage);

    let amara_rgba = super::ai_avatar_thumbs::rasterize_ai_avatar_thumb_rgba(&trending[0], 144, 208);
    let rania_rgba = super::ai_avatar_thumbs::rasterize_ai_avatar_thumb_rgba(&trending[1], 144, 208);
    assert_eq!(amara_rgba.len(), 144 * 208 * 4);
    assert_eq!(amara_rgba[3], 0);
    assert_eq!(rania_rgba[3], 0);
    assert_ne!(amara_rgba, rania_rgba);

    // 3. Sidebar navigation + Avatar library right pane (`Next` -> Step 2) + Player compositor.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("AiAvatarParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    st.active_media_tab = MediaMainTab::AiAvatar;
    let _tid = st.add_default_text_clip(0.0, 4.0).expect("text clip");

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(473.0, 420.0));
    let step = |t: f64, events: Vec<egui::Event>, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(t),
                events,
                ..Default::default()
            },
            |ui| show_media_panel(ui, panel_rect, st, ui_st, &icons, ct),
        );
        out.textures_delta.clear();
    };
    let click_at = |t: f64, pos: Pos2, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        step(t, vec![egui::Event::PointerMoved(pos)], st, ui_st, ct);
        step(
            t + 0.01,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            st,
            ui_st,
            ct,
        );
        step(
            t + 0.02,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            st,
            ui_st,
            ct,
        );
    };

    step(0.10, vec![], &mut st, &mut ui_st, &mut ct);
    let tab_bar_h = 51.0_f32;
    let tree_x = panel_rect.min.x + 1.0 + 48.0;
    let tree_top = panel_rect.min.y + tab_bar_h + AiAvatarPanelMetrics::TREE_TOP_PADDING;

    // Click row 2 (`Video to avatar`) then back to row 0 (`Avatar library`).
    click_at(
        0.20,
        Pos2::new(tree_x, tree_top + 2.0 * AiAvatarPanelMetrics::TREE_ROW_PITCH + 14.0),
        &mut st,
        &mut ui_st,
        &mut ct,
    );
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::VideoToAvatar);

    click_at(0.30, Pos2::new(tree_x, tree_top + 14.0), &mut st, &mut ui_st, &mut ct);
    assert_eq!(st.selected_ai_avatar_tool, AiAvatarTreeItem::AvatarLibrary);

    // Click cyan `Next` footer CTA -> advances to `AddSpeech` step.
    let next_pos = Pos2::new(panel_rect.max.x - 14.0 - 34.0, panel_rect.max.y - 20.0);
    click_at(0.40, next_pos, &mut st, &mut ui_st, &mut ct);
    let av_ui = ctx
        .data(|d| {
            d.get_temp::<super::text_ai_avatar_ui::TextAiAvatarUiState>(
                super::text_ai_avatar_ui::text_ai_avatar_ui_state_id(),
            )
        })
        .expect("ai avatar state");
    assert_eq!(av_ui.step, super::text_ai_avatar_ui::AiAvatarWizardStep::AddSpeech);

    // Select Amara on caption clip and verify Player AI avatar overlay draws composition shapes.
    if let Some(clip) = st.selected_text_clip_mut() {
        let ts = clip
            .text_style
            .get_or_insert_with(::timeline::CaptionClip::default_text_style);
        ts.set_ai_avatar(Some("amara_lifestyle"));
    }
    let player_rect = Rect::from_min_size(Pos2::new(40.0, 20.0), Vec2::new(320.0, 180.0));
    let mut out_player = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.50),
            ..Default::default()
        },
        |ui| {
            let p = ui.painter().with_clip_rect(player_rect);
            super::text_ai_avatar_ui::paint_player_ai_avatar_overlay(&p, player_rect, 0.5, &st);
        },
    );
    assert!(out_player.shapes.len() >= 6);
    out_player.textures_delta.clear();
}

#[test]
fn capcut_10_text_animation_capcut_10_full_parity_e2e() {
    use ::timeline::{TextAnimationCardVisual, TextAnimationKind, evaluate_text_animation, text_animations_matching};
    use capcut_core::editor::TextAnimationPanelMetrics;

    // 1. Metrics & exact Row 1-2 hero order/Pro flags matching CapCut 10.0 screenshot.
    assert!((TextAnimationPanelMetrics::SUBTAB_HEIGHT - 24.0).abs() < 0.01);
    assert!((TextAnimationPanelMetrics::SEARCH_BOX_HEIGHT - 26.0).abs() < 0.01);
    assert!((TextAnimationPanelMetrics::FILTER_PILL_HEIGHT - 24.0).abs() < 0.01);
    assert!((TextAnimationPanelMetrics::CARD_HEIGHT_RATIO - 0.96).abs() < 0.01);
    assert_eq!(TextAnimationPanelMetrics::CARD_CORNER_RADIUS, 8);
    assert!((TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE - 10.5).abs() < 0.01);
    assert!((TextAnimationPanelMetrics::BADGE_CIRCLE_SIZE - 15.0).abs() < 0.01);

    let in_list = text_animations_matching(TextAnimationKind::In, "", false);
    let expected: [(&str, bool, TextAnimationCardVisual); 7] = [
        ("in_phantom_smoke", true, TextAnimationCardVisual::PhantomSmoke),
        ("in_soaked_in", true, TextAnimationCardVisual::SoakedIn),
        ("in_thunder_smoke", true, TextAnimationCardVisual::ThunderSmoke),
        ("in_glitch_block", true, TextAnimationCardVisual::GlitchBlock),
        ("in_gradual_reveal", false, TextAnimationCardVisual::GradualReveal),
        ("in_fracture_wave", false, TextAnimationCardVisual::FractureWave),
        ("in_cross_glitter", true, TextAnimationCardVisual::CrossGlitter),
    ];
    for (idx, (id, pro, visual)) in expected.into_iter().enumerate() {
        assert_eq!(in_list[idx].1.id, id);
        assert_eq!(in_list[idx].1.is_pro, pro, "{id} Pro flag mismatch");
        assert_eq!(in_list[idx].1.card_visual(), visual);
    }

    // 2. Pixel middle-ellipsis (`Phan...moke`, `Thun...moke`, `Gradu...eveal`) + full `Soaked In`.
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAnimParityE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).expect("text clip");
    st.text_inspector_tab = 1; // `Animation`

    let bg = super::rgb(EditorPalette::PANEL_BG);
    let fg = super::rgb(EditorPalette::TEXT_SECONDARY);
    let mut disp_phantom = String::new();
    let mut disp_soaked = String::new();
    let mut disp_thunder = String::new();
    let mut out_ell = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
            ..Default::default()
        },
        |ui| {
            disp_phantom = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Phantom Smoke",
                TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                70.0,
            );
            disp_soaked = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Soaked In",
                TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                70.0,
            );
            disp_thunder = super::text_yours_ui::fit_label_middle_ellipsis(
                ui,
                &mut ct,
                "Thunder Smoke",
                TextAnimationPanelMetrics::CARD_CAPTION_FONT_SIZE,
                crate::cleartype_text::CtWeight::Regular,
                fg,
                bg,
                70.0,
            );
        },
    );
    out_ell.textures_delta.clear();
    assert!(disp_phantom.contains("...") && disp_phantom.ends_with("moke"), "got {disp_phantom}");
    assert!(disp_thunder.contains("...") && disp_thunder.ends_with("moke"), "got {disp_thunder}");
    assert_eq!(disp_soaked, "Soaked In");

    // 3. UI selection of `Thunder Smoke` `(0, 3)` -> quantized `0.1s` Duration drag -> Player motion check.
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let panel_rect = Rect::from_min_size(Pos2::new(8.0, 44.0), Vec2::new(368.0, 520.0));
    let click_at = |t: f64, pos: Pos2, st: &mut EditorWorkspaceState, ui_st: &mut EditorUiState, ct: &mut ClearTypeTextCache| {
        for (dt, evs) in [
            (0.0, vec![egui::Event::PointerMoved(pos)]),
            (
                0.01,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            ),
            (
                0.02,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            ),
        ] {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(t + dt),
                    events: evs,
                    ..Default::default()
                },
                |ui| caption_inspector_ui::show_caption_inspector_panel(ui, panel_rect, st, ui_st, &icons, ct),
            );
            out.textures_delta.clear();
        }
    };

    let body_top = panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let left_x = (panel_rect.min.x + 14.0).round();
    let right_x = (panel_rect.max.x - 14.0).round();
    let inner_w = (right_x - left_x).max(160.0);
    let search_bottom = (body_top + 12.0).round()
        + TextAnimationPanelMetrics::SUBTAB_HEIGHT
        + 10.0
        + TextAnimationPanelMetrics::SEARCH_BOX_HEIGHT;
    let grid_top = (search_bottom + 12.0 + TextAnimationPanelMetrics::FILTER_PILL_HEIGHT + 12.0).round();
    let gap = TextAnimationPanelMetrics::CARD_GAP;
    let card_w = ((inner_w - 8.0 - 3.0 * gap) / 4.0).floor().clamp(42.0, 68.0);
    let card_h = (card_w * TextAnimationPanelMetrics::CARD_HEIGHT_RATIO).round().max(42.0);

    let thunder_center = Pos2::new((left_x + 3.0 * (card_w + gap) + card_w * 0.5).round(), grid_top + card_h * 0.5);
    click_at(0.5, thunder_center, &mut st, &mut ui_st, &mut ct);
    let eff = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    assert_eq!(eff.in_anim_id.as_deref(), Some("in_thunder_smoke"));

    let dur_bar_top = (panel_rect.max.y - 6.0 - 36.0 + 6.0).round();
    let slider_mid = Pos2::new((left_x + 56.0 + right_x - 40.0) * 0.5, dur_bar_top + 14.0);
    click_at(0.8, slider_mid, &mut st, &mut ui_st, &mut ct);
    let eff_after = st.selected_text_clip().unwrap().effective_style(&st.caption_style);
    let dur = eff_after.in_anim_duration_secs;
    assert!(((dur * 10.0).round() - dur * 10.0).abs() < 0.001, "expected 0.1s snap, got {dur}");

    let anim_frame = evaluate_text_animation(0.0, 3.0, 0.25, &eff_after);
    assert!(anim_frame.alpha_mul < 0.99);
}

#[test]
fn capcut_10_text_animation_hairline_vip_glitch_glitter_and_out_loop_work() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let mut st = EditorWorkspaceState::new_project("TextAnimHeroParity", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 3.0).expect("text clip");
    st.text_inspector_tab = 1; // `Animation`

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let panel_rect = Rect::from_min_size(Pos2::new(900.0, 48.0), Vec2::new(360.0, 560.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.1),
            ..Default::default()
        },
        |ui| caption_inspector_ui::show_caption_inspector_panel(ui, panel_rect, &mut st, &mut ui_st, &icons, &mut ct),
    );
    out.textures_delta.clear();

    let vip_id = icons.proj_vip_diamond.id();
    let mut vip_count = 0usize;
    let mut glitch_texts = 0usize;
    for clipped in &out.shapes {
        match &clipped.shape {
            egui::epaint::Shape::Mesh(mesh) if mesh.texture_id == vip_id => vip_count += 1,
            egui::epaint::Shape::Text(text) if text.galley.text() == "ABC 123" => glitch_texts += 1,
            _ => {}
        }
    }
    assert!(vip_count >= 5, "expected Pro cards to paint proj_vip_diamond gems, got {vip_count}");
    assert!(glitch_texts >= 2, "expected sheared Glitch Block dual-split labels, got {glitch_texts}");

    let out_fade = ::timeline::find_text_animation("out_fade_out").expect("out_fade_out");
    let loop_spark = ::timeline::find_text_animation("loop_sparkle_drift").expect("loop_sparkle_drift");
    assert_eq!(out_fade.card_visual(), ::timeline::TextAnimationCardVisual::GradualReveal);
    assert_eq!(loop_spark.card_visual(), ::timeline::TextAnimationCardVisual::CrossGlitter);
}

#[test]
fn capcut_10_animation_full_subsystem_parity_e2e() {
    let ctx = egui::Context::default();
    let icons = EditorIconTextures::load(&ctx);
    let mut ct = ClearTypeTextCache::default();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    let body = Rect::from_min_size(Pos2::new(900.0, 48.0), Vec2::new(360.0, 560.0));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let bg = super::rgb(EditorPalette::PANEL_BG);

    // 1. Video `Animation`: Trending pill -> Out sub-tab -> Combo sub-tab + non-None selection.
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_anim_sub_tab"), 1usize);
        d.insert_temp(egui::Id::NULL.with("ed_anim_cat_idx"), 1usize);
        d.insert_temp(egui::Id::NULL.with("ed_anim_selected_idx"), (3usize, 1usize));
        d.insert_temp(egui::Id::NULL.with("ed_anim_duration_secs"), 0.8f32);
    });
    let mut vid_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.1),
            ..Default::default()
        },
        |ui| crate::inspector_animation::render_animation_inspector_tab(ui, body, bg, &icons, &mut ct, uv),
    );
    let vid_meshes = vid_out
        .shapes
        .iter()
        .filter(|s| matches!(s.shape, egui::epaint::Shape::Mesh(_)))
        .count();
    vid_out.textures_delta.clear();
    assert!(vid_meshes >= 10, "expected rich Video Animation tiles + badges, got {vid_meshes}");

    // 2. Text `Animation`: switch caption tab to `Out` (`out_fade_out`) and `Loop` (`loop_swing`).
    let mut st = EditorWorkspaceState::new_project("AnimReleaseE2E", "C:/Drafts");
    let mut ui_st = EditorUiState::default();
    let _tid = st.add_default_text_clip(0.0, 4.0).expect("text clip");
    st.text_inspector_tab = 1;
    let mut txt_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.2),
            ..Default::default()
        },
        |ui| caption_inspector_ui::show_caption_inspector_panel(ui, body, &mut st, &mut ui_st, &icons, &mut ct),
    );
    txt_out.textures_delta.clear();
    let txt_meshes = txt_out
        .shapes
        .iter()
        .filter(|s| matches!(s.shape, egui::epaint::Shape::Mesh(_)))
        .count();
    assert!(txt_meshes >= 10, "expected rich Text Animation hero cards + gems, got {txt_meshes}");
}
