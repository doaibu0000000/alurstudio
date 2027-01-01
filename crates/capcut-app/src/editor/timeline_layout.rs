use super::*;

/// Exact CapCut 9.9 Timeline canvas geometry (`MainTimeLine.qml`: `timeLineHeader`, `timeLinePlaceHolder`,
/// `TimelineCursor`, and `ScrollBar.horizontal`).
#[derive(Debug, Clone, Copy)]
pub(super) struct TimelineCanvasLayout {
    pub(super) header_divider: Rect,
    pub(super) drop_rect: Rect,
    pub(super) placeholder_icon: Rect,
    pub(super) playhead_min_x: f32,
    pub(super) playhead_max_x: f32,
    pub(super) playhead_head: Rect,
    pub(super) playhead_stem: Rect,
    pub(super) scrollbar_rect: Rect,
}

/// Computes pixel-exact Timeline canvas rects matching `MainTimeLine.qml` and REA measurements:
/// - `timeLineHeader`: `foldWidth = 28px`, `1px` `#141414` border at `panel.min.x + 27` from `tb.max.y + 27` to `panel.max.y`
/// - `timeLinePlaceHolder`: `left = panel.min.x + 78` (`28 + 50`), `right = panel.max.x - 6`, `height = 70`, `32×32` icon at `leftMargin: 16`
/// - `TimelineCursor`: `14×14` handle flush at `y = tb.max.y`, `2px` stem ending `6px` above scrollbar
/// - `ScrollBar.horizontal`: `height = 6`, `2px` above panel bottom, starting `3px` right of `header_divider`.
#[cfg(test)]
pub(super) fn compute_timeline_canvas_layout(
    panel_rect: Rect,
    tb_rect: Rect,
    playhead_fraction: f32,
    header_folded: bool,
) -> TimelineCanvasLayout {
    compute_timeline_canvas_layout_ex(panel_rect, tb_rect, playhead_fraction, header_folded, false)
}

/// Same as [`compute_timeline_canvas_layout`], but with `header_expanded = true` the `timeLineHeader`
/// widens to CapCut's populated `124px` track header (`TimeLineTrackHeader.qml`: video/lock/hide/mute/more).
pub(super) fn compute_timeline_canvas_layout_ex(
    panel_rect: Rect,
    tb_rect: Rect,
    playhead_fraction: f32,
    header_folded: bool,
    header_expanded: bool,
) -> TimelineCanvasLayout {
    let header_w: f32 = match (header_expanded, header_folded) {
        (true, false) => 124.0, // Populated expanded (`TimeLineTrackHeader.qml`: 5 icons)
        (true, true) => 28.0,   // Populated folded (`MainTimeLine.qml`: `foldWidth = 28`, centered `...`)
        (false, false) => 28.0, // Empty unfolded (`foldWidth = 28`)
        (false, true) => 6.0,   // Empty folded slim edge
    };
    const RULER_H: f32 = 27.0;  // `timelineRuler.rulerHeightSpan`
    const TIME_LEFT_MARGIN: f32 = 50.0; // `VECContext.timelineOffset` -> `28 + 50 = 78px`
    const END_SHADOW_W: f32 = 6.0; // `timelineEndShadow.width`
    const SCROLLBAR_H: f32 = 6.0;
    const SCROLLBAR_BOTTOM_MARGIN: f32 = 2.0;

    let header_div_x = (panel_rect.min.x + header_w - 1.0).round();
    let header_divider = Rect::from_min_max(
        Pos2::new(header_div_x, (tb_rect.max.y + RULER_H).round()),
        Pos2::new(header_div_x + 1.0, panel_rect.max.y.round()),
    );

    let sb_max_y = (panel_rect.max.y - SCROLLBAR_BOTTOM_MARGIN).round();
    let sb_min_y = sb_max_y - SCROLLBAR_H;
    let scrollbar_rect = Rect::from_min_max(
        Pos2::new((header_div_x + 3.0).round(), sb_min_y),
        Pos2::new((panel_rect.max.x - END_SHADOW_W).max(header_div_x + 28.0).round(), sb_max_y),
    );

    let flicker_top = (tb_rect.max.y + RULER_H).round();
    let flicker_bottom = (sb_min_y - 4.0).max(flicker_top + 40.0).round();
    let drop_left = (header_div_x + 1.0 + TIME_LEFT_MARGIN).round();
    let drop_right = (panel_rect.max.x - END_SHADOW_W).max(drop_left + 120.0).round();
    let drop_h = 70.0_f32.min((flicker_bottom - flicker_top - 12.0).max(40.0)).round();
    let drop_top = ((flicker_top + flicker_bottom - drop_h) * 0.5).round();
    let drop_rect = Rect::from_min_size(
        Pos2::new(drop_left, drop_top),
        Vec2::new(drop_right - drop_left, drop_h),
    );

    let placeholder_icon = Rect::from_min_size(
        Pos2::new((drop_rect.min.x + 16.0).round(), (drop_rect.center().y - 16.0).round()),
        Vec2::splat(32.0),
    );

    let playhead_min_x = drop_left;
    let playhead_max_x = (drop_right - 14.0).max(playhead_min_x + 10.0).round();
    let playhead_x = (playhead_min_x
        + playhead_fraction.clamp(0.0, 1.0) * (playhead_max_x - playhead_min_x))
        .round();
    let playhead_head = Rect::from_min_size(
        Pos2::new((playhead_x - 7.0).round(), tb_rect.max.y.round()),
        Vec2::splat(14.0),
    );
    let stem_bottom = (sb_min_y - 6.0).max(playhead_head.max.y + 8.0).round();
    let playhead_stem = Rect::from_min_max(
        Pos2::new(playhead_x - 1.0, playhead_head.max.y),
        Pos2::new(playhead_x + 1.0, stem_bottom),
    );

    TimelineCanvasLayout {
        header_divider,
        drop_rect,
        placeholder_icon,
        playhead_min_x,
        playhead_max_x,
        playhead_head,
        playhead_stem,
        scrollbar_rect,
    }
}

/// Minimum supported Timeline pixels-per-second floor (`0.0005 px/s`), allowing multi-hour clips
/// (`07:40:08:08` -> `~0.0065 px/s`, `10:00:00` / `20:00:00` ruler) with exact scrubbing & trimming.
pub(super) const MIN_TIMELINE_PX_PER_SEC: f32 = 0.0005;

/// Timeline horizontal scale: exactly `16 px/s` at CapCut's default zoom (`zoom_level = 0.35`,
/// `00:10` major ticks every `160px`), doubling / halving per `0.1` zoom step across
/// `[TimelineToolState::MIN_LONG_ZOOM_LEVEL, 1.0]`.
pub(super) fn timeline_px_per_sec(zoom_level: f32) -> f32 {
    16.0 * 2.0_f32.powf((zoom_level.clamp(TimelineToolState::MIN_LONG_ZOOM_LEVEL, 1.0) - 0.35) * 10.0)
}

/// CapCut 9.9 REA (`VECreator.dll` `MainTimeLineCanvasModelImpl::setPixelSize` `0x182706f6f`,
/// constant `[0x18a6d5048] = 0x3fd3333333333333 = 0.3`): trailing empty canvas slack after the
/// last clip equals `30%` of the scrollable timeline viewport width.
pub(super) const TIMELINE_TRAILING_SLACK_RATIO: f32 = 0.3;

/// Computes CapCut 9.9's exact `timeLineFlicker.contentWidth` and `maxContentX`
/// (`MainTimeLineCanvasModelImpl::setPixelSize` `0x182706f5b–0x182706f81` + `0x182709090`
/// + `MainTimeLine.qml` L411, L1153).
pub(super) fn compute_timeline_scroll_bounds(
    duration_secs: f64,
    px_per_sec: f32,
    viewport_w: f32,
    time_left_margin: f32,
    has_clips: bool,
) -> (f32, f32) {
    let vp = viewport_w.max(60.0);
    let left_margin = time_left_margin.max(0.0);
    if !has_clips {
        return (vp, 0.0);
    }
    let min_canvas_w = (vp - left_margin).max(0.0);
    let candidate_w = (duration_secs.max(0.0) as f32) * px_per_sec.max(MIN_TIMELINE_PX_PER_SEC)
        + vp * TIMELINE_TRAILING_SLACK_RATIO;
    let canvas_w = candidate_w.max(min_canvas_w);
    let flicker_content_w = left_margin + canvas_w;
    let max_scroll_x = (flicker_content_w - vp).max(0.0);
    (flicker_content_w, max_scroll_x)
}

/// Computes the post-zoom `timeline_scroll_x` (`contentX`) that locks the playhead at its exact
/// pre-zoom screen X across every zoom input (`Ctrl+Wheel`, trackpad pinch, toolbar `-`/`+`/slider,
/// and `Ctrl+-`/`Ctrl++`), matching CapCut 9.9 `MainTimeLineCanvasModelImpl::setPixelSize`
/// (`0x182706eb9–0x182706f21`) + `onPixelSizeChanged` (`0x1826a7576–0x1826a761a`).
pub(super) fn compute_playhead_anchored_scroll_x(
    playhead_secs: f64,
    duration_secs: f64,
    old_pps: f32,
    new_pps: f32,
    old_scroll_x: f32,
    viewport_w: f32,
    time_left_margin: f32,
) -> f32 {
    let old_cursor_x = (playhead_secs.max(0.0) as f32) * old_pps.max(MIN_TIMELINE_PX_PER_SEC);
    let old_screen_offset = old_cursor_x - old_scroll_x;
    let new_cursor_x = (playhead_secs.max(0.0) as f32) * new_pps.max(MIN_TIMELINE_PX_PER_SEC);
    let (_, new_max_scroll_x) =
        compute_timeline_scroll_bounds(duration_secs, new_pps, viewport_w, time_left_margin, true);
    (new_cursor_x - old_screen_offset).clamp(0.0, new_max_scroll_x)
}

/// CapCut 9.9 REA (`VECreator.dll` `0x1826ee8bb`, constant `[0x18a6d53d8] = 0x4024000000000000 = 10.0`):
/// when playback auto-pages the zoomed Timeline, the playhead reappears at `viewport_w / 10.0`
/// (`10%` of viewport width from the left edge).
pub(super) const TIMELINE_PLAYBACK_PAGE_INSET_DIVISOR: f32 = 10.0;

/// Updates `scroll_x` (`contentX`) and `follow_suppressed` (`!0xaa3`) during Timeline playback,
/// matching CapCut 9.9 `VECreator.dll` `0x1826a73ec–0x1826a747c` + `vtable+0x170` (`0x1826ee840`).
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_playback_playhead_follow_scroll(
    is_playing: bool,
    manual_scroll: bool,
    playhead_secs: f64,
    px_per_sec: f32,
    scroll_x: f32,
    viewport_w: f32,
    time_left_margin: f32,
    max_scroll_x: f32,
    follow_suppressed: bool,
) -> (f32, bool) {
    let max_s = max_scroll_x.max(0.0);
    let clamped_scroll = scroll_x.clamp(0.0, max_s);
    if !is_playing {
        return (clamped_scroll, false);
    }
    if manual_scroll {
        return (clamped_scroll, true);
    }
    let vp = viewport_w.max(60.0);
    let cursor_flicker_x =
        time_left_margin.max(0.0) + (playhead_secs.max(0.0) as f32) * px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    if cursor_flicker_x >= clamped_scroll && cursor_flicker_x <= clamped_scroll + vp {
        (clamped_scroll, false)
    } else if !follow_suppressed {
        let left_inset = vp / TIMELINE_PLAYBACK_PAGE_INSET_DIVISOR;
        let paged_scroll = (cursor_flicker_x - left_inset).clamp(0.0, max_s);
        (paged_scroll, false)
    } else {
        (clamped_scroll, true)
    }
}

/// CapCut 10.0 `MainTimeLine.qml:445` -> `QtQuick/Controls/Basic/ScrollBar.qml` vertical scrollbar
/// auto-hide timing constants: `opacity = 0.0` at rest, `0.75` when active, `450ms` `PauseAnimation`
/// hold, and `200ms` `NumberAnimation` linear fade-out to `0.0`.
pub(super) const TIMELINE_VSB_ACTIVE_OPACITY: f32 = 0.75;
pub(super) const TIMELINE_VSB_PAUSE_SECS: f64 = 0.45;
pub(super) const TIMELINE_VSB_FADE_SECS: f64 = 0.20;

/// Advances the Qt Quick Controls 2 `Basic/ScrollBar.qml` opacity state machine for the Timeline
/// vertical scrollbar (`MainTimeLine.qml:445`). Returns `true` while an active hold/fade timer
/// requires continued repaints.
pub(super) fn step_timeline_vscroll_opacity(
    opacity: &mut f32,
    active_prev: &mut bool,
    inactive_since: &mut Option<f64>,
    active_now: bool,
    now: f64,
) -> bool {
    let mut needs_repaint = false;
    if active_now {
        *opacity = TIMELINE_VSB_ACTIVE_OPACITY;
        *inactive_since = None;
    } else {
        if *active_prev {
            *inactive_since = Some(now);
        }
        if let Some(since) = *inactive_since {
            let elapsed = (now - since).max(0.0);
            if elapsed < TIMELINE_VSB_PAUSE_SECS {
                *opacity = TIMELINE_VSB_ACTIVE_OPACITY;
                needs_repaint = true;
            } else if elapsed < TIMELINE_VSB_PAUSE_SECS + TIMELINE_VSB_FADE_SECS {
                let t = ((elapsed - TIMELINE_VSB_PAUSE_SECS) / TIMELINE_VSB_FADE_SECS) as f32;
                *opacity = (TIMELINE_VSB_ACTIVE_OPACITY * (1.0 - t))
                    .clamp(0.0, TIMELINE_VSB_ACTIVE_OPACITY);
                needs_repaint = true;
            } else {
                *opacity = 0.0;
                *inactive_since = None;
            }
        } else {
            *opacity = 0.0;
        }
    }
    *active_prev = active_now;
    needs_repaint
}

/// Populated main-track geometry (`MainTimeLineTrackBase.qml` + `TimeLineTrackHeader.qml`).
#[derive(Debug, Clone, Copy)]
pub(super) struct MainTrackLayout {
    /// Full-width `74px` main track row (clip vertical extent).
    pub(super) lane: Rect,
    /// `video | lock | hide | mute | more` `16×16` header icons (`24px` pitch, first centered at `+15px`).
    pub(super) header_icons: [Rect; 5],
    /// `38×38` `Cover` tile, `rightMargin: 8` left of `00:00`.
    pub(super) cover: Rect,
}

/// CapCut 10.0 REA timeline track stack constants (`VECConstKeys` + `MainTimeLineVideoTrack.qml`
/// + `MainTimeLineTrackBase.qml` + `MainTimeLineFollowSegments.qml` + `MainTimeLine.qml:1172-1193`):
/// - Empty main-track drop placeholder height: `48px` inside a `50px` lane (`1st` drag in CapCut).
/// - Secondary/overlay video clip height: `50px` inside `52px` lane (`kSegmentVerticalGap = 1px`).
/// - Vertical gap between adjacent track lanes (`kTrackGap`): `2px` (`4px` clip-to-clip visual gap).
/// - Floating drag ghost height (`MainTimeLineFollowSegments.qml`): `50px`.
/// - Upper reserved empty drop band above topmost overlay track: `47px` (pixel-verified `427 -> 474`).
/// - Lower scroll padding below Main Track at bottom scroll: `52px` (pixel-verified `581..632`).
/// - `bottomAdsorbRect` top apron above pinned Main Track: `8px` (`1px #000000` + `7px #2F2F2F`).
pub(super) const TIMELINE_EMPTY_MAIN_CLIP_H: f32 = 48.0;
#[cfg(test)]
pub(super) const TIMELINE_OVERLAY_CLIP_H: f32 = 50.0;
/// CapCut 10.0 `VECConstKeys::kAudioTrackHeight` (`VECreator.dll` `0x1811dd430 = 50.0`):
/// `50px` audio track lane = `48px` audio clip + `1px` top/bottom `kSegmentVerticalGap`.
pub(super) const TIMELINE_AUDIO_CLIP_H: f32 = 48.0;
pub(super) const TIMELINE_SEGMENT_V_GAP: f32 = 1.0;
pub(super) const TIMELINE_TRACK_GAP: f32 = 2.0;
/// CapCut 10.0 Caption/Text track lane (`MainTimeLineTrackBase.qml` + `VECreator.dll` REA):
/// `24px` track lane = `22px` terracotta caption bar + `1px` top/bottom `TIMELINE_SEGMENT_V_GAP`,
/// separated from adjacent caption lanes and the topmost video track by `TIMELINE_TRACK_GAP = 2px`
/// (`26px` pitch, `4px` total dark clearance between caption pill bottom and video clip top).
pub(super) const TIMELINE_CAPTION_BAR_H: f32 = 22.0;
pub(super) const TIMELINE_CAPTION_LANE_H: f32 = TIMELINE_CAPTION_BAR_H + TIMELINE_SEGMENT_V_GAP * 2.0;
pub(super) const TIMELINE_DRAG_GHOST_H: f32 = 50.0;
pub(super) const TIMELINE_UPPER_RESERVED_AREA: f32 = 47.0;
pub(super) const TIMELINE_LOWER_RESERVED_AREA: f32 = 52.0;
/// CapCut 10.0 `VECreator.dll` `MainTimeLineCanvasModelImpl::updateTrackLayout`
/// (`0x18275d650` / `0x18275d65d` / `0x1811dd747`): `48.0px` upper/lower canvas reserves
/// and `76.0px` default Main Track reference height used when centering/anchoring tracks.
pub(super) const TIMELINE_CANVAS_UPPER_RESERVED: f32 = 48.0;
pub(super) const TIMELINE_CANVAS_LOWER_RESERVED: f32 = 48.0;
pub(super) const TIMELINE_DEFAULT_MAIN_TRACK_H: f32 = 76.0;
pub(super) const TIMELINE_BOTTOM_ADSORB_APRON: f32 = 8.0;

#[derive(Debug, Clone, Copy)]
pub(super) struct OverlayTrackLayout {
    pub(super) track_index: usize,
    /// Full track lane (`52px` tall = `50px` clip + `1px` top/bottom `kSegmentVerticalGap`).
    pub(super) lane: Rect,
    pub(super) clip_min_y: f32,
    pub(super) clip_h: f32,
    /// `video | lock | hide | mute | more (...)` `16×16` header icons (`24px` pitch).
    pub(super) header_icons: [Rect; 5],
}

#[derive(Debug, Clone, Copy)]
pub(super) struct AudioTrackLayout {
    pub(super) track_index: usize,
    pub(super) slot: usize,
    /// Full track lane (`50px` tall = `48px` clip + `1px` top/bottom `kSegmentVerticalGap`).
    pub(super) lane: Rect,
    pub(super) clip_min_y: f32,
    pub(super) clip_h: f32,
    /// `audio | lock | (unused hide slot) | mute | more (...)` `16×16` header icons (`24px` pitch).
    pub(super) header_icons: [Rect; 5],
}

#[derive(Debug, Clone)]
pub(super) struct TimelineTrackStackLayout {
    /// Main video track (`track_index == 0`) lane (`clip_h + 2px`), `Cover`, and header icons.
    pub(super) main: MainTrackLayout,
    pub(super) main_clip_min_y: f32,
    pub(super) main_clip_h: f32,
    /// Overlay video tracks (`track_index = 1..=N`) ordered bottom-to-top above the main track.
    pub(super) overlays: Vec<OverlayTrackLayout>,
    /// Dedicated Audio tracks (`track_index = AUDIO_TRACK_INDEX_BASE + slot`) ordered top-to-bottom below the main track.
    pub(super) audio_tracks: Vec<AudioTrackLayout>,
    /// Maximum vertical scroll offset in logical px (`0.0` when all tracks fit without scrolling).
    pub(super) max_scroll_y: f32,
    /// Clamped vertical scroll offset actually applied to this layout.
    pub(super) scroll_y: f32,
    /// CapCut `bottomAdsorbRect` (`Fill_Background_Level4` `#2F2F2F` + `1px #000000` top hairline)
    /// pinning the Main Track at the bottom when overlay tracks push its natural bottom past `vp_bot`.
    pub(super) bottom_adsorb_rect: Option<Rect>,
    /// Maximum visible Y for overlay tracks and overlay left headers (`adsorb_top` when adsorbed,
    /// else `vp_bot`), allowing lower overlay tracks to peek cleanly behind `bottomAdsorbRect`.
    pub(super) overlay_clip_max_y: f32,
}

impl TimelineTrackStackLayout {
    pub(super) fn clip_vertical_band(&self, track_index: usize) -> (f32, f32) {
        if track_index == 0 {
            (self.main_clip_min_y, self.main_clip_h)
        } else if is_audio_track_index(track_index) {
            if let Some(au) = self.audio_tracks.iter().find(|a| a.track_index == track_index) {
                (au.clip_min_y, au.clip_h)
            } else {
                (
                    self.main.lane.max.y + TIMELINE_TRACK_GAP + TIMELINE_SEGMENT_V_GAP,
                    TIMELINE_AUDIO_CLIP_H,
                )
            }
        } else if let Some(ov) = self.overlays.iter().find(|o| o.track_index == track_index) {
            (ov.clip_min_y, ov.clip_h)
        } else {
            (self.main_clip_min_y, self.main_clip_h)
        }
    }
}

/// Computes CapCut 10.0 `MainTimeLineTrackBase.qml` (`x: viewModel.x` = `00:00` / `origin_x`)
/// visible track lane rectangle inside `clip_bounds`, keeping the `50px` left gutter
/// (`header_divider.max.x .. origin_x`, beneath `Cover`) clean `#262626` when unscrolled.
#[inline]
pub(super) fn compute_track_lane_canvas_rect(
    origin_x: f32,
    lane: Rect,
    clip_bounds: Rect,
) -> Rect {
    let left = origin_x.round().max(clip_bounds.min.x);
    if left >= clip_bounds.max.x {
        return Rect::NOTHING;
    }
    Rect::from_min_max(
        Pos2::new(left, lane.min.y),
        Pos2::new(clip_bounds.max.x, lane.max.y),
    )
    .intersect(clip_bounds)
}

/// Computes the vertical stack of the main video track (`track_index == 0`) plus any overlay video
/// tracks (`track_index >= 1`), delegating to [`compute_timeline_track_stack_with_audio`] with `0` audio tracks.
#[cfg(test)]
pub(super) fn compute_timeline_track_stack(
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    main_clip_h: f32,
    overlay_count: usize,
    scroll_x: f32,
    scroll_y: f32,
) -> TimelineTrackStackLayout {
    compute_timeline_track_stack_with_audio(
        panel_rect,
        canvas,
        main_clip_h,
        overlay_count,
        0,
        scroll_x,
        scroll_y,
    )
}

/// Computes the vertical stack of the main video track (`track_index == 0`), overlay video tracks
/// (`track_index = 1..=overlay_count`) above it, and dedicated Audio tracks (`AUDIO_TRACK_INDEX_BASE + slot`)
/// below it using default heights for overlays and audio tracks.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_timeline_track_stack_with_audio(
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    main_clip_h: f32,
    overlay_count: usize,
    audio_count: usize,
    scroll_x: f32,
    scroll_y: f32,
) -> TimelineTrackStackLayout {
    let ov_modes = vec![TrackHeightMode::Default; overlay_count];
    let au_modes = vec![TrackHeightMode::Default; audio_count];
    compute_timeline_track_stack_with_heights(
        panel_rect,
        canvas,
        main_clip_h,
        &ov_modes,
        &au_modes,
        scroll_x,
        scroll_y,
    )
}

/// Computes the vertical stack of the main video track (`track_index == 0`), overlay video tracks
/// (`track_index = 1..=overlay_heights.len()`) above it, and dedicated Audio tracks
/// (`AUDIO_TRACK_INDEX_BASE + slot`) below it using per-track CapCut 10.0 `Short / Default / Tall`
/// heights (`VECreator.dll` `0x1827730ee..0x182773170`: Main `24/76/113`, Overlay `24/52/77`,
/// Audio `24/50/74`) and `MainTimeLine.qml` (`bottomAdsorbRect` L1172-1193) vertical scrolling.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_timeline_track_stack_with_heights(
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    main_clip_h: f32,
    overlay_heights: &[TrackHeightMode],
    audio_heights: &[TrackHeightMode],
    scroll_x: f32,
    scroll_y: f32,
) -> TimelineTrackStackLayout {
    compute_timeline_track_stack_with_heights_and_captions(
        panel_rect,
        canvas,
        main_clip_h,
        overlay_heights,
        audio_heights,
        0,
        scroll_x,
        scroll_y,
    )
}

/// Same as [`compute_timeline_track_stack_with_heights`], additionally reserving vertical space
/// above the topmost video/overlay track for `caption_lane_count` stacked caption tracks (`24px`
/// lane + `2px` `TIMELINE_TRACK_GAP` = `26px` per lane, matching `compute_caption_lane_y`) so
/// multi-track caption stacks (`media_1797386001344_a43a2a03.png`) never clip under the Timeline
/// ruler and scroll smoothly.
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_timeline_track_stack_with_heights_and_captions(
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    main_clip_h: f32,
    overlay_heights: &[TrackHeightMode],
    audio_heights: &[TrackHeightMode],
    caption_lane_count: usize,
    scroll_x: f32,
    scroll_y: f32,
) -> TimelineTrackStackLayout {
    let vp_top = canvas.header_divider.min.y.round();
    let vp_bot = (canvas.scrollbar_rect.min.y - 2.0).max(vp_top + 40.0).round();
    let vp_h = (vp_bot - vp_top).max(40.0);
    let min_clip_h = TrackHeightMode::Short.clip_height_px();
    let clip_h = main_clip_h
        .min((vp_h - TIMELINE_SEGMENT_V_GAP * 2.0).max(min_clip_h))
        .round();
    let main_lane_h = clip_h + TIMELINE_SEGMENT_V_GAP * 2.0;

    let overlay_count = overlay_heights.len();
    let audio_count = audio_heights.len();
    let overlay_total_h: f32 = overlay_heights
        .iter()
        .map(|m| m.overlay_track_height_px() + TIMELINE_TRACK_GAP)
        .sum();
    let caption_total_h: f32 =
        (caption_lane_count as f32) * (TIMELINE_CAPTION_LANE_H + TIMELINE_TRACK_GAP);
    let audio_total_h: f32 = audio_heights
        .iter()
        .map(|m| m.audio_track_height_px() + TIMELINE_TRACK_GAP)
        .sum();

    let (
        main_top,
        audio_anchor_bot,
        max_scroll_y,
        applied_scroll_y,
        bottom_adsorb_rect,
        overlay_clip_max_y,
    ) = if overlay_count == 0 && audio_count == 0 && caption_lane_count <= 1 {
        // Keep the Main Track top edge stably anchored (`vp_top + 64px`) across `Short` (24px),
        // `Default` (76px), and `Tall` (113px) so toggling `Track height` expands/contracts
        // downward from the same top Y without bouncing upward (`max_scroll_y == 0`).
        let offset = 64.0_f32.min((vp_h - main_lane_h - 4.0).max(6.0));
        let top = (vp_top + offset).round();
        (top, top + main_lane_h, 0.0, 0.0, None, vp_bot)
    } else if overlay_count == 0 && caption_lane_count <= 1 {
        // Exact CapCut 10.0 `VECreator.dll` `MainTimeLineCanvasModelImpl::updateTrackLayout`
        // (`0x18275d63c..0x18275d9e0`): with dedicated Audio tracks below Main Track,
        // `upperSum = 48.0`, `lowerSum = 48.0 + audio_total_h`,
        // `totalTracksH = upperSum + lowerSum + main_lane_h + gap`,
        // `canvasH = max(vp_h, totalTracksH)`, and when `lowerSum > (canvasH - mainRefH) * 0.5`,
        // Main Track shifts up to `canvasH - (mainRefH + lowerSum)` (`vp_top + 50px` at default
        // viewport height, leaving ~28-30px clean clearance below a single Audio clip).
        let upper_sum = TIMELINE_CANVAS_UPPER_RESERVED;
        let lower_sum = TIMELINE_CANVAS_LOWER_RESERVED + audio_total_h;
        let total_tracks_h = upper_sum + lower_sum + main_lane_h + TIMELINE_TRACK_GAP;
        let canvas_h = vp_h.max(total_tracks_h);
        let main_h_ref = TIMELINE_DEFAULT_MAIN_TRACK_H.max(main_lane_h);
        let half_rem = (canvas_h - main_h_ref) * 0.5;
        let offset = if lower_sum > half_rem {
            (canvas_h - (main_h_ref + lower_sum)).max(upper_sum + TIMELINE_TRACK_GAP)
        } else {
            half_rem
        };
        let max_sy = (canvas_h - vp_h).max(0.0);
        let sy = scroll_y.clamp(0.0, max_sy);
        let top = (vp_top + offset - sy).round();
        (top, top + main_lane_h, max_sy, sy, None, vp_bot)
    } else {
        let main_virtual_top = TIMELINE_UPPER_RESERVED_AREA + caption_total_h + overlay_total_h;
        let lower_pad = TIMELINE_LOWER_RESERVED_AREA + audio_total_h;
        let content_h = main_virtual_top + main_lane_h + lower_pad;
        let max_sy = (content_h - vp_h).max(0.0);
        let sy = scroll_y.clamp(0.0, max_sy);
        let natural_main_top = (vp_top + main_virtual_top - sy).round();
        let natural_main_bot = natural_main_top + main_lane_h;
        if natural_main_bot > vp_bot {
            let pinned_top = (vp_bot - main_lane_h).round().max(vp_top);
            let adsorb_top = (pinned_top - TIMELINE_BOTTOM_ADSORB_APRON).max(vp_top);
            let adsorb_bot = (panel_rect.max.y - 2.0).max(vp_bot).round();
            let adsorb_rect = Rect::from_min_max(
                Pos2::new(panel_rect.min.x, adsorb_top),
                Pos2::new(panel_rect.max.x - 6.0, adsorb_bot),
            );
            (pinned_top, natural_main_bot, max_sy, sy, Some(adsorb_rect), adsorb_top)
        } else {
            (natural_main_top, natural_main_bot, max_sy, sy, None, vp_bot)
        }
    };

    let main_lane = Rect::from_min_max(
        Pos2::new(panel_rect.min.x, main_top),
        Pos2::new(panel_rect.max.x, main_top + main_lane_h),
    );
    let main_cy = main_lane.center().y.round();
    let mut header_icons = [Rect::NOTHING; 5];
    for (i, r) in header_icons.iter_mut().enumerate() {
        let cx = panel_rect.min.x + 15.0 + 24.0 * (i as f32);
        *r = Rect::from_center_size(Pos2::new(cx, main_cy), Vec2::splat(16.0));
    }
    let cover = Rect::from_min_size(
        Pos2::new((canvas.playhead_min_x - scroll_x - 8.0 - 38.0).round(), main_cy - 19.0),
        Vec2::splat(38.0),
    );
    let main = MainTrackLayout {
        lane: main_lane,
        header_icons,
        cover,
    };

    let mut top_down_tops = vec![0.0_f32; overlay_count];
    let mut ov_y = vp_top + TIMELINE_UPPER_RESERVED_AREA + caption_total_h - applied_scroll_y;
    for idx_from_top in 0..overlay_count {
        let ov_idx = overlay_count - 1 - idx_from_top;
        top_down_tops[ov_idx] = ov_y.round();
        ov_y += overlay_heights[ov_idx].overlay_track_height_px() + TIMELINE_TRACK_GAP;
    }
    let mut overlays = Vec::with_capacity(overlay_count);
    for (idx, &mode) in overlay_heights.iter().enumerate() {
        let track_index = idx + 1;
        let lane_top = top_down_tops[idx];
        let lane_h = mode.overlay_track_height_px();
        let ov_clip_h = mode.overlay_clip_height_px();
        let lane_bot = lane_top + lane_h;
        let lane = Rect::from_min_max(
            Pos2::new(panel_rect.min.x, lane_top),
            Pos2::new(panel_rect.max.x, lane_bot),
        );
        let ov_cy = lane.center().y.round();
        let mut ov_icons = [Rect::NOTHING; 5];
        for (i, r) in ov_icons.iter_mut().enumerate() {
            let cx = panel_rect.min.x + 15.0 + 24.0 * (i as f32);
            *r = Rect::from_center_size(Pos2::new(cx, ov_cy), Vec2::splat(16.0));
        }
        overlays.push(OverlayTrackLayout {
            track_index,
            lane,
            clip_min_y: lane_top + TIMELINE_SEGMENT_V_GAP,
            clip_h: ov_clip_h,
            header_icons: ov_icons,
        });
    }

    let mut audio_tracks = Vec::with_capacity(audio_count);
    let mut au_y = audio_anchor_bot + TIMELINE_TRACK_GAP;
    for (slot, &mode) in audio_heights.iter().enumerate() {
        let track_index = audio_track_index(slot);
        let lane_top = au_y.round();
        let lane_h = mode.audio_track_height_px();
        let au_clip_h = mode.audio_clip_height_px();
        let lane_bot = lane_top + lane_h;
        let lane = Rect::from_min_max(
            Pos2::new(panel_rect.min.x, lane_top),
            Pos2::new(panel_rect.max.x, lane_bot),
        );
        let au_cy = lane.center().y.round();
        let mut au_icons = [Rect::NOTHING; 5];
        for (i, r) in au_icons.iter_mut().enumerate() {
            let cx = panel_rect.min.x + 15.0 + 24.0 * (i as f32);
            *r = Rect::from_center_size(Pos2::new(cx, au_cy), Vec2::splat(16.0));
        }
        audio_tracks.push(AudioTrackLayout {
            track_index,
            slot,
            lane,
            clip_min_y: lane_top + TIMELINE_SEGMENT_V_GAP,
            clip_h: au_clip_h,
            header_icons: au_icons,
        });
        au_y += lane_h + TIMELINE_TRACK_GAP;
    }

    TimelineTrackStackLayout {
        main,
        main_clip_min_y: main_top + TIMELINE_SEGMENT_V_GAP,
        main_clip_h: clip_h,
        overlays,
        audio_tracks,
        max_scroll_y,
        scroll_y: applied_scroll_y,
        bottom_adsorb_rect,
        overlay_clip_max_y,
    }
}

/// CapCut drag-over resolution matching `MainTimeLineHighlightTipsSegment.qml` (gray bordered
/// placeholder on an existing track) vs `MainTimeLineHighlightTipsTrack.qml` (`1.5px` horizontal
/// cyan line inserting a new overlay video track above or dedicated audio track below Main Track).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum TimelineDragTarget {
    ExistingTrack {
        track_index: usize,
        start_secs: f64,
        placeholder_rect: Rect,
        snap_line_x: Option<f32>,
    },
    InsertOverlayTrack {
        insert_track_index: usize,
        start_secs: f64,
        insert_line_y: f32,
        snap_line_x: Option<f32>,
    },
    InsertAudioTrack {
        insert_track_index: usize,
        start_secs: f64,
        insert_line_y: f32,
        snap_line_x: Option<f32>,
    },
}

impl TimelineDragTarget {
    #[must_use]
    pub(super) fn start_secs(self) -> f64 {
        match self {
            Self::ExistingTrack { start_secs, .. }
            | Self::InsertOverlayTrack { start_secs, .. }
            | Self::InsertAudioTrack { start_secs, .. } => start_secs,
        }
    }

    #[must_use]
    pub(super) fn snap_line_x(self) -> Option<f32> {
        match self {
            Self::ExistingTrack { snap_line_x, .. }
            | Self::InsertOverlayTrack { snap_line_x, .. }
            | Self::InsertAudioTrack { snap_line_x, .. } => snap_line_x,
        }
    }
}

/// CapCut Desktop 10.0 `MainTimeLineAdsorbModelImpl` (`VECreator.dll` `0x18b0064f0`, loaded in
/// `adsorbSegment` `0x182b2e8e0` and all adsorb entry points): universal `6.0` logical-pixel
/// magnetic snap threshold (`6.0 / px_per_sec` seconds, `|delta| <= thresh`), toggled by
/// `Auto snapping (N)`.
pub(super) const TIMELINE_ADSORB_RADIUS_PX: f32 = 6.0;

/// CapCut `MainTimeLineCursorModelImpl::xToAdsorbedTime` (`0x182a09d40`) ->
/// `MainTimeLineAdsorbModelImpl::adsorbSegment` (`0x182b2e8e0`, `duration = 0`, `6.0` logical px):
/// magnetically snaps a Timeline playhead timestamp to `00:00` or any clip's start/end edge across
/// all tracks within `TIMELINE_ADSORB_RADIUS_PX` when `state.timeline.auto_snapping` is enabled.
/// Prefers clip start edges on exact-seam ties so `active_visible_video_clip_at(t)` always lands
/// squarely on the incoming clip's frame #0.
pub(super) fn snap_playhead_secs(
    raw_secs: f64,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
) -> Option<f64> {
    if !state.timeline.auto_snapping || state.timeline_clips.is_empty() {
        return None;
    }
    let pps = f64::from(px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
    let max_px = f64::from(TIMELINE_ADSORB_RADIUS_PX) + 1e-4;
    let mut best: Option<(f64, bool, f64)> = None;
    let mut consider = |cand: f64, is_start: bool| {
        let cand = cand.max(0.0);
        let dist_px = (raw_secs - cand).abs() * pps;
        if dist_px > max_px {
            return;
        }
        let replace = match best {
            None => true,
            Some((b_dist, b_start, _)) => {
                dist_px + 1e-6 < b_dist || ((dist_px - b_dist).abs() <= 1e-6 && is_start && !b_start)
            }
        };
        if replace {
            best = Some((dist_px, is_start, cand));
        }
    };
    consider(0.0, true);
    for c in &state.timeline_clips {
        consider(c.start_secs, true);
        consider(c.end_secs(), false);
    }
    let thresh_secs = (f64::from(TIMELINE_ADSORB_RADIUS_PX) + 1e-4) / f64::from(pps);
    for mt in state.marker_snap_candidates_near(raw_secs, thresh_secs, None) {
        consider(mt, true);
    }
    best.map(|(_, _, cand)| cand)
}

/// Snaps a dragged clip's start timestamp against `00:00`, the playhead, existing clip edges,
/// and timeline markers when `auto_snapping` is enabled (`MainTimeLineAdsorbModelImpl`, `6.0px`).
pub(super) fn snap_drag_start_secs(
    pointer_x: f32,
    origin_x: f32,
    px_per_sec: f32,
    clip_dur_secs: f64,
    ignore_clip_id: Option<u64>,
    state: &EditorWorkspaceState,
) -> (f64, Option<f32>) {
    let pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    let raw_t = f64::from((pointer_x - origin_x) / pps).max(0.0);
    if !state.timeline.auto_snapping {
        return (raw_t, None);
    }
    let thresh_secs = (f64::from(TIMELINE_ADSORB_RADIUS_PX) + 1e-4) / f64::from(pps);
    let mut candidates =
        Vec::with_capacity(2 + state.timeline_clips.len() * 2 + state.timeline_markers.len());
    candidates.push(0.0_f64);
    candidates.push(state.timeline_playhead_secs.max(0.0));
    for c in &state.timeline_clips {
        if ignore_clip_id == Some(c.id) {
            continue;
        }
        candidates.push(c.start_secs);
        candidates.push(c.end_secs());
    }
    candidates.extend(state.marker_snap_candidates_near(raw_t, thresh_secs, ignore_clip_id));
    candidates.extend(state.marker_snap_candidates_near(
        raw_t + clip_dur_secs,
        thresh_secs,
        ignore_clip_id,
    ));

    let mut best_dist = thresh_secs;
    let mut snapped_start = raw_t;
    let mut snap_x: Option<f32> = None;

    for cand in candidates {
        let d_left = (raw_t - cand).abs();
        if d_left <= best_dist {
            best_dist = d_left;
            snapped_start = cand.max(0.0);
            snap_x = Some((origin_x + (cand as f32) * pps).round());
        }
        let cand_from_right = cand - clip_dur_secs;
        if cand_from_right >= 0.0 {
            let d_right = (raw_t - cand_from_right).abs();
            if d_right <= best_dist {
                best_dist = d_right;
                snapped_start = cand_from_right;
                snap_x = Some((origin_x + (cand as f32) * pps).round());
            }
        }
    }
    (snapped_start, snap_x)
}

/// CapCut 10.0 `MainTimeLineCanvasModelImpl::adjustSegmentPosition` (`VECreator.dll` `0x1826ed490`) +
/// `MainTimeLineAdsorbModelImpl` (`6.0px`): tests EVERY dragged clip's start AND end edge (including
/// internal seams between adjacent multi-selected clips, matching `seg3_16.png`) against `00:00`,
/// the playhead, all non-dragged clip edges across all tracks, and markers.
/// Returns `(Some(snapped_delta_secs), Some(snap_line_x))` when snapped, or `(None, None)` otherwise.
pub(super) fn snap_group_drag_delta_secs(
    raw_delta_secs: f64,
    clip_ids: &[u64],
    group_min_start: f64,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
) -> (Option<f64>, Option<f32>) {
    if !state.timeline.auto_snapping || clip_ids.is_empty() {
        return (None, None);
    }
    let pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    let thresh_secs = (f64::from(TIMELINE_ADSORB_RADIUS_PX) + 1e-4) / f64::from(pps);
    let mut candidates =
        Vec::with_capacity(2 + state.timeline_clips.len() * 2 + state.timeline_markers.len());
    candidates.push(0.0_f64);
    candidates.push(state.timeline_playhead_secs.max(0.0));
    let mut dragged_edges = Vec::with_capacity(clip_ids.len() * 2);
    for c in &state.timeline_clips {
        if clip_ids.contains(&c.id) {
            if !state.is_track_locked(c.track_index) {
                dragged_edges.push(c.start_secs);
                dragged_edges.push(c.end_secs());
            }
        } else {
            candidates.push(c.start_secs);
            candidates.push(c.end_secs());
        }
    }
    candidates.extend(state.all_visible_marker_timestamps(clip_ids));
    if dragged_edges.is_empty() {
        return (None, None);
    }

    let mut best_dist = thresh_secs;
    let mut snapped_delta: Option<f64> = None;
    let mut snap_x: Option<f32> = None;

    for edge in dragged_edges {
        let raw_edge = edge + raw_delta_secs;
        for &cand in &candidates {
            let dist = (raw_edge - cand).abs();
            if dist <= best_dist {
                let cand_delta = cand - edge;
                if group_min_start + cand_delta >= -1e-4 {
                    best_dist = dist;
                    snapped_delta = Some(cand_delta.max(-group_min_start));
                    snap_x = Some((origin_x + (cand as f32) * pps).round());
                }
            }
        }
    }
    (snapped_delta, snap_x)
}

/// Resolves whether a dragged media clip targets the main track (full-height bordered gray
/// placeholder), an existing non-overlapping overlay track, or inserts a new overlay track above
/// (horizontal `1.5px` cyan insertion line matching `MainTimeLineHighlightTipsTrack.qml`).
#[cfg(test)]
pub(super) fn compute_timeline_drag_target(
    pointer: Pos2,
    origin_x: f32,
    px_per_sec: f32,
    clip_dur_secs: f64,
    stack: &TimelineTrackStackLayout,
    state: &EditorWorkspaceState,
) -> TimelineDragTarget {
    compute_timeline_drag_target_for_kind(
        pointer,
        origin_x,
        px_per_sec,
        clip_dur_secs,
        stack,
        state,
        false,
    )
}

/// Kind-aware CapCut 10.0 media drag-over target resolution:
/// - `is_audio == true`: Audio assets NEVER target Main Track (`0`) or Overlay Video Tracks (`1..`);
///   on an empty Timeline they show `1.5px #004D52` `InsertAudioTrack` directly BELOW Main Track
///   at `00:00` (`f_122`, `f_195`), and on populated Timelines target existing unlocked non-overlapping
///   Audio tracks below Main Track or insert a new Audio track below/between them.
/// - `is_audio == false`: Video/Photo assets target Main Track (`0`) or Overlay Video Tracks above.
pub(super) fn compute_timeline_drag_target_for_kind(
    pointer: Pos2,
    origin_x: f32,
    px_per_sec: f32,
    clip_dur_secs: f64,
    stack: &TimelineTrackStackLayout,
    state: &EditorWorkspaceState,
    is_audio: bool,
) -> TimelineDragTarget {
    let w = ((clip_dur_secs as f32) * px_per_sec).round().max(8.0);
    if is_audio {
        if state.timeline_clips.is_empty() {
            return TimelineDragTarget::InsertAudioTrack {
                insert_track_index: audio_track_index(0),
                start_secs: 0.0,
                insert_line_y: (stack.main.lane.max.y + TIMELINE_TRACK_GAP).round(),
                snap_line_x: None,
            };
        }
        let (snapped_start, snap_line_x) =
            snap_drag_start_secs(pointer.x, origin_x, px_per_sec, clip_dur_secs, None, state);
        if stack.audio_tracks.is_empty() || pointer.y < stack.audio_tracks[0].lane.min.y {
            return TimelineDragTarget::InsertAudioTrack {
                insert_track_index: audio_track_index(0),
                start_secs: snapped_start,
                insert_line_y: (stack.main.lane.max.y + TIMELINE_TRACK_GAP).round(),
                snap_line_x,
            };
        }
        for au in &stack.audio_tracks {
            if pointer.y >= au.lane.min.y && pointer.y <= au.lane.max.y {
                let edge_zone = (au.lane.height() / 6.0).clamp(4.0, 8.0);
                if pointer.y < au.lane.min.y + edge_zone {
                    return TimelineDragTarget::InsertAudioTrack {
                        insert_track_index: au.track_index,
                        start_secs: snapped_start,
                        insert_line_y: (au.lane.min.y - 1.0).round(),
                        snap_line_x,
                    };
                }
                if pointer.y > au.lane.max.y - edge_zone {
                    return TimelineDragTarget::InsertAudioTrack {
                        insert_track_index: audio_track_index(au.slot + 1),
                        start_secs: snapped_start,
                        insert_line_y: (au.lane.max.y + 1.0).round(),
                        snap_line_x,
                    };
                }
                if !state.is_track_locked(au.track_index)
                    && !state.has_overlap_on_track(au.track_index, snapped_start, clip_dur_secs, None)
                {
                    let sx = (origin_x + (snapped_start as f32) * px_per_sec).round();
                    return TimelineDragTarget::ExistingTrack {
                        track_index: au.track_index,
                        start_secs: snapped_start,
                        placeholder_rect: Rect::from_min_size(
                            Pos2::new(sx, au.clip_min_y),
                            Vec2::new(w, au.clip_h),
                        ),
                        snap_line_x,
                    };
                }
                return TimelineDragTarget::InsertAudioTrack {
                    insert_track_index: audio_track_index(au.slot + 1),
                    start_secs: snapped_start,
                    insert_line_y: (au.lane.max.y + 1.0).round(),
                    snap_line_x,
                };
            }
        }
        if let Some(last_above) = stack.audio_tracks.iter().rev().find(|a| pointer.y > a.lane.max.y) {
            return TimelineDragTarget::InsertAudioTrack {
                insert_track_index: audio_track_index(last_above.slot + 1),
                start_secs: snapped_start,
                insert_line_y: (last_above.lane.max.y + 1.0).round(),
                snap_line_x,
            };
        }
        return TimelineDragTarget::InsertAudioTrack {
            insert_track_index: audio_track_index(0),
            start_secs: snapped_start,
            insert_line_y: (stack.main.lane.max.y + TIMELINE_TRACK_GAP).round(),
            snap_line_x,
        };
    }

    if state.timeline_clips.is_empty() {
        return TimelineDragTarget::ExistingTrack {
            track_index: 0,
            start_secs: 0.0,
            placeholder_rect: Rect::from_min_size(
                Pos2::new(origin_x.round(), stack.main_clip_min_y),
                Vec2::new(w, stack.main_clip_h),
            ),
            snap_line_x: None,
        };
    }

    // Main track (`track_index == 0`): pointer on or below the main track top edge -> append slot
    // matching exact full main-track clip height (`74px` at Default) + `2px` crisp gap after clip
    // (skipped when Main Track is locked so drops create an unlocked overlay track above).
    if pointer.y >= stack.main.lane.min.y && !state.is_track_locked(0) {
        let main_end = state.main_track_duration_secs();
        let gap = if main_end > 0.0 { 2.0 } else { 0.0 };
        let slot_x = (origin_x + (main_end as f32) * px_per_sec + gap).round();
        let slot_w = (w - gap).max(8.0);
        return TimelineDragTarget::ExistingTrack {
            track_index: 0,
            start_secs: main_end,
            placeholder_rect: Rect::from_min_size(
                Pos2::new(slot_x, stack.main_clip_min_y),
                Vec2::new(slot_w, stack.main_clip_h),
            ),
            snap_line_x: None,
        };
    }

    // Above the main track: snap horizontally and check existing overlay tracks or insert a new one.
    let (snapped_start, snap_line_x) =
        snap_drag_start_secs(pointer.x, origin_x, px_per_sec, clip_dur_secs, None, state);

    if pointer.y >= stack.overlay_clip_max_y {
        return TimelineDragTarget::InsertOverlayTrack {
            insert_track_index: 1,
            start_secs: snapped_start,
            insert_line_y: stack.overlay_clip_max_y.round(),
            snap_line_x,
        };
    }

    if let Some(top_ov) = stack.overlays.last() {
        if pointer.y < top_ov.lane.min.y {
            return TimelineDragTarget::InsertOverlayTrack {
                insert_track_index: top_ov.track_index + 1,
                start_secs: snapped_start,
                insert_line_y: (top_ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                snap_line_x,
            };
        }
        for ov in stack.overlays.iter().rev() {
            let ov_vis_max_y = ov.lane.max.y.min(stack.overlay_clip_max_y);
            if ov.lane.min.y >= stack.overlay_clip_max_y {
                continue;
            }
            if pointer.y >= ov.lane.min.y && pointer.y <= ov_vis_max_y {
                let edge_zone = ((ov_vis_max_y - ov.lane.min.y) / 6.0).clamp(4.0, 10.0);
                if pointer.y < ov.lane.min.y + edge_zone {
                    return TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index: ov.track_index + 1,
                        start_secs: snapped_start,
                        insert_line_y: (ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                        snap_line_x,
                    };
                }
                if ov_vis_max_y == ov.lane.max.y && pointer.y > ov.lane.max.y - edge_zone {
                    return TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index: ov.track_index,
                        start_secs: snapped_start,
                        insert_line_y: (ov.lane.max.y + 1.0).round(),
                        snap_line_x,
                    };
                }
                if !state.is_track_locked(ov.track_index)
                    && !state.is_sticker_overlay_track(ov.track_index)
                    && !state.has_overlap_on_track(ov.track_index, snapped_start, clip_dur_secs, None)
                {
                    let sx = (origin_x + (snapped_start as f32) * px_per_sec).round();
                    return TimelineDragTarget::ExistingTrack {
                        track_index: ov.track_index,
                        start_secs: snapped_start,
                        placeholder_rect: Rect::from_min_size(
                            Pos2::new(sx, ov.clip_min_y),
                            Vec2::new(w, ov.clip_h),
                        ),
                        snap_line_x,
                    };
                }
                if ov_vis_max_y == ov.lane.max.y && pointer.y > ov.lane.center().y {
                    return TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index: ov.track_index,
                        start_secs: snapped_start,
                        insert_line_y: (ov.lane.max.y + 1.0).round(),
                        snap_line_x,
                    };
                }
                return TimelineDragTarget::InsertOverlayTrack {
                    insert_track_index: ov.track_index + 1,
                    start_secs: snapped_start,
                    insert_line_y: (ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                    snap_line_x,
                };
            }
        }
        // Not inside any overlay lane -> pointer sits in the gap directly below a visible overlay track.
        for ov in &stack.overlays {
            let ov_vis_max_y = ov.lane.max.y.min(stack.overlay_clip_max_y);
            if ov.lane.min.y >= stack.overlay_clip_max_y {
                continue;
            }
            if pointer.y > ov_vis_max_y {
                return TimelineDragTarget::InsertOverlayTrack {
                    insert_track_index: ov.track_index,
                    start_secs: snapped_start,
                    insert_line_y: (ov_vis_max_y + 1.0).min(stack.overlay_clip_max_y).round(),
                    snap_line_x,
                };
            }
        }
    }

    // No overlay tracks yet (or right above main track): insert overlay track 1 with cyan line
    // directly along the top of the main track (`MainTimeLineHighlightTipsTrack.qml`).
    TimelineDragTarget::InsertOverlayTrack {
        insert_track_index: 1,
        start_secs: snapped_start,
        insert_line_y: (stack.main.lane.min.y - TIMELINE_TRACK_GAP).round(),
        snap_line_x,
    }
}

/// Resolves CapCut 10.0's unified 2D intra-timeline clip drag (single OR multi-selected group —
/// `MainTimeLineSegment.qml:888-911` + `MainTimeLineCanvasModelImpl::dragSegmentPositionInCanvasChanged`
/// `0x18270dcd0` + `highlight_tips_normal` `0x1826fe940`):
/// - Uses `probe_y = pointer.y` (`0x1826fec25` `movsd 0x8(%r12), %xmm1`) so hovering the cursor tip
///   above an overlay track immediately activates the `1.5px #004D52` horizontal track-insertion line.
/// - Snaps EVERY dragged clip's start & end edges (including internal seams) via `snap_group_drag_delta_secs`.
/// - Allows visual `float_dx_px` to float left past `00:00` (`0x1826ee180`, `seg3_09`/`seg3_10`),
///   while clamping `commit_delta_secs` so the leftmost clip lands at `>= 0.0` on drop (`left_seg3`).
/// - Returns `(anchor_float_rect, float_dx_px, float_dy_px, commit_delta_secs, target)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_clip_group_drag_target_and_float(
    pointer: Pos2,
    press_pos: Pos2,
    grab_offset_x: f32,
    grab_offset_y: f32,
    orig_clip_h: f32,
    anchor_clip_id: u64,
    clip_ids: &[u64],
    origin_x: f32,
    px_per_sec: f32,
    stack: &TimelineTrackStackLayout,
    state: &EditorWorkspaceState,
) -> (Rect, f32, f32, f64, TimelineDragTarget) {
    let pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    let movable: Vec<&TimelineClip> = state
        .timeline_clips
        .iter()
        .filter(|c| clip_ids.contains(&c.id) && !state.is_track_locked(c.track_index))
        .collect();
    let anchor_clip = movable
        .iter()
        .copied()
        .find(|c| c.id == anchor_clip_id)
        .or_else(|| movable.first().copied())
        .or_else(|| state.timeline_clips.iter().find(|c| c.id == anchor_clip_id));

    let (anchor_start, anchor_dur, anchor_track) = anchor_clip
        .map_or((0.0, 0.1, 0), |c| (c.start_secs, c.duration_secs(), c.track_index));
    let group_min_start = movable
        .iter()
        .map(|c| c.start_secs)
        .fold(f64::INFINITY, f64::min);
    let group_min_start = if group_min_start.is_finite() {
        group_min_start
    } else {
        anchor_start
    };
    let effective_ids: Vec<u64> = if movable.is_empty() {
        vec![anchor_clip_id]
    } else {
        movable.iter().map(|c| c.id).collect()
    };

    let clip_w = ((anchor_dur as f32) * pps).round().max(8.0);
    let float_w = if clip_w > 2.0 {
        (clip_w - TIMELINE_CLIP_SEAM_RIGHT_MARGIN).max(1.0)
    } else {
        clip_w
    };
    let anchor_orig_x = (origin_x + (anchor_start as f32) * pps).round();
    let raw_left_x = pointer.x - grab_offset_x;
    let raw_dx_px = raw_left_x - anchor_orig_x;
    let raw_delta_secs = f64::from(raw_dx_px / pps);
    let (snapped_delta_opt, snap_line_x) = snap_group_drag_delta_secs(
        raw_delta_secs,
        &effective_ids,
        group_min_start,
        origin_x,
        pps,
        state,
    );
    let (float_dx_px, commit_delta_secs) = if let Some(sd) = snapped_delta_opt {
        ((sd as f32) * pps, sd.max(-group_min_start))
    } else {
        (raw_dx_px, raw_delta_secs.max(-group_min_start))
    };
    let snapped_anchor_start = (anchor_start + commit_delta_secs).max(0.0);
    let float_x = (anchor_orig_x + float_dx_px).round();
    let float_y = (pointer.y - grab_offset_y).round();
    let float_dy_px = pointer.y - press_pos.y;
    let float_rect =
        Rect::from_min_size(Pos2::new(float_x, float_y), Vec2::new(float_w, orig_clip_h));

    // Exact CapCut 10.0 `VECreator.dll` `0x1826fec25`: track targeting probes `pointer.y`!
    let probe_y = pointer.y;

    let same_source_track = movable.iter().all(|c| c.track_index == anchor_track);

    // Dedicated Audio track clips stay strictly inside the Audio track domain below Main Track!
    if is_audio_track_index(anchor_track) {
        let anchor_slot = audio_track_slot(anchor_track).unwrap_or(0);
        let group_fits_on_audio = |target_audio_track: usize| -> bool {
            let target_slot = audio_track_slot(target_audio_track).unwrap_or(0);
            let slot_delta = target_slot as isize - anchor_slot as isize;
            for c in &movable {
                if !is_audio_track_index(c.track_index) {
                    continue;
                }
                let dst = if same_source_track {
                    target_audio_track
                } else {
                    let c_slot = audio_track_slot(c.track_index).unwrap_or(0);
                    audio_track_index((c_slot as isize + slot_delta).max(0) as usize)
                };
                if state.is_track_locked(dst) {
                    return false;
                }
                let s = (c.start_secs + commit_delta_secs).max(0.0);
                if state.has_overlap_on_track_excluding(dst, s, c.duration_secs(), &effective_ids) {
                    return false;
                }
            }
            true
        };
        if stack.audio_tracks.is_empty() || probe_y < stack.audio_tracks[0].lane.min.y {
            return (
                float_rect,
                float_dx_px,
                float_dy_px,
                commit_delta_secs,
                TimelineDragTarget::InsertAudioTrack {
                    insert_track_index: audio_track_index(0),
                    start_secs: snapped_anchor_start,
                    insert_line_y: (stack.main.lane.max.y + TIMELINE_TRACK_GAP).round(),
                    snap_line_x,
                },
            );
        }
        for au in &stack.audio_tracks {
            if probe_y >= au.lane.min.y && probe_y <= au.lane.max.y {
                let edge_zone = (au.lane.height() / 6.0).clamp(3.0, 6.0);
                if probe_y < au.lane.min.y + edge_zone {
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::InsertAudioTrack {
                            insert_track_index: au.track_index,
                            start_secs: snapped_anchor_start,
                            insert_line_y: (au.lane.min.y - 1.0).round(),
                            snap_line_x,
                        },
                    );
                }
                if probe_y > au.lane.max.y - edge_zone {
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::InsertAudioTrack {
                            insert_track_index: audio_track_index(au.slot + 1),
                            start_secs: snapped_anchor_start,
                            insert_line_y: (au.lane.max.y + 1.0).round(),
                            snap_line_x,
                        },
                    );
                }
                if group_fits_on_audio(au.track_index) {
                    let sx = (origin_x + (snapped_anchor_start as f32) * pps).round();
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::ExistingTrack {
                            track_index: au.track_index,
                            start_secs: snapped_anchor_start,
                            placeholder_rect: Rect::from_min_size(
                                Pos2::new(sx, au.clip_min_y),
                                Vec2::new(clip_w, au.clip_h),
                            ),
                            snap_line_x,
                        },
                    );
                }
                return (
                    float_rect,
                    float_dx_px,
                    float_dy_px,
                    commit_delta_secs,
                    TimelineDragTarget::InsertAudioTrack {
                        insert_track_index: audio_track_index(au.slot + 1),
                        start_secs: snapped_anchor_start,
                        insert_line_y: (au.lane.max.y + 1.0).round(),
                        snap_line_x,
                    },
                );
            }
        }
        let last_slot = stack
            .audio_tracks
            .iter()
            .rev()
            .find(|a| probe_y > a.lane.max.y)
            .map_or((0, stack.main.lane.max.y + TIMELINE_TRACK_GAP), |a| {
                (a.slot + 1, a.lane.max.y + 1.0)
            });
        return (
            float_rect,
            float_dx_px,
            float_dy_px,
            commit_delta_secs,
            TimelineDragTarget::InsertAudioTrack {
                insert_track_index: audio_track_index(last_slot.0),
                start_secs: snapped_anchor_start,
                insert_line_y: last_slot.1.round(),
                snap_line_x,
            },
        );
    }

    let mut other_main_clips: Vec<&TimelineClip> = state
        .timeline_clips
        .iter()
        .filter(|c| c.track_index == 0 && !effective_ids.contains(&c.id))
        .collect();
    other_main_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
    let any_dragged_on_main = movable.iter().any(|c| c.track_index == 0);
    let any_sticker = movable.iter().any(|c| c.is_sticker_clip());
    let can_leave_main = !any_dragged_on_main || !other_main_clips.is_empty();

    let group_fits_on_overlay = |target_ov_track: usize| -> bool {
        let track_delta = target_ov_track as isize - anchor_track as isize;
        for c in &movable {
            let dst = if same_source_track {
                target_ov_track
            } else {
                (c.track_index as isize + track_delta).max(1) as usize
            };
            if state.is_track_locked(dst) {
                return false;
            }
            if state.timeline_clips.iter().any(|other| {
                !effective_ids.contains(&other.id)
                    && other.track_index == dst
                    && other.is_sticker_clip() != c.is_sticker_clip()
            }) {
                return false;
            }
            let s = (c.start_secs + commit_delta_secs).max(0.0);
            if state.has_overlap_on_track_excluding(dst, s, c.duration_secs(), &effective_ids) {
                return false;
            }
        }
        true
    };

    let main_track_target = || -> TimelineDragTarget {
        if state.timeline.main_track_magnet {
            let first_target = (group_min_start + commit_delta_secs).max(0.0);
            let ins_idx = other_main_clips
                .iter()
                .position(|c| first_target <= c.start_secs + c.duration_secs() * 0.5)
                .unwrap_or(other_main_clips.len());
            if ins_idx == other_main_clips.len() {
                let slot_start = other_main_clips.last().map_or(0.0, |c| c.end_secs());
                let gap = if slot_start > 0.0 { 2.0 } else { 0.0 };
                let slot_x = (origin_x + (slot_start as f32) * pps + gap).round();
                let slot_w = (clip_w - gap).max(8.0);
                TimelineDragTarget::ExistingTrack {
                    track_index: 0,
                    start_secs: slot_start,
                    placeholder_rect: Rect::from_min_size(
                        Pos2::new(slot_x, stack.main_clip_min_y),
                        Vec2::new(slot_w, stack.main_clip_h),
                    ),
                    snap_line_x,
                }
            } else {
                let slot_start = other_main_clips[ins_idx].start_secs;
                let slot_x = (origin_x + (slot_start as f32) * pps).round();
                TimelineDragTarget::ExistingTrack {
                    track_index: 0,
                    start_secs: slot_start,
                    placeholder_rect: Rect::from_min_size(
                        Pos2::new(slot_x, stack.main_clip_min_y),
                        Vec2::new(clip_w, stack.main_clip_h),
                    ),
                    snap_line_x,
                }
            }
        } else {
            let fits_main = movable.iter().all(|c| {
                let s = (c.start_secs + commit_delta_secs).max(0.0);
                !state.has_overlap_on_track_excluding(0, s, c.duration_secs(), &effective_ids)
            });
            if fits_main {
                let slot_x = (origin_x + (snapped_anchor_start as f32) * pps).round();
                TimelineDragTarget::ExistingTrack {
                    track_index: 0,
                    start_secs: snapped_anchor_start,
                    placeholder_rect: Rect::from_min_size(
                        Pos2::new(slot_x, stack.main_clip_min_y),
                        Vec2::new(clip_w, stack.main_clip_h),
                    ),
                    snap_line_x,
                }
            } else {
                TimelineDragTarget::InsertOverlayTrack {
                    insert_track_index: 1,
                    start_secs: snapped_anchor_start,
                    insert_line_y: (stack.main.lane.min.y - TIMELINE_TRACK_GAP).round(),
                    snap_line_x,
                }
            }
        }
    };

    // CapCut `10.2.0.4372` (`TRACK type=sticker`): Sticker clips never drop onto Main Track 0.
    // Dragging a sticker onto or below Main Track clamps to `InsertOverlayTrack(1)` with the
    // `#004D52` horizontal track-insertion line directly above Main Track (`t_1_3` / `t_6_0` / `t_8_0`).
    if !any_sticker
        && !state.is_track_locked(0)
        && (probe_y >= stack.main.lane.min.y || !can_leave_main)
    {
        return (
            float_rect,
            float_dx_px,
            float_dy_px,
            commit_delta_secs,
            main_track_target(),
        );
    }

    if stack.bottom_adsorb_rect.is_some() && probe_y >= stack.overlay_clip_max_y {
        if !any_sticker && !state.is_track_locked(0) && probe_y >= stack.main.lane.min.y - 4.0 {
            return (
                float_rect,
                float_dx_px,
                float_dy_px,
                commit_delta_secs,
                main_track_target(),
            );
        }
        return (
            float_rect,
            float_dx_px,
            float_dy_px,
            commit_delta_secs,
            TimelineDragTarget::InsertOverlayTrack {
                insert_track_index: 1,
                start_secs: snapped_anchor_start,
                insert_line_y: stack.overlay_clip_max_y.round(),
                snap_line_x,
            },
        );
    }

    if let Some(top_ov) = stack.overlays.last() {
        if probe_y < top_ov.lane.min.y {
            return (
                float_rect,
                float_dx_px,
                float_dy_px,
                commit_delta_secs,
                TimelineDragTarget::InsertOverlayTrack {
                    insert_track_index: top_ov.track_index + 1,
                    start_secs: snapped_anchor_start,
                    insert_line_y: (top_ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                    snap_line_x,
                },
            );
        }
        for ov in stack.overlays.iter().rev() {
            let ov_vis_max_y = ov.lane.max.y.min(stack.overlay_clip_max_y);
            if ov.lane.min.y >= stack.overlay_clip_max_y {
                continue;
            }
            if probe_y >= ov.lane.min.y && probe_y <= ov_vis_max_y {
                let edge_zone = ((ov_vis_max_y - ov.lane.min.y) / 6.0).clamp(3.0, 6.0);
                if probe_y < ov.lane.min.y + edge_zone {
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::InsertOverlayTrack {
                            insert_track_index: ov.track_index + 1,
                            start_secs: snapped_anchor_start,
                            insert_line_y: (ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                            snap_line_x,
                        },
                    );
                }
                if ov_vis_max_y == ov.lane.max.y && probe_y > ov.lane.max.y - edge_zone {
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::InsertOverlayTrack {
                            insert_track_index: ov.track_index,
                            start_secs: snapped_anchor_start,
                            insert_line_y: (ov.lane.max.y + 1.0).round(),
                            snap_line_x,
                        },
                    );
                }
                if group_fits_on_overlay(ov.track_index) {
                    let sx = (origin_x + (snapped_anchor_start as f32) * pps).round();
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::ExistingTrack {
                            track_index: ov.track_index,
                            start_secs: snapped_anchor_start,
                            placeholder_rect: Rect::from_min_size(
                                Pos2::new(sx, ov.clip_min_y),
                                Vec2::new(clip_w, ov.clip_h),
                            ),
                            snap_line_x,
                        },
                    );
                }
                if ov_vis_max_y == ov.lane.max.y && probe_y > ov.lane.center().y {
                    return (
                        float_rect,
                        float_dx_px,
                        float_dy_px,
                        commit_delta_secs,
                        TimelineDragTarget::InsertOverlayTrack {
                            insert_track_index: ov.track_index,
                            start_secs: snapped_anchor_start,
                            insert_line_y: (ov.lane.max.y + 1.0).round(),
                            snap_line_x,
                        },
                    );
                }
                return (
                    float_rect,
                    float_dx_px,
                    float_dy_px,
                    commit_delta_secs,
                    TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index: ov.track_index + 1,
                        start_secs: snapped_anchor_start,
                        insert_line_y: (ov.lane.min.y - TIMELINE_TRACK_GAP).round(),
                        snap_line_x,
                    },
                );
            }
        }
        for ov in &stack.overlays {
            let ov_vis_max_y = ov.lane.max.y.min(stack.overlay_clip_max_y);
            if ov.lane.min.y >= stack.overlay_clip_max_y {
                continue;
            }
            if probe_y > ov_vis_max_y {
                return (
                    float_rect,
                    float_dx_px,
                    float_dy_px,
                    commit_delta_secs,
                    TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index: ov.track_index,
                        start_secs: snapped_anchor_start,
                        insert_line_y: (ov_vis_max_y + 1.0).min(stack.overlay_clip_max_y).round(),
                        snap_line_x,
                    },
                );
            }
        }
    }

    (
        float_rect,
        float_dx_px,
        float_dy_px,
        commit_delta_secs,
        TimelineDragTarget::InsertOverlayTrack {
            insert_track_index: 1,
            start_secs: snapped_anchor_start,
            insert_line_y: (stack.main.lane.min.y - TIMELINE_TRACK_GAP).round(),
            snap_line_x,
        },
    )
}

/// Single-clip convenience wrapper around `compute_clip_group_drag_target_and_float`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_clip_drag_target_and_float(
    pointer: Pos2,
    grab_offset_x: f32,
    grab_offset_y: f32,
    orig_clip_h: f32,
    clip_id: u64,
    _clip_dur_secs: f64,
    origin_x: f32,
    px_per_sec: f32,
    stack: &TimelineTrackStackLayout,
    state: &EditorWorkspaceState,
) -> (Rect, TimelineDragTarget) {
    let (float_rect, _, _, _, target) = compute_clip_group_drag_target_and_float(
        pointer,
        pointer,
        grab_offset_x,
        grab_offset_y,
        orig_clip_h,
        clip_id,
        &[clip_id],
        origin_x,
        px_per_sec,
        stack,
        state,
    );
    (float_rect, target)
}

#[cfg(test)]
pub(super) fn compute_main_track_layout(
    panel_rect: Rect,
    canvas: &TimelineCanvasLayout,
    clip_h: f32,
    scroll_x: f32,
) -> MainTrackLayout {
    let min_top = (canvas.header_divider.min.y + 6.0).round();
    let max_bot = (canvas.scrollbar_rect.min.y - 6.0).max(min_top + 36.0).round();
    let avail_h = (max_bot - min_top).max(36.0);
    let h = clip_h.min(avail_h).round();
    let cy = canvas.drop_rect.center().y.round();
    let top = (cy - h * 0.5).clamp(min_top, (max_bot - h).max(min_top)).round();
    let lane = Rect::from_min_max(
        Pos2::new(panel_rect.min.x, top),
        Pos2::new(panel_rect.max.x, top + h),
    );
    let lane_cy = lane.center().y.round();
    let mut header_icons = [Rect::NOTHING; 5];
    for (i, r) in header_icons.iter_mut().enumerate() {
        let cx = panel_rect.min.x + 15.0 + 24.0 * (i as f32);
        *r = Rect::from_center_size(Pos2::new(cx, lane_cy), Vec2::splat(16.0));
    }
    let cover = Rect::from_min_size(
        Pos2::new((canvas.playhead_min_x - scroll_x - 8.0 - 38.0).round(), lane_cy - 19.0),
        Vec2::splat(38.0),
    );
    MainTrackLayout {
        lane,
        header_icons,
        cover,
    }
}

/// CapCut 9.9 `VECTimelineRuler` (`VECreator.dll` `0x182949B8E`–`0x18294A480`, `MainTimeLine.qml` L1413–1432)
/// visual tokens and layout geometry:
/// - `topMargin`: `3.0` logical px (`timelinePrerenderIndicator.indicatorTotalHeightSpan`)
/// - `longLineHeight`: `10.0` logical (`drawLine(x, 0, x, 10)` w/ 1px pen = `11.0px` painted)
/// - `shortLineHeight`: `longLineHeight * 0.5` (`0x188326138 = 0.5`; `drawLine(x, 0, x, 5)` = `6.0px` painted)
/// - `textOffsetX`: `4.0` (`0x18a6d4f94 = 4`), `textYSub`: `1.0` (`0x1883172f0 = 1.0`), `OverlineRegular10` (`10.0px`)
/// - Colors on `#262626`: `longLineColor = #6D6D6D` (`Line_Level4`), `lineColor = #404040` (`Transparency_White_012`),
///   `textColor = #6C6C6C` (`Grey1`).
pub(super) const RULER_TOP_MARGIN: f32 = 3.0;
pub(super) const RULER_HEIGHT_EXPANDED: f32 = 24.0;
pub(super) const RULER_LONG_TICK_H: f32 = 11.0;
pub(super) const RULER_SHORT_TICK_H: f32 = 6.0;
pub(super) const RULER_TEXT_OFFSET_X: f32 = 4.0;
pub(super) const RULER_TEXT_CENTER_Y_OFF: f32 = 5.5;
pub(super) const RULER_TEXT_SIZE: f32 = 10.0;
pub(super) const RULER_LONG_TICK_COLOR: Color32 = Color32::from_rgb(0x6D, 0x6D, 0x6D);
pub(super) const RULER_SHORT_TICK_COLOR: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
pub(super) const RULER_TEXT_COLOR: Color32 = Color32::from_rgb(0x6C, 0x6C, 0x6C);
/// CapCut 9.9 `VECConstKeys::kRulerPixelSize1s` (`VECreator.dll` `0x1811c8000` = `3e-4 px/µs` = `300.0 px/s`):
/// threshold above which the ruler switches into frame intervals (`15f`, `10f`, `5f`, `3f`, `2f`)
/// and displays the translucent single-frame highlight box (`MainTimeLine.qml` L1788–1795).
pub(super) const RULER_PIXEL_SIZE_1S: f32 = 300.0;
/// CapCut `LVColor.White1A` over `#262626` -> `#3F3F3F` (`media_1797070355940_5f34c175.png`).
pub(super) const RULER_FRAME_MASK_COLOR: Color32 = Color32::from_rgba_premultiplied(29, 29, 29, 29);

/// Returns the active Timeline frame rate (clamped cleanly, defaulting to `30.0` fps).
pub(super) fn active_timeline_fps(state: &EditorWorkspaceState) -> f32 {
    state
        .active_timeline_clip_at(state.timeline_playhead_secs)
        .map(|(_, a)| a.fps)
        .or_else(|| {
            state
                .timeline_clips
                .first()
                .and_then(|c| state.media_by_id(c.media_id))
                .map(|a| a.fps)
        })
        .filter(|fps| fps.is_finite() && *fps >= 1.0)
        .unwrap_or(30.0)
}

/// One CapCut `MainRulerAccuracy` tier (`VECreator.dll` `AVTimelineRulerAccuracyConfigImpl`
/// + `VECConstKeys::kRulerPixelSize*` `0x1811c7c90`–`0x1811c80e0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RulerAccuracy {
    pub(super) major_secs: f32,
    pub(super) subdivisions: u32,
}

/// Selects CapCut 9.9's exact `MainRulerAccuracy` major interval and minor subdivision count from
/// `VECConstKeys::kRulerPixelSize*` (`px/µs × 1e6`):
/// - `<= 30`: `10s` (`10` sub), `<= 60`: `5s` (`10` sub), `<= 100`: `3s` (`6` sub),
/// - `<= 150`: `2s` (`10` sub), `<= 300` (`kRulerPixelSize1s`): `1s` (`10` sub),
/// - `<= 600`: `15f` (`5` sub), `<= 800`: `10f` (`10` sub), `<= 1000`: `5f` (`5` sub),
/// - `<= 1300`: `3f` (`3` sub), `> 1300`: `2f` (`2` sub).
pub(super) fn select_ruler_accuracy(px_per_sec: f32, fps: f32) -> RulerAccuracy {
    let pps = px_per_sec.max(0.001);
    let f = fps.clamp(1.0, 240.0);
    if pps <= 0.008 {
        RulerAccuracy { major_secs: 36000.0, subdivisions: 10 }
    } else if pps <= 0.016 {
        RulerAccuracy { major_secs: 18000.0, subdivisions: 10 }
    } else if pps <= 0.026 {
        RulerAccuracy { major_secs: 10800.0, subdivisions: 6 }
    } else if pps <= 0.04 {
        RulerAccuracy { major_secs: 7200.0, subdivisions: 10 }
    } else if pps <= 0.08 {
        RulerAccuracy { major_secs: 3600.0, subdivisions: 10 }
    } else if pps <= 0.16 {
        RulerAccuracy { major_secs: 1800.0, subdivisions: 10 }
    } else if pps <= 0.5 {
        RulerAccuracy { major_secs: 600.0, subdivisions: 10 }
    } else if pps <= 1.0 {
        RulerAccuracy { major_secs: 300.0, subdivisions: 10 }
    } else if pps <= 1.6 {
        RulerAccuracy { major_secs: 180.0, subdivisions: 6 }
    } else if pps <= 2.5 {
        RulerAccuracy { major_secs: 120.0, subdivisions: 10 }
    } else if pps <= 5.0 {
        RulerAccuracy { major_secs: 60.0, subdivisions: 10 }
    } else if pps <= 10.0 {
        RulerAccuracy { major_secs: 30.0, subdivisions: 10 }
    } else if pps <= 30.0 {
        RulerAccuracy { major_secs: 10.0, subdivisions: 10 }
    } else if pps <= 60.0 {
        RulerAccuracy { major_secs: 5.0, subdivisions: 10 }
    } else if pps <= 100.0 {
        RulerAccuracy { major_secs: 3.0, subdivisions: 6 }
    } else if pps <= 150.0 {
        RulerAccuracy { major_secs: 2.0, subdivisions: 10 }
    } else if pps <= RULER_PIXEL_SIZE_1S {
        RulerAccuracy { major_secs: 1.0, subdivisions: 10 }
    } else if pps <= 600.0 {
        RulerAccuracy { major_secs: 15.0 / f, subdivisions: 5 }
    } else if pps <= 800.0 {
        RulerAccuracy { major_secs: 10.0 / f, subdivisions: 10 }
    } else if pps <= 1000.0 {
        RulerAccuracy { major_secs: 5.0 / f, subdivisions: 5 }
    } else if pps <= 1300.0 {
        RulerAccuracy { major_secs: 3.0 / f, subdivisions: 3 }
    } else {
        RulerAccuracy { major_secs: 2.0 / f, subdivisions: 2 }
    }
}

/// Computes CapCut 9.9's single-frame highlight rectangle (`MainTimeLine.qml` L1788–1795) beside
/// the playhead when `px_per_sec > RULER_PIXEL_SIZE_1S` (`300.0 px/s`).
pub(super) fn compute_playhead_frame_highlight_rect(
    playhead_x: f32,
    ruler_top: f32,
    px_per_sec: f32,
    fps: f32,
    ruler_clip: Rect,
) -> Option<Rect> {
    if px_per_sec <= RULER_PIXEL_SIZE_1S {
        return None;
    }
    let frame_w = (px_per_sec / fps.clamp(1.0, 240.0)).round().max(2.0);
    let raw = Rect::from_min_size(
        Pos2::new(playhead_x.round(), ruler_top.round()),
        Vec2::new(frame_w, RULER_HEIGHT_EXPANDED),
    );
    let clipped = raw.intersect(ruler_clip);
    clipped.is_positive().then_some(clipped)
}

/// Formats a CapCut ruler label (`00:00`, `00:10`, `01:30`, `1:00:00`, or unpadded sub-second
/// `5f`, `10f`, `15f`, `20f` matching `VECreator.dll` `0x18265a820`–`0x18265a99f`).
pub(super) fn format_ruler_label(secs: f64, major_secs: f32, fps: f32) -> String {
    let s = secs.max(0.0);
    let f = f64::from(fps.clamp(1.0, 240.0)).round() as u64;
    if major_secs < 0.99 && f > 0 {
        let total_frames = (s * (f as f64)).round() as u64;
        let rem_frames = total_frames % f;
        if rem_frames != 0 {
            return format!("{rem_frames}f");
        }
        let whole_secs = total_frames / f;
        let (h, m, sec) = (whole_secs / 3600, (whole_secs % 3600) / 60, whole_secs % 60);
        return if h > 0 {
            format!("{h}:{m:02}:{sec:02}")
        } else {
            format!("{m:02}:{sec:02}")
        };
    }
    let total = s.round() as u64;
    let (h, m, sec) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

/// Paints CapCut 9.9's `VECTimelineRuler` (`0x18294A180`–`0x18294A480` 2-pass algorithm):
/// - Pass 1: all vertical ticks across visible span (`1px × 11px` `#6D6D6D` major every `subdivisions`,
///   `1px × 6px` `#404040` minor in between, top-aligned at `tb_rect.max.y + 3.0`).
/// - Pass 2: `OverlineRegular10` (`10px Regular`, `#6C6C6C`) timecode labels at `(major_x + 4.0, tick_top + 5.5)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_timeline_ruler(
    ui: &mut egui::Ui,
    canvas: &TimelineCanvasLayout,
    panel_rect: Rect,
    tb_rect: Rect,
    origin_x: f32,
    px_per_sec: f32,
    fps: f32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let top = tb_rect.max.y.round();
    let tick_top = top + RULER_TOP_MARGIN;
    let x_max = panel_rect.max.x - 4.0;
    let clip = Rect::from_min_max(
        Pos2::new(canvas.header_divider.max.x, top),
        Pos2::new(x_max, top + RULER_HEIGHT_EXPANDED),
    );
    let acc = select_ruler_accuracy(px_per_sec, fps);
    let major_px = acc.major_secs * px_per_sec;
    let minor_px = major_px / (acc.subdivisions as f32);
    if minor_px <= 0.5 {
        return;
    }
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let first_minor = ((clip.min.x - origin_x) / minor_px).floor().max(0.0) as u32;
    let first_major = ((clip.min.x - origin_x) / major_px)
        .floor()
        .max(0.0) as u32;
    let start_major = first_major.saturating_sub(1);

    ui.scope_builder(egui::UiBuilder::new().max_rect(clip), |ui| {
        ui.set_clip_rect(clip);

        // Pass 1 (`0x18294A2B2`): draw all major + minor ticks top-aligned at `tick_top`.
        let mut minor_idx = first_minor;
        let mut count = 0_u32;
        while count < 1000 {
            let x = (origin_x + (minor_idx as f32) * minor_px).round();
            if x > x_max {
                break;
            }
            if x >= clip.min.x {
                let is_major = (minor_idx % acc.subdivisions) == 0;
                let (h, col) = if is_major {
                    (RULER_LONG_TICK_H, RULER_LONG_TICK_COLOR)
                } else {
                    (RULER_SHORT_TICK_H, RULER_SHORT_TICK_COLOR)
                };
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(x, tick_top), Vec2::new(1.0, h)),
                    CornerRadius::ZERO,
                    col,
                );
            }
            minor_idx += 1;
            count += 1;
        }

        // Pass 2 (`0x18294A3A0`): draw `OverlineRegular10` timecode labels on top of ticks.
        let mut major_idx = start_major;
        let mut label_count = 0_u32;
        while label_count < 1000 {
            let text_x = (origin_x + (major_idx as f32) * major_px).round() + RULER_TEXT_OFFSET_X;
            if text_x > x_max {
                break;
            }
            let secs = f64::from(major_idx) * f64::from(acc.major_secs);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, tick_top + RULER_TEXT_CENTER_Y_OFF),
                &format_ruler_label(secs, acc.major_secs, fps),
                RULER_TEXT_SIZE,
                CtWeight::Regular,
                RULER_TEXT_COLOR,
                panel_bg,
            );
            major_idx += 1;
            label_count += 1;
        }
    });
}

/// CapCut 10.0 `MainTimeLine.qml` (`autoScrollMargin: 20`, L28/43-53/67-138) + `VECreator.dll`
/// `MainTimeLineConfig` (`0x182b2c6a8–0x182b2c6bd`: `scrolTimeInterval = 20ms`,
/// `scrolHorizontalStep = 60px`, `scrolVerticalStep = 4px`) edge auto-scroll constants.
pub(super) const TIMELINE_AUTO_SCROLL_MARGIN: f32 = 20.0;
pub(super) const TIMELINE_AUTO_SCROLL_INTERVAL_SECS: f32 = 0.020;
pub(super) const TIMELINE_AUTO_SCROLL_H_STEP: f32 = 60.0;
pub(super) const TIMELINE_AUTO_SCROLL_V_STEP: f32 = 4.0;
pub(super) const TIMELINE_AUTO_SCROLL_INIT_FACTOR: f32 = 0.2;
pub(super) const TIMELINE_AUTO_SCROLL_ACCEL_DELAY_SECS: f64 = 0.5;
pub(super) const TIMELINE_AUTO_SCROLL_ACCEL_RATE: f32 = 0.1;
/// Overshoot boost matching live CapCut 10.0 (`media_1797117694516_9c5a6497.mp4` `frame_018..034`)
/// when the pointer is dragged past the left/right edges of the timeline viewport.
pub(super) const TIMELINE_AUTO_SCROLL_OVERSHOOT_FACTOR: f32 = 0.55;

/// Computes one frame's CapCut edge auto-scroll step `(new_scroll_x, new_scroll_y, new_start_time, moved)`
/// for playhead scrubbing (`cursorScrollTimer`), clip dragging (`dragScrollTimer`), media drag-over
/// (`dropScrollTimer`), and edge trimming (`cutScrollTimer`).
#[allow(clippy::too_many_arguments)]
pub(super) fn step_timeline_edge_auto_scroll(
    pointer: Pos2,
    vp_rect: Rect,
    scroll_x: f32,
    max_scroll_x: f32,
    scroll_y: f32,
    max_scroll_y: f32,
    allow_vertical: bool,
    auto_scroll_start: Option<f64>,
    now: f64,
    dt_secs: f32,
) -> (f32, f32, Option<f64>, bool) {
    let dir_x: i32 = if max_scroll_x > 0.5
        && pointer.x > vp_rect.max.x - TIMELINE_AUTO_SCROLL_MARGIN
        && scroll_x < max_scroll_x
    {
        1
    } else if max_scroll_x > 0.5
        && pointer.x < vp_rect.min.x + TIMELINE_AUTO_SCROLL_MARGIN
        && scroll_x > 0.0
    {
        -1
    } else {
        0
    };

    let dir_y: i32 = if allow_vertical
        && max_scroll_y > 0.5
        && pointer.y > vp_rect.max.y - TIMELINE_AUTO_SCROLL_MARGIN
        && scroll_y < max_scroll_y
    {
        1
    } else if allow_vertical
        && max_scroll_y > 0.5
        && pointer.y < vp_rect.min.y + TIMELINE_AUTO_SCROLL_MARGIN
        && scroll_y > 0.0
    {
        -1
    } else {
        0
    };

    if dir_x == 0 && dir_y == 0 {
        return (scroll_x, scroll_y, None, false);
    }

    let start = auto_scroll_start.unwrap_or(now);
    let elapsed = (now - start).max(0.0);
    let ticks = dt_secs.clamp(1.0 / 240.0, 0.05) / TIMELINE_AUTO_SCROLL_INTERVAL_SECS;

    let mut next_x = scroll_x;
    if dir_x != 0 {
        let init_h = TIMELINE_AUTO_SCROLL_H_STEP * TIMELINE_AUTO_SCROLL_INIT_FACTOR;
        let mut step_h = if elapsed > TIMELINE_AUTO_SCROLL_ACCEL_DELAY_SECS {
            (init_h
                + (elapsed / TIMELINE_AUTO_SCROLL_ACCEL_DELAY_SECS) as f32
                    * TIMELINE_AUTO_SCROLL_ACCEL_RATE
                    * TIMELINE_AUTO_SCROLL_H_STEP)
                .min(TIMELINE_AUTO_SCROLL_H_STEP)
        } else {
            init_h
        };
        let overshoot = if dir_x > 0 {
            (pointer.x - vp_rect.max.x).max(0.0)
        } else {
            (vp_rect.min.x - pointer.x).max(0.0)
        };
        step_h += overshoot * TIMELINE_AUTO_SCROLL_OVERSHOOT_FACTOR;
        next_x = (scroll_x + (dir_x as f32) * step_h * ticks).clamp(0.0, max_scroll_x);
    }

    let mut next_y = scroll_y;
    if dir_y != 0 {
        let init_v = TIMELINE_AUTO_SCROLL_V_STEP * TIMELINE_AUTO_SCROLL_INIT_FACTOR;
        let step_v = if elapsed > TIMELINE_AUTO_SCROLL_ACCEL_DELAY_SECS {
            (init_v
                + (elapsed / TIMELINE_AUTO_SCROLL_ACCEL_DELAY_SECS) as f32
                    * TIMELINE_AUTO_SCROLL_ACCEL_RATE
                    * TIMELINE_AUTO_SCROLL_V_STEP)
                .min(TIMELINE_AUTO_SCROLL_V_STEP)
        } else {
            init_v
        };
        next_y = (scroll_y + (dir_y as f32) * step_v * ticks).clamp(0.0, max_scroll_y);
    }

    let moved = (next_x - scroll_x).abs() > 1e-4 || (next_y - scroll_y).abs() > 1e-4;
    let next_start = if moved { Some(start) } else { None };
    (next_x, next_y, next_start, moved)
}

/// CapCut 9.9 `VECTimelineCursor::paint` (`0x1829ca774–0x1829ca8cb`):
/// draws an antialiased `round(dpr)/dpr` white vertical line centered on integer `x = 7`
/// (`drawLine(7, 14, 7, height)`), straddling 2 adjacent physical pixels at ~47% alpha (`alpha = 120`,
/// compositing on `#262626` to RGB `133..147`).
pub(super) const PLAYHEAD_STEM_COLOR: Color32 = Color32::from_rgba_premultiplied(120, 120, 120, 120);

pub(super) fn compute_playhead_stem_rect(x: f32, top_y: f32, bottom_y: f32, ppp: f32) -> Rect {
    let half_w = 1.0 / ppp.clamp(1.0, 4.0);
    Rect::from_min_max(Pos2::new(x - half_w, top_y), Pos2::new(x + half_w, bottom_y))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayheadScrubStep {
    pub(super) scrubbing: bool,
    pub(super) last_x: Option<f32>,
    pub(super) seek_to_x: Option<f32>,
}

/// Pure state machine matching CapCut 9.9 `MainTimeLine.qml` (`cursor.pressed`, `headerMouseArea`,
/// `cursorMouseArea`, `timelineRulerMouseArea`) for both primary and secondary mouse buttons.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_playhead_scrub_step(
    was_scrubbing: bool,
    prev_last_x: Option<f32>,
    any_pressed: bool,
    any_down: bool,
    pointer_x: Option<f32>,
    in_head: bool,
    in_stem: bool,
    in_ruler: bool,
    blocked: bool,
) -> PlayheadScrubStep {
    if was_scrubbing {
        if !any_down {
            return PlayheadScrubStep {
                scrubbing: false,
                last_x: None,
                seek_to_x: None,
            };
        }
        if let Some(px) = pointer_x {
            let moved = prev_last_x.is_none_or(|lx| (px - lx).abs() >= 0.5);
            return PlayheadScrubStep {
                scrubbing: true,
                last_x: if moved { Some(px) } else { prev_last_x },
                seek_to_x: if moved { Some(px) } else { None },
            };
        }
        return PlayheadScrubStep {
            scrubbing: true,
            last_x: prev_last_x,
            seek_to_x: None,
        };
    }

    if any_pressed && !blocked {
        if let Some(px) = pointer_x {
            if in_head || in_stem || in_ruler {
                return PlayheadScrubStep {
                    scrubbing: true,
                    last_x: Some(px),
                    seek_to_x: if in_ruler && !in_head { Some(px) } else { None },
                };
            }
        }
    }

    PlayheadScrubStep {
        scrubbing: false,
        last_x: None,
        seek_to_x: None,
    }
}

/// Pure hover-cursor state machine matching CapCut 10.0 `MainTimeLine.qml` (`headerMouseArea`
/// L1907-1913 & `cursorMouseArea` L1948-1972): Qt Quick only calls `setHoverCursor` from
/// `onPositionChanged` when the mouse pointer moves (or while dragging the playhead). A moving
/// playhead gliding under a stationary arrow cursor during playback therefore keeps the default
/// arrow, whereas moving the mouse onto the playhead immediately switches to `<|>`.
#[must_use]
pub(super) fn resolve_playhead_hover_cursor(
    was_active: bool,
    raw_hovered: bool,
    playhead_pressed: bool,
    pointer_in_canvas_x: bool,
    fold_hovered: bool,
    pointer_moved: bool,
) -> bool {
    if fold_hovered {
        return false;
    }
    if playhead_pressed {
        return pointer_in_canvas_x;
    }
    if !raw_hovered {
        return false;
    }
    was_active || pointer_moved
}

/// Moves the Timeline playhead to pointer `x`, switching the Player to `Player-Timeline 01`.
/// Applies CapCut `MainTimeLineCursorModelImpl::xToAdsorbedTime` (`6.0px` magnetic snap to clip
/// start/end edges & `00:00` when `Auto snapping` is ON), falling back to discrete frame ticks
/// when zoomed into CapCut frame view (`px_per_sec > RULER_PIXEL_SIZE_1S`).
pub(super) fn scrub_timeline_playhead(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    origin_x: f32,
    px_per_sec: f32,
    x: f32,
    ctx: &egui::Context,
) {
    let total = state.timeline_duration_secs();
    let raw_t = (f64::from((x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC))).clamp(0.0, total);
    let snapped_opt = snap_playhead_secs(raw_t, px_per_sec, state);
    ui_state.playhead_adsorbed = snapped_opt.is_some();
    let t = if let Some(snapped) = snapped_opt {
        snapped.clamp(0.0, total)
    } else if px_per_sec > RULER_PIXEL_SIZE_1S {
        let fps = f64::from(active_timeline_fps(state));
        ((raw_t * fps).round() / fps).clamp(0.0, total)
    } else {
        raw_t
    };
    state.timeline_playhead_secs = t;
    if state.has_media_selection() {
        let was_previewing = state.selected_media_id.is_some();
        state.clear_media_selection();
        if was_previewing {
            ui_state.reset_player_cache();
        }
    }
    state.is_playing = false;
    ui_state.stop_playback();
    ui_state.scrub_cache.set_playback_active(false);
    ui_state.timeline_seek_dirty = true;
    ctx.request_repaint();
}

#[derive(Default)]
pub(super) struct TimelineClipPassOut {
    pub(super) clicked_clip: Option<u64>,
    pub(super) clicked_clip_x: Option<f32>,
    pub(super) right_clicked_clip: Option<(u64, Pos2)>,
    pub(super) hovered_clip_band: Option<(f32, f32)>,
    pub(super) over_any_clip: bool,
    pub(super) any_edge_hovered: bool,
    pub(super) trim_delta: Option<(u64, bool, f64, bool, bool)>,
    pub(super) volume_update: Option<(u64, f32, bool, bool)>,
    pub(super) fade_update: Option<(u64, bool, f32, bool, bool)>,
    pub(super) volume_tooltip: Option<(Pos2, String)>,
    pub(super) started_body_drag: Option<TimelineClipDragState>,
    pub(super) selected_borders: Vec<(Rect, Rect)>,
    pub(super) speed_curve_update: Option<(u64, usize, f32)>,
}

/// CapCut 10.0 `MainTimeLine.qml` L606 (`multiSelectMoveThreshold: 4` on Win/macOS) &
/// `ScalableSelectBox` measured pixel-exact from live CapCut recording (`Transparency_White_008`
/// fill `#3A3A3A` over `#282828` + `1px` `Transparency_White_012` `#424242` border, sharp corners).
pub(super) const TIMELINE_MARQUEE_THRESHOLD_PX: f32 = 4.0;
pub(super) const TIMELINE_MARQUEE_FILL_COLOR: Color32 = Color32::from_rgba_premultiplied(21, 21, 21, 21);
pub(super) const TIMELINE_MARQUEE_BORDER_COLOR: Color32 = Color32::from_rgba_premultiplied(31, 31, 31, 31);

/// Resolves the live CapCut marquee box rectangle (`MainTimeLine.qml` L755-765 `selectMouseChanged`):
/// requires `|dx| >= 4px && |dy| >= 4px` to activate, then tracks `[anchor .. current]` seamlessly.
#[must_use]
pub(super) fn resolve_timeline_marquee_rect(anchor: Pos2, current: Pos2, was_active: bool) -> Option<Rect> {
    let w = (current.x - anchor.x).abs();
    let h = (current.y - anchor.y).abs();
    if !was_active && (w < TIMELINE_MARQUEE_THRESHOLD_PX || h < TIMELINE_MARQUEE_THRESHOLD_PX) {
        return None;
    }
    Some(Rect::from_two_pos(anchor, current))
}

/// Collects all clip IDs whose visible clipped rect intersects `marquee_rect` (preserving
/// `base_selection` when `additive` / `Ctrl` is held, matching `MainTimeLine.qml` L686 & L766).
#[must_use]
pub(super) fn collect_marquee_hit_clip_ids(
    marquee_rect: Rect,
    visible_clips: &[(u64, Rect)],
    additive: bool,
    base_selection: &[u64],
) -> Vec<u64> {
    let mut hits: Vec<u64> = if additive {
        base_selection.to_vec()
    } else {
        Vec::new()
    };
    for &(clip_id, vis_rect) in visible_clips {
        if vis_rect.is_positive() && vis_rect.intersects(marquee_rect) && !hits.contains(&clip_id) {
            hits.push(clip_id);
        }
    }
    hits
}

/// CapCut 10.0 `MainTimeLineSegment.qml` L451 (`shadowBkg.anchors.rightMargin: root.width > 2 ? 1 : 0`)
/// + `MainTimeLineSegmentVideo.qml` L1453–1454 (`frameContent.anchors.{left,right}Margin: 1`):
/// produces the crisp `1px` dark track-lane seam + rounded corner notch + `1px` `#004D52` filmstrip
/// side borders between contiguous clips at every zoom level.
pub(super) const TIMELINE_CLIP_SEAM_RIGHT_MARGIN: f32 = 1.0;
pub(super) const TIMELINE_CLIP_FRAME_SIDE_MARGIN: f32 = 1.0;

/// Computes CapCut's exact `shadowBkg` visual rectangle for a Timeline clip from its logical
/// `[start_secs, end_secs]` span, using endpoint rounding (`x0`, `x1`) so adjacent clips share
/// zero rounding drift and always leave CapCut's exact `1px` seam (`rightMargin: 1`).
pub(super) fn compute_timeline_clip_rect(
    origin_x: f32,
    start_secs: f64,
    end_secs: f64,
    px_per_sec: f32,
    clip_min_y: f32,
    clip_band_h: f32,
) -> Rect {
    let x0 = (origin_x + (start_secs as f32) * px_per_sec).round();
    let x1 = (origin_x + (end_secs as f32) * px_per_sec).round().max(x0 + 4.0);
    let raw_w = x1 - x0;
    let vis_w = if raw_w > 2.0 {
        (raw_w - TIMELINE_CLIP_SEAM_RIGHT_MARGIN).max(1.0)
    } else {
        raw_w
    };
    Rect::from_min_size(Pos2::new(x0, clip_min_y), Vec2::new(vis_w, clip_band_h))
}

/// CapCut 10.0 `MainTimeLineSegment.qml` (L99, L1345–1589) + `MainTimeLineSegmentVideo.qml`
/// (L1110/L1116/L2676) + `VECreator.dll` `L-L.svg` (`0x958af90`), `R-L.svg` (`0x9591367`),
/// `L-S.svg` (`0x958cd1b`), `R-S.svg` (`0x955c037`), `L-XS.svg` (`0x958a253`) exact selection frame.
pub(super) const TIMELINE_RANGE_SLIDER_W: f32 = 3.0;
pub(super) const TIMELINE_RANGE_SLIDER_BAR_H: f32 = 1.0;
pub(super) const TIMELINE_RANGE_SLIDER_RADIUS: u8 = 3;
pub(super) const TIMELINE_RANGE_SLIDER_DOT_COLOR: Color32 = Color32::from_rgb(0xB2, 0xB2, 0xB2);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TimelineSelectionBorderRects {
    pub(super) left_handle: Rect,
    pub(super) right_handle: Rect,
    pub(super) top_bar: Rect,
    pub(super) bottom_bar: Rect,
    pub(super) dot_step: f32,
}

/// Computes CapCut's exact `rangeSliderLeft` / `rangeSliderRight` (`3px` outer rounded white caps
/// sitting at `[x - 3, x]` and `[x + w, x + w + 3]`) and `rangeSliderTop` / `rangeSliderBottom`
/// (`1px` flush horizontal white bars connecting them).
pub(super) fn compute_timeline_selection_border_rects(clip_rect: Rect) -> TimelineSelectionBorderRects {
    let left_handle = Rect::from_min_size(
        Pos2::new(clip_rect.min.x - TIMELINE_RANGE_SLIDER_W, clip_rect.min.y),
        Vec2::new(TIMELINE_RANGE_SLIDER_W, clip_rect.height()),
    );
    let right_handle = Rect::from_min_size(
        Pos2::new(clip_rect.max.x, clip_rect.min.y),
        Vec2::new(TIMELINE_RANGE_SLIDER_W, clip_rect.height()),
    );
    let top_bar = Rect::from_min_size(
        clip_rect.min,
        Vec2::new(clip_rect.width(), TIMELINE_RANGE_SLIDER_BAR_H),
    );
    let bottom_bar = Rect::from_min_size(
        Pos2::new(clip_rect.min.x, clip_rect.max.y - TIMELINE_RANGE_SLIDER_BAR_H),
        Vec2::new(clip_rect.width(), TIMELINE_RANGE_SLIDER_BAR_H),
    );
    let dot_step = if clip_rect.height() < 26.0 { 1.5 } else { 2.0 };
    TimelineSelectionBorderRects {
        left_handle,
        right_handle,
        top_bar,
        bottom_bar,
        dot_step,
    }
}

/// Paints CapCut's exact selected-clip range-slider border (`L-L.svg` / `R-L.svg` + `1px` top/bottom
/// white lines + 5 vertical `#B2B2B2` center grip dots per handle).
pub(super) fn paint_timeline_selection_border(ui: &egui::Ui, clip_rect: Rect) {
    let b = compute_timeline_selection_border_rects(clip_rect);
    let p = ui.painter();

    p.rect_filled(b.top_bar, CornerRadius::ZERO, Color32::WHITE);
    p.rect_filled(b.bottom_bar, CornerRadius::ZERO, Color32::WHITE);

    p.rect_filled(
        b.left_handle,
        CornerRadius {
            nw: TIMELINE_RANGE_SLIDER_RADIUS,
            sw: TIMELINE_RANGE_SLIDER_RADIUS,
            ne: 0,
            se: 0,
        },
        Color32::WHITE,
    );
    p.rect_filled(
        b.right_handle,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: TIMELINE_RANGE_SLIDER_RADIUS,
            se: TIMELINE_RANGE_SLIDER_RADIUS,
        },
        Color32::WHITE,
    );

    // 5 centered 1×1 `#B2B2B2` grip dots inside each 3px white cap (`L-L.svg` / `R-L.svg` / `L-S.svg`).
    if clip_rect.height() >= 14.0 {
        let cy = clip_rect.center().y;
        for handle in [b.left_handle, b.right_handle] {
            let cx = handle.min.x + 1.5;
            for k in -2..=2 {
                let dy = cy + (k as f32) * b.dot_step;
                let dot = Rect::from_center_size(Pos2::new(cx, dy), Vec2::splat(1.0));
                p.rect_filled(dot, CornerRadius::ZERO, TIMELINE_RANGE_SLIDER_DOT_COLOR);
            }
        }
    }
}

/// CapCut 10.0 REA Track Header & Track State overlay constants (`MainTimeLineTrack.qml` L50-78,
/// `TimeLineTrackHeader.qml` L155-338, `FusionUI.dll` `LVColor::Black1`/`Black0`/`White0A`):
/// - Hide track overlay (`z: 1000`): `LVColor.Black1` (`#1B1B1C`) at `opacity: 0.8` (`alpha = 204`),
///   `anchors.leftMargin: -4` (begins `4px` right of `Cover`, keeping `Cover` bright).
/// - Lock track overlay (`z: 2000`): tiled `horizontalStripes.png` (`6.0` logical px diagonal `\`
///   period), `height: parent.height - 4` centered in lane, `radius: 4`, `rightMargin: 12`.
/// - Header icon hover mask (`QUIButton`): `16×16` circle (`radius: 8`), `hoveredMaskColor: LVColor.White0A`
///   (`#14FAFAFA`), `activedMaskColor: LVColor.Black0` (`#070709`), tooltip `14px` below icon (`3 + 11`).
pub(super) const TRACK_HIDE_LEFT_MARGIN: f32 = 4.0;
pub(super) const TRACK_LOCK_STRIPE_PERIOD_LOGICAL: f32 = 6.0;
pub(super) const TRACK_LOCK_STRIPE_RIGHT_MARGIN: f32 = 12.0;
pub(super) const TRACK_HEADER_HOVER_CIRCLE_RADIUS: f32 = 8.0;
pub(super) const TRACK_HEADER_TIP_ANCHOR_Y_OFFSET: f32 = 3.0;

#[inline]
pub(super) fn track_hide_overlay_color() -> Color32 {
    Color32::from_rgba_unmultiplied(0x1B, 0x1B, 0x1C, 204)
}

#[inline]
pub(super) fn track_header_hover_mask_color() -> Color32 {
    Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x14)
}

#[inline]
pub(super) fn track_header_active_mask_color() -> Color32 {
    Color32::from_rgb(0x07, 0x07, 0x09)
}

/// Resolves exact CapCut 10.0 `TimeLineTrackHeader.qml` tooltip copy for Track Header buttons
/// (`1 = Lock`, `2 = Hide`, `3 = Mute`, `4 = Track settings`), suppressing Mute tooltips while
/// the track is Hidden (`TimeLineTrackHeader.qml` L188-198) and suppressing all tooltips when
/// the `Track settings` menu is open.
pub(super) fn resolve_track_header_button_tooltip(
    code: u8,
    locked: bool,
    hidden: bool,
    muted: bool,
    menu_open: bool,
) -> Option<&'static str> {
    if menu_open {
        return None;
    }
    match code {
        1 => Some(if locked { "Unlock track" } else { "Lock track" }),
        2 => Some(if hidden { "Show track" } else { "Hide track" }),
        3 => (!hidden).then_some(if muted { "Unmute track" } else { "Mute track" }),
        4 => Some("Track settings"),
        _ => None,
    }
}

/// Computes the track-wide Hide dim overlay rect (`MainTimeLineTrack.qml` L50-60:
/// `anchors.leftMargin: -4`, `anchors.right: parent.right`, `anchors.top/bottom: parent`),
/// clipped to `clip_bounds` and stopping `4px` right of `Cover`.
pub(super) fn compute_track_hide_overlay_rect(lane: Rect, origin_x: f32, clip_bounds: Rect) -> Option<Rect> {
    let left = (origin_x - TRACK_HIDE_LEFT_MARGIN).round().max(clip_bounds.min.x);
    let rect = Rect::from_min_max(
        Pos2::new(left, lane.min.y),
        Pos2::new(clip_bounds.max.x, lane.max.y),
    )
    .intersect(clip_bounds);
    rect.is_positive().then_some(rect)
}

/// Computes the rounded diagonal-stripe Lock overlay rect (`MainTimeLineTrack.qml` L62-78:
/// `height: parent.height - 4`, `anchors.centerIn: parent`, `radius: 4`, `rightMargin: 12`),
/// anchored at `origin_x` (`00:00`) so scrolling keeps the stripe phase locked to timeline time.
pub(super) fn compute_track_lock_stripe_rect(lane: Rect, origin_x: f32, clip_bounds: Rect) -> Option<Rect> {
    let left = origin_x.round();
    let right = (clip_bounds.max.x - TRACK_LOCK_STRIPE_RIGHT_MARGIN).round();
    if right <= left {
        return None;
    }
    let h = (lane.height() - 4.0).max(12.0).round();
    let y0 = (lane.center().y - h * 0.5).round();
    let full = Rect::from_min_max(Pos2::new(left, y0), Pos2::new(right, y0 + h));
    full.intersect(clip_bounds).is_positive().then_some(full)
}

/// Paints CapCut 10.0 `MainTimeLineTrack.qml` Hide (`z: 1000` `#1B1B1C @ 0.8`) and Lock (`z: 2000`
/// tiled `horizontalStripes.png`, `r=4`) overlays over a track lane, clipped strictly to `clip_bounds`.
pub(super) fn paint_track_hide_and_lock_overlays(
    ui: &mut egui::Ui,
    lane: Rect,
    origin_x: f32,
    clip_bounds: Rect,
    hidden: bool,
    locked: bool,
    editor_icons: &EditorIconTextures,
) {
    if (!hidden && !locked) || !clip_bounds.is_positive() {
        return;
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(clip_bounds), |ui| {
        ui.set_clip_rect(clip_bounds);
        if hidden {
            if let Some(hide_rect) = compute_track_hide_overlay_rect(lane, origin_x, clip_bounds) {
                ui.painter()
                    .rect_filled(hide_rect, CornerRadius::ZERO, track_hide_overlay_color());
            }
        }
        if locked {
            if let Some(full_rect) = compute_track_lock_stripe_rect(lane, origin_x, clip_bounds) {
                // Clamp far-offscreen left edge during deep horizontal zoom while preserving exact
                // `origin_x` UV phase (`6.0` logical px period) and rounding when visible.
                let min_draw_x = (clip_bounds.min.x - 12.0).round();
                let draw_rect = Rect::from_min_max(
                    Pos2::new(full_rect.min.x.max(min_draw_x), full_rect.min.y),
                    full_rect.max,
                );
                if draw_rect.is_positive() {
                    let u0 = (draw_rect.min.x - full_rect.min.x) / TRACK_LOCK_STRIPE_PERIOD_LOGICAL;
                    let u1 = (draw_rect.max.x - full_rect.min.x) / TRACK_LOCK_STRIPE_PERIOD_LOGICAL;
                    let v1 = draw_rect.height() / TRACK_LOCK_STRIPE_PERIOD_LOGICAL;
                    let stripe_uv = Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u1, v1));
                    egui::Image::from_texture((editor_icons.th_lock_stripes.id(), draw_rect.size()))
                        .uv(stripe_uv)
                        .corner_radius(CornerRadius::same(4))
                        .paint_at(ui, draw_rect);
                }
            }
        }
    });
}

/// Paints the `16×16` circular hover/pressed mask behind a Track Header icon (`QUIButton`, `radius: 8`).
pub(super) fn paint_track_header_button_mask(
    painter: &egui::Painter,
    icon_rect: Rect,
    hovered: bool,
    pressed: bool,
) {
    if pressed {
        painter.circle_filled(
            icon_rect.center(),
            TRACK_HEADER_HOVER_CIRCLE_RADIUS,
            track_header_active_mask_color(),
        );
    } else if hovered {
        painter.circle_filled(
            icon_rect.center(),
            TRACK_HEADER_HOVER_CIRCLE_RADIUS,
            track_header_hover_mask_color(),
        );
    }
}

/// Pushes updated per-track mute/hide gains into the active `TimelinePlaybackEngine` on the exact click frame.
pub(super) fn sync_track_live_audio(state: &EditorWorkspaceState, ui_state: &mut EditorUiState) {
    let mute_all = ui_state.voiceover_dialog.should_mute_project_audio();
    if let Some(tpb) = ui_state.timeline_playback.as_ref() {
        for (cid, gain) in build_timeline_live_gains(state) {
            tpb.set_clip_gain(cid, if mute_all { 0.0 } else { gain });
        }
    }
}

/// Applies Lock (`1`), Hide (`2`), or Mute (`3`) toggles consistently for Main Track, Overlay Tracks,
/// and the folded Track Header menu (`TimeLineTrackHeader.qml` L155-208).
pub(super) fn handle_track_header_toggle(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    track_index: usize,
    code: u8,
    ctx: &egui::Context,
) {
    match code {
        1 => {
            state.toggle_track_locked(track_index);
            ctx.request_repaint();
        }
        2 => {
            state.toggle_track_hidden(track_index);
            if !state.is_playing {
                ui_state.reset_player_cache();
            }
            sync_track_live_audio(state, ui_state);
            ui_state.timeline_seek_dirty = true;
            ctx.request_repaint();
        }
        3 => {
            if !state.is_track_hidden(track_index) {
                state.toggle_track_muted(track_index);
                sync_track_live_audio(state, ui_state);
                ctx.request_repaint();
            }
        }
        _ => {}
    }
}

/// Exact CapCut 10.0 fade-in / fade-out anchor vertical center:
/// - Video clips (`MainTimeLineSegmentVideo.qml` L3014-3023 `bottomMargin: 12; height: 8`):
///   `clip_rect.max.y - 16.0` across `Default` & `Tall`, `30%`/`60%`/`100%`.
/// - Audio clips (`MainTimeLineSegmentAudio.qml` L958 `bottomMargin: soundContent.height - captionItem.height - height - 1`):
///   `clip_rect.min.y + AUDIO_CLIP_HEAD_H (16) + 5 = clip_rect.min.y + 21.0`.
#[must_use]
pub(super) fn compute_fade_anchor_y_for_clip(clip_rect: Rect, is_audio_only: bool) -> f32 {
    if is_audio_only {
        (clip_rect.min.y + AUDIO_CLIP_HEAD_H + 5.0)
            .min(clip_rect.max.y - 5.0)
            .round()
    } else {
        (clip_rect.max.y - 16.0)
            .clamp(clip_rect.min.y + TIMELINE_CLIP_HEAD_H + 4.0, clip_rect.max.y - 6.0)
            .round()
    }
}

/// Video-clip convenience wrapper around [`compute_fade_anchor_y_for_clip`].
#[cfg(test)]
#[must_use]
pub(super) fn compute_fade_anchor_y(clip_rect: Rect) -> f32 {
    compute_fade_anchor_y_for_clip(clip_rect, false)
}

/// Exact CapCut 9.9 `SegmentKeyFrameAudioLine::volumeToYPosition` (`VECreator.dll` `0x182a0b460`):
/// maps `volume_db` in `[-60.0, +20.0]` logarithmically onto `[strip_h, 0.0]` via `(H + 1) - (H + 1)^t`.
pub(super) fn volume_db_to_y(volume_db: f32, strip_h: f32) -> f32 {
    let h = strip_h.max(1.0);
    let min_db = VOLUME_DB_MIN;
    let max_db = VOLUME_DB_MAX;
    let t = ((volume_db.clamp(min_db, max_db) - min_db) / (max_db - min_db)).clamp(0.0, 1.0);
    let base = h + 1.0;
    (base - base.powf(t)).clamp(0.0, h)
}

/// Exact inverse `SegmentKeyFrameAudioLine::yPositionToVolume` (`VECreator.dll` `0x182a0b530`):
/// maps local strip Y in `[0.0, strip_h]` back onto `volume_db` in `[+20.0, -60.0]`.
pub(super) fn y_to_volume_db(local_y: f32, strip_h: f32) -> f32 {
    let h = strip_h.max(1.0);
    let min_db = VOLUME_DB_MIN;
    let max_db = VOLUME_DB_MAX;
    let y = local_y.clamp(0.0, h);
    let base = h + 1.0;
    let t = ((h - y + 1.0).ln() / base.ln()).clamp(0.0, 1.0);
    (min_db + t * (max_db - min_db)).clamp(min_db, max_db)
}

/// Exact CapCut 9.9 `MainTimeLineSegmentVideo.qml` L1683 + `VECreator.dll` `0x182a08a92` (`'f', 1`)
/// volume line tooltip label: `"-∞dB"` at `-60.0dB`, `"0.0dB"` at zero, else `"{:.1}dB"`.
pub(super) fn format_volume_db_tip(volume_db: f32) -> String {
    let rounded = (volume_db.clamp(
        VOLUME_DB_MIN,
        VOLUME_DB_MAX,
    ) * 10.0)
        .round()
        / 10.0;
    if rounded <= VOLUME_DB_MIN + 0.05 {
        "-∞dB".to_owned()
    } else if rounded.abs() < 0.05 {
        "0.0dB".to_owned()
    } else {
        format!("{rounded:.1}dB")
    }
}

/// Exact CapCut 10.0 `SoundWaveRenderer` & `FusionUI.dll` (`LVColor`) colors:
/// - Video track waveform strip background `#004D52`, normal bar teal `#00777E`,
/// - Dedicated Audio track (`Track_Steel` `#0E3058`, `Track_SteelV` `#0E81B3`, filename pill `#224266`),
/// - Peak warning amber-orange `#F08A34`, and over-limit clipping red `#EA3223`.
pub(super) const WAVE_STRIP_BG: Color32 = Color32::from_rgb(0x00, 0x4D, 0x52);
pub(super) const WAVE_BAR_TEAL: Color32 = Color32::from_rgb(0x00, 0x77, 0x7E);
pub(super) const WAVE_STRIP_AUDIO_BG: Color32 = Color32::from_rgb(0x0E, 0x30, 0x58);
pub(super) const WAVE_BAR_AUDIO_BLUE: Color32 = Color32::from_rgb(0x0E, 0x81, 0xB3);
pub(super) const AUDIO_CLIP_PILL_BG: Color32 = Color32::from_rgb(0x22, 0x42, 0x66);
pub(super) const WAVE_BAR_WARN_ORANGE: Color32 = Color32::from_rgb(0xF0, 0x8A, 0x34);
pub(super) const WAVE_BAR_CLIP_RED: Color32 = Color32::from_rgb(0xEA, 0x32, 0x23);

/// CapCut 9.9 `SoundWaveRenderer` (`VECreator.dll` `0x181eba29f–0x181eba39a`, `.data` `0x18f57fde0..0x18f57fdf4`:
/// `max_db = +2.0`, `warn_db = -2.0`, `ref_db = -6.0`, `min_db = -50.0`, `gamma = 2.0`):
/// computes `(teal_px, orange_px, red_px)` stacked from the bottom of a waveform strip of height `strip_h`
/// for a scaled linear peak `amp = raw_peak * volume_linear_gain`.
pub(super) fn compute_waveform_bar_zones(amp: f32, strip_h: f32) -> (f32, f32, f32) {
    let h = strip_h.floor();
    if amp <= 1e-4 || h < 1.0 {
        return (0.0, 0.0, 0.0);
    }
    const MIN_DB: f32 = -50.0;
    const REF_DB: f32 = -6.0;
    const MAX_DB: f32 = 2.0;
    const REF_SPAN: f32 = REF_DB - MIN_DB; // 44.0
    const MAX_SPAN: f32 = MAX_DB - MIN_DB; // 52.0
    const TEAL_FRAC: f32 = REF_SPAN / MAX_SPAN; // 44 / 52 ≈ 0.84615

    let db = (20.0 * amp.log10()).clamp(MIN_DB, MAX_DB);
    if db <= MIN_DB + 1e-4 {
        return (0.0, 0.0, 0.0);
    }
    let norm = ((db - MIN_DB) / REF_SPAN).max(0.0);
    let ratio = (norm * norm * TEAL_FRAC).clamp(0.0, 1.0);
    let total_px = (ratio * h).round().clamp(1.0, h);
    if h < 4.0 {
        return (total_px, 0.0, 0.0);
    }
    // Exact CapCut `VECreator.dll` `0x181ebc862–0x181ebc937` `[-50..-6] : [-6..-2] : [-2..+2]` (`44 : 4 : 4`)
    // pixel bands: on `16px` strip -> `14px` teal (`#00777E`), `1px` orange (`#F08A34`), `1px` red (`#EA3223`).
    let red_band = (h * (4.0 / MAX_SPAN)).round().max(1.0);
    let teal_cap = (h * TEAL_FRAC).round().clamp(1.0, (h - red_band - 1.0).max(1.0));
    let orange_cap = (h - red_band).max(teal_cap);

    let teal_px = total_px.min(teal_cap);
    let orange_px = (total_px - teal_px).clamp(0.0, (orange_cap - teal_cap).max(0.0));
    let red_px = (total_px - teal_px - orange_px).max(0.0);
    (teal_px, orange_px, red_px)
}

/// Appends one unfeathered pixel-aligned solid quad into `mesh` (matching CapCut's `QSGSoundWaveNode`
/// GPU geometry). Required for `1×1` px orange (`#F08A34`) and red (`#EA3223`) waveform peak tips
/// because `epaint`'s feathered `rect_filled` shrinks `1×1` rects inward by `0.5px` on all 4 sides,
/// collapsing their inner quad to zero area and causing 0 pixels to rasterize on the GPU.
#[inline]
pub(super) fn push_crisp_quad(mesh: &mut egui::Mesh, rect: Rect, color: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), color);
    mesh.colored_vertex(rect.right_top(), color);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

pub(super) const TIMELINE_CLIP_HEAD_H: f32 = 18.0; // `MainTimeLineSegmentVideo.qml` L2831-2833 (`topMargin: 2 + height: 16`), aligning thumbnail top with `Cover`.
pub(super) const AUDIO_CLIP_HEAD_H: f32 = 16.0; // `MainTimeLineSegmentAudio.qml` L958 (`captionItem.height: 16`, fade anchor at `clip_top + 21`).

/// CapCut 10.0 `MainTimeLineSegmentVideoViewModel::updateHeightLayout` (`VECreator.dll`
/// `0x18283494a` `0x18b006458 = 50.0` Main Track & `0x1828349c4` `0x18b006468 = 50.0` Overlay):
/// every video & photo timeline filmstrip tile has a fixed `50.0px` logical width regardless of
/// `Track height` (`Default`/`Tall`) or `Audio waveform size` (`30%`/`60%`), filled with a
/// center-cropped (`Qt::KeepAspectRatioByExpanding`) cover image.
pub(super) const TIMELINE_FRAME_TILE_W: f32 = 50.0;

/// Computes CapCut 10.0 `VEFramePaintedItem` / `VEFrameQSGItem` (`VECreator.dll`
/// `0x186e13b26..0x186e13b48`, `Qt::KeepAspectRatioByExpanding`) center-cropped UV coordinates
/// for tile `tile_idx` inside a horizontal `tile_count`-tile sheet (`tile_count = 1` for photos
/// or single-frame video textures) painted into a `tile_w × tile_h` (`50 × strip_h`) slot.
#[inline]
pub(super) fn compute_timeline_tile_cover_uv(
    src_aspect: f32,
    tile_w: f32,
    tile_h: f32,
    tile_idx: usize,
    tile_count: usize,
) -> Rect {
    let count = tile_count.max(1);
    let idx = tile_idx.min(count - 1) as f32;
    let inv_n = 1.0 / (count as f32);
    let base_u0 = idx * inv_n;

    let src_a = if src_aspect.is_finite() && src_aspect > 1e-4 {
        src_aspect
    } else {
        1.0
    };
    let dst_a = (tile_w.max(1.0)) / (tile_h.max(1.0));
    let (local_u0, local_u1, v0, v1) = if src_a > dst_a {
        // Source is wider than tile (e.g., 0.95 portrait photo in Tall 30% 50×66, or 16:9 video):
        // keep full vertical height `[0..1]` and center-crop left/right horizontally.
        let u_span = (dst_a / src_a).clamp(0.01, 1.0);
        let pad = 0.5 * (1.0 - u_span);
        (pad, 1.0 - pad, 0.0, 1.0)
    } else {
        // Source is taller than tile (e.g., 0.95 portrait photo in Default 30% 50×40 or Tall 60% 50×31):
        // keep full horizontal width `[0..1]` and center-crop top/bottom vertically.
        let v_span = (src_a / dst_a).clamp(0.01, 1.0);
        let pad = 0.5 * (1.0 - v_span);
        (0.0, 1.0, pad, 1.0 - pad)
    };
    Rect::from_min_max(
        Pos2::new(base_u0 + local_u0 * inv_n, v0),
        Pos2::new(base_u0 + local_u1 * inv_n, v1),
    )
}

/// Computes center-cropped UV coordinates (`Qt::KeepAspectRatioByExpanding`) for tile `tile_idx`
/// inside a `cols × rows` 2D filmstrip atlas (e.g. `8×8 = 64` tiles) painted into a `tile_w × tile_h`
/// Timeline slot.
#[inline]
pub(super) fn compute_timeline_atlas_tile_cover_uv(
    src_aspect: f32,
    tile_w: f32,
    tile_h: f32,
    tile_idx: usize,
    cols: usize,
    rows: usize,
) -> Rect {
    let c = cols.max(1);
    let r = rows.max(1);
    let clamped = tile_idx.min(c * r - 1);
    let col = (clamped % c) as f32;
    let row = (clamped / c) as f32;
    let inv_c = 1.0 / (c as f32);
    let inv_r = 1.0 / (r as f32);

    let src_a = if src_aspect.is_finite() && src_aspect > 1e-4 {
        src_aspect
    } else {
        1.0
    };
    let dst_a = (tile_w.max(1.0)) / (tile_h.max(1.0));
    let (local_u0, local_u1, local_v0, local_v1) = if src_a > dst_a {
        let u_span = (dst_a / src_a).clamp(0.01, 1.0);
        let pad = 0.5 * (1.0 - u_span);
        (pad, 1.0 - pad, 0.0, 1.0)
    } else {
        let v_span = (src_a / dst_a).clamp(0.01, 1.0);
        let pad = 0.5 * (1.0 - v_span);
        (0.0, 1.0, pad, 1.0 - pad)
    };
    Rect::from_min_max(
        Pos2::new((col + local_u0) * inv_c, (row + local_v0) * inv_r),
        Pos2::new((col + local_u1) * inv_c, (row + local_v1) * inv_r),
    )
}

/// Computes the exact source video timestamp sampled by Timeline filmstrip tile `k` (`0, 1, 2, ...`),
/// clamped strictly within `[clip.trim_in_secs .. clip.trim_out_secs]` so short split clips never
/// sample frames from neighboring scenes past `clip.trim_out_secs`.
#[inline]
pub(super) fn compute_timeline_tile_source_secs(
    clip: &TimelineClip,
    tile_k: f32,
    tile_w: f32,
    strip_width: f32,
    px_per_sec: f32,
) -> f64 {
    if let Some(frozen) = clip.quick_tools.frozen_frame_secs {
        return frozen.max(0.0);
    }
    let safe_pps = f64::from(px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
    let start_px = (tile_k * tile_w).max(0.0);
    let end_px = ((tile_k + 1.0) * tile_w).min(strip_width.max(start_px));
    let visible_span = (end_px - start_px).max(0.0);
    // Anchor the first tile near the clip's opening frame (matching CapCut's `MainTimeLineSegmentVideo`)
    // so short 1-3s split clips always display their own opening scene instead of drifting toward the tail.
    let sample_px = if tile_k < 0.5 {
        start_px + visible_span * 0.25
    } else {
        start_px + visible_span * 0.5
    };
    let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
    let src_offset = (f64::from(sample_px) / safe_pps) * speed;
    let max_t = (clip.trim_out_secs - 0.001).max(clip.trim_in_secs);
    let raw_t = if clip.quick_tools.reversed {
        clip.trim_out_secs - src_offset
    } else {
        clip.trim_in_secs + src_offset
    };
    raw_t.clamp(clip.trim_in_secs, max_t)
}

/// Computes CapCut `10.1.0.4336` `VEFramePaintedItem` source-zero screen X for a non-frozen,
/// forward-playing video clip so filmstrip tiles remain anchored to source media time during
/// left-edge trimming and keep their exact left partial-tile crop after magnetic compaction.
#[inline]
pub(super) fn compute_source_anchored_filmstrip_origin_x(
    strip_inner_min_x: f32,
    clip: &TimelineClip,
    px_per_sec: f32,
) -> f32 {
    let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
    let safe_pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    strip_inner_min_x - ((clip.trim_in_secs.max(0.0) / speed) as f32) * safe_pps
}

/// Computes the fixed source timestamp sampled by source-anchored filmstrip tile `k` (`0, 1, 2, ...`),
/// matching CapCut `10.1.0.4336`'s fixed `k * tile_duration` tile grid so tiles neither shift nor
/// flicker as the left trim edge sweeps across them.
#[inline]
pub(super) fn compute_source_anchored_filmstrip_tile_secs(
    clip: &TimelineClip,
    tile_k: f32,
    tile_w: f32,
    px_per_sec: f32,
    dur_src: f64,
) -> f64 {
    let safe_pps = f64::from(px_per_sec.max(MIN_TIMELINE_PX_PER_SEC));
    let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
    let raw_t = (f64::from(tile_k.max(0.0) * tile_w) / safe_pps) * speed;
    raw_t.clamp(0.0, (dur_src - 0.001).max(0.0))
}

/// Computes the strict clip rectangle for a timeline clip's `18px` caption band
/// (`MainTimeLineSegmentVideo.qml` L1366 `videoContent { clip: true; anchors.fill: parent }`),
/// ensuring filename and duration pills never overflow narrow or dragged clips.
#[inline]
pub(super) fn compute_timeline_clip_head_clip_rect(head: Rect, parent_clip: Rect) -> Rect {
    head.intersect(parent_clip)
}

/// Interior geometry of the `38×38` timeline `Cover` tile (`MainTimeLineMainTrackInnerHeader.qml` L406-435):
/// `14×14` edit icon anchored at `topMargin: 5` and `"Cover"` (`OverlineRegular10`) at `bottomMargin: 5`.
#[derive(Debug, Clone, Copy)]
pub(super) struct CoverInnerLayout {
    pub(super) icon_rect: Rect,
    pub(super) label_center: Pos2,
}

pub(super) fn compute_cover_inner_layout(cover: Rect) -> CoverInnerLayout {
    let cx = cover.center().x.round();
    CoverInnerLayout {
        icon_rect: Rect::from_min_size(Pos2::new((cx - 7.0).round(), cover.min.y + 5.0), Vec2::splat(14.0)),
        // `OverlineRegular10` (`14px` line height) anchored at `bottomMargin: 5`:
        // `cover.max.y - 5.0 - 7.0 = cover.min.y + 26.0` (baseline at `cover.max.y - 9.0`).
        label_center: Pos2::new(cx, cover.max.y - 12.0),
    }
}
