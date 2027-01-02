use super::*;

/// Applies a clip's `Transform` (`Scale`, `Position X/Y`) to the fitted Player frame rect.
#[cfg(test)]
pub(super) fn apply_video_transform_rect(base: Rect, src_w: f32, tf: &VideoTransform) -> Rect {
    let sx = tf.scale_x / 100.0;
    let sy = if tf.uniform_scale { sx } else { tf.scale_y / 100.0 };
    let unit = base.width() / src_w.max(1.0);
    let center = base.center() + Vec2::new(tf.pos_x * unit, -tf.pos_y * unit);
    Rect::from_center_size(center, Vec2::new(base.width() * sx, base.height() * sy))
}

/// Accumulated per-frame clip interactions shared across the overlay and main-track Z-passes.

/// Computes the Player video display `Rect` snapped to exact integer physical screen pixels
/// (even-aligned width & height) together with its physical `(w_px, h_px)` dimensions.
pub(super) fn compute_player_frame_rect(
    canvas_rect: Rect,
    src_w: f32,
    src_h: f32,
    ppp: f32,
) -> (Rect, (u32, u32)) {
    let cw_px = (canvas_rect.width() * ppp).floor().max(2.0);
    let ch_px = (canvas_rect.height() * ppp).floor().max(2.0);
    let scale = (cw_px / src_w.max(1.0)).min(ch_px / src_h.max(1.0));
    let draw_w_px = (((src_w * scale).round() as u32).max(2) / 2) * 2;
    let draw_h_px = (((src_h * scale).round() as u32).max(2) / 2) * 2;
    let draw_w_px = draw_w_px.clamp(2, (cw_px as u32 & !1).max(2));
    let draw_h_px = draw_h_px.clamp(2, (ch_px as u32 & !1).max(2));
    let min_x_px = (canvas_rect.center().x * ppp - (draw_w_px as f32) * 0.5).round();
    let min_y_px = (canvas_rect.center().y * ppp - (draw_h_px as f32) * 0.5).round();
    let rect = Rect::from_min_size(
        Pos2::new(min_x_px / ppp, min_y_px / ppp),
        Vec2::new((draw_w_px as f32) / ppp, (draw_h_px as f32) / ppp),
    );
    (rect, (draw_w_px, draw_h_px))
}

/// Applies CapCut `Player.qml` `videoEntity.scale(zoomValue)` (`0.5..=4.0`) to the `100%` fitted
/// Player composition rect around `canvas_rect.center()`, snapped to physical display pixels.
pub(super) fn compute_player_frame_rect_zoomed(
    canvas_rect: Rect,
    src_w: f32,
    src_h: f32,
    zoom_factor: f32,
    ppp: f32,
) -> (Rect, (u32, u32)) {
    let (base_rect, base_phys) = compute_player_frame_rect(canvas_rect, src_w, src_h, ppp);
    let z = zoom_factor.clamp(0.5, 4.0);
    if (z - 1.0).abs() < 1e-4 {
        return (base_rect, base_phys);
    }
    let scaled_w_px = ((((base_phys.0 as f32) * z).round() as u32).max(2) / 2) * 2;
    let scaled_h_px = ((((base_phys.1 as f32) * z).round() as u32).max(2) / 2) * 2;
    let min_x_px = (canvas_rect.center().x * ppp - (scaled_w_px as f32) * 0.5).round();
    let min_y_px = (canvas_rect.center().y * ppp - (scaled_h_px as f32) * 0.5).round();
    let rect = Rect::from_min_size(
        Pos2::new(min_x_px / ppp, min_y_px / ppp),
        Vec2::new((scaled_w_px as f32) / ppp, (scaled_h_px as f32) / ppp),
    );
    // Keep decode target capped sensibly so 400% zoom remains crisp without excessive decode cost.
    let decode_w = scaled_w_px.min(2048) & !1;
    let decode_h = scaled_h_px.min(2048) & !1;
    (rect, (decode_w.max(2), decode_h.max(2)))
}

/// Fits a media frame `(src_w, src_h)` centered inside composition canvas `base_rect` without
/// stretching when `state.details.aspect_ratio` overrides the original clip aspect ratio.
pub(super) fn fit_media_rect_in_canvas(base_rect: Rect, src_w: f32, src_h: f32) -> Rect {
    if src_w <= 0.0 || src_h <= 0.0 || !base_rect.is_positive() {
        return base_rect;
    }
    let scale = (base_rect.width() / src_w).min(base_rect.height() / src_h);
    Rect::from_center_size(
        base_rect.center(),
        Vec2::new(src_w * scale, src_h * scale),
    )
}

/// Scales the Player decode resolution according to CapCut's `Playback quality` setting
/// (`Full = 100%`, `High = 75%`, `Medium = 50%`, `Low = 25%`; never affects export).
pub(super) fn apply_playback_quality_dims(phys: (u32, u32), quality: PlayerPlaybackQuality) -> (u32, u32) {
    let f = quality.scale_factor();
    if (f - 1.0).abs() < 1e-4 {
        return phys;
    }
    let min_w = phys.0.min(64).max(2);
    let min_h = phys.1.min(64).max(2);
    let w = ((((phys.0 as f32) * f).round() as u32).max(min_w) / 2) * 2;
    let h = ((((phys.1 as f32) * f).round() as u32).max(min_h) / 2) * 2;
    (w.max(2), h.max(2))
}

/// Exact CapCut 10.0 `PlayerSafeAreaViewModel::updateDraftRatioValid` (`VECreator.dll` `0x18242c870`):
/// `qFuzzyCompare(double(canvas_w) / double(canvas_h), 0.5625)` (`9.0 / 16.0`, tolerance `1e-12`).
/// Returns `true` ONLY for exact `9:16` canvases (e.g. `1080×1920`, `720×1280`), hiding the social
/// safe-area button & overlay on `3:4`, `5.8-inch`, `1:1`, and all landscape ratios.
#[must_use]
pub(super) fn is_draft_ratio_valid_for_safe_area(canvas_w: f64, canvas_h: f64) -> bool {
    if !canvas_w.is_finite() || !canvas_h.is_finite() || canvas_w <= 0.0 || canvas_h <= 0.0 {
        return false;
    }
    const TARGET_9_16: f64 = 0.5625; // `VECreator.dll` `0x18b7c6d00` (`9.0 / 16.0`)
    const QFUZZY_SCALE: f64 = 1_000_000_000_000.0; // `VECreator.dll` `0x18858fdc8` (`1e12`)
    let ratio = canvas_w / canvas_h;
    (ratio - TARGET_9_16).abs() * QFUZZY_SCALE <= ratio.abs().min(TARGET_9_16)
}

/// Exact CapCut 10.0 `VEPlayerViewModel::canvasInfoLabel` (`VECreator.dll` `0x22d11b5` + `en.po`).
pub(super) fn player_canvas_ratio_badge_label(aspect_ratio: &str) -> &'static str {
    match aspect_ratio {
        "Original" | "Adapted" => "Ratio",
        "Custom" | "Customized" => "Custom",
        "16:9" => "16:9",
        "4:3" => "4:3",
        "2.35:1" => "2.35",
        "2:1" => "2:1",
        "1.85:1" => "1.85",
        "9:16" => "9:16",
        "3:4" => "3:4",
        "5.8-inch" => "5.8\"",
        "1:1" => "1:1",
        _ => "Ratio",
    }
}

/// CapCut 10.0 `Player.qml:623` + `ControlItem.qml:102-617` exact right-side control bar metrics.
pub(super) const PLAYER_CONTROL_RIGHT_MARGIN: f32 = 8.0;
pub(super) const PLAYER_CONTROL_ROW_SPACING: f32 = 8.0;
pub(super) const PLAYER_SAFE_AREA_BTN_SIZE: f32 = 24.0;
pub(super) const PLAYER_BADGE_FONT_PX: f32 = 10.0;
pub(super) const PLAYER_BADGE_HEIGHT: f32 = 12.0;
pub(super) const PLAYER_BADGE_PAD_X: f32 = 4.0;
pub(super) const PLAYER_SCALE_BTN_SIZE: f32 = 28.0;
pub(super) const PLAYER_VLINE_WIDTH: f32 = 1.0;
pub(super) const PLAYER_VLINE_HEIGHT: f32 = 8.0;
pub(super) const PLAYER_FULLSCREEN_BTN_SIZE: f32 = 14.0;
/// `ControlItem.qml:588` (`LVColor.Black4`), verified pixel-exact `#29292D` in CapCut 10.0.
pub(super) const PLAYER_VLINE_COLOR: Color32 = Color32::from_rgb(0x29, 0x29, 0x2D);
/// `ControlItem.qml:284, 536` (`opacity: 0.2` of `#E0E0E0` over `#262626` -> `#4B4B4B`).
pub(super) const PLAYER_BADGE_DISABLED_FG: Color32 = Color32::from_rgb(0x4B, 0x4B, 0x4B);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerRightControlsLayout {
    pub(super) safe_area_rect: Option<Rect>,
    pub(super) quality_rect: Rect,
    pub(super) zoom_rect: Rect,
    pub(super) ratio_rect: Rect,
    pub(super) vline_rect: Rect,
    pub(super) fullscreen_rect: Rect,
}

impl PlayerRightControlsLayout {
    pub(super) fn leftmost_x(&self) -> f32 {
        self.safe_area_rect
            .map_or(self.quality_rect.min.x, |r| r.min.x)
    }
}

/// Computes exact horizontal & vertical rectangles for the 5 right-side CapCut 10.0 Player bar
/// controls (`ControlItem.qml:199-617`: `safeAreaBtn`, `previewQualityInfo`, `scale`,
/// `canvasInfo`, `vLine`, `fullScreen`) with exact `spacing: 8` and `rightMargin: 8`.
pub(super) fn compute_player_right_controls_layout(
    ctrl_rect: Rect,
    show_safe_area: bool,
    quality_text_w: f32,
    ratio_text_w: f32,
) -> PlayerRightControlsLayout {
    let cy = ctrl_rect.center().y.round();
    let mut right = (ctrl_rect.max.x - PLAYER_CONTROL_RIGHT_MARGIN).round();

    let fullscreen_rect = Rect::from_min_size(
        Pos2::new(
            right - PLAYER_FULLSCREEN_BTN_SIZE,
            (cy - PLAYER_FULLSCREEN_BTN_SIZE * 0.5).round(),
        ),
        Vec2::splat(PLAYER_FULLSCREEN_BTN_SIZE),
    );
    right = fullscreen_rect.min.x - PLAYER_CONTROL_ROW_SPACING;

    let vline_rect = Rect::from_min_size(
        Pos2::new(
            right - PLAYER_VLINE_WIDTH,
            (cy - PLAYER_VLINE_HEIGHT * 0.5).round(),
        ),
        Vec2::new(PLAYER_VLINE_WIDTH, PLAYER_VLINE_HEIGHT),
    );
    right = vline_rect.min.x - PLAYER_CONTROL_ROW_SPACING;

    // `ControlItem.qml:533`: `Layout.preferredWidth: canvasInfoLabel.contentWidth + 4`
    // (allows compact badges like `1:1` = `15px` and `2:1` = `17px` exact to CapCut 10.0).
    let ratio_w = (ratio_text_w + PLAYER_BADGE_PAD_X).round().max(12.0);
    let ratio_rect = Rect::from_min_size(
        Pos2::new(right - ratio_w, (cy - PLAYER_BADGE_HEIGHT * 0.5).round()),
        Vec2::new(ratio_w, PLAYER_BADGE_HEIGHT),
    );
    right = ratio_rect.min.x - PLAYER_CONTROL_ROW_SPACING;

    let zoom_rect = Rect::from_min_size(
        Pos2::new(
            right - PLAYER_SCALE_BTN_SIZE,
            (cy - PLAYER_SCALE_BTN_SIZE * 0.5).round(),
        ),
        Vec2::splat(PLAYER_SCALE_BTN_SIZE),
    );
    right = zoom_rect.min.x - PLAYER_CONTROL_ROW_SPACING;

    let quality_w = (quality_text_w + PLAYER_BADGE_PAD_X).round().max(12.0);
    let quality_rect = Rect::from_min_size(
        Pos2::new(
            right - quality_w,
            (cy - PLAYER_BADGE_HEIGHT * 0.5).round(),
        ),
        Vec2::new(quality_w, PLAYER_BADGE_HEIGHT),
    );
    right = quality_rect.min.x - PLAYER_CONTROL_ROW_SPACING;

    let safe_area_rect = show_safe_area.then(|| {
        Rect::from_min_size(
            Pos2::new(
                right - PLAYER_SAFE_AREA_BTN_SIZE,
                (cy - PLAYER_SAFE_AREA_BTN_SIZE * 0.5).round(),
            ),
            Vec2::splat(PLAYER_SAFE_AREA_BTN_SIZE),
        )
    });

    PlayerRightControlsLayout {
        safe_area_rect,
        quality_rect,
        zoom_rect,
        ratio_rect,
        vline_rect,
        fullscreen_rect,
    }
}

/// CapCut 10.0 `Player.qml:622` + `ControlItem.qml:124-188` + `FusionUI.dll` REA metrics & colors
/// for the Player bottom-left timecode (`00:00:16:12 / 00:01:20:24`) and audio meter gap.
pub(super) const PLAYER_TIMECODE_LEFT_MARGIN: f32 = 8.0;
pub(super) const PLAYER_TIMECODE_FONT_PX: f32 = 11.0;
pub(super) const PLAYER_TIMECODE_SEP_FONT_PX: f32 = 12.0;
pub(super) const PLAYER_TIMECODE_ROW_SPACING: f32 = 4.0;
pub(super) const PLAYER_AUDIO_INDICATOR_GAP: f32 = 12.0;
/// `FusionUI.dll:0x18001bda0` (`LVColor.Brand_Primary_Default`): `#00C1CD`.
pub(super) const PLAYER_TIMECODE_CURRENT_FG: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
/// `FusionUI.dll:0x18001f5a0` (`LVColor.Line_Level3`): `#1FFFFFFF` composited over `#262626` (`#404040`).
pub(super) const PLAYER_TIMECODE_SEP_FG: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
/// `FusionUI.dll:0x180021d60` (`LVColor.Text_Primary`): `#E0E0E0`.
pub(super) const PLAYER_TIMECODE_TOTAL_FG: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
/// `ControlItem.qml:140, 158` disabled timecode color: `"#343435"`.
pub(super) const PLAYER_TIMECODE_DISABLED_FG: Color32 = Color32::from_rgb(0x34, 0x34, 0x35);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerTimecodeLayout {
    pub(super) cur_pos: Pos2,
    pub(super) sep_pos: Pos2,
    pub(super) tot_pos: Pos2,
    pub(super) meter_x: f32,
}

/// Computes exact horizontal & vertical positions of CapCut 10.0 `ControlItem.qml:124-188`
/// (`timeTextRowLayout`: `progressText` -> `4px` -> `sepLine "/"` -> `4px` -> `totalTextEntity`
/// -> `12px` -> `AudioIndicatorIcon`), using fixed `LVFont.getTextRect(font, "00:00:00:00").width`
/// slots so `/` and total duration never jitter horizontally during playback or scrubbing.
pub(super) fn compute_player_timecode_layout(
    ctrl_rect: Rect,
    slot_w: f32,
    sep_w: f32,
) -> PlayerTimecodeLayout {
    let cy = ctrl_rect.center().y.round();
    let cur_x = (ctrl_rect.min.x + PLAYER_TIMECODE_LEFT_MARGIN).round();
    let sep_x = (cur_x + slot_w + PLAYER_TIMECODE_ROW_SPACING).round();
    let tot_x = (sep_x + sep_w + PLAYER_TIMECODE_ROW_SPACING).round();
    let meter_x = (tot_x + slot_w + PLAYER_AUDIO_INDICATOR_GAP).round();
    PlayerTimecodeLayout {
        cur_pos: Pos2::new(cur_x, cy),
        sep_pos: Pos2::new(sep_x, cy),
        tot_pos: Pos2::new(tot_x, cy),
        meter_x,
    }
}

pub(super) fn resolve_player_timecode_colors(enabled: bool) -> (Color32, Color32, Color32) {
    if enabled {
        (
            PLAYER_TIMECODE_CURRENT_FG,
            PLAYER_TIMECODE_SEP_FG,
            PLAYER_TIMECODE_TOTAL_FG,
        )
    } else {
        // `ControlItem.qml:151`: `sepLine` stays `LVColor.Line_Level3` even when disabled.
        (
            PLAYER_TIMECODE_DISABLED_FG,
            PLAYER_TIMECODE_SEP_FG,
            PLAYER_TIMECODE_DISABLED_FG,
        )
    }
}

/// CapCut 10.0 `ControlItem.qml:167-179` + `AudioIndicatorIcon.qml:15-121` + `playEntity` (`L619-654`)
/// exact REA metrics, thresholds, and colors for the stereo 2×5 audio level meter & Play/Pause button.
pub(super) const PLAYER_AUDIO_METER_W: f32 = 22.0;
pub(super) const PLAYER_AUDIO_METER_H: f32 = 16.0;
/// `AudioIndicatorIcon.qml:94-108`: each channel spans half width minus `width * 0.05` (`11 - 1.1 = 9.9px`).
pub(super) const PLAYER_AUDIO_METER_COL_W: f32 = 9.9;
pub(super) const PLAYER_AUDIO_METER_RIGHT_COL_OFFSET: f32 = 12.1;
/// `AudioIndicatorIcon.qml:55-56`: `spacing: 1`, `blockHeight: (16 - 4 * 1) / 5 = 2.4`.
pub(super) const PLAYER_AUDIO_METER_BLOCK_H: f32 = 2.4;
pub(super) const PLAYER_AUDIO_METER_BLOCK_SPACING: f32 = 1.0;
pub(super) const PLAYER_AUDIO_METER_BLOCK_RADIUS: u8 = 1;
/// `AudioIndicatorIcon.qml:70-74`: `piece = 1 / 5`, `value = (5 - index - 1) * 0.2 + 0.1`.
pub(super) const PLAYER_AUDIO_METER_THRESHOLDS: [f32; 5] = [0.90, 0.70, 0.50, 0.30, 0.10];
/// `AudioIndicatorIcon.qml:78-84`: unlit `#373636`, red `#BE0301`, orange `#AC5702`, green `#1C6F1C`.
pub(super) const PLAYER_AUDIO_METER_UNLIT: Color32 = Color32::from_rgb(0x37, 0x36, 0x36);
/// `ControlItem.qml:175`: `opacity: 0.2` of `#373636` composited over `#262626` -> `#292929`.
pub(super) const PLAYER_AUDIO_METER_DISABLED: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
pub(super) const PLAYER_AUDIO_METER_RED: Color32 = Color32::from_rgb(0xBE, 0x03, 0x01);
pub(super) const PLAYER_AUDIO_METER_ORANGE: Color32 = Color32::from_rgb(0xAC, 0x57, 0x02);
pub(super) const PLAYER_AUDIO_METER_GREEN: Color32 = Color32::from_rgb(0x1C, 0x6F, 0x1C);
/// `ControlItem.qml:636-637`: `playEntity` `width: 28, height: 28` matching `play.svg` / `pause.svg` 1:1.
pub(super) const PLAYER_PLAY_BTN_SIZE: f32 = 28.0;

/// CapCut 10.0 `MainMultiTimelineLayout.qml:13, 84-86, 165-176` `AudioIndicatorPanel` docked split metrics.
pub(super) const AUDIO_INDICATOR_PANEL_DEFAULT_W: f32 = 122.0;
pub(super) const AUDIO_INDICATOR_PANEL_MIN_W: f32 = 90.0;
pub(super) const AUDIO_INDICATOR_PANEL_MAX_W: f32 = 280.0;
pub(super) const AUDIO_INDICATOR_PANEL_HANDLE_W: f32 = 5.0;
/// `AudioIndicatorPanel.qml:277`: scale tick labels in dB (`-9999` renders as `"-∞"`).
pub(super) const AUDIO_INDICATOR_PANEL_SCALE_DBS: [f64; 8] =
    [6.0, 0.0, -6.0, -12.0, -20.0, -30.0, -50.0, -9999.0];

/// Computes exact `(meter_rect, play_rect)` for CapCut 10.0 `ControlItem.qml:167-179, 619-654`:
/// - `meter_rect`: `22×16` vertically centered on `cy` at `meter_x`.
/// - `play_rect`: integer-aligned `28×28` horizontally centered in `ctrl_rect` (`anchors.horizontalCenter`),
///   clamped safely inside `[meter_rect.max.x, right_leftmost_x]` only if the panel is resized ultra-narrow.
#[must_use]
pub(super) fn compute_player_center_transport_layout(
    ctrl_rect: Rect,
    meter_x: f32,
    right_leftmost_x: f32,
) -> (Rect, Rect) {
    let cy = ctrl_rect.center().y.round();
    let meter_rect = Rect::from_min_size(
        Pos2::new(meter_x.round(), (cy - PLAYER_AUDIO_METER_H * 0.5).round()),
        Vec2::new(PLAYER_AUDIO_METER_W, PLAYER_AUDIO_METER_H),
    );
    let half_play = PLAYER_PLAY_BTN_SIZE * 0.5;
    let play_min_cx = meter_rect.max.x + half_play;
    let play_max_cx = (right_leftmost_x - half_play).max(play_min_cx);
    let play_cx = ctrl_rect.center().x.clamp(play_min_cx, play_max_cx).round();
    let play_rect = Rect::from_min_size(
        Pos2::new((play_cx - half_play).round(), (cy - half_play).round()),
        Vec2::splat(PLAYER_PLAY_BTN_SIZE),
    );
    (meter_rect, play_rect)
}

/// Resolves the exact CapCut 10.0 `AudioIndicatorIcon.qml:70-84` color for block `row_idx` (`0 = top`..`4 = bottom`).
#[must_use]
pub(super) fn resolve_player_audio_meter_block_color(
    row_idx: usize,
    level: f32,
    enabled: bool,
) -> Color32 {
    if !enabled {
        return PLAYER_AUDIO_METER_DISABLED;
    }
    let threshold = PLAYER_AUDIO_METER_THRESHOLDS[row_idx.min(4)];
    if level < threshold {
        PLAYER_AUDIO_METER_UNLIT
    } else if row_idx == 0 {
        PLAYER_AUDIO_METER_RED
    } else if row_idx == 1 {
        PLAYER_AUDIO_METER_ORANGE
    } else {
        PLAYER_AUDIO_METER_GREEN
    }
}

/// Splits the bottom Timeline region horizontally into `(timeline_rect, split_handle_rect, panel_rect)`
/// matching CapCut 10.0 `MainMultiTimelineLayout.qml:78-180` (`timeLineAreaSplitView`, `5px` handle,
/// `90..=280px` resizable `AudioIndicatorPanel`, default `122px`).
#[must_use]
pub(super) fn compute_timeline_audio_indicator_split(
    full_timeline_rect: Rect,
    desired_panel_w: f32,
) -> (Rect, Rect, Rect) {
    let max_allowed = (full_timeline_rect.width() * 0.45)
        .min(AUDIO_INDICATOR_PANEL_MAX_W)
        .max(AUDIO_INDICATOR_PANEL_MIN_W);
    let panel_w = desired_panel_w
        .clamp(AUDIO_INDICATOR_PANEL_MIN_W, max_allowed)
        .min((full_timeline_rect.width() - 120.0).max(AUDIO_INDICATOR_PANEL_MIN_W))
        .round();
    let handle_w = AUDIO_INDICATOR_PANEL_HANDLE_W;
    let panel_min_x = (full_timeline_rect.max.x - panel_w).round();
    let handle_min_x = (panel_min_x - handle_w).round();
    let tl_rect = Rect::from_min_max(
        full_timeline_rect.min,
        Pos2::new(handle_min_x.max(full_timeline_rect.min.x), full_timeline_rect.max.y),
    );
    let handle_rect = Rect::from_min_max(
        Pos2::new(handle_min_x, full_timeline_rect.min.y),
        Pos2::new(panel_min_x, full_timeline_rect.max.y),
    );
    let panel_rect = Rect::from_min_max(
        Pos2::new(panel_min_x, full_timeline_rect.min.y),
        full_timeline_rect.max,
    );
    (tl_rect, handle_rect, panel_rect)
}

/// Formats CapCut `AudioIndicatorPanel.qml:74, 118` top peak dB readout (`-∞` when `< -100`,
/// integer `toFixed(0)` with `"-0"` normalized to `"0"`).
#[must_use]
pub(super) fn format_audio_indicator_peak_db(db: f64) -> String {
    if !db.is_finite() || db < -100.0 {
        return "-∞".to_owned();
    }
    let rounded = db.round() as i32;
    if rounded == 0 {
        "0".to_owned()
    } else {
        rounded.to_string()
    }
}

/// Exact CapCut 10.0 `Player.qml:986-1113` Audio preview cover constants (`#000000` stage +
/// centered `170×170` `#1E1E1E` rounded square `r=16` + centered `26×31` `#CECECE` music note `♪`).
pub(super) const PLAYER_AUDIO_COVER_SIZE: f32 = 170.0;
pub(super) const PLAYER_AUDIO_COVER_RADIUS: f32 = 16.0;
pub(super) const PLAYER_AUDIO_COVER_BG: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
pub(super) const PLAYER_AUDIO_COVER_ICON_FG: Color32 = Color32::from_rgb(0xCE, 0xCE, 0xCE);

/// Resolves the active Media bin preview target for the Player (`(asset, display_secs, is_hover_preview)`):
/// 1. Active yellow `previewLine` hover preview (`ui_state.media_preview_axis_hover`) takes priority
///    for BOTH unselected and selected `Video`, `Photo`, and `Audio` cards (`VECreator.dll` `0x181ee9f3e`).
/// 2. Otherwise falls back to `state.selected_media()` UNLESS `endPreviewOnGoing()` (`0x182011200`)
///    ended Media preview when the pointer exited a paused card (`media_preview_ended_by_hover`).
#[must_use]
pub(super) fn resolve_active_media_preview(
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
) -> Option<(ImportedMediaAsset, f64, bool)> {
    if let Some((hover_id, hover_secs)) = ui_state.media_preview_axis_hover {
        if let Some(asset) = state.media_by_id(hover_id) {
            return Some((asset.clone(), hover_secs, true));
        }
    }
    if !ui_state.media_preview_ended_by_hover || state.is_playing {
        if let Some(asset) = state.selected_media() {
            return Some((asset.clone(), state.preview_time_secs, false));
        }
    }
    None
}

/// Computes the centered `170×170` rounded cover rectangle inside `canvas_rect` (`Player.qml:995-1007`),
/// scaling proportionally when `canvas_rect` is narrower or shorter than `186px`.
#[must_use]
pub(super) fn compute_player_audio_cover_rect(canvas_rect: Rect) -> Rect {
    let side = PLAYER_AUDIO_COVER_SIZE
        .min((canvas_rect.width() - 16.0).max(24.0))
        .min((canvas_rect.height() - 16.0).max(24.0))
        .round();
    Rect::from_center_size(canvas_rect.center().round(), Vec2::splat(side))
}

/// Paints CapCut 10.0's `Player.qml:986-1113` Audio preview stage (`#000000` canvas, centered
/// `170×170` `#1E1E1E` `r=16` square, and centered `26×31` `#CECECE` single eighth-note `♪`).
pub(super) fn paint_player_audio_cover(painter: &egui::Painter, canvas_rect: Rect) {
    if !canvas_rect.is_positive() {
        return;
    }
    painter.rect_filled(canvas_rect, CornerRadius::ZERO, Color32::BLACK);
    let cover_rect = compute_player_audio_cover_rect(canvas_rect);
    let scale = (cover_rect.width() / PLAYER_AUDIO_COVER_SIZE).clamp(0.25, 2.0);
    let radius = (PLAYER_AUDIO_COVER_RADIUS * scale).round().clamp(4.0, 16.0) as u8;
    painter.rect_filled(cover_rect, CornerRadius::same(radius), PLAYER_AUDIO_COVER_BG);

    // Centered `26×31` CapCut/TikTok eighth-note (`coverImage.png`, measured from `frame_029.png`):
    // 270° open ring `(9.5, 21.0, r=7.7)` from 12:00 CCW to 3:00, vertical stem up to `(17.2, 1.8)`,
    // and crisp angled flag down-right to `(24.8, 6.2)` (`stroke = 3.5px`).
    let note_w = 26.0 * scale;
    let note_h = 31.0 * scale;
    let origin = Pos2::new(
        cover_rect.center().x - note_w * 0.5 - 1.0 * scale,
        cover_rect.center().y - note_h * 0.5 + 0.5 * scale,
    );
    let arc_center = Pos2::new(origin.x + 9.5 * scale, origin.y + 21.0 * scale);
    let arc_r = 7.7 * scale;
    let mut pts = Vec::with_capacity(32);
    const ARC_STEPS: usize = 24;
    let start_ang = -std::f32::consts::FRAC_PI_2; // 12:00 (top of open ring)
    let end_ang = -std::f32::consts::TAU; // 270° CCW -> 3:00 (base of stem)
    for i in 0..=ARC_STEPS {
        let t = (i as f32) / (ARC_STEPS as f32);
        let a = start_ang + (end_ang - start_ang) * t;
        pts.push(Pos2::new(
            arc_center.x + a.cos() * arc_r,
            arc_center.y + a.sin() * arc_r,
        ));
    }
    let stem_top = Pos2::new(origin.x + 17.2 * scale, origin.y + 1.8 * scale);
    let flag_tip = Pos2::new(origin.x + 24.8 * scale, origin.y + 6.2 * scale);
    pts.push(stem_top);
    pts.push(flag_tip);

    let stroke = Stroke::new((3.5 * scale).max(1.5), PLAYER_AUDIO_COVER_ICON_FG);
    painter.add(Shape::line(pts, stroke));
}

/// Resolves CapCut 10.0's live Player preview timestamps `(timecode_secs, frame_sample_secs)`
/// while dragging a Timeline clip's left (`true`) or right (`false`) trim edge
/// (`VECreator.dll` `MainTimeLineSegmentViewModel::cutLeftPositionChanged` `0x18285eb21..0x18285ebe5`
/// and `cutRightPositionChanged`):
/// - Left edge: visual frame samples `clip.start_secs` (the exact live in-point). When trimming a
///   Main Track clip with `main_track_magnet` enabled, CapCut's cyan Player timecode displays
///   `max(orig_start, cur_start + orig_trim_in / speed)` (adjusted downward if un-trimming left
///   past `00:00`), matching Drags 1-3 (`00:09:08`, `00:21:29`, `00:34:20`) verbatim.
/// - Right edge: cyan timecode displays `clip.end_secs()` (`f_006`: `00:00:53:16`, `f_020`:
///   `00:00:53:18`, `f_032`: `00:00:12:20`), while visual frame evaluation samples
///   `(clip.end_secs() - 1e-3).max(clip.start_secs)` so the trimmed clip's exact last visible
///   frame stays active even when another clip starts at `clip.end_secs()` or on an overlay track.
pub(super) fn resolve_trim_preview_timestamps_with_origin(
    state: &EditorWorkspaceState,
    trimming_clip: Option<(u64, bool)>,
    orig_start_secs: Option<f64>,
    orig_trim_in_secs: Option<f64>,
) -> Option<(f64, f64)> {
    let (clip_id, is_left) = trimming_clip?;
    let clip = state.timeline_clips.iter().find(|c| c.id == clip_id)?;
    if is_left {
        let sample = clip.start_secs.max(0.0);
        let tc = if clip.track_index == 0 && state.timeline.main_track_magnet {
            let speed = f64::from(clip.meta.speed_rate.clamp(
                capcut_core::editor::AUDIO_SPEED_MIN,
                capcut_core::editor::AUDIO_SPEED_MAX,
            ));
            let orig_start = orig_start_secs.unwrap_or(clip.start_secs);
            let orig_in = orig_trim_in_secs.unwrap_or(0.0).max(0.0);
            let orig_in_tl = orig_in / speed;
            let untrim_delta_tl = (clip.trim_in_secs - orig_in).min(0.0) / speed;
            (clip.start_secs + orig_in_tl + untrim_delta_tl)
                .max(orig_start)
                .max(0.0)
        } else {
            sample
        };
        Some((tc, sample))
    } else {
        let end = clip.end_secs().max(clip.start_secs);
        let sample = (end - 1e-3).max(clip.start_secs);
        Some((end, sample))
    }
}

#[cfg(test)]
pub(super) fn resolve_trim_preview_timestamps(
    state: &EditorWorkspaceState,
    trimming_clip: Option<(u64, bool)>,
) -> Option<(f64, f64)> {
    resolve_trim_preview_timestamps_with_origin(state, trimming_clip, None, None)
}

/// Paints a smooth circular arc stroke used by CapCut 10.0 `TaskCenterComboBox.qml`
/// (`task_loading.svg`, 270° spinning arc) and `TaskCenterPanel.qml` (`Progress` ring).
fn paint_task_center_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    sweep_rad: f32,
    stroke_w: f32,
    color: Color32,
) {
    let clamped = sweep_rad.clamp(0.0, std::f32::consts::TAU);
    if clamped < 0.02 {
        return;
    }
    let steps = ((clamped / std::f32::consts::TAU) * 28.0).ceil().clamp(4.0, 32.0) as usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start_rad + clamped * (i as f32 / steps as f32);
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(stroke_w, color)));
}

/// Cancellable task target for CapCut 10.0 `TaskCenterPanel.qml` `[×]` button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaskCenterCancelTarget {
    Stabilize(u64),
    EnhanceQuality(u64),
    AutoRemoval(u64),
    CustomRemoval(u64),
    EnhanceVoice(u64),
    NormalizeLoudness(u64),
    IsolateVoice(u64),
    AudioTranslator(u64),
}

/// One live background row shown in CapCut `10.1.0.4336` `TaskCenterPanel.qml`.
struct TaskCenterRunningEntry {
    clip_id: u64,
    clip_name: String,
    cancel: Option<TaskCenterCancelTarget>,
    name: String,
    pct: f32,
    waiting: bool,
    desc: String,
}

/// Resolves the clip display name shown in CapCut `10.1.0.4336` `TaskCenterPanel.qml`
/// section headers (`viewModel.groupDisplayName(section)`).
fn task_center_clip_display_name(state: &EditorWorkspaceState, clip_id: u64) -> String {
    if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id) {
        if let Some(label) = clip.meta.custom_label.as_deref()
            && !label.is_empty()
        {
            return label.to_owned();
        }
        if let Some(asset) = state.media_by_id(clip.media_id)
            && !asset.file_name.is_empty()
        {
            return asset.file_name.clone();
        }
    }
    "Clip".to_owned()
}

/// Truncates `text` with trailing `"..."` to fit within `max_w` (matching QML `Text.ElideRight`).
fn elide_task_center_text(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    font_px: f32,
    weight: CtWeight,
    color: Color32,
    bg: Color32,
    max_w: f32,
) -> String {
    if cleartype_text.measure_width(ui, text, font_px, weight, color, bg) <= max_w {
        return text.to_owned();
    }
    let mut s = text.to_owned();
    while !s.is_empty() {
        s.pop();
        let cand = format!("{s}...");
        if cleartype_text.measure_width(ui, &cand, font_px, weight, color, bg) <= max_w {
            return cand;
        }
    }
    "...".to_owned()
}

/// Paints exact CapCut `10.1.0.4336` `TaskCenterPanel.qml` `Progress` ring (`16×16`,
/// `radius = 6`, `lineWidth = 2`, track `#33FFFFFF`, round-capped clockwise `#FFFFFF` arc).
fn paint_task_center_panel_progress_ring(painter: &egui::Painter, rect: Rect, progress_01: f32) {
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.5 - 2.0).max(2.0);
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x33)),
    );
    let p = if progress_01.is_finite() {
        progress_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let sweep = p * std::f32::consts::TAU;
    if sweep > 0.005 {
        let start = -std::f32::consts::FRAC_PI_2;
        paint_task_center_arc(painter, center, radius, start, sweep, 2.0, Color32::WHITE);
        let pt_at = |a: f32| Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        painter.circle_filled(pt_at(start), 1.0, Color32::WHITE);
        painter.circle_filled(pt_at(start + sweep), 1.0, Color32::WHITE);
    }
}

/// Renders CapCut `10.1.0.4336` `TaskCenterComboBox.qml` in the Player header (`height: 22`,
/// `radius: 4`, `leftMargin: 12`) plus its click-triggered `TaskCenterPanel.qml` dropdown
/// (`width: 300`, `radius: 8`, `headerHeight: 28`, `cellHeight: 30`, `verticalMargin: 8`) with
/// per-clip section headers, white circular progress rings, `"100%"` finished rows, and
/// hover-only `[×]` cancellation.
#[allow(clippy::too_many_arguments)]
fn show_player_task_center_header(
    ui: &mut egui::Ui,
    header_rect: Rect,
    panel_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    running_tasks: &[TaskCenterRunningEntry],
    header_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    now: f64,
) {
    let is_running = !running_tasks.is_empty();
    let finished_label = ui_state
        .task_center_last_finished
        .as_ref()
        .map(|(lbl, _)| lbl.as_str());
    let info_text = ::timeline::format_task_center_header(
        running_tasks.len(),
        if is_running { None } else { finished_label },
    );

    let text_col = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 230); // #E6FFFFFF
    let text_w = cleartype_text.measure_width(
        ui,
        &info_text,
        12.0,
        CtWeight::SemiBold,
        text_col,
        header_bg,
    );
    // Exact `TaskCenterComboBox.qml` L17: `4 + 16 + 4 + (ceil(textW) + 4) + 4 + 8 + 7`, capped by maxWidth 300.
    let max_avail = (header_rect.width() - 56.0).clamp(120.0, 300.0);
    let combo_w = (4.0 + 16.0 + 4.0 + text_w.ceil() + 4.0 + 4.0 + 8.0 + 7.0).min(max_avail);
    let combo_rect = Rect::from_min_size(
        Pos2::new(
            (header_rect.min.x + 12.0).round(),
            (header_rect.center().y - 11.0).round(),
        ),
        Vec2::new(combo_w, 22.0),
    );
    let combo_resp = ui.interact(
        combo_rect,
        egui::Id::NULL.with("ed_player_task_center_combo"),
        Sense::click(),
    );
    // Exact `TaskCenterComboBox.qml:150-164`: transparent (`LVColor.Clear`) while popup is open;
    // fill only while pointer is directly hovering or pressing the combo header.
    let combo_bg = if combo_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x1E, 0x1E, 0x22)
    } else if combo_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x38, 0x38, 0x3E) // LVColor.Fill_Button_Level2
    } else {
        header_bg
    };
    if combo_bg != header_bg {
        ui.painter()
            .rect_filled(combo_rect, CornerRadius::same(4), combo_bg);
    }

    // `stateItem`: 16×16 leftMargin 4
    let icon_rect = Rect::from_min_size(
        Pos2::new(combo_rect.min.x + 4.0, (combo_rect.center().y - 8.0).round()),
        Vec2::splat(16.0),
    );
    if is_running {
        // `task_loading.svg`: r=5.83, 20% white track + `#FAFBFF` 270° arc rotating 360° / 2400ms.
        let ic = icon_rect.center();
        let r = 5.83_f32;
        ui.painter().circle_stroke(
            ic,
            r,
            Stroke::new(1.67, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 51)),
        );
        let phase = ((now % 2.4) / 2.4) as f32 * std::f32::consts::TAU;
        paint_task_center_arc(
            ui.painter(),
            ic,
            r,
            phase - std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU * 0.75,
            1.67,
            Color32::from_rgb(0xFA, 0xFB, 0xFF),
        );
        ui.ctx().request_repaint();
    } else {
        ui.painter()
            .image(editor_icons.task_success_filled.id(), icon_rect, uv, Color32::WHITE);
        // Ensure the 3.0s (`0xbb8`) completion banner auto-expires smoothly back to `"Player-Timeline 01"`.
        if !ui_state.task_center_popup_open {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    // `infoText` (`SubtitleSemibold12`, `#E6FFFFFF`)
    let text_x = (icon_rect.max.x + 4.0).round();
    let max_text_w = (combo_rect.max.x - 19.0 - text_x).max(20.0);
    let draw_text = elide_task_center_text(
        ui,
        cleartype_text,
        &info_text,
        12.0,
        CtWeight::SemiBold,
        text_col,
        combo_bg,
        max_text_w,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(text_x, combo_rect.center().y.round()),
        &draw_text,
        12.0,
        CtWeight::SemiBold,
        text_col,
        combo_bg,
    );

    // `arrowIcon`: 8×8, flips vertically when `TaskCenterPanel` is open.
    let arrow_rect = Rect::from_min_size(
        Pos2::new(
            (combo_rect.max.x - 7.0 - 8.0).round(),
            (combo_rect.center().y - 4.0).round(),
        ),
        Vec2::splat(8.0),
    );
    let arrow_tex = if ui_state.task_center_popup_open {
        &editor_icons.task_arrow_up
    } else {
        &editor_icons.task_arrow_down
    };
    ui.painter().image(arrow_tex.id(), arrow_rect, uv, Color32::WHITE);

    if combo_resp.clicked() {
        ui_state.task_center_popup_open = !ui_state.task_center_popup_open;
        if ui_state.task_center_popup_open {
            ui_state.player_menu_open = false;
            ui_state.player_bar_popup = None;
        } else {
            ui_state.task_center_selected_group = None;
        }
    }

    if !ui_state.task_center_popup_open {
        return;
    }

    // --- `TaskCenterPanel.qml` dropdown (`width: 300`, `headerHeight: 28`, `cellHeight: 30`, `verticalMargin: 8`) ---
    // Group rows by `clip_id` (section header per clip + rows beneath it).
    struct TaskGroup<'a> {
        clip_id: u64,
        clip_name: String,
        rows: Vec<&'a TaskCenterRunningEntry>,
    }
    let mut groups: Vec<TaskGroup<'_>> = Vec::new();
    let finished_fallback_clip_id = ui_state
        .task_center_last_finished_clip_id
        .or(state.selected_timeline_clip_id)
        .or_else(|| state.timeline_clips.first().map(|c| c.id))
        .unwrap_or(0);
    let finished_clip_name = task_center_clip_display_name(state, finished_fallback_clip_id);
    if is_running {
        for entry in running_tasks {
            if let Some(g) = groups.iter_mut().find(|g| g.clip_id == entry.clip_id) {
                g.rows.push(entry);
            } else {
                groups.push(TaskGroup {
                    clip_id: entry.clip_id,
                    clip_name: entry.clip_name.clone(),
                    rows: vec![entry],
                });
            }
        }
    }

    let header_h = 28.0_f32;
    let cell_h = 30.0_f32;
    let group_gap = 6.0_f32;
    let v_margin = 8.0_f32;
    let content_h = if is_running {
        let mut h = 0.0_f32;
        for (gi, g) in groups.iter().enumerate() {
            if gi > 0 {
                h += group_gap;
            }
            h += header_h + (g.rows.len() as f32) * cell_h;
        }
        h
    } else if finished_label.is_some() {
        header_h + cell_h
    } else {
        0.0
    };
    let popup_w = 300.0_f32.min((panel_rect.width() - 16.0).max(200.0));
    let popup_h = (v_margin * 2.0 + content_h).min(262.0);
    let screen = ui.ctx().content_rect();
    let popup_x = (combo_rect.min.x - 4.0)
        .clamp(screen.min.x + 6.0, (screen.max.x - popup_w - 6.0).max(screen.min.x + 6.0));
    let popup_y = (combo_rect.max.y + 4.0).min((screen.max.y - popup_h - 6.0).max(screen.min.y + 6.0));
    let popup_rect = Rect::from_min_size(Pos2::new(popup_x.round(), popup_y.round()), Vec2::new(popup_w, popup_h));

    let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let outside_click = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !combo_rect.contains(p))
    });
    if esc_pressed || outside_click {
        ui_state.task_center_popup_open = false;
        ui_state.task_center_selected_group = None;
        return;
    }

    let mut cancel_target: Option<TaskCenterCancelTarget> = None;
    let mut clicked_group_clip: Option<u64> = None;
    let popup_bg = Color32::from_rgb(0x29, 0x28, 0x2D); // CapCut 10.1 LVColor.Black4
    let sel_group_bg = Color32::from_rgb(0x38, 0x38, 0x3E); // LVColor.Fill_Button_Level2
    let row_hover_bg = Color32::from_rgb(0x3C, 0x3B, 0x40); // Alpha10W_White_01 over #29282D
    let divider_col = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 30); // #1EFFFFFF
    let fg_dim = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 179); // opacity 0.7
    let fg_bright = Color32::WHITE;

    egui::Area::new(egui::Id::NULL.with("ed_player_task_center_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_rect.min)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 6],
                blur: 16,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), popup_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                StrokeKind::Inside,
            );

            let list_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + 2.0, rect.min.y + v_margin),
                Pos2::new(rect.max.x - 2.0, rect.max.y - v_margin),
            );
            let list_w = list_rect.width().max(1.0);
            let selected_group = ui_state.task_center_selected_group;

            if is_running {
                let mut y = list_rect.min.y;
                for (gi, g) in groups.iter().enumerate() {
                    if gi > 0 {
                        y += group_gap;
                    }
                    let is_sel = selected_group == Some(g.clip_id);
                    let row_fg = if is_sel { fg_bright } else { fg_dim };

                    // Section header (`headerHeight: 28`, `leftMargin: 12`, `rightMargin: 12`, `ButtonSemibold11`)
                    let sec_rect = Rect::from_min_size(Pos2::new(list_rect.min.x, y), Vec2::new(list_w, header_h));
                    if sec_rect.max.y <= list_rect.max.y + 1.0 {
                        let sec_resp = ui.interact(
                            sec_rect,
                            egui::Id::NULL.with(("ed_tc_group", g.clip_id)),
                            Sense::click(),
                        );
                        let sec_bg = if is_sel {
                            ui.painter().rect_filled(sec_rect, CornerRadius::ZERO, sel_group_bg);
                            sel_group_bg
                        } else {
                            popup_bg
                        };
                        if sec_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if sec_resp.clicked() {
                            clicked_group_clip = Some(g.clip_id);
                        }
                        let sec_max_w = (list_w - 24.0).max(40.0);
                        let sec_txt = elide_task_center_text(
                            ui,
                            cleartype_text,
                            &g.clip_name,
                            11.5,
                            CtWeight::SemiBold,
                            row_fg,
                            sec_bg,
                            sec_max_w,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(sec_rect.min.x + 12.0, sec_rect.center().y.round()),
                            &sec_txt,
                            11.5,
                            CtWeight::SemiBold,
                            row_fg,
                            sec_bg,
                        );
                    }
                    y += header_h;

                    for (ri, entry) in g.rows.iter().enumerate() {
                        let row_rect = Rect::from_min_size(Pos2::new(list_rect.min.x, y), Vec2::new(list_w, cell_h));
                        y += cell_h;
                        if row_rect.max.y > list_rect.max.y + 1.0 {
                            continue;
                        }
                        let row_hovered = ui.input(|i| {
                            i.pointer
                                .hover_pos()
                                .is_some_and(|p| row_rect.contains(p))
                        });
                        let rbg = if row_hovered {
                            ui.painter().rect_filled(row_rect, CornerRadius::ZERO, row_hover_bg);
                            row_hover_bg
                        } else if is_sel {
                            ui.painter().rect_filled(row_rect, CornerRadius::ZERO, sel_group_bg);
                            sel_group_bg
                        } else {
                            popup_bg
                        };

                        // `cellState`: 16×16 circular progress ring (`leftMargin: 8`, white arc `#FFFFFF`)
                        let st_rect = Rect::from_min_size(
                            Pos2::new(row_rect.min.x + 8.0, (row_rect.center().y - 8.0).round()),
                            Vec2::splat(16.0),
                        );
                        paint_task_center_panel_progress_ring(
                            ui.painter(),
                            st_rect,
                            if entry.waiting { 0.0 } else { entry.pct / 100.0 },
                        );

                        // `cellName` (`leftMargin: 4`, `SubtitleSemibold12`)
                        let name_x = (st_rect.max.x + 4.0).round();
                        let name_w = cleartype_text.measure_width(
                            ui,
                            &entry.name,
                            12.0,
                            CtWeight::SemiBold,
                            row_fg,
                            rbg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(name_x, row_rect.center().y.round()),
                            &entry.name,
                            12.0,
                            CtWeight::SemiBold,
                            row_fg,
                            rbg,
                        );

                        // `cellDivider` (`width: 1`, `height: 10`, `leftMargin: 6`, `#1EFFFFFF`)
                        let div_x = (name_x + name_w + 6.0).round();
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(div_x, (row_rect.center().y - 5.0).round()),
                                Vec2::new(1.0, 10.0),
                            ),
                            CornerRadius::ZERO,
                            divider_col,
                        );

                        // `cellDesc` (`leftMargin: 6`, e.g. `"73.4%"` or `"Waiting..."`)
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(div_x + 7.0, row_rect.center().y.round()),
                            &entry.desc,
                            11.5,
                            CtWeight::Regular,
                            row_fg,
                            rbg,
                        );

                        // `cellRemove`: 14×14 `[×]` (`task_close.svg`, `rightMargin: 16`), visible ONLY on hover.
                        let mut close_clicked = false;
                        let mut row_click_max_x = row_rect.max.x;
                        if let Some(target) = entry.cancel {
                            let close_rect = Rect::from_min_size(
                                Pos2::new(
                                    (row_rect.max.x - 16.0 - 14.0).round(),
                                    (row_rect.center().y - 7.0).round(),
                                ),
                                Vec2::splat(14.0),
                            );
                            row_click_max_x = (close_rect.min.x - 4.0).max(row_rect.min.x);
                            let btn_id = match target {
                                TaskCenterCancelTarget::Stabilize(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel", cid))
                                }
                                TaskCenterCancelTarget::EnhanceQuality(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_enhance", cid))
                                }
                                TaskCenterCancelTarget::AutoRemoval(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_auto_removal", cid))
                                }
                                TaskCenterCancelTarget::CustomRemoval(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_custom_removal", cid))
                                }
                                TaskCenterCancelTarget::EnhanceVoice(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_enhance_voice", cid))
                                }
                                TaskCenterCancelTarget::NormalizeLoudness(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_normalize_loudness", cid))
                                }
                                TaskCenterCancelTarget::IsolateVoice(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_isolate_voice", cid))
                                }
                                TaskCenterCancelTarget::AudioTranslator(cid) => {
                                    egui::Id::NULL.with(("ed_tc_cancel_audio_translator", cid))
                                }
                            };
                            let close_resp = ui
                                .interact(close_rect.expand(4.0), btn_id, Sense::click())
                                .on_hover_text("Cancel");
                            if close_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if row_hovered || close_resp.hovered() {
                                let tint = if close_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 200)
                                };
                                ui.painter()
                                    .image(editor_icons.task_close.id(), close_rect, uv, tint);
                            }
                            if close_resp.clicked() {
                                cancel_target = Some(target);
                                close_clicked = true;
                            }
                        }

                        if !close_clicked {
                            let row_click_rect = Rect::from_min_max(
                                row_rect.min,
                                Pos2::new(row_click_max_x, row_rect.max.y),
                            );
                            let row_resp = ui.interact(
                                row_click_rect,
                                egui::Id::NULL.with(("ed_tc_row", g.clip_id, ri)),
                                Sense::click(),
                            );
                            if row_resp.clicked() {
                                clicked_group_clip = Some(g.clip_id);
                            }
                        }
                    }
                }
            } else if let Some(lbl) = finished_label {
                let is_sel = selected_group == Some(finished_fallback_clip_id);
                let row_fg = if is_sel { fg_bright } else { fg_dim };

                // Section header (`28px`): clip filename (`ClipDown.App_...`)
                let sec_rect = Rect::from_min_size(list_rect.min, Vec2::new(list_w, header_h));
                let sec_bg = if is_sel {
                    ui.painter().rect_filled(sec_rect, CornerRadius::ZERO, sel_group_bg);
                    sel_group_bg
                } else {
                    popup_bg
                };
                let sec_max_w = (list_w - 24.0).max(40.0);
                let sec_txt = elide_task_center_text(
                    ui,
                    cleartype_text,
                    &finished_clip_name,
                    11.5,
                    CtWeight::SemiBold,
                    row_fg,
                    sec_bg,
                    sec_max_w,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(sec_rect.min.x + 12.0, sec_rect.center().y.round()),
                    &sec_txt,
                    11.5,
                    CtWeight::SemiBold,
                    row_fg,
                    sec_bg,
                );
                let sec_resp = ui.interact(
                    sec_rect,
                    egui::Id::NULL.with(("ed_tc_group_done", finished_fallback_clip_id)),
                    Sense::click(),
                );
                if sec_resp.clicked() && finished_fallback_clip_id != 0 {
                    clicked_group_clip = Some(finished_fallback_clip_id);
                }

                // Finished task row (`30px`): `[✓]  Stabilize  |  100%` (`VECreator.dll @ 0x183ce748f`)
                let row_rect = Rect::from_min_size(
                    Pos2::new(list_rect.min.x, list_rect.min.y + header_h),
                    Vec2::new(list_w, cell_h),
                );
                let row_hovered = ui.input(|i| {
                    i.pointer
                        .hover_pos()
                        .is_some_and(|p| row_rect.contains(p))
                });
                let rbg = if row_hovered {
                    ui.painter().rect_filled(row_rect, CornerRadius::ZERO, row_hover_bg);
                    row_hover_bg
                } else if is_sel {
                    ui.painter().rect_filled(row_rect, CornerRadius::ZERO, sel_group_bg);
                    sel_group_bg
                } else {
                    popup_bg
                };
                let st_rect = Rect::from_min_size(
                    Pos2::new(row_rect.min.x + 8.0, (row_rect.center().y - 8.0).round()),
                    Vec2::splat(16.0),
                );
                ui.painter()
                    .image(editor_icons.task_success_filled.id(), st_rect, uv, Color32::WHITE);
                let name_x = (st_rect.max.x + 4.0).round();
                let name_w = cleartype_text.measure_width(
                    ui,
                    lbl,
                    12.0,
                    CtWeight::SemiBold,
                    row_fg,
                    rbg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(name_x, row_rect.center().y.round()),
                    lbl,
                    12.0,
                    CtWeight::SemiBold,
                    row_fg,
                    rbg,
                );
                let div_x = (name_x + name_w + 6.0).round();
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(div_x, (row_rect.center().y - 5.0).round()),
                        Vec2::new(1.0, 10.0),
                    ),
                    CornerRadius::ZERO,
                    divider_col,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(div_x + 7.0, row_rect.center().y.round()),
                    "100%",
                    11.5,
                    CtWeight::Regular,
                    row_fg,
                    rbg,
                );
                let row_resp = ui.interact(
                    row_rect,
                    egui::Id::NULL.with(("ed_tc_row_done", finished_fallback_clip_id)),
                    Sense::click(),
                );
                if row_resp.clicked() && finished_fallback_clip_id != 0 {
                    clicked_group_clip = Some(finished_fallback_clip_id);
                }
            }
        });

    if let Some(cid) = clicked_group_clip {
        ui_state.task_center_selected_group = Some(cid);
        if state.timeline_clips.iter().any(|c| c.id == cid) {
            state.select_single_timeline_clip(cid);
        }
    }

    if let Some(target) = cancel_target {
        match target {
            TaskCenterCancelTarget::Stabilize(cid) => {
                cancel_stabilize_for_clip(cid, state, ui_state, ui.ctx(), now);
            }
            TaskCenterCancelTarget::EnhanceQuality(cid) => {
                cancel_enhance_quality_for_clip(cid, state, ui_state, ui.ctx(), now);
            }
            TaskCenterCancelTarget::AutoRemoval(cid) => {
                cancel_auto_removal_for_clip(cid, state, ui_state, now);
            }
            TaskCenterCancelTarget::CustomRemoval(cid) => {
                cancel_custom_removal_for_clip(cid, ui_state, now, true);
            }
            TaskCenterCancelTarget::EnhanceVoice(cid) => {
                super::enhance_voice_worker::cancel_enhance_voice_for_clip(cid, state, ui_state);
            }
            TaskCenterCancelTarget::NormalizeLoudness(cid) => {
                super::loudness_normalize_worker::cancel_normalize_loudness_for_clip(
                    cid, state, ui_state,
                );
            }
            TaskCenterCancelTarget::IsolateVoice(cid) => {
                super::isolate_voice_worker::cancel_isolate_voice_for_clip(cid, state, ui_state);
            }
            TaskCenterCancelTarget::AudioTranslator(cid) => {
                super::audio_translator_worker::cancel_audio_translator_for_clip(ui_state, cid);
            }
        }
        if ui_state.stabilize_progress_pct.is_empty()
            && ui_state.enhance_quality_progress.is_empty()
            && ui_state.auto_removal_progress.is_empty()
            && ui_state.custom_removal_progress.is_empty()
            && ui_state.video_fx_progress.is_empty()
            && ui_state.enhance_voice_progress.is_empty()
            && !ui_state.normalize_loudness_progress.values().any(|&p| p < 100)
            && ui_state.isolate_voice_progress.is_empty()
            && ui_state.audio_translator_progress.is_empty()
        {
            ui_state.task_center_popup_open = false;
            ui_state.task_center_selected_group = None;
        }
    }
}

/// Panel 4: Right Full-Height Player (`Player.qml` + `ControlItem.qml` + `AudioIndicatorIcon.qml`).
pub(super) fn show_player_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let (header_rect, body_rect) =
        paint_panel_shell(ui.painter(), rect, EditorLayoutMetrics::PANEL_HEADER_HEIGHT);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let header_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let now = ui.input(|i| i.time);

    // Immediately stop & clear any background tasks whose clip was deleted earlier in this frame
    // (e.g. Delete/D/Q/W/Ctrl+X/Trash/Undo), matching CapCut `VideoAlgController::removeSegment`.
    prune_orphaned_clip_tasks(state, ui_state);

    // Header: `"Previewing — video"` / `"Previewing — Image"` / `"Previewing — Audio"` when
    // hovering or previewing a Media bin asset; else CapCut 10.0 `TaskCenterComboBox.qml`
    // (`Applying 1 feature...` / `Stabilize applied`) while background tasks are running or
    // recently finished (3.0s hold); else `"Player-Timeline 01"`.
    let active_media = resolve_active_media_preview(state, ui_state);
    let selected_asset = active_media.as_ref().map(|(a, _, _)| a.clone());
    if let Some((_, done_at)) = &ui_state.task_center_last_finished {
        if !ui_state.task_center_popup_open && now - *done_at >= 3.0 {
            ui_state.task_center_last_finished = None;
            ui_state.task_center_last_finished_clip_id = None;
        }
    }
    let mut tc_tasks: Vec<TaskCenterRunningEntry> = Vec::new();
    let mut enh_ids: Vec<u64> = ui_state.enhance_quality_progress.keys().copied().collect();
    enh_ids.sort_unstable();
    for cid in enh_ids {
        if let Some(&phase) = ui_state.enhance_quality_progress.get(&cid) {
            let waiting = matches!(phase, ::timeline::EnhanceQualityPhase::Waiting)
                || ui_state.enhance_quality_queued_clips.contains(&cid);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::EnhanceQuality(cid)),
                name: ::timeline::ENHANCE_QUALITY_TASK_LABEL.to_owned(),
                pct: if waiting { 0.0 } else { phase.progress_pct() },
                waiting,
                desc: ::timeline::format_enhance_quality_task_desc(phase),
            });
        }
    }
    let mut stab_ids: Vec<u64> = ui_state.stabilize_progress_pct.keys().copied().collect();
    stab_ids.sort_unstable();
    for cid in stab_ids {
        if let Some(&pct) = ui_state.stabilize_progress_pct.get(&cid) {
            let waiting = ui_state.stabilize_queued_clips.contains(&cid);
            let p = if waiting { 0.0 } else { pct.clamp(0.0, 100.0) };
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::Stabilize(cid)),
                name: "Stabilize".to_owned(),
                pct: p,
                waiting,
                desc: if waiting {
                    "Waiting...".to_owned()
                } else {
                    format!("{p:.1}%")
                },
            });
        }
    }
    let mut rmbg_ids: Vec<u64> = ui_state.auto_removal_progress.keys().copied().collect();
    rmbg_ids.sort_unstable();
    for cid in rmbg_ids {
        if let Some(&phase) = ui_state.auto_removal_progress.get(&cid) {
            let waiting = matches!(phase, ::timeline::AutoRemovalPhase::Queued);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::AutoRemoval(cid)),
                name: ::timeline::AUTO_REMOVAL_TASK_LABEL.to_owned(),
                pct: phase.progress_pct(),
                waiting,
                desc: ::timeline::format_auto_removal_task_desc(phase),
            });
        }
    }
    let mut crmbg_ids: Vec<u64> = ui_state.custom_removal_progress.keys().copied().collect();
    crmbg_ids.sort_unstable();
    for cid in crmbg_ids {
        if let Some(&phase) = ui_state.custom_removal_progress.get(&cid) {
            let waiting = matches!(phase, ::timeline::AutoRemovalPhase::Queued);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::CustomRemoval(cid)),
                name: ::timeline::CUSTOM_REMOVAL_TASK_LABEL.to_owned(),
                pct: phase.progress_pct(),
                waiting,
                desc: ::timeline::format_custom_removal_task_desc(phase),
            });
        }
    }
    let mut vfx_ids: Vec<u64> = ui_state.video_fx_progress.keys().copied().collect();
    vfx_ids.sort_unstable();
    for cid in vfx_ids {
        if let Some((lbl, pct)) = ui_state.video_fx_progress.get(&cid) {
            let p = f32::from(*pct).clamp(0.0, 100.0);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: None,
                name: lbl.clone(),
                pct: p,
                waiting: false,
                desc: format!("{p:.1}%"),
            });
        }
    }
    let mut enhv_ids: Vec<u64> = ui_state.enhance_voice_progress.keys().copied().collect();
    enhv_ids.sort_unstable();
    for cid in enhv_ids {
        if let Some(&pct) = ui_state.enhance_voice_progress.get(&cid) {
            let p = pct.clamp(0.0, 100.0);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::EnhanceVoice(cid)),
                name: "Enhance voice".to_owned(),
                pct: p,
                waiting: false,
                desc: format!("{p:.1}%"),
            });
        }
    }
    let mut norm_ids: Vec<u64> = ui_state.normalize_loudness_progress.keys().copied().collect();
    norm_ids.sort_unstable();
    for cid in norm_ids {
        if let Some(&pct) = ui_state.normalize_loudness_progress.get(&cid)
            && pct < 100
        {
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::NormalizeLoudness(cid)),
                name: "Normalize loudness".to_owned(),
                pct: f32::from(pct),
                waiting: false,
                desc: format!("{pct}%"),
            });
        }
    }
    let mut iso_ids: Vec<u64> = ui_state.isolate_voice_progress.keys().copied().collect();
    iso_ids.sort_unstable();
    for cid in iso_ids {
        if let Some(&pct) = ui_state.isolate_voice_progress.get(&cid) {
            let p = pct.clamp(0.0, 100.0);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::IsolateVoice(cid)),
                name: "Isolate voice".to_owned(),
                pct: p,
                waiting: false,
                desc: format!("{p:.1}%"),
            });
        }
    }
    let mut at_ids: Vec<u64> = ui_state.audio_translator_progress.keys().copied().collect();
    at_ids.sort_unstable();
    for cid in at_ids {
        if let Some(&pct) = ui_state.audio_translator_progress.get(&cid) {
            let p = pct.clamp(0.0, 100.0);
            tc_tasks.push(TaskCenterRunningEntry {
                clip_id: cid,
                clip_name: task_center_clip_display_name(state, cid),
                cancel: Some(TaskCenterCancelTarget::AudioTranslator(cid)),
                name: "Audio translator".to_owned(),
                pct: p,
                waiting: false,
                desc: format!("{p:.1}%"),
            });
        }
    }
    if state.is_playing || ui_state.playhead_scrubbing || selected_asset.is_some() {
        ui_state.previewing_sticker = None;
        ui_state.hover_preview_sticker = None;
    }
    let active_sticker_preview = ui_state
        .hover_preview_sticker
        .clone()
        .or_else(|| ui_state.previewing_sticker.clone());
    let text_card_previewing =
        selected_asset.is_none() && ui_state.default_text_card_hovered && !ui_state.dragging_default_text;
    let audio_audition_previewing = selected_asset.is_none()
        && !text_card_previewing
        && super::audio_library_ui::is_audio_audition_active(ui.ctx());
    let sticker_card_previewing = selected_asset.is_none()
        && !text_card_previewing
        && !audio_audition_previewing
        && active_sticker_preview.is_some();
    let show_task_center = selected_asset.is_none()
        && !text_card_previewing
        && !audio_audition_previewing
        && !sticker_card_previewing
        && (!tc_tasks.is_empty() || ui_state.task_center_last_finished.is_some());
    if !show_task_center {
        ui_state.task_center_popup_open = false;
        ui_state.task_center_selected_group = None;
    }

    if show_task_center {
        show_player_task_center_header(
            ui,
            header_rect,
            rect,
            state,
            ui_state,
            &tc_tasks,
            header_bg,
            editor_icons,
            cleartype_text,
            uv,
            now,
        );
    } else {
        let header_title: &str = if text_card_previewing {
            "Previewing — Text"
        } else if sticker_card_previewing {
            "Previewing — Stickers"
        } else if audio_audition_previewing {
            "Previewing — Audio"
        } else {
            selected_asset
                .as_ref()
                .map_or(state.player_title.as_str(), |a| a.kind.preview_header_label())
        };
        let title_pos = Pos2::new((header_rect.min.x + 12.0).round(), header_rect.center().y.round());
        let title_fg = rgb(EditorPalette::TEXT_PRIMARY);
        cleartype_text.paint_left_center_w(
            ui,
            title_pos,
            header_title,
            12.0,
            CtWeight::Regular,
            title_fg,
            header_bg,
        );
        if sticker_card_previewing
            && active_sticker_preview.as_ref().is_some_and(|p| p.pro)
        {
            let tw = cleartype_text.measure_width(
                ui,
                header_title,
                12.0,
                CtWeight::Regular,
                title_fg,
                header_bg,
            );
            let badge_r = Rect::from_center_size(
                Pos2::new((title_pos.x + tw + 11.0).round(), title_pos.y),
                Vec2::splat(13.0),
            );
            ui.painter()
                .image(editor_icons.pro_diamond.id(), badge_r, uv, Color32::WHITE);
        }
    }
    // Player More Menu (`Player.qml` L477-501: `width: 30`, `rightMargin: 8`, `topMargin: 5`, `bottomMargin: 5`, `opacity: 0.5` when idle/empty).
    let menu_rect = Rect::from_min_size(
        Pos2::new((header_rect.max.x - 8.0 - 30.0).round(), (header_rect.min.y + 5.0).round()),
        Vec2::new(30.0, (header_rect.height() - 10.0).max(20.0)),
    );
    let menu_resp = ui.interact(menu_rect, egui::Id::NULL.with("ed_player_menu"), Sense::click());
    let menu_tint = if ui_state.player_menu_open || menu_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            menu_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
        );
        Color32::from_rgb(0xE0, 0xE0, 0xE6)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 128)
    };
    ui.painter().image(
        editor_icons.player_menu.id(),
        menu_rect,
        uv,
        menu_tint,
    );
    if menu_resp.clicked() {
        ui_state.player_menu_open = !ui_state.player_menu_open;
        if ui_state.player_menu_open {
            ui_state.player_bar_popup = None;
        }
    }

    if ui_state.player_menu_open {
        show_player_menu_popup(ui, menu_rect, ui_state, editor_icons, cleartype_text, now);
    }

    // Bottom Player Transport Bar (`ControlItem.qml`: `height: 36`).
    let ctrl_h = EditorLayoutMetrics::PLAYER_CONTROL_HEIGHT;
    let ctrl_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, (body_rect.max.y - ctrl_h).max(body_rect.min.y)),
        body_rect.max,
    );

    // Live Preview Canvas (`Player.qml` L621-624: `topMargin: 1, left/right/bottomMargin: 8`).
    // Snap `frame_rect` to exact integer physical display pixels (`ppp`) so 1:1 Lanczos-3 frames
    // render with zero sub-pixel offset and zero GPU bilinear softening.
    let canvas_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x + 8.0, body_rect.min.y + 1.0),
        Pos2::new(body_rect.max.x - 8.0, (ctrl_rect.min.y - 8.0).max(body_rect.min.y + 8.0)),
    );
    if canvas_rect.is_positive() {
        let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
        ui_state.player_canvas_phys_size = (
            ((canvas_rect.width() * ppp).floor() as u32).max(2),
            ((canvas_rect.height() * ppp).floor() as u32).max(2),
        );
    }
    let media_hover_secs = active_media
        .as_ref()
        .and_then(|(_, secs, is_hover)| (*is_hover).then_some(*secs));
    let display_media_secs = active_media
        .as_ref()
        .map_or(state.preview_time_secs, |(_, secs, _)| *secs);
    let trim_preview = selected_asset
        .is_none()
        .then(|| {
            resolve_trim_preview_timestamps_with_origin(
                state,
                ui_state.trimming_clip,
                ui_state.trimming_orig_start_secs,
                ui_state.trimming_orig_trim_in_secs,
            )
        })
        .flatten();
    let trim_previewing = trim_preview.is_some();
    let preview_hovering =
        selected_asset.is_none() && !trim_previewing && ui_state.preview_axis_hover_secs.is_some();
    let display_timeline_timecode_secs = trim_preview
        .map(|(tc, _)| tc)
        .or(ui_state.preview_axis_hover_secs)
        .unwrap_or(state.timeline_playhead_secs);
    let display_timeline_sample_secs = trim_preview
        .map(|(_, sample)| sample)
        .or(ui_state.preview_axis_hover_secs)
        .unwrap_or(state.timeline_playhead_secs);
    let active_layers: Vec<(TimelineClip, ImportedMediaAsset)> = if selected_asset.is_none() {
        state
            .active_visible_video_clips_at(display_timeline_sample_secs)
            .into_iter()
            .map(|(c, a)| (c.clone(), a.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let mut active_timeline = active_layers.last().cloned();
    let has_timeline = !state.timeline_clips.is_empty() || !state.caption_clips.is_empty();
    let zoom_factor = ui_state.player_zoom.factor();
    if zoom_factor <= 1.0 + 1e-4 {
        ui_state.player_pan_norm = Vec2::ZERO;
    }
    let mut timeline_canvas_safe_area_valid = false;
    let mut active_zoomed_frame: Option<Rect> = None;

    if text_card_previewing {
        ui_state.player_edit_drag = None;
        ui_state.player_caption_edit_drag = None;
        if canvas_rect.is_positive() {
            let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
            let (pw, ph) = state
                .timeline_canvas_dimensions()
                .map_or((1920.0_f32, 1080.0_f32), |(w, h)| (w as f32, h as f32));
            let (preview_rect, _) =
                compute_player_frame_rect_zoomed(canvas_rect, pw, ph, 1.0, ppp);
            let frame_painter = ui.painter().with_clip_rect(preview_rect.intersect(canvas_rect));
            frame_painter.rect_filled(preview_rect, CornerRadius::ZERO, Color32::BLACK);
            let desired_px = ::timeline::text_overlay_em_px(
                preview_rect.width(),
                preview_rect.height(),
                ::timeline::TEXT_FONT_SIZE_DEFAULT,
                1.0,
            );
            let (raster_px, gpu_scale) = ::timeline::quantize_text_raster_px(desired_px);
            let font_id = egui::FontId::new(
                raster_px,
                resolve_caption_font_family("System", false),
            );
            let gal = layout_caption_line_scaled(
                &frame_painter,
                "Default text",
                &font_id,
                gpu_scale,
                Color32::WHITE,
                false,
                0.0,
            );
            let sz = gal.size();
            let pos = Pos2::new(
                (preview_rect.center().x - sz.x * 0.5).round(),
                (preview_rect.center().y - sz.y * 0.5).round(),
            );
            frame_painter.galley(pos, gal, Color32::TRANSPARENT);
        }
    } else if let Some(ref asset) = selected_asset {
        ui_state.player_edit_drag = None;
        ui_state.player_caption_edit_drag = None;
        if asset.kind == MediaAssetKind::Audio {
            if canvas_rect.is_positive() {
                paint_player_audio_cover(ui.painter(), canvas_rect);
            }
        } else {
            let (src_w, src_h) = if asset.width > 0 && asset.height > 0 {
                (asset.width as f32, asset.height as f32)
            } else {
                ui_state
                    .player_live_texture
                    .as_ref()
                    .and_then(|(id, tex)| (*id == asset.id).then_some(tex))
                    .or_else(|| ui_state.media_textures.get(&asset.id))
                    .map_or((0.0, 0.0), |tex| {
                        let ts = tex.resolution_vec2();
                        (ts.x, ts.y)
                    })
            };
            if src_w > 0.0 && src_h > 0.0 && canvas_rect.is_positive() {
                let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
                let (raw_frame_rect, raw_phys) =
                    compute_player_frame_rect_zoomed(canvas_rect, src_w, src_h, zoom_factor, ppp);
                active_zoomed_frame = Some(raw_frame_rect);
                let frame_rect = apply_player_zoom_pan(
                    raw_frame_rect,
                    canvas_rect,
                    zoom_factor,
                    ui_state.player_pan_norm,
                    ppp,
                );
                let frame_phys = apply_playback_quality_dims(raw_phys, ui_state.player_quality);
                ui_state.player_target_phys_size = frame_phys;

                // When paused on a video, live-scrub via `ScrubCacheManager` + `FastScrub` while the
                // yellow Media preview axis is active (`ResourceInfoView.qml:518`), and decode a crisp
                // timestamp-keyed Lanczos-3 `Exact` frame whenever settled on `state.preview_time_secs`
                // (so leaving the yellow preview line immediately restores the white `playLine` frame).
                if asset.kind == MediaAssetKind::Video && !state.is_playing {
                    let target_phys = media_playback::compute_viewport_playback_dimensions(
                        asset.width,
                        asset.height,
                        frame_phys.0,
                        frame_phys.1,
                    );
                    if media_hover_secs.is_some() {
                        ui_state
                            .scrub_cache
                            .ensure_cached(asset, frame_phys, ui.ctx().clone());
                        ui_state.media_preview_still_key = None;
                        ui_state.player_still_req_key = None;
                        let best_delta = ui_state.apply_cached_scrub_frame_if_closer(
                            ui.ctx(),
                            asset.id,
                            display_media_secs,
                            0.60,
                        );
                        if best_delta.is_none_or(|d| d > 0.045) {
                            let bucket = (display_media_secs * 30.0).round() as i64;
                            if ui_state.last_fast_scrub_key != Some((asset.id, bucket)) {
                                ui_state.last_fast_scrub_key = Some((asset.id, bucket));
                                ui_state.seek_worker.request(
                                    asset.id,
                                    asset.path.clone(),
                                    display_media_secs,
                                    target_phys,
                                    SeekMode::FastScrub,
                                    ui.ctx().clone(),
                                );
                            }
                        }
                    } else {
                        let secs_ms = (display_media_secs * 1000.0).round() as i64;
                        let req_key = (asset.id, target_phys.0, target_phys.1, secs_ms);
                        if ui_state.media_preview_still_key != Some(req_key) {
                            ui_state.media_preview_still_key = Some(req_key);
                            ui_state.player_still_req_key = Some((asset.id, target_phys.0, target_phys.1));
                            ui_state.last_fast_scrub_key = None;
                            let _ = ui_state.apply_cached_scrub_frame_if_closer(
                                ui.ctx(),
                                asset.id,
                                display_media_secs,
                                0.60,
                            );
                            ui_state.seek_worker.request(
                                asset.id,
                                asset.path.clone(),
                                display_media_secs,
                                target_phys,
                                SeekMode::Exact,
                                ui.ctx().clone(),
                            );
                        }
                    }
                }

                let preview_tex = ui_state
                    .player_live_texture
                    .as_ref()
                    .and_then(|(id, tex)| (*id == asset.id).then_some(tex))
                    .or_else(|| ui_state.media_textures.get(&asset.id));
                if let Some(tex) = preview_tex {
                    let canvas_painter = ui.painter().with_clip_rect(canvas_rect);
                    canvas_painter.rect_filled(frame_rect, CornerRadius::ZERO, Color32::BLACK);
                    canvas_painter.image(tex.id(), frame_rect, uv, Color32::WHITE);
                    if ui_state.player_operator_safe_area {
                        paint_player_safe_area_overlay(
                            &canvas_painter,
                            frame_rect,
                            canvas_rect,
                            true,
                            None,
                        );
                    }
                }
            }
        }
    } else if has_timeline {
        let canvas_dims = state.timeline_canvas_dimensions().or_else(|| {
            active_layers.first().and_then(|(_, a)| {
                (a.width > 0 && a.height > 0).then_some((a.width, a.height))
            })
        });
        let (canvas_w, canvas_h) = canvas_dims.map_or_else(
            || {
                active_layers
                    .first()
                    .and_then(|(c, a)| {
                        ui_state
                            .timeline_clip_textures
                            .get(&c.id)
                            .and_then(|(id, tex)| (*id == a.id).then_some(tex))
                            .or_else(|| {
                                ui_state
                                    .player_live_texture
                                    .as_ref()
                                    .and_then(|(id, tex)| (*id == a.id).then_some(tex))
                            })
                            .or_else(|| ui_state.media_textures.get(&a.id))
                            .map(|tex| {
                                let ts = tex.resolution_vec2();
                                (ts.x, ts.y)
                            })
                    })
                    .unwrap_or_else(|| {
                        if !state.caption_clips.is_empty() {
                            (1920.0, 1080.0)
                        } else {
                            (0.0, 0.0)
                        }
                    })
            },
            |(w, h)| (w as f32, h as f32),
        );
        timeline_canvas_safe_area_valid =
            is_draft_ratio_valid_for_safe_area(canvas_w as f64, canvas_h as f64);
        if canvas_w > 0.0 && canvas_h > 0.0 && canvas_rect.is_positive() {
            let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
            let (raw_base_rect, raw_phys) =
                compute_player_frame_rect_zoomed(canvas_rect, canvas_w, canvas_h, zoom_factor, ppp);
            active_zoomed_frame = Some(raw_base_rect);
            let base_rect = apply_player_zoom_pan(
                raw_base_rect,
                canvas_rect,
                zoom_factor,
                ui_state.player_pan_norm,
                ppp,
            );
            let frame_phys = apply_playback_quality_dims(raw_phys, ui_state.player_quality);
            ui_state.player_target_phys_size = frame_phys;
            let visible_canvas_clip = base_rect.intersect(canvas_rect);

            // CapCut 10.0 `EditControl.qml` + `EditPanel.qml`: process direct canvas transform
            // interactions (move, corner scale, rotate, top-left delete, click-to-select) BEFORE
            // painting the video frames so every layer and selection handle moves with 0-frame lag.
            let minimap_rect = (zoom_factor > 1.0 + 1e-4)
                .then(|| {
                    compute_player_minimap_layout(
                        canvas_rect,
                        raw_base_rect,
                        zoom_factor,
                        ui_state.player_pan_norm,
                    )
                    .map(|m| m.global_rect)
                })
                .flatten();
            let marquee_dragging = ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active);
            let txt_roi_consumed = super::text_tracking_ui::update_text_tracking_roi_interaction(
                ui,
                canvas_rect,
                base_rect,
                display_timeline_sample_secs,
                state,
            );
            let (caption_consumed, caption_hovered_handle) = if txt_roi_consumed {
                (true, None)
            } else {
                update_player_caption_edit_interaction(
                    ui,
                    canvas_rect,
                    base_rect,
                    display_timeline_sample_secs,
                    minimap_rect,
                    marquee_dragging,
                    state,
                    ui_state,
                )
            };
            let basic_fx_consumed = if caption_consumed {
                ui_state.basic_fx_gizmo_drag = None;
                false
            } else {
                update_player_basic_fx_interaction(
                    ui,
                    canvas_rect,
                    base_rect,
                    canvas_w,
                    canvas_h,
                    display_timeline_sample_secs,
                    state,
                    ui_state,
                )
            };
            let custom_pen_consumed = if caption_consumed || basic_fx_consumed {
                ui_state.custom_shape_pen = None;
                false
            } else {
                super::custom_shape_pen::update_custom_shape_pen_interaction(
                    ui,
                    canvas_rect,
                    base_rect,
                    canvas_w,
                    canvas_h,
                    display_timeline_sample_secs,
                    minimap_rect,
                    marquee_dragging,
                    state,
                    ui_state,
                )
            };
            let edit_hovered_corner =
                if caption_consumed || basic_fx_consumed || custom_pen_consumed {
                    ui_state.player_edit_drag = None;
                    None
                } else {
                    update_player_edit_control_interaction(
                        ui,
                        canvas_rect,
                        base_rect,
                        canvas_w,
                        canvas_h,
                        minimap_rect,
                        state,
                        ui_state,
                    )
                };

            // Re-read unoccluded visual layers (bottom-to-top) after interactive transform / delete
            // updates so completely covered lower tracks never trigger redundant decodes or draws.
            let active_layers: Vec<(TimelineClip, ImportedMediaAsset)> = state
                .active_unoccluded_video_clips_at(display_timeline_sample_secs)
                .into_iter()
                .map(|(c, a)| (c.clone(), a.clone()))
                .collect();
            active_timeline = active_layers.last().cloned();

            // Black composition viewport canvas (`base_rect`), shown behind Track 0 and in empty gaps.
            let canvas_painter = ui.painter().with_clip_rect(canvas_rect);
            canvas_painter.rect_filled(base_rect, CornerRadius::ZERO, Color32::BLACK);

            paint_timeline_composited_layers(
                ui,
                state,
                ui_state,
                &active_layers,
                display_timeline_sample_secs,
                base_rect,
                visible_canvas_clip,
                canvas_w,
                canvas_h,
                frame_phys,
                ui_state.playhead_scrubbing || preview_hovering || trim_previewing,
            );

            paint_player_basic_fx_overlays(
                ui,
                &canvas_painter,
                base_rect,
                canvas_w,
                canvas_h,
                display_timeline_sample_secs,
                state,
                ui_state,
                cleartype_text,
            );

            super::effects_panel_ui::paint_player_active_fx_overlay(
                ui,
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
                cleartype_text,
            );

            super::transitions_panel_ui::paint_player_active_transition_overlay(
                ui,
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
                cleartype_text,
            );

            super::filters_panel_ui::paint_player_active_filter_overlay(
                ui,
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
                cleartype_text,
            );

            super::templates_panel_ui::paint_player_active_template_overlay(
                ui,
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
                cleartype_text,
            );

            // CapCut `PlayerSafeArea.qml`: operator 5%/10% safe frame and `9:16` social-media HUD mask.
            let active_social = if timeline_canvas_safe_area_valid {
                ui_state.player_safe_area
            } else {
                PlayerSocialSafeArea::None
            };
            let social_tex = ui_state.social_safe_area_texture(ui.ctx(), active_social);
            if ui_state.player_operator_safe_area || social_tex.is_some() {
                paint_player_safe_area_overlay(
                    &canvas_painter,
                    base_rect,
                    canvas_rect,
                    ui_state.player_operator_safe_area,
                    social_tex,
                );
            }

            // Live CapCut 10.0 AI Avatar presenter + background composite synced to playhead.
            super::text_ai_avatar_ui::paint_player_ai_avatar_overlay(
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
            );

            // Live CapCut 10.0 active caption / bilingual subtitle overlay synced to playhead
            // (`EditControl.qml`: rotated text, cyan snap guides, `1px` white box, top-left `×`,
            // `9×9` corner scale dots, `4×12` left/right wrap-width pills, bottom rotate handle,
            // `70×24` rotation pill, and custom `30×20` `cursor_shape.svg` cursor).
            paint_player_caption_overlay(
                ui,
                &canvas_painter,
                canvas_rect,
                base_rect,
                display_timeline_sample_secs,
                state,
                ui_state,
                caption_hovered_handle,
                editor_icons,
                cleartype_text,
                marquee_dragging,
            );
            super::text_tracking_ui::paint_text_tracking_roi_overlay(
                ui,
                &canvas_painter,
                base_rect,
                display_timeline_sample_secs,
                state,
                cleartype_text,
            );

            // CapCut `10.2.0.4372` live sticker card preview (`frame_002.png`, `frame_006.png`):
            // composite hovered or clicked sticker centered over the current video frame and suppress
            // EditControl handles while previewing or actively trimming a clip edge (`frame_004..014`).
            if let Some(ref preview) = active_sticker_preview
                && sticker_card_previewing
            {
                paint_previewing_sticker_overlay(
                    ui,
                    &canvas_painter,
                    canvas_rect,
                    base_rect,
                    preview,
                    now,
                    uv,
                    cleartype_text,
                );
            } else if !trim_previewing
                && super::custom_shape_pen::active_custom_pen_clip_id(
                    state,
                    display_timeline_sample_secs,
                )
                .is_some()
            {
                super::custom_shape_pen::paint_custom_shape_pen_overlay(
                    ui,
                    canvas_rect,
                    base_rect,
                    canvas_w,
                    canvas_h,
                    display_timeline_sample_secs,
                    state,
                    ui_state,
                    cleartype_text,
                );
            } else if !trim_previewing {
                // CapCut 10.0 `EditControl.qml` + `EditPanel.qml`: cyan alignment snap guides,
                // rotated `1px #FFFFFF` selection frame, `16×16` top-left delete button (`close2.svg`),
                // `9×9` corner scale dots (`dotRT/dotLB/dotRB`), `16×16` bottom rotate handle (`rotation.svg`),
                // `70×24` white rotation angle pill, and custom rotated `30×20` `cursor_shape.svg` cursor.
                paint_player_edit_control_overlay(
                    ui,
                    canvas_rect,
                    base_rect,
                    canvas_w,
                    canvas_h,
                    display_timeline_sample_secs,
                    state,
                    ui_state,
                    edit_hovered_corner,
                    editor_icons,
                    cleartype_text,
                );
            }

            // CapCut `MainTimeLineMainTrackInnerHeader.qml:531-543` (`viewModel.showCoverPreview()`):
            // hovering the Timeline `Cover` tile while a custom cover is set displays the live cover
            // directly in the Player canvas, reverting immediately when pointer leaves.
            if ui_state.cover_editor.hover_preview_active && state.has_custom_cover() {
                if let Some(ref cov_tex) = ui_state.cover_editor.committed_cover_tex {
                    canvas_painter.rect_filled(base_rect, CornerRadius::ZERO, Color32::BLACK);
                    canvas_painter.image(cov_tex.id(), base_rect, uv, Color32::WHITE);
                }
            }
        } else {
            ui_state.player_edit_drag = None;
            ui_state.player_caption_edit_drag = None;
        }
    } else if sticker_card_previewing {
        ui_state.player_edit_drag = None;
        ui_state.player_caption_edit_drag = None;
        if canvas_rect.is_positive()
            && let Some(ref preview) = active_sticker_preview
        {
            let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
            let (pw, ph) = state
                .timeline_canvas_dimensions()
                .map_or((1920.0_f32, 1080.0_f32), |(w, h)| (w as f32, h as f32));
            let (preview_rect, _) =
                compute_player_frame_rect_zoomed(canvas_rect, pw, ph, 1.0, ppp);
            let frame_painter = ui.painter().with_clip_rect(preview_rect.intersect(canvas_rect));
            frame_painter.rect_filled(preview_rect, CornerRadius::ZERO, Color32::BLACK);
            paint_previewing_sticker_overlay(
                ui,
                &frame_painter,
                canvas_rect,
                preview_rect,
                preview,
                now,
                uv,
                cleartype_text,
            );
        }
    } else {
        ui_state.player_edit_drag = None;
        ui_state.player_caption_edit_drag = None;
    }

    // CapCut `EditPanel.qml:115-145` + `VECreator.dll` `MiniMapView` (`0x1823c0680`/`0x1823c0750`/
    // `0x1823c0b70`): floating bottom-right minimap (`maxEdge: 64`, `rightMargin: 8`, `bottomMargin: 8`)
    // shown when `zoom > 100%`, supporting direct scope drag and middle-mouse canvas pan.
    if let Some(zoomed_frame_rect) = active_zoomed_frame {
        if zoom_factor > 1.0 + 1e-4 && canvas_rect.is_positive() {
            paint_and_interact_player_minimap(
                ui,
                canvas_rect,
                zoomed_frame_rect,
                zoom_factor,
                &mut ui_state.player_pan_norm,
            );
        }
    }

    let timecode_spec: Option<(f64, f64, f32)> = if sticker_card_previewing
        && let Some(ref preview) = active_sticker_preview
    {
        let dur = preview.duration_secs.max(1.0);
        let cur = if let Some(s) = preview.scrub_secs {
            s.clamp(0.0, dur)
        } else {
            if !cfg!(test) && ui.input(|i| i.focused) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
            (now - preview.started_at).max(0.0) % dur
        };
        Some((cur, dur, 30.0))
    } else if let Some(ref asset) = selected_asset {
        Some((display_media_secs, asset.duration_secs, asset.fps))
    } else if has_timeline {
        let fps = active_timeline
            .as_ref()
            .map(|(_, a)| a.fps)
            .or_else(|| {
                state
                    .timeline_clips
                    .first()
                    .and_then(|c| state.media_by_id(c.media_id))
                    .map(|a| a.fps)
            })
            .unwrap_or(30.0);
        let total_tc_secs = if trim_previewing {
            ui_state
                .trimming_pre_total_secs
                .unwrap_or_else(|| state.timeline_duration_secs())
        } else {
            state.timeline_duration_secs()
        };
        Some((display_timeline_timecode_secs, total_tc_secs, fps))
    } else {
        None
    };
    let (cur_tc, tot_tc, enabled_tc) = if let Some((cur_secs, tot_secs, fps)) = timecode_spec {
        (
            ImportedMediaAsset::format_timecode(cur_secs, fps),
            ImportedMediaAsset::format_timecode(tot_secs, fps),
            true,
        )
    } else {
        ("00:00:00:00".to_owned(), "00:00:00:00".to_owned(), false)
    };
    let (cur_fg, sep_fg, tot_fg) = resolve_player_timecode_colors(enabled_tc);
    let slot_w = cleartype_text.measure_width_tabular(
        ui,
        "00:00:00:00",
        PLAYER_TIMECODE_FONT_PX,
        CtWeight::Regular,
        tot_fg,
        panel_bg,
    );
    let sep_w = cleartype_text.measure_width(
        ui,
        "/",
        PLAYER_TIMECODE_SEP_FONT_PX,
        CtWeight::Regular,
        sep_fg,
        panel_bg,
    );
    let tc_layout = compute_player_timecode_layout(ctrl_rect, slot_w, sep_w);
    cleartype_text.paint_left_center_tabular_w(
        ui,
        tc_layout.cur_pos,
        &cur_tc,
        PLAYER_TIMECODE_FONT_PX,
        CtWeight::Regular,
        cur_fg,
        panel_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        tc_layout.sep_pos,
        "/",
        PLAYER_TIMECODE_SEP_FONT_PX,
        CtWeight::Regular,
        sep_fg,
        panel_bg,
    );
    cleartype_text.paint_left_center_tabular_w(
        ui,
        tc_layout.tot_pos,
        &tot_tc,
        PLAYER_TIMECODE_FONT_PX,
        CtWeight::Regular,
        tot_fg,
        panel_bg,
    );

    let active_transport = selected_asset.is_some() || has_timeline;
    let disabled_icon_tint = Color32::from_rgba_unmultiplied(255, 255, 255, 51); // `opacity: 0.2`

    // Right-side CapCut 10.0 Player controls (`ControlItem.qml:199-617`):
    // `[Social Safe Area (9:16 only per VECreator.dll:0x18242c870)]` `[Full]` `[🔍]` `[Ratio]` `|` `[⛶]`
    let show_safe_area = has_timeline && selected_asset.is_none() && timeline_canvas_safe_area_valid;
    let quality_label = ui_state.player_quality.badge_label();
    let ratio_label = if state.details.resolution == "Custom" {
        "Custom"
    } else {
        player_canvas_ratio_badge_label(&state.details.aspect_ratio)
    };
    let badge_enabled_fg = PLAYER_TIMECODE_TOTAL_FG; // `LVColor.Text_Primary` `#E0E0E0`
    let quality_text_w = cleartype_text.measure_width(
        ui,
        quality_label,
        PLAYER_BADGE_FONT_PX,
        CtWeight::Regular,
        badge_enabled_fg,
        panel_bg,
    );
    let ratio_text_w = cleartype_text.measure_width(
        ui,
        ratio_label,
        PLAYER_BADGE_FONT_PX,
        CtWeight::Regular,
        badge_enabled_fg,
        panel_bg,
    );
    let right_layout = compute_player_right_controls_layout(
        ctrl_rect,
        show_safe_area,
        quality_text_w,
        ratio_text_w,
    );

    // Exact CapCut 10.0 `AudioIndicatorIcon` (`22×16`) + `playEntity` (`28×28`, centered).
    let (meter_rect, play_rect) = compute_player_center_transport_layout(
        ctrl_rect,
        tc_layout.meter_x,
        right_layout.leftmost_x(),
    );

    // Stereo L/R 5-block audio level meter (`ControlItem.qml:167-179` + `AudioIndicatorIcon.qml:1-121`):
    // `22×16`, 2 columns (`9.9px` wide, `2.2px` gap) × 5 rounded `2.4px` blocks (`1px` spacing, `r=1`),
    // thresholds `[0.90, 0.70, 0.50, 0.30, 0.10]`, unlit `#373636` (disabled `#292929`), green `#1C6F1C`,
    // orange `#AC5702`, red `#BE0301`; clicking toggles the docked `AudioIndicatorPanel` (`Player.qml:945`).
    let meter_resp = ui.interact(
        meter_rect,
        egui::Id::NULL.with("ed_player_audio_indicator"),
        Sense::click(),
    );
    if meter_resp.hovered() && active_transport {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let meter_col_xs = [
        meter_rect.min.x,
        meter_rect.min.x + PLAYER_AUDIO_METER_RIGHT_COL_OFFSET,
    ];
    let block_stride = PLAYER_AUDIO_METER_BLOCK_H + PLAYER_AUDIO_METER_BLOCK_SPACING;
    for col_idx in 0..2 {
        let bx = meter_col_xs[col_idx];
        let level = ui_state.audio_levels[col_idx];
        for row_idx in 0..5 {
            let by = meter_rect.min.y + (row_idx as f32) * block_stride;
            let col = resolve_player_audio_meter_block_color(row_idx, level, active_transport);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(bx, by),
                    Vec2::new(PLAYER_AUDIO_METER_COL_W, PLAYER_AUDIO_METER_BLOCK_H),
                ),
                CornerRadius::same(PLAYER_AUDIO_METER_BLOCK_RADIUS),
                col,
            );
        }
    }
    if meter_resp.clicked() && active_transport {
        ui_state.audio_indicator_panel_open = !ui_state.audio_indicator_panel_open;
        if ui_state.player_bar_popup == Some(PlayerBarPopup::ZoomSlider) {
            ui_state.player_bar_popup = None;
        }
        ui.ctx().request_repaint();
    }

    // Centered Play/Pause button (`ControlItem.qml:619-654`: `28×28`, 1:1 `play.svg` `#CECECE` /
    // `pause.svg` `#D4D4D4`, `opacity: enabled ? 1.0 : 0.2`, `PointingHandCursor`).
    let play_resp = ui.interact(play_rect, egui::Id::NULL.with("ed_player_play"), Sense::click());
    if play_resp.hovered() && active_transport {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let play_tex = if state.is_playing {
        &editor_icons.player_pause
    } else {
        &editor_icons.player_play
    };
    let play_tint = if active_transport {
        Color32::WHITE
    } else {
        disabled_icon_tint
    };
    ui.painter().image(play_tex.id(), play_rect, uv, play_tint);
    if play_resp.clicked() && active_transport {
        let pointer_pos = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
        handle_play_pause_action(state, ui_state, ui.ctx(), false, pointer_pos);
    }

    let window_rect = ui.ctx().content_rect();
    let mut hover_tip: Option<(Pos2, &'static str)> = None;

    // 1. Social media safe-area preview (`ControlItem.qml:199-253`: `24×24`, `off_tiktok` / `on_*`).
    if let Some(safe_rect) = right_layout.safe_area_rect {
        let safe_resp = ui.interact(safe_rect, egui::Id::NULL.with("ed_player_safe_area"), Sense::click());
        let safe_open = ui_state.player_bar_popup == Some(PlayerBarPopup::SafeArea);
        if safe_resp.hovered() || safe_open {
            if safe_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if !safe_open {
                    hover_tip = Some((
                        player_bar_tooltip_anchor(safe_rect, window_rect),
                        "Social media preview",
                    ));
                }
            }
            ui.painter().rect_filled(
                safe_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            );
        }
        let safe_tex = match ui_state.player_safe_area {
            PlayerSocialSafeArea::None => &editor_icons.player_safe_off_tiktok,
            PlayerSocialSafeArea::TikTok => &editor_icons.player_safe_on_tiktok,
            PlayerSocialSafeArea::YouTubeShorts => &editor_icons.player_safe_on_youtube,
            PlayerSocialSafeArea::InstagramReels => &editor_icons.player_safe_on_instagram,
        };
        ui.painter().image(safe_tex.id(), safe_rect, uv, Color32::WHITE);
        if safe_resp.clicked() {
            ui_state.player_menu_open = false;
            ui_state.player_bar_popup = if safe_open { None } else { Some(PlayerBarPopup::SafeArea) };
        }
    }

    // 2. Playback quality badge (`ControlItem.qml:279-316`: `[Full]`, `1px` border, `radius: 1`, `10px`).
    let quality_enabled = active_transport;
    let quality_hit = right_layout.quality_rect.expand2(Vec2::new(2.0, 4.0));
    let quality_resp = ui.interact(quality_hit, egui::Id::NULL.with("ed_player_quality"), Sense::click());
    let quality_open = ui_state.player_bar_popup == Some(PlayerBarPopup::PlaybackQuality);
    let quality_fg = if quality_enabled {
        badge_enabled_fg
    } else {
        PLAYER_BADGE_DISABLED_FG
    };
    if quality_resp.hovered() {
        if quality_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if !quality_open {
            hover_tip = Some((
                player_bar_tooltip_anchor(right_layout.quality_rect, window_rect),
                "Playback quality",
            ));
        }
    }
    ui.painter().rect_stroke(
        right_layout.quality_rect,
        CornerRadius::same(1),
        Stroke::new(1.0, quality_fg),
        StrokeKind::Inside,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(
            right_layout.quality_rect.center().x.round(),
            right_layout.quality_rect.center().y.round(),
        ),
        quality_label,
        PLAYER_BADGE_FONT_PX,
        CtWeight::Regular,
        quality_fg,
        panel_bg,
    );
    if quality_resp.clicked() && quality_enabled {
        ui_state.player_menu_open = false;
        ui_state.player_bar_popup = if quality_open {
            None
        } else {
            Some(PlayerBarPopup::PlaybackQuality)
        };
    }

    // 3. Player zoom button (`ControlItem.qml:318-519`: `28×28`, `magnification_disable`/`enable`).
    let zoom_enabled = active_transport;
    let zoom_resp = ui.interact(right_layout.zoom_rect, egui::Id::NULL.with("ed_player_zoom"), Sense::click());
    let zoom_open = ui_state.player_bar_popup == Some(PlayerBarPopup::ZoomSlider);
    if zoom_resp.hovered() {
        if zoom_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if !zoom_open {
            hover_tip = Some((
                player_bar_tooltip_anchor(right_layout.zoom_rect, window_rect),
                "Zoom",
            ));
        }
    }
    let zoom_tex = if zoom_open {
        &editor_icons.player_scale_enable
    } else {
        &editor_icons.player_scale_disable
    };
    ui.painter().image(
        zoom_tex.id(),
        right_layout.zoom_rect,
        uv,
        if zoom_enabled { Color32::WHITE } else { disabled_icon_tint },
    );
    if zoom_resp.clicked() && zoom_enabled {
        ui_state.player_menu_open = false;
        ui_state.player_bar_popup = if zoom_open { None } else { Some(PlayerBarPopup::ZoomSlider) };
    }

    // 4. Canvas aspect ratio badge (`ControlItem.qml:521-581`: `[Ratio]`, `1px` border, `radius: 1`, `10px`).
    let ratio_enabled = has_timeline && selected_asset.is_none();
    let ratio_hit = right_layout.ratio_rect.expand2(Vec2::new(2.0, 4.0));
    let ratio_resp = ui.interact(ratio_hit, egui::Id::NULL.with("ed_player_ratio"), Sense::click());
    let ratio_open = ui_state.player_bar_popup == Some(PlayerBarPopup::AspectRatio);
    let ratio_fg = if ratio_enabled {
        badge_enabled_fg
    } else {
        PLAYER_BADGE_DISABLED_FG
    };
    if ratio_resp.hovered() {
        if ratio_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if !ratio_open {
            hover_tip = Some((
                player_bar_tooltip_anchor(right_layout.ratio_rect, window_rect),
                "Aspect ratio",
            ));
        }
    }
    ui.painter().rect_stroke(
        right_layout.ratio_rect,
        CornerRadius::same(1),
        Stroke::new(1.0, ratio_fg),
        StrokeKind::Inside,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(
            right_layout.ratio_rect.center().x.round(),
            right_layout.ratio_rect.center().y.round(),
        ),
        ratio_label,
        PLAYER_BADGE_FONT_PX,
        CtWeight::Regular,
        ratio_fg,
        panel_bg,
    );
    if ratio_resp.clicked() && ratio_enabled {
        ui_state.player_menu_open = false;
        ui_state.player_bar_popup = if ratio_open { None } else { Some(PlayerBarPopup::AspectRatio) };
    }

    // 5. Vertical separator (`ControlItem.qml:583-590`: `1×8` `LVColor.Black4` `#29292D`).
    ui.painter().rect_filled(right_layout.vline_rect, CornerRadius::ZERO, PLAYER_VLINE_COLOR);

    // 6. Fullscreen toggle button (`ControlItem.qml:591-616`: `14×14`, `fullscreen.svg`).
    let fs_enabled = active_transport;
    let fs_hit = right_layout.fullscreen_rect.expand(4.0);
    let fs_resp = ui.interact(fs_hit, egui::Id::NULL.with("ed_player_fullscreen"), Sense::click());
    if fs_resp.hovered() {
        if fs_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        hover_tip = Some((
            player_bar_tooltip_anchor(right_layout.fullscreen_rect, window_rect),
            "Full screen",
        ));
    }
    ui.painter().image(
        editor_icons.player_fullscreen.id(),
        right_layout.fullscreen_rect,
        uv,
        if fs_enabled { Color32::WHITE } else { disabled_icon_tint },
    );
    if fs_resp.clicked() && fs_enabled {
        if ui_state.player_fullscreen_active {
            exit_player_fullscreen(ui, ui_state);
        } else {
            enter_player_fullscreen(ui, ui_state);
        }
    }

    if let Some((tip_pos, tip_text)) = hover_tip {
        paint_instant_lv_tooltip(ui, tip_pos, window_rect, tip_text, cleartype_text);
    }

    // Active Player bottom bar popup (`SafeArea`, `PlaybackQuality`, `ZoomSlider`, `AspectRatio`).
    match ui_state.player_bar_popup {
        Some(PlayerBarPopup::SafeArea) => {
            if let Some(safe_rect) = right_layout.safe_area_rect {
                show_player_safe_area_popup(
                    ui,
                    safe_rect,
                    window_rect,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                );
            } else {
                ui_state.player_bar_popup = None;
            }
        }
        Some(PlayerBarPopup::PlaybackQuality) => {
            show_player_quality_popup(
                ui,
                quality_hit,
                window_rect,
                ui_state,
                editor_icons,
                cleartype_text,
            );
        }
        Some(PlayerBarPopup::ZoomSlider) => {
            show_player_zoom_popup(
                ui,
                right_layout.zoom_rect,
                window_rect,
                ui_state,
                editor_icons,
                cleartype_text,
            );
        }
        Some(PlayerBarPopup::AspectRatio) => {
            show_player_ratio_popup(
                ui,
                ratio_hit,
                window_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
            );
        }
        None => {}
    }
}

/// Computes the `anchor` for `paint_instant_lv_tooltip` (`tip_y = anchor.y + 11.0`, `tip_h = 18.0`)
/// so Player bottom-bar tooltips sit cleanly **below** the button when room exists (matching CapCut's
/// top-docked Default/Media/Adjustment layouts) and cleanly **above** when near the window bottom.
pub(super) fn player_bar_tooltip_anchor(btn_rect: Rect, window_rect: Rect) -> Pos2 {
    if btn_rect.max.y + 6.0 + 18.0 + 4.0 <= window_rect.max.y {
        Pos2::new(btn_rect.center().x, btn_rect.max.y - 5.0)
    } else {
        Pos2::new(btn_rect.center().x, btn_rect.min.y - 35.0)
    }
}

/// Paints CapCut `PlayerSafeArea.qml` overlays over `base_rect`:
/// - `operator_safe`: 5% action-safe & 10% title-safe `0.5px` white inset rectangles (`L43-62`).
/// - `social_tex`: exact CapCut 10.0 `144×256` vector-rasterized `mask_tiktok.svg` /
///   `mask_youtube.svg` / `mask_instagram.svg` texture with `#60000000` `DropShadow` (`L21-104`).
/// Splits caption text into balanced horizontal lines that fit within `max_wrap_w`, matching
/// CapCut 10.0 Auto Captions' centered 2-line wrap (`base-techniques.md:226-227` & recording).
pub(super) fn split_caption_balanced_lines<F>(
    text: &str,
    max_wrap_w: f32,
    mut measure_width: F,
) -> Vec<String>
where
    F: FnMut(&str) -> f32,
{
    let mut lines = Vec::new();
    for raw_para in text.lines() {
        let para = raw_para.trim();
        if para.is_empty() {
            continue;
        }
        if measure_width(para) <= max_wrap_w {
            lines.push(para.to_owned());
            continue;
        }
        let words: Vec<&str> = para.split_whitespace().collect();
        if words.len() <= 1 {
            lines.push(para.to_owned());
            continue;
        }

        // First try an aesthetically balanced 2-line split (like CapCut's
        // "gini deh sekarang lu bisa" / "bikin animasi kayak gini").
        let mut best_two: Option<(f32, f32, String, String)> = None;
        for split in 1..words.len() {
            let left = words[..split].join(" ");
            let right = words[split..].join(" ");
            let lw = measure_width(&left);
            let rw = measure_width(&right);
            if lw <= max_wrap_w && rw <= max_wrap_w {
                let max_w = lw.max(rw);
                // Mild preference for top line slightly wider than bottom line.
                let imbalance = (lw - rw).abs() + if lw < rw { 6.0 } else { 0.0 };
                let replace = match &best_two {
                    None => true,
                    Some((bm, bi, _, _)) => (imbalance + max_w * 0.25) < (*bi + *bm * 0.25),
                };
                if replace {
                    best_two = Some((max_w, imbalance, left, right));
                }
            }
        }
        if let Some((_, _, l1, l2)) = best_two {
            lines.push(l1);
            lines.push(l2);
            continue;
        }

        // Fallback greedy word wrap when font size forces 3+ lines.
        let mut cur = String::new();
        for w in words {
            let candidate = if cur.is_empty() {
                w.to_owned()
            } else {
                format!("{cur} {w}")
            };
            if !cur.is_empty() && measure_width(&candidate) > max_wrap_w {
                lines.push(std::mem::take(&mut cur));
                cur.push_str(w);
            } else {
                cur = candidate;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() && !text.trim().is_empty() {
        lines.push(text.trim().to_owned());
    }
    lines
}

/// Wraps caption text greedily left-to-right to fit an explicit user-dragged wrap width
/// (`EditControl.qml:1651-1723` `fixedWidthUndo`, `media_1797386132439_0bd4fa73.png`):
/// widening the right/left vertical pill handle pulls words onto earlier lines live without
/// changing `Font size`, while narrowing pushes words onto additional lines.
pub(super) fn wrap_caption_to_fixed_width<F>(
    text: &str,
    max_wrap_w: f32,
    mut measure_width: F,
) -> Vec<String>
where
    F: FnMut(&str) -> f32,
{
    let limit = max_wrap_w.max(12.0);
    let mut lines = Vec::new();
    for raw_para in text.lines() {
        let para = raw_para.trim();
        if para.is_empty() {
            continue;
        }
        let words: Vec<&str> = para.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let mut cur = String::new();
        for w in words {
            let candidate = if cur.is_empty() {
                w.to_owned()
            } else {
                format!("{cur} {w}")
            };
            if !cur.is_empty() && measure_width(&candidate) > limit {
                lines.push(std::mem::take(&mut cur));
                cur.push_str(w);
            } else {
                cur = candidate;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() && !text.trim().is_empty() {
        lines.push(text.trim().to_owned());
    }
    lines
}

/// Paints a single horizontally centered caption line matching CapCut 10.0 default Auto Captions
/// (`media_1797381214517_ff9a700b.jpg` + `videoeditor.dll` `border_width = 0.0`):
/// zero hard black stroke/outline, only a soft feathered diffuse shadow behind crisp single-pass
/// `#FFFFFF` geometric Medium glyphs (switching to SemiBold font when `Bold` is toggled on).
/// Supports arbitrary box rotation (`rotation_deg`) around `pivot_center` using `TextShape::with_angle`.
#[allow(clippy::too_many_arguments)]
fn layout_caption_line(
    painter: &egui::Painter,
    line: &str,
    font_id: &egui::FontId,
    color: Color32,
    italic: bool,
    char_spacing_px: f32,
) -> std::sync::Arc<egui::Galley> {
    if !italic && char_spacing_px.abs() < 0.01 {
        return painter.layout_no_wrap(line.to_owned(), font_id.clone(), color);
    }
    let mut job = egui::text::LayoutJob::default();
    job.append(
        line,
        0.0,
        egui::TextFormat {
            font_id: font_id.clone(),
            color,
            italics: italic,
            extra_letter_spacing: char_spacing_px,
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// Probes a font face's true visual vertical ink span (`"Hg"`, cap-top to descender-bottom) to
/// compute CapCut-parity `(norm_row_h, y_shift)` in unscaled `font_id.size` units.
///
/// Over 80% of CapCut's 9,500+ fonts (e.g. `DouyinSans.otf` with `hhea.lineGap = 1000`,
/// `CC-Manga.ttf` with `hhea.descent = -15116`, display fonts with `hhea=(2140,-3500,0)`) report
/// inflated `hhea` ascent/descent/lineGap metrics that cause `epaint`'s `row_height = ascent -
/// descent + line_gap` to leave huge dead vertical gaps or push glyphs outside the selection box.
/// Normalizing against actual `"Hg"` ink bounds matches CapCut's `AmazingEngine` / `BEF` tight
/// `1.00 * em` line box across every font while preserving natural optical ascent headroom and
/// expanding smoothly for genuinely tall calligraphic/script glyphs.
fn probe_caption_font_vertical_metrics(
    painter: &egui::Painter,
    font_id: &egui::FontId,
) -> (f32, f32) {
    let raster_em = font_id.size.max(1.0);
    let probe = painter.layout_no_wrap("Hg".to_owned(), font_id.clone(), Color32::WHITE);
    let mb = probe.mesh_bounds;
    if mb.min.y.is_finite() && mb.max.y.is_finite() && mb.max.y > mb.min.y {
        let ink_top = mb.min.y;
        let ink_bot = mb.max.y;
        let ink_h = (ink_bot - ink_top).max(1.0);
        let norm_h = raster_em.max(ink_h + raster_em * 0.08);
        let free_v = (norm_h - ink_h).max(0.0);
        let desired_top_lead = if ink_top >= 0.0 && ink_top <= raster_em * 0.22 {
            ink_top.clamp(free_v * 0.35, free_v.min(raster_em * 0.20))
        } else {
            free_v * 0.50
        };
        let y_shift = desired_top_lead - ink_top;
        (norm_h, y_shift)
    } else {
        (raster_em, 0.0)
    }
}

fn scale_and_normalize_caption_galley(
    galley: std::sync::Arc<egui::Galley>,
    scale: f32,
    norm_h_unscaled: f32,
    y_shift_unscaled: f32,
) -> std::sync::Arc<egui::Galley> {
    let target_h = (norm_h_unscaled * scale).max(1.0);
    let needs_scale = (scale - 1.0).abs() >= 1e-4;
    let needs_norm =
        y_shift_unscaled.abs() >= 0.05 || (galley.rect.height() - norm_h_unscaled).abs() >= 0.05;
    if !needs_scale && !needs_norm {
        return galley;
    }
    let transform_bounds = |r: Rect| {
        if r.min.x.is_finite() && r.max.x.is_finite() && r.min.y.is_finite() && r.max.y.is_finite()
        {
            Rect::from_min_max(
                Pos2::new(r.min.x * scale, (r.min.y + y_shift_unscaled) * scale),
                Pos2::new(r.max.x * scale, (r.max.y + y_shift_unscaled) * scale),
            )
        } else {
            r
        }
    };
    let mut scaled = (*galley).clone();
    scaled.rect = Rect::from_min_max(
        Pos2::new(scaled.rect.min.x * scale, 0.0),
        Pos2::new(scaled.rect.max.x * scale, target_h),
    );
    scaled.mesh_bounds = transform_bounds(scaled.mesh_bounds);
    for placed in &mut scaled.rows {
        placed.pos = Pos2::new(placed.pos.x * scale, placed.pos.y * scale);
        let row = std::sync::Arc::make_mut(&mut placed.row);
        row.size = Vec2::new(row.size.x * scale, target_h);
        row.visuals.mesh_bounds = transform_bounds(row.visuals.mesh_bounds);
        // Leave `v.uv` untouched in texel coordinates so epaint's Tessellator normalizes
        // against the final end-of-frame font atlas resolution.
        for v in &mut row.visuals.mesh.vertices {
            v.pos = Pos2::new(v.pos.x * scale, (v.pos.y + y_shift_unscaled) * scale);
        }
    }
    std::sync::Arc::new(scaled)
}

#[allow(clippy::too_many_arguments)]
fn layout_caption_line_scaled(
    painter: &egui::Painter,
    line: &str,
    font_id: &egui::FontId,
    gpu_scale: f32,
    color: Color32,
    italic: bool,
    char_spacing_px: f32,
) -> std::sync::Arc<egui::Galley> {
    let raster_spacing = if gpu_scale > 1e-4 {
        char_spacing_px / gpu_scale
    } else {
        char_spacing_px
    };
    let (norm_h_unscaled, y_shift_unscaled) = probe_caption_font_vertical_metrics(painter, font_id);
    let gal = layout_caption_line(painter, line, font_id, color, italic, raster_spacing);
    scale_and_normalize_caption_galley(gal, gpu_scale, norm_h_unscaled, y_shift_unscaled)
}

#[cfg(test)]
pub(super) fn layout_caption_line_scaled_for_test(
    painter: &egui::Painter,
    line: &str,
    font_id: &egui::FontId,
    gpu_scale: f32,
) -> std::sync::Arc<egui::Galley> {
    layout_caption_line_scaled(painter, line, font_id, gpu_scale, Color32::WHITE, false, 0.0)
}

#[allow(clippy::too_many_arguments)]
fn paint_centered_caption_line(
    painter: &egui::Painter,
    line: &str,
    font_id: &egui::FontId,
    gpu_scale: f32,
    center_x: f32,
    y: f32,
    pivot_center: Pos2,
    rotation_deg: f32,
    fill: Color32,
    underline: bool,
    italic: bool,
    char_spacing_px: f32,
    alignment: ::timeline::CaptionTextAlignment,
    box_left_x: f32,
    box_right_x: f32,
    style: &::timeline::CaptionStyle,
    opacity_mul: f32,
) -> Vec2 {
    let desired_px = font_id.size * gpu_scale.max(0.01);
    let fx_scale = (desired_px / 18.0).clamp(0.75, 4.5);
    let effect_plan = style
        .text_effect_asset_id
        .as_deref()
        .and_then(|eid| {
            super::text_effects_catalog_win::render_plan_for_effect_asset(
                eid,
                fx_scale,
                opacity_mul,
            )
        })
        .or_else(|| {
            style
                .text_effect_index
                .and_then(|idx| ::timeline::TEXT_EFFECT_PRESETS.get(idx))
                .map(|spec| {
                    super::text_effects_ui::text_effect_render_plan(spec, fx_scale, opacity_mul)
                })
        });
    let mod_alpha = |a: u8| -> u8 { ((a as f32) * opacity_mul).round().clamp(0.0, 255.0) as u8 };
    let eff_fill = effect_plan.as_ref().map_or_else(
        || Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), mod_alpha(fill.a())),
        |p| p.fill_color,
    );
    let fg_galley = layout_caption_line_scaled(
        painter,
        line,
        font_id,
        gpu_scale,
        eff_fill,
        italic,
        char_spacing_px,
    );
    let sz = fg_galley.size();
    let aligned_x = match alignment {
        ::timeline::CaptionTextAlignment::Left => box_left_x,
        ::timeline::CaptionTextAlignment::Right => (box_right_x - sz.x).max(box_left_x),
        _ => center_x - sz.x * 0.5,
    };
    let local_pos = Pos2::new(aligned_x.round(), y.round());

    let is_rot = rotation_deg.abs() >= 1e-4;
    let angle = rotation_deg.to_radians();
    let (s, c) = angle.sin_cos();
    let rot_pt = |p: Pos2| -> Pos2 {
        if !is_rot {
            return p;
        }
        let d = p - pivot_center;
        Pos2::new(
            pivot_center.x + d.x * c - d.y * s,
            pivot_center.y + d.x * s + d.y * c,
        )
    };
    if style.curve_enabled && style.curve_strength.abs() > 0.5 && !line.is_empty() {
        let arc = compute_curved_caption_arc_metrics(&[sz], sz.y, style.curve_strength);
        paint_curved_caption_lines(
            painter,
            &[line.to_owned()],
            1.0,
            false,
            font_id,
            gpu_scale,
            Pos2::new(center_x, y + sz.y * 0.5),
            pivot_center,
            rotation_deg,
            fill,
            underline,
            italic,
            char_spacing_px,
            alignment,
            sz.y,
            arc,
            style,
            opacity_mul,
        );
        return sz;
    }
    let draw_galley_at = |galley: std::sync::Arc<egui::Galley>, p: Pos2| {
        if !is_rot {
            painter.galley(p, galley, Color32::TRANSPARENT);
        } else {
            let shape = egui::epaint::TextShape::new(rot_pt(p), galley, Color32::TRANSPARENT)
                .with_angle(angle);
            painter.add(egui::Shape::Text(shape));
        }
    };

    if let Some(plan) = effect_plan.as_ref() {
        for pass in &plan.passes {
            let p_gal = layout_caption_line_scaled(
                painter,
                line,
                font_id,
                gpu_scale,
                pass.color,
                italic,
                char_spacing_px,
            );
            if pass.ring_radius > 0.05 {
                let r = pass.ring_radius;
                for (dx, dy) in [
                    (-r, 0.0),
                    (r, 0.0),
                    (0.0, -r),
                    (0.0, r),
                    (-r * 0.72, -r * 0.72),
                    (r * 0.72, -r * 0.72),
                    (-r * 0.72, r * 0.72),
                    (r * 0.72, r * 0.72),
                ] {
                    draw_galley_at(p_gal.clone(), local_pos + pass.offset + Vec2::new(dx, dy));
                }
            } else {
                draw_galley_at(p_gal, local_pos + pass.offset);
            }
        }
    }

    if style.shadow_enabled {
        // Blurry drop shadows (`shadow_blur > 0.5`) are rendered smoothly via CapCut's optical
        // separable Gaussian shadow pass (`paint_optical_caption_shadow`); crisp `Bluriness = 0%`
        // shadows draw a sharp single-pass offset glyph directly here.
        if style.shadow_blur <= 0.5 {
            let [sr, sg, sb, sa] = style.shadow_color_rgba;
            let sh_a =
                mod_alpha(((sa as f32) * (style.shadow_opacity / 100.0)).round().clamp(0.0, 255.0) as u8);
            let scale_f = (desired_px / 18.0).clamp(0.6, 3.2);
            let base_off = if style.shadow_distance <= 0.05 {
                Vec2::ZERO
            } else {
                let rad = style.shadow_angle_deg.to_radians();
                let dist = (style.shadow_distance * 0.24 * scale_f).clamp(0.5, 48.0);
                Vec2::new(rad.cos() * dist, -rad.sin() * dist)
            };
            let sh_gal = layout_caption_line_scaled(
                painter,
                line,
                font_id,
                gpu_scale,
                Color32::from_rgba_unmultiplied(sr, sg, sb, sh_a),
                italic,
                char_spacing_px,
            );
            draw_galley_at(sh_gal, local_pos + base_off);
        }
    } else if !style.glow_enabled && !style.background_enabled && style.bubble_style_index.is_none() && effect_plan.is_none() {
        let ambient = layout_caption_line_scaled(
            painter,
            line,
            font_id,
            gpu_scale,
            Color32::from_rgba_unmultiplied(0, 0, 0, mod_alpha(18)),
            italic,
            char_spacing_px,
        );
        let drop_near = layout_caption_line_scaled(
            painter,
            line,
            font_id,
            gpu_scale,
            Color32::from_rgba_unmultiplied(0, 0, 0, mod_alpha(44)),
            italic,
            char_spacing_px,
        );
        let drop_far = layout_caption_line_scaled(
            painter,
            line,
            font_id,
            gpu_scale,
            Color32::from_rgba_unmultiplied(0, 0, 0, mod_alpha(22)),
            italic,
            char_spacing_px,
        );
        for (dx, dy) in [(-1.4, -0.6), (1.4, -0.6), (-1.4, 1.4), (1.4, 1.4)] {
            draw_galley_at(ambient.clone(), local_pos + Vec2::new(dx, dy));
        }
        draw_galley_at(drop_near, local_pos + Vec2::new(0.0, 1.1));
        draw_galley_at(drop_far, local_pos + Vec2::new(0.0, 2.2));
    }

    if style.stroke_enabled && style.stroke_thickness > 0.1 {
        let [kr, kg, kb, ka] = style.stroke_color_rgba;
        let st_col = Color32::from_rgba_unmultiplied(kr, kg, kb, mod_alpha(ka));
        let st_gal = layout_caption_line_scaled(
            painter,
            line,
            font_id,
            gpu_scale,
            st_col,
            italic,
            char_spacing_px,
        );
        let t = (style.stroke_thickness * 0.062 * (desired_px / 18.0).clamp(0.7, 3.2)).clamp(0.8, 7.0);
        // 16-angle outer ring (plus 8-angle inner fill ring for thick strokes) eliminates corner notches.
        for k in 0..16 {
            let theta = (k as f32) * (std::f32::consts::TAU / 16.0);
            let (sy, cx) = theta.sin_cos();
            draw_galley_at(st_gal.clone(), local_pos + Vec2::new(cx * t, sy * t));
        }
        if t > 2.0 {
            let inner = t * 0.52;
            for k in 0..8 {
                let theta = (k as f32) * (std::f32::consts::TAU / 8.0);
                let (sy, cx) = theta.sin_cos();
                draw_galley_at(st_gal.clone(), local_pos + Vec2::new(cx * inner, sy * inner));
            }
        }
    }

    draw_galley_at(fg_galley.clone(), local_pos);
    // Synthetic bold fallback when `Bold` is enabled on a single-weight font face that lacks
    // a dedicated bold TTF (e.g. single-file CapCut display fonts).
    if style.bold
        && resolve_caption_font_family(&style.font_family, true)
            == resolve_caption_font_family(&style.font_family, false)
    {
        let embolden_dx = (desired_px * 0.028).clamp(0.55, 2.4);
        draw_galley_at(fg_galley, local_pos + Vec2::new(embolden_dx, 0.0));
    }
    if let Some(plan) = effect_plan.as_ref() {
        let local_center = Pos2::new(local_pos.x + sz.x * 0.5, local_pos.y + sz.y * 0.5);
        let half_w = (sz.x * 0.48).max(8.0);
        let half_h = (sz.y * 0.42).max(6.0);
        for orn in &plan.ornaments {
            let pt = rot_pt(
                local_center + Vec2::new(orn.norm_offset.x * half_w, orn.norm_offset.y * half_h),
            );
            if orn.is_star {
                super::text_effects_ui::paint_diamond_sparkle(painter, pt, orn.size, orn.color);
            } else {
                painter.circle_filled(pt, orn.size, orn.color);
            }
        }
    }
    if underline {
        let ul_thickness = (desired_px * 0.065).max(1.2);
        let uy = local_pos.y + sz.y - (desired_px * 0.08).max(1.5);
        painter.line_segment(
            [
                rot_pt(Pos2::new(local_pos.x, uy)),
                rot_pt(Pos2::new(local_pos.x + sz.x, uy)),
            ],
            Stroke::new(ul_thickness, eff_fill),
        );
    }
    sz
}

/// Exact circular-arc layout metrics for CapCut 10.0 `Curve` (`-360°..=360°`, default `+72°`).
#[derive(Debug, Clone, Copy)]
pub(super) struct CurvedCaptionArcMetrics {
    pub radius: f32,
    pub sweep_rad: f32,
    pub max_line_w: f32,
    pub content_w: f32,
    pub content_h: f32,
    pub aabb_cx: f32,
    pub aabb_cy: f32,
}

/// Computes the exact tight bounding box & circle radius for CapCut 10.0 circular `Curve` text
/// spanning `curve_deg` (`-360°..=360°`, default `+72°`, positive = arch upward, negative = U smile).
pub(super) fn compute_curved_caption_arc_metrics(
    line_sizes: &[Vec2],
    line_pitch: f32,
    curve_deg: f32,
) -> CurvedCaptionArcMetrics {
    let sweep_rad = curve_deg.clamp(-360.0, 360.0).to_radians();
    let abs_sweep = sweep_rad.abs().max(0.008);
    let sign = if sweep_rad >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let max_line_w = line_sizes
        .iter()
        .map(|s| s.x)
        .fold(0.0_f32, f32::max)
        .max(24.0);
    let base_h = line_sizes.first().map_or(18.0, |s| s.y).max(10.0);
    let radius = (max_line_w / abs_sweep).max(base_h * 0.75);

    let mid_idx = (line_sizes.len().saturating_sub(1) as f32) * 0.5;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    let mut include_polar = |r: f32, theta: f32| {
        let x = sign * r * theta.sin();
        let y = -sign * r * theta.cos();
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    };

    for (idx, sz) in line_sizes.iter().enumerate() {
        let w_i = sz.x.max(4.0);
        let h_i = sz.y.max(10.0);
        let line_off = ((idx as f32) - mid_idx) * line_pitch;
        let r_i = (radius - sign * line_off).max(h_i * 0.60);
        let r_in = (r_i - h_i * 0.5).max(2.0);
        let r_out = r_i + h_i * 0.5;
        let half_theta = (w_i * 0.5) / radius;
        const STEPS: usize = 48;
        for step in 0..=STEPS {
            let t = (step as f32) / (STEPS as f32);
            let theta = sign * (-half_theta + t * 2.0 * half_theta);
            include_polar(r_in, theta);
            include_polar(r_out, theta);
        }
        // Include exact cardinal extrema (`0`, `±π/2`, `±π`) whenever inside `[-half_theta, +half_theta]`.
        for card in [
            -std::f32::consts::PI,
            -std::f32::consts::FRAC_PI_2,
            0.0,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ] {
            if card.abs() <= half_theta {
                include_polar(r_in, card);
                include_polar(r_out, card);
            }
        }
    }

    if !min_x.is_finite() || !max_x.is_finite() {
        return CurvedCaptionArcMetrics {
            radius,
            sweep_rad,
            max_line_w,
            content_w: max_line_w,
            content_h: base_h,
            aabb_cx: 0.0,
            aabb_cy: -sign * radius,
        };
    }

    CurvedCaptionArcMetrics {
        radius,
        sweep_rad,
        max_line_w,
        content_w: (max_x - min_x).max(24.0),
        content_h: (max_y - min_y).max(base_h),
        aabb_cx: (min_x + max_x) * 0.5,
        aabb_cy: (min_y + max_y) * 0.5,
    }
}

/// Paints CapCut 10.0 circularly curved text lines (`-360°..=360°`, default `+72°`) centered
/// inside `block_center`, supporting multi-line concentric arcs, alignment, rotation, Stroke,
/// Shadow, Text Effects, and Underline (`a3a8b1d6.png` & `07611d14.png`).
#[allow(clippy::too_many_arguments)]
fn paint_curved_caption_lines(
    painter: &egui::Painter,
    lines: &[String],
    visible_char_frac: f32,
    show_typewriter_cursor: bool,
    font_id: &egui::FontId,
    gpu_scale: f32,
    block_center: Pos2,
    pivot_center: Pos2,
    rotation_deg: f32,
    fill: Color32,
    underline: bool,
    italic: bool,
    char_spacing_px: f32,
    alignment: ::timeline::CaptionTextAlignment,
    line_pitch: f32,
    arc: CurvedCaptionArcMetrics,
    style: &::timeline::CaptionStyle,
    opacity_mul: f32,
) {
    let desired_px = font_id.size * gpu_scale.max(0.01);
    let fx_scale = (desired_px / 18.0).clamp(0.75, 4.5);
    let effect_plan = style
        .text_effect_asset_id
        .as_deref()
        .and_then(|eid| {
            super::text_effects_catalog_win::render_plan_for_effect_asset(
                eid,
                fx_scale,
                opacity_mul,
            )
        })
        .or_else(|| {
            style
                .text_effect_index
                .and_then(|idx| ::timeline::TEXT_EFFECT_PRESETS.get(idx))
                .map(|spec| {
                    super::text_effects_ui::text_effect_render_plan(spec, fx_scale, opacity_mul)
                })
        });
    let mod_alpha = |a: u8| -> u8 { ((a as f32) * opacity_mul).round().clamp(0.0, 255.0) as u8 };
    let eff_fill = effect_plan.as_ref().map_or_else(
        || Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), mod_alpha(fill.a())),
        |p| p.fill_color,
    );

    let sign = if arc.sweep_rad >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let base_angle = rotation_deg.to_radians();
    let (bs, bc) = base_angle.sin_cos();
    let mid_idx = (lines.len().saturating_sub(1) as f32) * 0.5;

    let scale_f = (desired_px / 18.0).clamp(0.6, 3.2);
    let shadow_off = if style.shadow_enabled && style.shadow_distance > 0.05 {
        let rad = style.shadow_angle_deg.to_radians();
        let dist = (style.shadow_distance * 0.24 * scale_f).clamp(0.5, 48.0);
        let ox = rad.cos() * dist;
        let oy = -rad.sin() * dist;
        Vec2::new(ox * bc - oy * bs, ox * bs + oy * bc)
    } else {
        Vec2::ZERO
    };
    let stroke_r = if style.stroke_enabled && style.stroke_thickness > 0.5 {
        (style.stroke_thickness / 100.0 * desired_px * 0.14).clamp(1.0, 14.0)
    } else {
        0.0
    };

    for (idx, line) in lines.iter().enumerate() {
        let is_last = idx + 1 == lines.len();
        let revealed = ::timeline::slice_chars_by_fraction(
            line,
            visible_char_frac,
            show_typewriter_cursor && is_last,
        );
        let full_chars: Vec<char> = line.chars().collect();
        let rev_chars: Vec<char> = revealed.chars().collect();
        if rev_chars.is_empty() {
            continue;
        }

        // Measure per-character widths on the full line so typewriter reveal never shifts letters.
        let mut char_widths = Vec::with_capacity(full_chars.len().max(rev_chars.len()));
        let mut line_h = desired_px;
        for &ch in &full_chars {
            let mut sbuf = [0u8; 4];
            let gs = ch.encode_utf8(&mut sbuf);
            let gal = layout_caption_line_scaled(painter, gs, font_id, gpu_scale, eff_fill, italic, 0.0);
            char_widths.push(gal.size().x.max(2.0));
            line_h = gal.size().y.max(8.0);
        }
        let actual_line_w: f32 = char_widths.iter().sum::<f32>()
            + char_spacing_px * (full_chars.len().saturating_sub(1) as f32);
        let line_align_x = match alignment {
            ::timeline::CaptionTextAlignment::Left => -(arc.max_line_w - actual_line_w).max(0.0) * 0.5,
            ::timeline::CaptionTextAlignment::Right => (arc.max_line_w - actual_line_w).max(0.0) * 0.5,
            _ => 0.0,
        };
        let line_off = ((idx as f32) - mid_idx) * line_pitch;
        let r_i = (arc.radius - sign * line_off).max(line_h * 0.60);

        let mut adv_x = 0.0_f32;
        for (ci, &ch) in rev_chars.iter().enumerate() {
            let mut sbuf = [0u8; 4];
            let gs = ch.encode_utf8(&mut sbuf);
            let cgal = layout_caption_line_scaled(painter, gs, font_id, gpu_scale, eff_fill, italic, 0.0);
            let gw = char_widths.get(ci).copied().unwrap_or_else(|| cgal.size().x.max(2.0));
            let gh = cgal.size().y.max(8.0);

            let s = line_align_x + (adv_x + gw * 0.5) - actual_line_w * 0.5;
            let theta = sign * (s / arc.radius);
            let cx_arc = sign * r_i * theta.sin();
            let cy_arc = -sign * r_i * theta.cos();
            let local_center = Pos2::new(
                block_center.x + (cx_arc - arc.aabb_cx),
                block_center.y + (cy_arc - arc.aabb_cy),
            );
            let d = local_center - pivot_center;
            let rot_center = Pos2::new(
                pivot_center.x + d.x * bc - d.y * bs,
                pivot_center.y + d.x * bs + d.y * bc,
            );
            let total_ang = base_angle + theta;
            let (ta_s, ta_c) = total_ang.sin_cos();
            let top_left = Pos2::new(
                rot_center.x - (gw * 0.5) * ta_c + (gh * 0.5) * ta_s,
                rot_center.y - (gw * 0.5) * ta_s - (gh * 0.5) * ta_c,
            );

            if style.shadow_enabled {
                let [sr, sg, sb, sa] = style.shadow_color_rgba;
                let sh_a = mod_alpha(
                    ((sa as f32) * (style.shadow_opacity / 100.0)).round().clamp(0.0, 255.0) as u8,
                );
                let sh_col = Color32::from_rgba_unmultiplied(sr, sg, sb, sh_a);
                let sh_gal = layout_caption_line_scaled(painter, gs, font_id, gpu_scale, sh_col, italic, 0.0);
                let sh_shape =
                    egui::epaint::TextShape::new(top_left + shadow_off, sh_gal, Color32::TRANSPARENT)
                        .with_angle(total_ang);
                painter.add(egui::Shape::Text(sh_shape));
            }
            if stroke_r > 0.05 {
                let [kr, kg, kb, ka] = style.stroke_color_rgba;
                let st_col = Color32::from_rgba_unmultiplied(kr, kg, kb, mod_alpha(ka));
                let st_gal = layout_caption_line_scaled(painter, gs, font_id, gpu_scale, st_col, italic, 0.0);
                for k in 0..8 {
                    let a = (k as f32) * (std::f32::consts::TAU / 8.0);
                    let off = Vec2::new(a.cos() * stroke_r, a.sin() * stroke_r);
                    let st_shape =
                        egui::epaint::TextShape::new(top_left + off, st_gal.clone(), Color32::TRANSPARENT)
                            .with_angle(total_ang);
                    painter.add(egui::Shape::Text(st_shape));
                }
            }
            if let Some(plan) = effect_plan.as_ref() {
                for pass in plan.passes.iter().take(2) {
                    let pgal = layout_caption_line_scaled(
                        painter,
                        gs,
                        font_id,
                        gpu_scale,
                        pass.color,
                        italic,
                        0.0,
                    );
                    let off = pass.offset
                        + if pass.ring_radius > 0.05 {
                            Vec2::new(pass.ring_radius * 0.55, pass.ring_radius * 0.55)
                        } else {
                            Vec2::ZERO
                        };
                    let pass_shape =
                        egui::epaint::TextShape::new(top_left + off, pgal, Color32::TRANSPARENT)
                            .with_angle(total_ang);
                    painter.add(egui::Shape::Text(pass_shape));
                }
            }
            let shape = egui::epaint::TextShape::new(top_left, cgal, Color32::TRANSPARENT)
                .with_angle(total_ang);
            painter.add(egui::Shape::Text(shape));

            if underline {
                let ul_y = gh * 0.36;
                let p0 = Pos2::new(
                    rot_center.x - (gw * 0.52) * ta_c - ul_y * ta_s,
                    rot_center.y - (gw * 0.52) * ta_s + ul_y * ta_c,
                );
                let p1 = Pos2::new(
                    rot_center.x + (gw * 0.52) * ta_c - ul_y * ta_s,
                    rot_center.y + (gw * 0.52) * ta_s + ul_y * ta_c,
                );
                painter.line_segment([p0, p1], Stroke::new((desired_px * 0.065).max(1.2), eff_fill));
            }
            adv_x += gw + char_spacing_px;
        }
    }
}

/// Resolves CapCut 10.0's Caption Inspector `Font` family (`System` -> geometric Medium sans
/// matching CapCut `Resources/Font/SystemFont/en.ttf` `Metropolis Medium`, upgraded to SemiBold
/// when `Bold` is enabled).
#[must_use]
pub(super) fn resolve_caption_font_family(font_family: &str, bold: bool) -> egui::FontFamily {
    match font_family {
        "Segoe UI" => {
            if bold {
                egui::FontFamily::Name(crate::app::BRAND_FONT_FAMILY.into())
            } else {
                egui::FontFamily::Proportional
            }
        }
        "Consolas" => egui::FontFamily::Monospace,
        "System" => {
            if bold {
                egui::FontFamily::Name(crate::app::HERO_FONT_FAMILY.into())
            } else {
                egui::FontFamily::Name(crate::app::CAPTION_SYSTEM_FONT_FAMILY.into())
            }
        }
        other => {
            if let Some(fam) = super::font_catalog::resolve_loaded_egui_font_family(other, bold) {
                fam
            } else if bold {
                egui::FontFamily::Name(crate::app::HERO_FONT_FAMILY.into())
            } else {
                egui::FontFamily::Name(crate::app::CAPTION_SYSTEM_FONT_FAMILY.into())
            }
        }
    }
}

/// Computes CapCut 10.0's exact pixel font size, tight line pitch, and default vertical center
/// fraction (`media_1797381214517_ff9a700b.jpg`: `cap_h ≈ 10-11px`, `line_pitch = 16px` = `3.21%`
/// of `498px` portrait height, 2-line center at `y = 0.768`).
#[must_use]
pub(super) fn caption_overlay_metrics(frame_rect: Rect, style_font_size: f32) -> (f32, f32, f32) {
    let is_portrait = frame_rect.width() < frame_rect.height();
    let clamped_size = style_font_size.clamp(4.0, 400.0);
    let base_px = if is_portrait {
        (frame_rect.height() * 0.00295 * clamped_size).clamp(10.0, 220.0)
    } else {
        (frame_rect.height() * 0.0040 * clamped_size).clamp(11.0, 220.0)
    };
    let line_pitch = (base_px * 1.10).round().max(10.0);
    let default_y_frac = if is_portrait { 0.768 } else { 0.845 };
    (base_px, line_pitch, default_y_frac)
}

/// Resolved per-caption/text layout and rotated `EditControl.qml` handle geometry on the Player canvas.
pub(super) struct CaptionPlayerBoxLayout {
    pub(super) clip_id: u64,
    pub(super) clip_start_secs: f64,
    pub(super) is_text_overlay: bool,
    pub(super) primary_lines: Vec<String>,
    pub(super) vertical_columns: Vec<Vec<String>>,
    pub(super) vertical_col_widths: Vec<f32>,
    pub(super) vertical_col_heights: Vec<f32>,
    pub(super) vertical_glyph_pitch: f32,
    pub(super) vertical_col_gap: f32,
    bi_lines: Vec<String>,
    pub(super) font_id: egui::FontId,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) desired_font_px: f32,
    pub(super) font_gpu_scale: f32,
    bi_font_id: egui::FontId,
    bi_gpu_scale: f32,
    pub(super) line_pitch: f32,
    bi_pitch: f32,
    bi_gap: f32,
    side_pad: f32,
    top_pad: f32,
    scale: f32,
    pos_offset_norm: [f32; 2],
    pub(super) default_y_frac: f32,
    pub(super) underline: bool,
    pub(super) italic: bool,
    pub(super) char_spacing_px: f32,
    pub(super) style: ::timeline::CaptionStyle,
    pub(super) anim_frame: ::timeline::TextAnimationFrame,
    pub(super) draw_rect: Rect,
    pub(super) geom: PlayerEditControlGeometry,
    pub(super) left_pill_center: Pos2,
    pub(super) right_pill_center: Pos2,
    pub(super) curved_arc: Option<CurvedCaptionArcMetrics>,
}

#[cfg(test)]
impl CaptionPlayerBoxLayout {
    pub(super) fn top_pad_for_test(&self) -> f32 {
        self.top_pad
    }
}

/// Computes exact screen-space text wrap lines, bounding rect, and CapCut 10.0 `EditControl.qml`
/// handle positions (top-left `×`, 3 corner dots, left/right `4×12` wrap-width pills, bottom
/// rotate handle) for every active visible caption/text clip at `playhead_secs`.
pub(super) fn resolve_active_caption_box_layouts(
    painter: &egui::Painter,
    frame_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
) -> Vec<CaptionPlayerBoxLayout> {
    resolve_active_caption_box_layouts_with_preview(painter, frame_rect, playhead_secs, state, None)
}

/// Same as [`resolve_active_caption_box_layouts`], with optional live CapCut `Font` picker
/// hover preview (`VEFontSpinComboBoxItemView.qml` `itemHoverd()`) applied transiently to the
/// selected text/caption without mutating workspace state.
pub(super) fn resolve_active_caption_box_layouts_with_preview(
    painter: &egui::Painter,
    frame_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
    hovered_preview_font: Option<&str>,
) -> Vec<CaptionPlayerBoxLayout> {
    let active: Vec<::timeline::CaptionClip> = state
        .active_captions_at(playhead_secs)
        .into_iter()
        .cloned()
        .collect();
    if active.is_empty() || !frame_rect.is_positive() {
        return Vec::new();
    }
    let fallback_style = &state.caption_style;
    let is_portrait = frame_rect.width() < frame_rect.height();

    let mut out = Vec::with_capacity(active.len());
    let mut stacked_auto_y: Option<f32> = None;

    for clip in active {
        let mut style = clip.effective_style(fallback_style).clone();
        let is_text_overlay = clip.is_text_overlay();
        if let Some(preview_font) = hovered_preview_font {
            let apply_preview = if is_text_overlay {
                state.selected_caption_clip_id == Some(clip.id)
                    || state.selected_caption_clip_ids.contains(&clip.id)
            } else {
                !state
                    .selected_text_clip()
                    .is_some_and(|t| t.is_text_overlay())
            };
            if apply_preview {
                style.font_family = preview_font.to_owned();
            }
        }
        let style = &style;
        let (raw_base_px, _, cap_y_frac) = caption_overlay_metrics(frame_rect, style.font_size);
        let default_y_frac = if is_text_overlay { 0.50 } else { cap_y_frac };
        super::font_catalog::ensure_caption_font_loaded(
            painter.ctx(),
            &style.font_family,
            style.bold,
        );
        let family = resolve_caption_font_family(&style.font_family, style.bold);

        let anim_frame = ::timeline::evaluate_text_animation(
            clip.start_secs,
            clip.end_secs,
            playhead_secs,
            style,
        );
        let (track_off, track_scale) =
            ::timeline::evaluate_text_motion_tracking(style, playhead_secs);
        let scale = (clip.effective_scale(style) * anim_frame.scale_mul * track_scale)
            .clamp(::timeline::CAPTION_SCALE_MIN * 0.4, ::timeline::CAPTION_SCALE_MAX * 1.6);
        let base_pos = clip.effective_pos_offset(style);
        let pos_offset_norm = [
            base_pos[0] + anim_frame.offset_norm[0] + track_off[0],
            base_pos[1] + anim_frame.offset_norm[1] + track_off[1],
        ];
        let fixed_width_norm = clip.effective_fixed_width_norm(style);
        let rotation_deg = clip.effective_rotation_deg(style) + anim_frame.rotation_delta_deg;

        let desired_base_px = if is_text_overlay {
            ::timeline::text_overlay_em_px(
                frame_rect.width(),
                frame_rect.height(),
                style.font_size,
                scale,
            )
        } else {
            (raw_base_px * scale).clamp(6.0, 260.0)
        };
        let (raster_px, font_gpu_scale) = ::timeline::quantize_text_raster_px(desired_base_px);
        let char_spacing_px = ::timeline::text_char_spacing_px(
            style.char_spacing,
            desired_base_px,
            scale,
            is_text_overlay,
        );
        let line_pitch = ::timeline::text_line_pitch_px(
            style.line_spacing,
            desired_base_px,
            scale,
            is_text_overlay,
        );
        let bi_desired_px = if is_text_overlay {
            (desired_base_px * 0.84).max(5.5)
        } else {
            (desired_base_px * 0.84).clamp(5.5, 220.0)
        };
        let (bi_raster_px, bi_gpu_scale) = ::timeline::quantize_text_raster_px(bi_desired_px);
        let bi_pitch = (bi_desired_px * 1.12).round().max(5.5);
        let font_id = egui::FontId::new(raster_px, family.clone());
        let bi_font_id = egui::FontId::new(bi_raster_px, family);

        let display_primary = style.transform_text(&clip.text);
        let vertical_glyph_pitch = (desired_base_px * 1.04 + char_spacing_px)
            .max(desired_base_px * 0.55)
            .round()
            .max(6.0);
        let vertical_col_gap = (desired_base_px * 0.30
            + (style.line_spacing.clamp(
                ::timeline::TEXT_LINE_SPACING_MIN as f32,
                ::timeline::TEXT_LINE_SPACING_MAX as f32,
            ) / 20.0)
                * desired_base_px
                * 0.50)
            .max(2.0)
            .round();
        let mut vertical_columns: Vec<Vec<String>> = Vec::new();
        let mut vertical_col_widths: Vec<f32> = Vec::new();
        let mut vertical_col_heights: Vec<f32> = Vec::new();

        let (primary_lines, explicit_inner_w) = if style.alignment.is_vertical() {
            // CapCut `Typesetting.Vertical`: each `\n` line is one vertical column arranged side-by-side
            // and aligned Top (`VerticalLeft`), Center (`VerticalCenter`), or Bottom (`VerticalRight`).
            vertical_columns = ::timeline::split_vertical_text_columns(&display_primary);
            for col in &vertical_columns {
                let mut col_w = (desired_base_px * 0.65).max(8.0);
                let mut first_h = desired_base_px;
                for (gi, g) in col.iter().enumerate() {
                    let gsz = layout_caption_line_scaled(
                        painter,
                        g,
                        &font_id,
                        font_gpu_scale,
                        Color32::WHITE,
                        style.italic,
                        0.0,
                    )
                    .size();
                    col_w = col_w.max(gsz.x);
                    if gi == 0 {
                        first_h = gsz.y.max(desired_base_px * 0.8);
                    }
                }
                let col_h = if col.is_empty() {
                    desired_base_px
                } else {
                    first_h + vertical_glyph_pitch * (col.len().saturating_sub(1) as f32)
                };
                vertical_col_widths.push(col_w.round());
                vertical_col_heights.push(col_h.round());
            }
            let flat_lines: Vec<String> = vertical_columns.iter().flatten().cloned().collect();
            let lines = if flat_lines.is_empty() {
                vec![String::new()]
            } else {
                flat_lines
            };
            (lines, None)
        } else if let Some(fw_norm) = fixed_width_norm {
            let inner_w = (fw_norm * frame_rect.width() * scale).max(22.0);
            let lines = wrap_caption_to_fixed_width(&display_primary, inner_w, |s| {
                layout_caption_line_scaled(
                    painter,
                    s,
                    &font_id,
                    font_gpu_scale,
                    Color32::WHITE,
                    style.italic,
                    char_spacing_px,
                )
                .size()
                .x
            });
            (lines, Some(inner_w))
        } else if is_text_overlay {
            // CapCut 10.0 Text overlays never auto-wrap unless the user explicitly drags
            // a left/right wrap-width pill (`fixed_width_norm.is_some()`): split strictly
            // on explicit `\n` newlines so single-line text expands smoothly past frame edges.
            let lines: Vec<String> = display_primary.split('\n').map(str::to_owned).collect();
            let lines = if lines.is_empty() {
                vec![String::new()]
            } else {
                lines
            };
            (lines, None)
        } else {
            let auto_w = (frame_rect.width() * if is_portrait { 0.80 } else { 0.82 } * scale)
                .max(60.0 * scale);
            let lines = split_caption_balanced_lines(&display_primary, auto_w, |s| {
                layout_caption_line_scaled(
                    painter,
                    s,
                    &font_id,
                    font_gpu_scale,
                    Color32::WHITE,
                    style.italic,
                    char_spacing_px,
                )
                .size()
                .x
            });
            (lines, None)
        };
        let primary_metrics: Vec<Vec2> = primary_lines
            .iter()
            .map(|l| {
                layout_caption_line_scaled(
                    painter,
                    l,
                    &font_id,
                    font_gpu_scale,
                    Color32::WHITE,
                    style.italic,
                    char_spacing_px,
                )
                .size()
            })
            .collect();

        let bi_lines: Vec<String> = clip
            .bilingual_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let txt = style.transform_text(s);
                if let Some(inner_w) = explicit_inner_w {
                    wrap_caption_to_fixed_width(&txt, inner_w, |seg| {
                        layout_caption_line_scaled(
                            painter,
                            seg,
                            &bi_font_id,
                            bi_gpu_scale,
                            Color32::WHITE,
                            style.italic,
                            char_spacing_px * 0.84,
                        )
                        .size()
                        .x
                    })
                } else if is_text_overlay {
                    let lines: Vec<String> = txt.split('\n').map(str::to_owned).collect();
                    if lines.is_empty() {
                        vec![String::new()]
                    } else {
                        lines
                    }
                } else {
                    let auto_w =
                        (frame_rect.width() * if is_portrait { 0.80 } else { 0.82 } * scale)
                            .max(60.0 * scale);
                    split_caption_balanced_lines(&txt, auto_w, |seg| {
                        layout_caption_line_scaled(
                            painter,
                            seg,
                            &bi_font_id,
                            bi_gpu_scale,
                            Color32::WHITE,
                            style.italic,
                            char_spacing_px * 0.84,
                        )
                        .size()
                        .x
                    })
                }
            })
            .unwrap_or_default();
        let bi_metrics: Vec<Vec2> = bi_lines
            .iter()
            .map(|l| {
                layout_caption_line_scaled(
                    painter,
                    l,
                    &bi_font_id,
                    bi_gpu_scale,
                    Color32::WHITE,
                    style.italic,
                    char_spacing_px * 0.84,
                )
                .size()
            })
            .collect();

        let curved_arc = if vertical_columns.is_empty()
            && style.curve_enabled
            && style.curve_strength.abs() > 0.5
            && !primary_metrics.is_empty()
        {
            Some(compute_curved_caption_arc_metrics(
                &primary_metrics,
                line_pitch,
                style.curve_strength,
            ))
        } else {
            None
        };
        let (p_w, p_h, p_first_h) = if !vertical_columns.is_empty() {
            let cols_w: f32 = vertical_col_widths.iter().sum::<f32>()
                + vertical_col_gap * (vertical_col_widths.len().saturating_sub(1) as f32);
            let cols_h = vertical_col_heights.iter().copied().fold(0.0_f32, f32::max);
            (cols_w, cols_h, desired_base_px)
        } else if let Some(arc) = curved_arc {
            let first_h = primary_metrics.first().map_or(desired_base_px, |s| s.y);
            (arc.content_w, arc.content_h, first_h)
        } else {
            let pw = primary_metrics.iter().map(|s| s.x).fold(0.0_f32, f32::max);
            let first_h = primary_metrics.first().map_or(desired_base_px, |s| s.y);
            let ph = if primary_metrics.is_empty() {
                0.0
            } else {
                first_h + line_pitch * primary_metrics.len().saturating_sub(1) as f32
            };
            (pw, ph, first_h)
        };
        let b_w = bi_metrics.iter().map(|s| s.x).fold(0.0_f32, f32::max);
        let b_first_h = bi_metrics.first().map_or(bi_desired_px, |s| s.y);
        let b_h = if bi_metrics.is_empty() {
            0.0
        } else {
            b_first_h + bi_pitch * bi_metrics.len().saturating_sub(1) as f32
        };
        let bi_gap = if bi_lines.is_empty() { 0.0 } else { 3.0 * scale };
        let content_w = explicit_inner_w
            .map_or(p_w.max(b_w), |iw| iw.max(p_w).max(b_w))
            .max(24.0);
        let content_h = (p_h + bi_gap + b_h).max(14.0);

        let live_bubble_asset = style.bubble_asset_id.as_deref().and_then(|eid| {
            super::bubble_catalog_win::with_bubble_texture_cache(painter.ctx(), |cache| {
                cache.get_or_load_player_asset(painter.ctx(), eid)
            })
        });
        let has_bubble = live_bubble_asset.is_some()
            || style
                .bubble_style_index
                .and_then(|i| ::timeline::TEXT_BUBBLE_PRESETS.get(i))
                .is_some();
        let (pad_x, pad_y) = if is_text_overlay {
            let (px, raw_py) =
                ::timeline::text_overlay_box_padding(desired_base_px, has_bubble, scale);
            // CapCut's `SystemFont/en.ttf` (`Metropolis Medium`) has `asc - desc = 1.00 * em`.
            // When falling back to fonts with taller vertical metrics (e.g. `Inter-Medium` `1.21 * em`),
            // absorb the extra metric lead so 1-line (`45px`), 2-line (`79px`), and 8-line (`283px`)
            // selection boxes match CapCut identically on every host.
            let py = if !has_bubble && vertical_columns.is_empty() && bi_lines.is_empty() {
                let excess_metric_h = (p_first_h - desired_base_px).max(0.0);
                (raw_py - excess_metric_h).max((desired_base_px * 0.14).clamp(4.0, 40.0))
            } else {
                raw_py
            };
            (px, py)
        } else if has_bubble {
            (26.0 * scale, 18.0 * scale)
        } else {
            (14.0, 8.0)
        };
        let mut side_pad = (pad_x * 0.5).round();
        let mut top_pad = (pad_y * 0.5).round();
        let mut box_w = content_w + pad_x;
        let mut box_h = content_h + pad_y;
        let center_x = frame_rect.center().x + pos_offset_norm[0] * frame_rect.width();
        let raw_center_y =
            frame_rect.min.y + frame_rect.height() * default_y_frac + pos_offset_norm[1] * frame_rect.height();
        let center_y = if !is_text_overlay && clip.pos_offset_norm.is_none() {
            if let Some(prev_top) = stacked_auto_y {
                prev_top - box_h * 0.5 - 8.0
            } else {
                raw_center_y
            }
        } else {
            raw_center_y
        };
        if !is_text_overlay && clip.pos_offset_norm.is_none() {
            stacked_auto_y = Some(center_y - box_h * 0.5);
        }

        let draw_rect = if let Some(ref asset) = live_bubble_asset {
            let (outer, text_center) =
                asset.compute_outer_rect(content_w, content_h, Pos2::new(center_x.round(), center_y.round()));
            box_w = outer.width();
            box_h = outer.height();
            side_pad = ((box_w - content_w) * 0.5).max(4.0).round();
            top_pad = ((text_center.y - content_h * 0.5) - outer.min.y)
                .clamp(4.0, (box_h - content_h).max(4.0))
                .round();
            outer
        } else {
            Rect::from_center_size(
                Pos2::new(center_x.round(), center_y.round()),
                Vec2::new(box_w.round(), box_h.round()),
            )
        };
        let geom = compute_player_edit_geometry(draw_rect, rotation_deg);
        let left_pill_center = Pos2::new((geom.lt.x + geom.lb.x) * 0.5, (geom.lt.y + geom.lb.y) * 0.5);
        let right_pill_center = Pos2::new((geom.rt.x + geom.rb.x) * 0.5, (geom.rt.y + geom.rb.y) * 0.5);

        out.push(CaptionPlayerBoxLayout {
            clip_id: clip.id,
            clip_start_secs: clip.start_secs,
            is_text_overlay,
            primary_lines,
            vertical_columns,
            vertical_col_widths,
            vertical_col_heights,
            vertical_glyph_pitch,
            vertical_col_gap,
            bi_lines,
            font_id,
            desired_font_px: desired_base_px,
            font_gpu_scale,
            bi_font_id,
            bi_gpu_scale,
            line_pitch,
            bi_pitch,
            bi_gap,
            side_pad,
            top_pad,
            scale,
            pos_offset_norm,
            default_y_frac,
            underline: style.underline,
            italic: style.italic,
            char_spacing_px,
            style: style.clone(),
            anim_frame,
            draw_rect,
            geom,
            left_pill_center,
            right_pill_center,
            curved_arc,
        });
    }
    out
}

/// Runs CapCut 10.0 `EditControl.qml` Player interaction for active caption clips BEFORE video
/// clips (captions sit above video tracks in Z-order):
/// - Body drag-to-reposition with `5px` cyan magnetic snap (`lineL/R/T/B/V/H`).
/// - Top-left `16×16` `×` close button to delete the selected caption clip.
/// - 3 corner scale dots (`dotRT`/`dotLB`/`dotRB`) for uniform text scaling (`sizeUndo`).
/// - Left & right `4×12` vertical white pill handles (`leftHandle`/`rightHandle`) for live
///   text-box wrap-width reflow (`fixedWidthUndo`, opposite edge anchored or `Alt` symmetric).
/// - Bottom-center `16×16` rotate button (`rotationBtn`) with `4°` snap every `90°`.
///
/// Returns `(consumed_pointer, hovered_resize_handle)`.
#[allow(clippy::too_many_arguments)]
fn update_player_caption_edit_interaction(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    sample_secs: f64,
    minimap_rect: Option<Rect>,
    marquee_dragging: bool,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> (bool, Option<PlayerCaptionHoverHandle>) {
    let (pointer_pos, primary_pressed, primary_down, ctrl_held, alt_held, esc_pressed) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.modifiers.ctrl || i.modifiers.command,
            i.modifiers.alt,
            i.key_pressed(egui::Key::Escape),
        )
    });

    // 1. Continue, cancel, or commit an active Player caption edit drag.
    if let Some(mut drag) = ui_state.player_caption_edit_drag.take() {
        if esc_pressed {
            state.caption_style = drag.undo_style;
            state.caption_clips = drag.undo_clips;
            ui.ctx().request_repaint();
            return (true, None);
        }
        if !state.caption_clips.iter().any(|c| c.id == drag.clip_id) {
            return (true, None);
        }
        if !primary_down {
            ui.ctx().request_repaint();
            return (true, None);
        }

        let mut active_handle: Option<PlayerCaptionHoverHandle> = None;
        if let Some(pos) = pointer_pos {
            let layouts = resolve_active_caption_box_layouts(ui.painter(), base_rect, sample_secs, state);
            if let Some(cur_layout) = layouts.iter().find(|l| l.clip_id == drag.clip_id) {
                let cur_rot = cur_layout.geom.rotation_deg;
                let default_y_frac = cur_layout.default_y_frac;
                match &mut drag.mode {
                    PlayerCaptionDragMode::Move {
                        grab_offset,
                        press_pos,
                        moved,
                    } => {
                        if *moved || (pos - *press_pos).length() >= 1.5 {
                            *moved = true;
                            let cand_center = pos - *grab_offset;
                            let (snapped_center, guides) = apply_player_edit_move_snap(
                                cand_center,
                                cur_layout.draw_rect.size(),
                                cur_rot,
                                base_rect,
                                ui_state.player_operator_safe_area,
                                ctrl_held,
                            );
                            drag.guides = guides;
                            let nx = ((snapped_center.x - base_rect.center().x)
                                / base_rect.width().max(1.0))
                            .clamp(-0.55, 0.55);
                            let (ny_min, ny_max) = if cur_layout.is_text_overlay {
                                (-0.52_f32, 0.52_f32)
                            } else {
                                (-0.85_f32, 0.35_f32)
                            };
                            let ny = ((snapped_center.y
                                - (base_rect.min.y + base_rect.height() * default_y_frac))
                                / base_rect.height().max(1.0))
                            .clamp(ny_min, ny_max);
                            state.apply_caption_player_transform(
                                drag.clip_id,
                                Some([nx, ny]),
                                None,
                                None,
                                None,
                            );
                        }
                        // CapCut `EditControl.qml:634, 2824-2825`: keep `Qt.ArrowCursor` (`Default`)
                        // throughout text/caption body drag (even while cyan snap guides appear).
                    }
                    PlayerCaptionDragMode::Scale {
                        corner,
                        start_pos,
                        center_pos,
                        offset_pos,
                        overturn,
                        start_scale,
                        moved,
                    } => {
                        *moved = true;
                        let radio_w = (pos.x - start_pos.x) * overturn.x / offset_pos.x.max(1.0);
                        let radio_h = (pos.y - start_pos.y) * overturn.y / offset_pos.y.max(1.0);
                        let radio = (radio_w + radio_h) * 0.5;
                        let raw_scale_pct = (*start_scale * (1.0 + radio) * 100.0)
                            .clamp(::timeline::CAPTION_SCALE_MIN * 100.0, ::timeline::CAPTION_SCALE_MAX * 100.0);
                        let orig_fit_size = Vec2::new(
                            cur_layout.draw_rect.width() / cur_layout.scale.max(0.1),
                            cur_layout.draw_rect.height() / cur_layout.scale.max(0.1),
                        );
                        let (snapped_pct, _, guides) = apply_player_edit_scale_snap(
                            raw_scale_pct,
                            raw_scale_pct,
                            true,
                            *center_pos,
                            orig_fit_size,
                            cur_rot,
                            base_rect,
                            ui_state.player_operator_safe_area,
                            ctrl_held,
                        );
                        drag.guides = guides;
                        let new_scale = (snapped_pct / 100.0)
                            .clamp(::timeline::CAPTION_SCALE_MIN, ::timeline::CAPTION_SCALE_MAX);
                        state.apply_caption_player_transform(
                            drag.clip_id,
                            None,
                            Some(new_scale),
                            None,
                            None,
                        );
                        active_handle = Some(PlayerCaptionHoverHandle::Corner(*corner, cur_rot));
                    }
                    PlayerCaptionDragMode::WrapWidth {
                        is_left,
                        start_pos,
                        start_center_norm,
                        start_width_px,
                        start_scale,
                        rot_deg,
                        alt_symmetric,
                        moved,
                    } => {
                        *moved = true;
                        let rot_rad = rot_deg.to_radians();
                        let dir = if *is_left { -1.0_f32 } else { 1.0_f32 };
                        let outward_axis = Vec2::new(rot_rad.cos() * dir, rot_rad.sin() * dir);
                        let offset_px = (pos - *start_pos).dot(outward_axis);
                        let mult = if *alt_symmetric { 2.0 } else { 1.0 };
                        let min_box_w = 36.0_f32;
                        let max_box_w =
                            (base_rect.width() * ::timeline::CAPTION_FIXED_WIDTH_MAX_NORM * (*start_scale))
                                .max(min_box_w + 1.0);
                        let new_box_w = (*start_width_px + offset_px * mult).clamp(min_box_w, max_box_w);
                        let inner_w = (new_box_w - 14.0).max(22.0);
                        let new_fw_norm = (inner_w
                            / (base_rect.width().max(1.0) * (*start_scale).max(0.1)))
                        .clamp(
                            ::timeline::CAPTION_FIXED_WIDTH_MIN_NORM,
                            ::timeline::CAPTION_FIXED_WIDTH_MAX_NORM,
                        );
                        let new_pos_norm = if *alt_symmetric {
                            None
                        } else {
                            let applied_delta_px =
                                (new_fw_norm * base_rect.width() * (*start_scale) + 14.0) - *start_width_px;
                            let nx = (start_center_norm[0]
                                + (applied_delta_px * 0.5 * rot_rad.cos() * dir)
                                    / base_rect.width().max(1.0))
                            .clamp(-0.55, 0.55);
                            let ny = (start_center_norm[1]
                                + (applied_delta_px * 0.5 * rot_rad.sin() * dir)
                                    / base_rect.height().max(1.0))
                            .clamp(-0.85, 0.35);
                            Some([nx, ny])
                        };
                        drag.guides = PlayerEditSnapGuides::default();
                        state.apply_caption_player_transform(
                            drag.clip_id,
                            new_pos_norm,
                            None,
                            Some(Some(new_fw_norm)),
                            None,
                        );
                        active_handle = Some(PlayerCaptionHoverHandle::SideWidth(*is_left, *rot_deg));
                    }
                    PlayerCaptionDragMode::Rotate {
                        center_pos,
                        last_vec,
                        base_deg,
                        unwrapped_delta_deg,
                        moved,
                    } => {
                        let cur_vec = pos - *center_pos;
                        if cur_vec.length_sq() >= 4.0 && last_vec.length_sq() >= 4.0 {
                            let cross = last_vec.x * cur_vec.y - last_vec.y * cur_vec.x;
                            let dot = last_vec.x * cur_vec.x + last_vec.y * cur_vec.y;
                            let step_deg = cross.atan2(dot).to_degrees();
                            if step_deg.abs() > 1e-4 {
                                *moved = true;
                                *unwrapped_delta_deg += step_deg;
                                *last_vec = cur_vec;
                            }
                            let snapped = apply_player_edit_rotate_snap(
                                *base_deg + *unwrapped_delta_deg,
                                ctrl_held,
                            );
                            state.apply_caption_player_transform(
                                drag.clip_id,
                                None,
                                None,
                                None,
                                Some(snapped),
                            );
                        }
                        // CapCut `EditControl.qml:1903-1910`: `rotationMouseArea` keeps `Qt.ArrowCursor`.
                    }
                }
            }
        }
        ui_state.player_caption_edit_drag = Some(drag);
        ui.ctx().request_repaint();
        return (true, active_handle);
    }

    if marquee_dragging || state.caption_track_hidden || state.caption_clips.is_empty() {
        return (false, None);
    }
    let blocked = ui_state.player_menu_open
        || ui_state.player_bar_popup.is_some()
        || ui_state.font_picker.open
        || ui_state.menu_open
        || ui_state.modify_dialog_open
        || ui_state.shortcuts_dialog_open
        || ui_state.linkage_dialog_open
        || ui_state.playhead_scrubbing
        || ui_state.dragging_media_id.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.dragging_timeline_caption.is_some()
        || ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_fade_clip.is_some();
    if blocked {
        return (false, None);
    }
    let Some(pos) = pointer_pos else {
        return (false, None);
    };
    if !canvas_rect.contains(pos)
        || minimap_rect.is_some_and(|r| r.contains(pos))
        || ui_state.voiceover_dialog.contains_point(pos)
    {
        return (false, None);
    }

    let layouts = resolve_active_caption_box_layouts(ui.painter(), base_rect, sample_secs, state);
    if layouts.is_empty() {
        return (false, None);
    }

    let selected_layout = layouts
        .iter()
        .rev()
        .find(|l| state.is_caption_clip_selected(l.clip_id));

    let dot_hit_box = Vec2::splat(PLAYER_EDIT_DOT_WIDTH + PLAYER_EDIT_DOT_HIT_MARGIN * 2.0);
    let close_hit_r = PLAYER_EDIT_CLOSE_DOT_WIDTH * 0.5 + 2.0;
    let rot_hit_r = PLAYER_EDIT_ROT_BTN_WIDTH * 0.5 + PLAYER_EDIT_DOT_HIT_MARGIN;
    // CapCut `EditControl.qml:1740, 1829-1844`: `leftHandle`/`rightHandle` is `4×12` (`anchors.fill: parent`),
    // so keep vertical hit extent strictly `12px` (±6px) to avoid colliding with `dotRT`/`dotLB`/`dotRB`
    // on single-line text boxes (`height ~25..31px`).
    let pill_hit_box = Vec2::new(8.0, 12.0);

    let mut hovered_handle: Option<PlayerCaptionHoverHandle> = None;
    let mut over_selected_handle = false;

    if let Some(sel) = selected_layout {
        if !state.caption_track_locked {
            if pos.distance(sel.geom.lt) <= close_hit_r {
                // CapCut `EditControl.qml:1572`: `dotLT` close button keeps `Qt.ArrowCursor`.
                over_selected_handle = true;
            } else if sel.curved_arc.is_none()
                && sel.draw_rect.height() > 12.0
                && sel.draw_rect.width() > 12.0
                && point_in_rotated_box(
                    pos,
                    sel.right_pill_center,
                    pill_hit_box,
                    sel.geom.rotation_deg,
                )
            {
                over_selected_handle = true;
                hovered_handle = Some(PlayerCaptionHoverHandle::SideWidth(
                    false,
                    sel.geom.rotation_deg,
                ));
            } else if sel.curved_arc.is_none()
                && sel.draw_rect.height() > 12.0
                && sel.draw_rect.width() >= 20.0
                && point_in_rotated_box(
                    pos,
                    sel.left_pill_center,
                    pill_hit_box,
                    sel.geom.rotation_deg,
                )
            {
                over_selected_handle = true;
                hovered_handle = Some(PlayerCaptionHoverHandle::SideWidth(
                    true,
                    sel.geom.rotation_deg,
                ));
            } else if sel.geom.dots_visible {
                for corner in [
                    PlayerEditCorner::Rb,
                    PlayerEditCorner::Rt,
                    PlayerEditCorner::Lb,
                ] {
                    if point_in_rotated_box(
                        pos,
                        sel.geom.corner_pos(corner),
                        dot_hit_box,
                        sel.geom.rotation_deg,
                    ) {
                        over_selected_handle = true;
                        hovered_handle = Some(PlayerCaptionHoverHandle::Corner(
                            corner,
                            sel.geom.rotation_deg,
                        ));
                        break;
                    }
                }
            }
            if !over_selected_handle && pos.distance(sel.geom.rot_btn_center) <= rot_hit_r {
                // CapCut `EditControl.qml:1903-1910`: `rotationBtn` keeps `Qt.ArrowCursor`.
                over_selected_handle = true;
            }
        }
    }

    let body_hit = layouts.iter().rev().find(|l| {
        point_in_rotated_box(pos, l.geom.center, l.geom.size, l.geom.rotation_deg)
    });

    // CapCut `EditControl.qml:1110, 2824-2825`: hovering text/caption body keeps `Qt.ArrowCursor` (`Default`).

    if !primary_pressed {
        return (over_selected_handle || body_hit.is_some(), hovered_handle);
    }

    let pause_playback = |state: &mut EditorWorkspaceState, ui_state: &mut EditorUiState| {
        if state.is_playing {
            state.is_playing = false;
            ui_state.timeline_follow_suppressed = false;
            ui_state.stop_playback();
            ui_state.scrub_cache.set_playback_active(false);
        }
    };

    // Priority 1–4: active selected caption handles (`dotLT` delete, `leftHandle`/`rightHandle`
    // wrap-width pill, 3 corner scale dots, `rotationBtn`).
    if let Some(sel) = selected_layout {
        if !state.caption_track_locked {
            if pos.distance(sel.geom.lt) <= close_hit_r {
                state.delete_selected_caption_clip();
                ui.ctx().request_repaint();
                return (true, None);
            }
            if let Some(PlayerCaptionHoverHandle::SideWidth(is_left, rot_deg)) = hovered_handle {
                pause_playback(state, ui_state);
                ui_state.player_caption_edit_drag = Some(PlayerCaptionEditDragState {
                    clip_id: sel.clip_id,
                    undo_style: state.caption_style.clone(),
                    undo_clips: state.caption_clips.clone(),
                    mode: PlayerCaptionDragMode::WrapWidth {
                        is_left,
                        start_pos: pos,
                        start_center_norm: sel.pos_offset_norm,
                        start_width_px: sel.draw_rect.width(),
                        start_scale: sel.scale,
                        rot_deg,
                        alt_symmetric: alt_held,
                        moved: false,
                    },
                    guides: PlayerEditSnapGuides::default(),
                });
                ui.ctx().request_repaint();
                return (true, hovered_handle);
            }
            if let Some(PlayerCaptionHoverHandle::Corner(corner, _)) = hovered_handle {
                pause_playback(state, ui_state);
                let d = pos - sel.geom.center;
                let overturn = Vec2::new(
                    if d.x > 0.0 { 1.0 } else { -1.0 },
                    if d.y > 0.0 { 1.0 } else { -1.0 },
                );
                let mut offset = Vec2::new(d.x.abs(), d.y.abs());
                if offset.x > offset.y {
                    offset.y += offset.x;
                } else {
                    offset.x += offset.y;
                }
                offset.x = offset.x.max(1.0);
                offset.y = offset.y.max(1.0);
                ui_state.player_caption_edit_drag = Some(PlayerCaptionEditDragState {
                    clip_id: sel.clip_id,
                    undo_style: state.caption_style.clone(),
                    undo_clips: state.caption_clips.clone(),
                    mode: PlayerCaptionDragMode::Scale {
                        corner,
                        start_pos: pos,
                        center_pos: sel.geom.center,
                        offset_pos: offset,
                        overturn,
                        start_scale: sel.scale,
                        moved: false,
                    },
                    guides: PlayerEditSnapGuides::default(),
                });
                ui.ctx().request_repaint();
                return (true, hovered_handle);
            }
            if pos.distance(sel.geom.rot_btn_center) <= rot_hit_r {
                pause_playback(state, ui_state);
                let mut init_vec = pos - sel.geom.center;
                if init_vec.length_sq() < 4.0 {
                    init_vec = Vec2::new(0.0, 24.0);
                }
                ui_state.player_caption_edit_drag = Some(PlayerCaptionEditDragState {
                    clip_id: sel.clip_id,
                    undo_style: state.caption_style.clone(),
                    undo_clips: state.caption_clips.clone(),
                    mode: PlayerCaptionDragMode::Rotate {
                        center_pos: sel.geom.center,
                        last_vec: init_vec,
                        base_deg: sel.geom.rotation_deg,
                        unwrapped_delta_deg: 0.0,
                        moved: false,
                    },
                    guides: PlayerEditSnapGuides::default(),
                });
                ui.ctx().request_repaint();
                return (true, None);
            }
        }
    }

    // Priority 5: click/drag inside any active caption text box.
    if let Some(hit) = body_hit {
        if let Some(focused) = ui.ctx().memory(|m| m.focused()) {
            ui.ctx().memory_mut(|m| m.surrender_focus(focused));
        }
        let cid = hit.clip_id;
        let center = hit.geom.center;
        state.select_single_caption_clip(cid);
        if !state.caption_track_locked {
            pause_playback(state, ui_state);
            ui_state.player_caption_edit_drag = Some(PlayerCaptionEditDragState {
                clip_id: cid,
                undo_style: state.caption_style.clone(),
                undo_clips: state.caption_clips.clone(),
                mode: PlayerCaptionDragMode::Move {
                    grab_offset: pos - center,
                    press_pos: pos,
                    moved: false,
                },
                guides: PlayerEditSnapGuides::default(),
            });
        }
        ui.ctx().request_repaint();
        return (true, None);
    }

    (false, None)
}

/// Paints a rotated `4×12` vertical white pill handle (`EditControl.qml:1827-1847`: `leftHandle` /
/// `rightHandle`, `width: 4`, `height: 12`, `radius: 4`, `color: LVColor.White0`).
fn paint_caption_width_pill_handle(painter: &egui::Painter, center: Pos2, rotation_deg: f32) {
    if rotation_deg.abs() < 1e-4 {
        let r = Rect::from_center_size(Pos2::new(center.x.round(), center.y.round()), Vec2::new(4.0, 12.0));
        painter.rect_filled(r, CornerRadius::same(2), PLAYER_EDIT_HANDLE_COLOR);
    } else {
        let (s, c) = rotation_deg.to_radians().sin_cos();
        let half_len = 4.0_f32;
        let p0 = Pos2::new(center.x + half_len * s, center.y - half_len * c);
        let p1 = Pos2::new(center.x - half_len * s, center.y + half_len * c);
        painter.line_segment([p0, p1], Stroke::new(4.0, PLAYER_EDIT_HANDLE_COLOR));
        painter.circle_filled(p0, 2.0, PLAYER_EDIT_HANDLE_COLOR);
        painter.circle_filled(p1, 2.0, PLAYER_EDIT_HANDLE_COLOR);
    }
}

/// Renders active Timeline caption clips directly over the Video Player frame matching CapCut 10.0:
/// - Unselected playback: centered balanced or explicit-width wrapped white text with feathered
///   radial dark drop-shadow and full rotation support.
/// - Selected caption (`EditControl.qml` + `media_1797386082310_fda1bcd6.png`,
///   `media_1797386098957_7a25df0d.png`, `media_1797386132439_0bd4fa73.png`): cyan alignment snap
///   guides, `1px` white rotated bounding box, top-left `16×16` `×` delete button, 3 `9×9` corner
///   scale dots (hidden while dragging side width pill), left/right `4×12` vertical white wrap-width
///   pills (opposite hidden while dragging), bottom `16×16` rotate handle, floating `70×24` white
///   rotation pill, and custom rotated `30×20` `cursor_shape.svg` resize cursor.
#[allow(clippy::too_many_arguments)]
fn paint_player_caption_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    frame_rect: Rect,
    playhead_secs: f64,
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
    hovered_handle: Option<PlayerCaptionHoverHandle>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    marquee_dragging: bool,
) {
    let hover_font = if ui_state.font_picker.open {
        ui_state.font_picker.hovered_preview_font.as_deref()
    } else {
        None
    };
    let layouts = resolve_active_caption_box_layouts_with_preview(
        painter,
        frame_rect,
        playhead_secs,
        state,
        hover_font,
    );
    if layouts.is_empty() {
        return;
    }

    // 1. Cyan `1px #00C1CD` magnetic snap guide lines while moving/scaling a caption (`EditPanel.qml`).
    if let Some(ref drag) = ui_state.player_caption_edit_drag {
        let g = drag.guides;
        if g.line_l {
            painter.rect_filled(
                Rect::from_min_size(frame_rect.left_top(), Vec2::new(1.0, frame_rect.height())),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_r {
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(frame_rect.max.x - 1.0, frame_rect.min.y),
                    Vec2::new(1.0, frame_rect.height()),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_t {
            painter.rect_filled(
                Rect::from_min_size(frame_rect.left_top(), Vec2::new(frame_rect.width(), 1.0)),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_b {
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(frame_rect.min.x, frame_rect.max.y - 1.0),
                    Vec2::new(frame_rect.width(), 1.0),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_h {
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(
                        frame_rect.min.x,
                        (frame_rect.min.y + (frame_rect.height() - 1.0) * 0.5).round(),
                    ),
                    Vec2::new(frame_rect.width(), 1.0),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_v {
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(
                        (frame_rect.min.x + (frame_rect.width() - 1.0) * 0.5).round(),
                        frame_rect.min.y,
                    ),
                    Vec2::new(1.0, frame_rect.height()),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
    }

    let mut selected_gizmo: Option<&CaptionPlayerBoxLayout> = None;
    // CapCut 10.0 clips rendered text glyphs, bubbles, and backgrounds strictly to the video
    // frame rect while keeping the white `EditControl.qml` selection frame & handles visible
    // inside the wider `canvas_rect` margins (`frame_024.png`, `frame_028.png`, `frame_030.png`).
    let frame_painter = painter.with_clip_rect(frame_rect.intersect(canvas_rect));

    // 2. Render all active caption & text overlay lines strictly clipped inside the video frame.
    for layout in &layouts {
        let opacity_mul = if layout.style.blend_enabled {
            ((layout.style.opacity / 100.0) * layout.anim_frame.alpha_mul).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if opacity_mul > 0.001 {
            let live_bubble_asset = layout.style.bubble_asset_id.as_deref().and_then(|eid| {
                super::bubble_catalog_win::with_bubble_texture_cache(frame_painter.ctx(), |cache| {
                    cache.get_or_load_player_asset(frame_painter.ctx(), eid)
                })
            });
            let active_bubble = if live_bubble_asset.is_none() {
                layout
                    .style
                    .bubble_style_index
                    .and_then(|i| ::timeline::TEXT_BUBBLE_PRESETS.get(i))
            } else {
                None
            };
            let mut cursor_y = (layout.draw_rect.min.y + layout.top_pad).round();
            let cx = layout.draw_rect.center().x;
            let box_left_x = layout.draw_rect.min.x + layout.side_pad;
            let box_right_x = layout.draw_rect.max.x - layout.side_pad;
            let pivot = layout.geom.center;
            let rot_deg = layout.geom.rotation_deg;
            let clip_local_secs = (playhead_secs - layout.clip_start_secs).max(0.0);

            if let Some(ref asset) = live_bubble_asset {
                let tint_a = (opacity_mul * 255.0).round().clamp(0.0, 255.0) as u8;
                paint_rotated_image_cropped_mirrored(
                    &frame_painter,
                    asset.texture.id(),
                    pivot,
                    layout.draw_rect.size(),
                    rot_deg.to_radians(),
                    false,
                    asset.uv_at(clip_local_secs),
                    Color32::from_rgba_unmultiplied(255, 255, 255, tint_a),
                );
            } else if let Some(spec) = active_bubble {
                super::text_bubble_ui::paint_bubble_shape(
                    &frame_painter,
                    layout.draw_rect,
                    spec,
                    rot_deg,
                    pivot,
                    opacity_mul,
                );
            }

            let eval_color = ::timeline::evaluate_text_color_at(&layout.style, clip_local_secs);
            let default_white_unmodified = eval_color == [255, 255, 255, 255]
                && layout.style.color_keyframes.is_empty()
                && layout.style.preset_style_index.is_none();
            let [cr, cg, cb, ca] = if default_white_unmodified {
                if let Some(ref asset) = live_bubble_asset {
                    if asset.light_interior {
                        [0x1E, 0x1E, 0x22, 255]
                    } else {
                        eval_color
                    }
                } else if let Some(spec) = active_bubble {
                    spec.text_rgba
                } else {
                    eval_color
                }
            } else {
                eval_color
            };
            let primary_fill = Color32::from_rgba_unmultiplied(cr, cg, cb, ca);

            if layout.style.background_enabled {
                let [br, bg, bb, ba] = layout.style.background_color_rgba;
                let bg_alpha = ((ba as f32) * (layout.style.background_opacity / 100.0) * opacity_mul)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let plate_col = Color32::from_rgba_unmultiplied(br, bg, bb, bg_alpha);
                let em = layout.desired_font_px.max(12.0);
                let pad_x = ((layout.style.background_padding_w / 100.0) * em * 1.65).clamp(0.0, em * 2.2);
                let pad_y = ((layout.style.background_padding_h / 100.0) * em * 1.15).clamp(0.0, em * 1.8);
                // CapCut `TextFramePanel.qml:191,205`: `50%` = centered (`0.0`), `0%` = `-1.0`, `100%` = `+1.0`.
                let norm_x = ((layout.style.background_offset_x - 50.0) / 50.0).clamp(-1.0, 1.0);
                let norm_y = ((layout.style.background_offset_y - 50.0) / 50.0).clamp(-1.0, 1.0);
                let shift = Vec2::new(norm_x * em * 0.9, norm_y * em * 0.9);
                let paint_bg_plate = |r: Rect| {
                    let min_dim = r.width().min(r.height()).max(1.0);
                    let radius = ((layout.style.background_radius / 100.0) * (min_dim * 0.5))
                        .clamp(0.0, min_dim * 0.5);
                    if rot_deg.abs() < 1e-4 {
                        frame_painter.rect_filled(r, CornerRadius::same(radius.round() as u8), plate_col);
                    } else {
                        let ang = rot_deg.to_radians();
                        let (sa, ca_ang) = ang.sin_cos();
                        let rot_c = |p: Pos2| {
                            let d = p - pivot;
                            Pos2::new(pivot.x + d.x * ca_ang - d.y * sa, pivot.y + d.x * sa + d.y * ca_ang)
                        };
                        let corners = vec![
                            rot_c(r.left_top()),
                            rot_c(r.right_top()),
                            rot_c(r.right_bottom()),
                            rot_c(r.left_bottom()),
                        ];
                        frame_painter.add(egui::Shape::convex_polygon(corners, plate_col, Stroke::NONE));
                    }
                };

                if layout.style.background_wrap_mode == ::timeline::CaptionBackgroundWrapMode::Wrap
                    && layout.vertical_columns.is_empty()
                    && !layout.primary_lines.is_empty()
                {
                    let mut line_y = cursor_y;
                    let n_lines = layout.primary_lines.len();
                    for (idx, line) in layout.primary_lines.iter().enumerate() {
                        let is_last = idx + 1 == n_lines;
                        let revealed = ::timeline::slice_chars_by_fraction(
                            line,
                            layout.anim_frame.visible_char_frac,
                            layout.anim_frame.show_typewriter_cursor && is_last,
                        );
                        let gal = layout_caption_line_scaled(
                            &frame_painter,
                            &revealed,
                            &layout.font_id,
                            layout.font_gpu_scale,
                            primary_fill,
                            layout.italic,
                            layout.char_spacing_px,
                        );
                        let gw = (gal.size().x * layout.font_gpu_scale).max(4.0);
                        let gh = (gal.size().y * layout.font_gpu_scale).max(em * 0.85);
                        let lx = match layout.style.alignment {
                            ::timeline::CaptionTextAlignment::Left
                            | ::timeline::CaptionTextAlignment::VerticalLeft => box_left_x,
                            ::timeline::CaptionTextAlignment::Right
                            | ::timeline::CaptionTextAlignment::VerticalRight => box_right_x - gw,
                            _ => cx - gw * 0.5,
                        };
                        let lr = Rect::from_min_size(Pos2::new(lx, line_y), Vec2::new(gw, gh))
                            .expand2(Vec2::new(pad_x, pad_y))
                            .translate(shift);
                        paint_bg_plate(lr);
                        line_y += if !is_last { layout.line_pitch } else { gh };
                    }
                } else {
                    let bg_rect = layout
                        .draw_rect
                        .expand2(Vec2::new(pad_x, pad_y))
                        .translate(shift);
                    paint_bg_plate(bg_rect);
                }
            }

            // CapCut 10.0 optical GPU-cached Glow (`Rays` / `Halo`) and separable Gaussian Shadow
            // passes rendered behind razor-sharp foreground text (`d5063a96.png`, `52847860.png`, `59eac084.png`).
            let is_curved_text = layout.style.curve_enabled && layout.style.curve_strength.abs() > 0.5;
            let needs_optical_shadow =
                layout.style.shadow_enabled && layout.style.shadow_blur > 0.5 && !is_curved_text;
            if layout.style.glow_enabled || needs_optical_shadow {
                let mut optical_lines: Vec<super::text_glow_shader::GlowLineGlyphs> = Vec::new();
                if !layout.vertical_columns.is_empty() {
                    let max_col_h = layout
                        .vertical_col_heights
                        .iter()
                        .copied()
                        .fold(0.0_f32, f32::max);
                    let total_cols_w: f32 = layout.vertical_col_widths.iter().sum::<f32>()
                        + layout.vertical_col_gap
                            * (layout.vertical_col_widths.len().saturating_sub(1) as f32);
                    let mut g_col_x = (cx - total_cols_w * 0.5).round();
                    for (ci, col) in layout.vertical_columns.iter().enumerate() {
                        let col_w = layout.vertical_col_widths.get(ci).copied().unwrap_or(16.0);
                        let col_h = layout.vertical_col_heights.get(ci).copied().unwrap_or(max_col_h);
                        let col_cx = g_col_x + col_w * 0.5;
                        let mut gy = cursor_y
                            + ::timeline::vertical_column_top_offset(
                                layout.style.alignment,
                                max_col_h,
                                col_h,
                            );
                        for g in col {
                            let gal = layout_caption_line_scaled(
                                &frame_painter,
                                g,
                                &layout.font_id,
                                layout.font_gpu_scale,
                                Color32::WHITE,
                                layout.italic,
                                0.0,
                            );
                            let gw = gal.size().x;
                            optical_lines.push(super::text_glow_shader::GlowLineGlyphs {
                                galley: gal,
                                local_pos: Pos2::new((col_cx - gw * 0.5).round(), gy),
                                gpu_scale: layout.font_gpu_scale,
                                italic: layout.italic,
                            });
                            gy += layout.vertical_glyph_pitch;
                        }
                        g_col_x += col_w + layout.vertical_col_gap;
                    }
                } else {
                    let mut gy = cursor_y;
                    for (idx, line) in layout.primary_lines.iter().enumerate() {
                        let is_last = idx + 1 == layout.primary_lines.len();
                        let revealed = ::timeline::slice_chars_by_fraction(
                            line,
                            layout.anim_frame.visible_char_frac,
                            layout.anim_frame.show_typewriter_cursor && is_last,
                        );
                        if !revealed.is_empty() {
                            let gal = layout_caption_line_scaled(
                                &frame_painter,
                                &revealed,
                                &layout.font_id,
                                layout.font_gpu_scale,
                                Color32::WHITE,
                                layout.italic,
                                layout.char_spacing_px,
                            );
                            let sz = gal.size();
                            let lx = match layout.style.alignment {
                                ::timeline::CaptionTextAlignment::Left
                                | ::timeline::CaptionTextAlignment::VerticalLeft => box_left_x.round(),
                                ::timeline::CaptionTextAlignment::Right
                                | ::timeline::CaptionTextAlignment::VerticalRight => (box_right_x - sz.x).round(),
                                _ => (cx - sz.x * 0.5).round(),
                            };
                            optical_lines.push(super::text_glow_shader::GlowLineGlyphs {
                                galley: gal,
                                local_pos: Pos2::new(lx, gy),
                                gpu_scale: layout.font_gpu_scale,
                                italic: layout.italic,
                            });
                            gy += if !is_last { layout.line_pitch } else { sz.y };
                        } else if !is_last {
                            gy += layout.line_pitch;
                        }
                    }
                }
                if layout.style.glow_enabled {
                    super::text_glow_shader::paint_optical_caption_glow(
                        &frame_painter,
                        frame_rect,
                        layout.draw_rect,
                        pivot,
                        rot_deg,
                        layout.desired_font_px,
                        &optical_lines,
                        &layout.style,
                        opacity_mul,
                    );
                }
                if needs_optical_shadow {
                    super::text_glow_shader::paint_optical_caption_shadow(
                        &frame_painter,
                        frame_rect,
                        layout.draw_rect,
                        pivot,
                        rot_deg,
                        layout.desired_font_px,
                        &optical_lines,
                        &layout.style,
                        opacity_mul,
                    );
                }
            }

            if !layout.vertical_columns.is_empty() {
                // CapCut `Typesetting.Vertical`: multi-column top-to-bottom layout aligned Top / Center / Bottom.
                let max_col_h = layout
                    .vertical_col_heights
                    .iter()
                    .copied()
                    .fold(0.0_f32, f32::max);
                let total_cols_w: f32 = layout.vertical_col_widths.iter().sum::<f32>()
                    + layout.vertical_col_gap
                        * (layout.vertical_col_widths.len().saturating_sub(1) as f32);
                let mut col_x = (cx - total_cols_w * 0.5).round();
                let is_rot = rot_deg.abs() >= 1e-4;
                let angle = rot_deg.to_radians();
                let (sa, ca_ang) = angle.sin_cos();
                let rot_pt = |p: Pos2| -> Pos2 {
                    if !is_rot {
                        return p;
                    }
                    let d = p - pivot;
                    Pos2::new(
                        pivot.x + d.x * ca_ang - d.y * sa,
                        pivot.y + d.x * sa + d.y * ca_ang,
                    )
                };
                for (ci, col) in layout.vertical_columns.iter().enumerate() {
                    let col_w = layout.vertical_col_widths.get(ci).copied().unwrap_or(16.0);
                    let col_h = layout.vertical_col_heights.get(ci).copied().unwrap_or(max_col_h);
                    let col_cx = col_x + col_w * 0.5;
                    let col_y0 = cursor_y
                        + ::timeline::vertical_column_top_offset(
                            layout.style.alignment,
                            max_col_h,
                            col_h,
                        );
                    let mut gy = col_y0;
                    for g in col {
                        let _ = paint_centered_caption_line(
                            &frame_painter,
                            g,
                            &layout.font_id,
                            layout.font_gpu_scale,
                            col_cx,
                            gy,
                            pivot,
                            rot_deg,
                            primary_fill,
                            false,
                            layout.italic,
                            0.0,
                            ::timeline::CaptionTextAlignment::Center,
                            col_x,
                            col_x + col_w,
                            &layout.style,
                            opacity_mul,
                        );
                        gy += layout.vertical_glyph_pitch;
                    }
                    if layout.underline && col_h > 1.0 {
                        let ul_thick = (layout.desired_font_px * 0.065).max(1.2);
                        let ux = col_x + col_w + 1.5;
                        let ul_col = Color32::from_rgba_unmultiplied(
                            primary_fill.r(),
                            primary_fill.g(),
                            primary_fill.b(),
                            ((primary_fill.a() as f32) * opacity_mul).round().clamp(0.0, 255.0) as u8,
                        );
                        frame_painter.line_segment(
                            [rot_pt(Pos2::new(ux, col_y0)), rot_pt(Pos2::new(ux, col_y0 + col_h))],
                            Stroke::new(ul_thick, ul_col),
                        );
                    }
                    col_x += col_w + layout.vertical_col_gap;
                }
                cursor_y += max_col_h;
            } else if let Some(arc) = layout.curved_arc {
                let block_center = Pos2::new(cx, cursor_y + arc.content_h * 0.5);
                paint_curved_caption_lines(
                    &frame_painter,
                    &layout.primary_lines,
                    layout.anim_frame.visible_char_frac,
                    layout.anim_frame.show_typewriter_cursor,
                    &layout.font_id,
                    layout.font_gpu_scale,
                    block_center,
                    pivot,
                    rot_deg,
                    primary_fill,
                    layout.underline,
                    layout.italic,
                    layout.char_spacing_px,
                    layout.style.alignment,
                    layout.line_pitch,
                    arc,
                    &layout.style,
                    opacity_mul,
                );
                cursor_y += arc.content_h;
            } else {
                for (idx, line) in layout.primary_lines.iter().enumerate() {
                    let is_last_line = idx + 1 == layout.primary_lines.len();
                    let revealed = ::timeline::slice_chars_by_fraction(
                        line,
                        layout.anim_frame.visible_char_frac,
                        layout.anim_frame.show_typewriter_cursor && is_last_line,
                    );
                    let sz = paint_centered_caption_line(
                        &frame_painter,
                        &revealed,
                        &layout.font_id,
                        layout.font_gpu_scale,
                        cx,
                        cursor_y,
                        pivot,
                        rot_deg,
                        primary_fill,
                        layout.underline,
                        layout.italic,
                        layout.char_spacing_px,
                        layout.style.alignment,
                        box_left_x,
                        box_right_x,
                        &layout.style,
                        opacity_mul,
                    );
                    if idx + 1 < layout.primary_lines.len() {
                        cursor_y += layout.line_pitch;
                    } else {
                        cursor_y += sz.y;
                    }
                }
            }
            if !layout.bi_lines.is_empty() {
                cursor_y += layout.bi_gap;
                for (idx, line) in layout.bi_lines.iter().enumerate() {
                    let sz = paint_centered_caption_line(
                        &frame_painter,
                        line,
                        &layout.bi_font_id,
                        layout.bi_gpu_scale,
                        cx,
                        cursor_y,
                        pivot,
                        rot_deg,
                        Color32::from_rgba_unmultiplied(0xEC, 0xF0, 0xF5, ca),
                        false,
                        layout.italic,
                        layout.char_spacing_px * 0.84,
                        layout.style.alignment,
                        box_left_x,
                        box_right_x,
                        &layout.style,
                        opacity_mul,
                    );
                    if idx + 1 < layout.bi_lines.len() {
                        cursor_y += layout.bi_pitch;
                    } else {
                        cursor_y += sz.y;
                    }
                }
            }
        }

        if !marquee_dragging && state.is_caption_clip_selected(layout.clip_id) {
            selected_gizmo = Some(layout);
        }
    }

    // 3. Paint CapCut 10.0 `EditControl.qml` selection frame & handles on top of text.
    if let Some(sel) = selected_gizmo {
        let geom = sel.geom;
        let rot_rad = geom.rotation_deg.to_radians();

        if geom.rotation_deg.abs() < 1e-4 {
            painter.rect_stroke(
                sel.draw_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0, PLAYER_EDIT_BORDER_COLOR),
                StrokeKind::Inside,
            );
        } else {
            painter.add(Shape::closed_line(
                vec![geom.lt, geom.rt, geom.rb, geom.lb],
                Stroke::new(1.0, PLAYER_EDIT_BORDER_COLOR),
            ));
        }

        let active_drag_mode = ui_state
            .player_caption_edit_drag
            .as_ref()
            .filter(|d| d.clip_id == sel.clip_id)
            .map(|d| &d.mode);
        let dragging_scale_corner = match active_drag_mode {
            Some(PlayerCaptionDragMode::Scale { corner, .. }) => Some(*corner),
            _ => None,
        };
        let dragging_wrap_side = match active_drag_mode {
            Some(PlayerCaptionDragMode::WrapWidth { is_left, .. }) => Some(*is_left),
            _ => None,
        };
        let dragging_rotate = matches!(active_drag_mode, Some(PlayerCaptionDragMode::Rotate { .. }));

        // Top-left `dotLT`: `16×16` `#E0E0E0` circle + `10×10` `close2.svg` (always visible).
        painter.circle_filled(
            geom.lt,
            PLAYER_EDIT_CLOSE_DOT_WIDTH * 0.5,
            PLAYER_EDIT_DOT_COLOR,
        );
        paint_rotated_image(
            painter,
            editor_icons.player_edit_close.id(),
            geom.lt,
            Vec2::splat(PLAYER_EDIT_CLOSE_ICON_SIZE),
            rot_rad,
            Color32::WHITE,
        );

        // 3 corner scale dots (`dotRT`, `dotLB`, `dotRB`, `9×9` `#E0E0E0`): hidden when dragging
        // left/right wrap-width pills (`!root.inTextOperator`, `media_1797386132439_0bd4fa73.png`),
        // and non-dragged corners hide while scaling one corner (`EditControl.qml:1589-1620`).
        if geom.dots_visible && dragging_wrap_side.is_none() {
            for corner in [
                PlayerEditCorner::Rt,
                PlayerEditCorner::Lb,
                PlayerEditCorner::Rb,
            ] {
                let visible = match dragging_scale_corner {
                    Some(active) => active == corner,
                    None => true,
                };
                if visible {
                    painter.circle_filled(
                        geom.corner_pos(corner),
                        PLAYER_EDIT_DOT_WIDTH * 0.5,
                        PLAYER_EDIT_DOT_COLOR,
                    );
                }
            }
        }

        // Left & right `4×12` vertical white wrap-width pill handles (`EditControl.qml:1827-1847`):
        // hidden while corner-scaling, rotating, or curving text (`07611d14.png`); hides opposite side pill while dragging one side.
        if sel.curved_arc.is_none()
            && dragging_scale_corner.is_none()
            && !dragging_rotate
            && sel.draw_rect.height() > 12.0
        {
            let show_left = match dragging_wrap_side {
                Some(true) => true,
                Some(false) => false,
                None => sel.draw_rect.width() >= 20.0,
            };
            let show_right = match dragging_wrap_side {
                Some(false) => true,
                Some(true) => false,
                None => sel.draw_rect.width() > 12.0,
            };
            if show_left {
                paint_caption_width_pill_handle(painter, sel.left_pill_center, geom.rotation_deg);
            }
            if show_right {
                paint_caption_width_pill_handle(painter, sel.right_pill_center, geom.rotation_deg);
            }
        }

        // Bottom-center `rotationBtn` (`16×16` `#FFFFFF` circle + `rotation.svg`): hidden while
        // corner-scaling or wrap-width dragging (`EditControl.qml:1878`).
        if dragging_scale_corner.is_none() && dragging_wrap_side.is_none() {
            painter.circle_filled(
                geom.rot_btn_center,
                PLAYER_EDIT_ROT_BTN_WIDTH * 0.5,
                Color32::WHITE,
            );
            paint_rotated_image(
                painter,
                editor_icons.player_edit_rotate.id(),
                geom.rot_btn_center,
                Vec2::splat(PLAYER_EDIT_ROT_BTN_WIDTH),
                rot_rad,
                Color32::WHITE,
            );
        }

        // Floating `70×24` white rotation angle pill (`rotationInfo`, `EditControl.qml:2163-2184`).
        if dragging_rotate {
            let label = format_capcut_player_rotation(geom.rotation_deg);
            let text_w = cleartype_text.measure_width(
                ui,
                &label,
                12.0,
                CtWeight::Regular,
                Color32::BLACK,
                Color32::WHITE,
            );
            let pill_w = (text_w + 18.0).max(PLAYER_EDIT_ROT_PILL_MIN_W).round();
            let pill_rect = Rect::from_min_size(
                Pos2::new(
                    (canvas_rect.center().x - pill_w * 0.5).round(),
                    (canvas_rect.min.y + PLAYER_EDIT_ROT_PILL_TOP_MARGIN).round(),
                ),
                Vec2::new(pill_w, PLAYER_EDIT_ROT_PILL_H),
            );
            painter.rect_filled(pill_rect, CornerRadius::same(12), Color32::WHITE);
            cleartype_text.paint_center_w(
                ui,
                pill_rect.center(),
                &label,
                12.0,
                CtWeight::Regular,
                Color32::BLACK,
                Color32::WHITE,
            );
        }
    }

    // 4. Custom rotated `30×20` `cursor_shape.svg` cursor (`EditControl.qml:1538, 1820`):
    // diagonal (`±45° + rot`) on corner dots; horizontal (`0° + rot`) on left/right width pills!
    if let Some(handle) = hovered_handle {
        if let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) {
            ui.ctx().set_cursor_icon(CursorIcon::None);
            let cursor_deg = match handle {
                PlayerCaptionHoverHandle::Corner(corner, rot_deg) => {
                    rot_deg + if corner.is_diag_nwse() { 45.0 } else { -45.0 }
                }
                PlayerCaptionHoverHandle::SideWidth(_, rot_deg) => rot_deg,
            };
            let cursor_painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::NULL.with("ed_player_cap_edit_cursor"),
            ));
            paint_rotated_image(
                &cursor_painter,
                editor_icons.player_edit_cursor_scale.id(),
                Pos2::new(pointer.x.round(), pointer.y.round()),
                Vec2::new(PLAYER_EDIT_CURSOR_W, PLAYER_EDIT_CURSOR_H),
                cursor_deg.to_radians(),
                Color32::WHITE,
            );
        }
    }
}

pub(super) fn paint_player_safe_area_overlay(
    canvas_painter: &egui::Painter,
    base_rect: Rect,
    canvas_rect: Rect,
    operator_safe: bool,
    social_tex: Option<egui::TextureId>,
) {
    let clip = base_rect.intersect(canvas_rect);
    if !clip.is_positive() {
        return;
    }
    let painter = canvas_painter.with_clip_rect(clip);
    if operator_safe {
        let white_thin = Stroke::new(0.75, Color32::from_rgba_unmultiplied(255, 255, 255, 210));
        for frac in [0.05_f32, 0.10_f32] {
            let inset = Rect::from_min_max(
                Pos2::new(
                    base_rect.min.x + base_rect.width() * frac,
                    base_rect.min.y + base_rect.height() * frac,
                ),
                Pos2::new(
                    base_rect.max.x - base_rect.width() * frac,
                    base_rect.max.y - base_rect.height() * frac,
                ),
            );
            painter.rect_stroke(inset, CornerRadius::ZERO, white_thin, StrokeKind::Inside);
        }
    }
    if let Some(tex_id) = social_tex {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(tex_id, base_rect, uv, Color32::WHITE);
    }
}

/// Exact CapCut 10.0 `LVMenu` + `LVMenuWithTitle` + `LVCheckMenuItem` geometry for the
/// Social Media Preview popup (`ControlItem.qml:231-247`, `menuItemPreferWidth: 250`,
/// `contentPadding: 6`, `titleHeight: 44`, `menuItemHeight: 36`, divider only before `None`,
/// cyan checkmark aligned on the RIGHT edge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerSafeAreaPopupLayout {
    pub(super) size: Vec2,
    pub(super) title_pos: Pos2,
    pub(super) subtitle_pos: Pos2,
    pub(super) subtitle_max_w: f32,
    pub(super) platform_rows: [Rect; 3],
    pub(super) divider_y: f32,
    pub(super) none_row: Rect,
    pub(super) icon_x: f32,
    pub(super) platform_text_x: f32,
    pub(super) none_text_x: f32,
    pub(super) check_center_x: f32,
}

pub(super) fn compute_player_safe_area_popup_layout(origin: Pos2) -> PlayerSafeAreaPopupLayout {
    const MENU_PAD_X: f32 = 6.0;
    const MENU_PAD_Y: f32 = 4.0;
    const ITEM_W: f32 = 250.0;
    const TITLE_H: f32 = 44.0;
    const ROW_H: f32 = 36.0;
    const DIV_H: f32 = 5.0;

    let pop_w = ITEM_W + MENU_PAD_X * 2.0; // 262.0
    let pop_h = MENU_PAD_Y + TITLE_H + ROW_H * 3.0 + DIV_H + ROW_H + MENU_PAD_Y; // 201.0
    let left_x = origin.x + MENU_PAD_X + 8.0; // +14.0 (`contentPadding 6 + leftMargin 8`)
    let top_rows_y = origin.y + MENU_PAD_Y + TITLE_H; // +48.0

    let row_rect = |y: f32| {
        Rect::from_min_size(Pos2::new(origin.x + MENU_PAD_X, y), Vec2::new(ITEM_W, ROW_H))
    };
    let platform_rows = [
        row_rect(top_rows_y),
        row_rect(top_rows_y + ROW_H),
        row_rect(top_rows_y + ROW_H * 2.0),
    ];
    let divider_y = top_rows_y + ROW_H * 3.0 + 2.0; // +158.0 (`rel_y = 157` inside #303030)
    let none_row = row_rect(top_rows_y + ROW_H * 3.0 + DIV_H); // +161.0

    PlayerSafeAreaPopupLayout {
        size: Vec2::new(pop_w, pop_h),
        title_pos: Pos2::new(left_x, origin.y + 16.5),
        subtitle_pos: Pos2::new(left_x, origin.y + 33.0),
        subtitle_max_w: ITEM_W - 16.0, // 234.0
        platform_rows,
        divider_y,
        none_row,
        icon_x: left_x,                 // +14.0 (`24×24` icon; phone box starts at +19)
        platform_text_x: left_x + 28.0, // +42.0 (`24px icon + 4px spacing`)
        none_text_x: left_x,            // +14.0 (`LVCheckMenuItem` hides empty iconLoader)
        check_center_x: origin.x + pop_w - MENU_PAD_X - 14.0, // right-aligned `hook.svg`
    }
}

/// Truncates `text` with `"..."` to fit within `max_w` (matching Qt `Text.ElideRight`).
pub(super) fn elide_text_right(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    font_px: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> (String, bool) {
    if cleartype_text.measure_width(ui, text, font_px, weight, fg, bg) <= max_w {
        return (text.to_owned(), false);
    }
    let ellipsis = "...";
    let ell_w = cleartype_text.measure_width(ui, ellipsis, font_px, weight, fg, bg);
    let budget = (max_w - ell_w).max(8.0);
    let mut best = String::new();
    for (idx, _) in text.char_indices().skip(1) {
        let prefix = &text[..idx];
        if cleartype_text.measure_width(ui, prefix, font_px, weight, fg, bg) <= budget {
            best = prefix.to_owned();
        } else {
            break;
        }
    }
    let trimmed = best.trim_end();
    (format!("{trimmed}{ellipsis}"), true)
}

/// CapCut 10.0 `ControlItem.qml:231-247` + `LVMenuWithTitle.qml` + `LVCheckMenuItem.qml`
/// (`262×201`, `radius: 8`, `titleHeight: 44`, 3×`36px` platform rows with left `24×24` icons,
/// `#404040` divider before `None`, cyan `✓` on the RIGHT edge).
pub(super) fn show_player_safe_area_popup(
    ui: &egui::Ui,
    anchor: Rect,
    window_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let probe = compute_player_safe_area_popup_layout(Pos2::ZERO);
    let pop_size = probe.size;
    let pop_x = (anchor.center().x - pop_size.x * 0.5)
        .clamp(
            window_rect.min.x + 8.0,
            (window_rect.max.x - pop_size.x - 8.0).max(window_rect.min.x + 8.0),
        )
        .round();
    let pop_y = (anchor.min.y - pop_size.y - 6.0)
        .clamp(
            window_rect.min.y + 8.0,
            (window_rect.max.y - pop_size.y - 8.0).max(window_rect.min.y + 8.0),
        )
        .round();
    let pop_pos = Pos2::new(pop_x, pop_y);
    let pop_rect = Rect::from_min_size(pop_pos, pop_size);
    let mut close = false;
    let mut sub_tip: Option<(Pos2, &'static str)> = None;

    const SUBTITLE_FULL: &str = "What you see may vary depending on your device.";
    let platform_items: [(PlayerSocialSafeArea, &str, &egui::TextureHandle); 3] = [
        (PlayerSocialSafeArea::TikTok, "TikTok", &editor_icons.player_safe_menu_tiktok),
        (
            PlayerSocialSafeArea::YouTubeShorts,
            "YouTube Shorts",
            &editor_icons.player_safe_menu_youtube,
        ),
        (
            PlayerSocialSafeArea::InstagramReels,
            "Instagram Reels",
            &editor_icons.player_safe_menu_instagram,
        ),
    ];

    egui::Area::new(egui::Id::NULL.with("ed_player_safe_area_popup"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_size, Sense::hover());
            let layout = compute_player_safe_area_popup_layout(rect.min);
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            let hover_bg = Color32::from_rgb(0x40, 0x40, 0x40); // `LVColor.Alpha8W_White_008` over `#303030`
            let title_fg = rgb(EditorPalette::TEXT_PRIMARY);
            let sub_fg = Color32::from_rgb(0x8E, 0x8E, 0x94);
            paint_lv_menu_surface(ui.painter(), rect, 8);

            // Header (`LVMenuWithTitle.qml`: `titleHeight: 44`, NO separator under subtitle).
            cleartype_text.paint_left_center_w(
                ui,
                layout.title_pos,
                "Preview your video for social media",
                12.0,
                CtWeight::Medium,
                title_fg,
                menu_bg,
            );
            let (sub_elided, sub_truncated) = elide_text_right(
                ui,
                cleartype_text,
                SUBTITLE_FULL,
                10.5,
                CtWeight::Regular,
                sub_fg,
                menu_bg,
                layout.subtitle_max_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                layout.subtitle_pos,
                &sub_elided,
                10.5,
                CtWeight::Regular,
                sub_fg,
                menu_bg,
            );
            if sub_truncated {
                let sub_hit = Rect::from_min_size(
                    Pos2::new(layout.subtitle_pos.x, layout.subtitle_pos.y - 8.0),
                    Vec2::new(layout.subtitle_max_w, 16.0),
                );
                if ui.interact(sub_hit, egui::Id::NULL.with("ed_psafe_sub"), Sense::hover()).hovered()
                {
                    sub_tip = Some((
                        Pos2::new(sub_hit.center().x, rect.min.y - 35.0),
                        SUBTITLE_FULL,
                    ));
                }
            }

            // 3 social platform items (`LVCheckMenuItem.qml`: `height: 36`, icon left, cyan `✓` right).
            for (idx, (mode, label, tex)) in platform_items.iter().enumerate() {
                let row = layout.platform_rows[idx];
                let bg_rect = row.shrink2(Vec2::new(0.0, 2.0)); // `menuSpacing / 2 = 2`
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_psafe_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(bg_rect, CornerRadius::same(4), hover_bg);
                    hover_bg
                } else {
                    menu_bg
                };
                let ic_rect = Rect::from_min_size(
                    Pos2::new(layout.icon_x, (row.center().y - 12.0).round()),
                    Vec2::splat(24.0),
                );
                ui.painter().image(tex.id(), ic_rect, uv, Color32::WHITE);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(layout.platform_text_x, row.center().y.round()),
                    label,
                    12.0,
                    CtWeight::Regular,
                    title_fg,
                    rbg,
                );
                if ui_state.player_safe_area == *mode {
                    let chk_rect = Rect::from_center_size(
                        Pos2::new(layout.check_center_x.round(), row.center().y.round()),
                        Vec2::splat(28.0),
                    );
                    ui.painter()
                        .image(editor_icons.menu_check_cyan.id(), chk_rect, uv, Color32::WHITE);
                }
                if resp.clicked() {
                    ui_state.player_safe_area = *mode;
                    close = true;
                }
            }

            // Divider ONLY between `Instagram Reels` and `None` (`#404040` `1px`).
            ui.painter().hline(
                (rect.min.x + 6.0)..=(rect.max.x - 6.0),
                layout.divider_y.round(),
                Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)),
            );

            // `None` row (`LVCheckMenuItem.qml`: no icon -> flush left at `+14`, cyan `✓` on right).
            let none_row = layout.none_row;
            let none_bg = none_row.shrink2(Vec2::new(0.0, 2.0));
            let none_resp = ui.interact(none_row, egui::Id::NULL.with("ed_psafe_none"), Sense::click());
            let nrbg = if none_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(none_bg, CornerRadius::same(4), hover_bg);
                hover_bg
            } else {
                menu_bg
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(layout.none_text_x, none_row.center().y.round()),
                "None",
                12.0,
                CtWeight::Regular,
                title_fg,
                nrbg,
            );
            if ui_state.player_safe_area == PlayerSocialSafeArea::None {
                let chk_rect = Rect::from_center_size(
                    Pos2::new(layout.check_center_x.round(), none_row.center().y.round()),
                    Vec2::splat(28.0),
                );
                ui.painter()
                    .image(editor_icons.menu_check_cyan.id(), chk_rect, uv, Color32::WHITE);
            }
            if none_resp.clicked() {
                ui_state.player_safe_area = PlayerSocialSafeArea::None;
                close = true;
            }
        });

    if let Some((tip_pos, tip_text)) = sub_tip {
        paint_instant_lv_tooltip(ui, tip_pos, window_rect, tip_text, cleartype_text);
    }

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.player_bar_popup = None;
    }
}

/// Exact CapCut 10.0 `LVMenu.qml` + `VEShortcutMenuItem.qml` (`height: tip.length > 0 ? 46 : ...`,
/// `checkimage: 14×14` left vertically centered, `textColunm` `spacing: 4`, `334×192`, `radius: 8`)
/// layout for the Player `Playback quality` popup menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerQualityPopupLayout {
    pub(super) size: Vec2,
    pub(super) rows: [Rect; 4],
    pub(super) check_center_x: f32,
    pub(super) text_x: f32,
    pub(super) title_offset_y: f32,
    pub(super) subtext_offset_y: f32,
}

pub(super) fn compute_player_quality_popup_layout(origin: Pos2) -> PlayerQualityPopupLayout {
    const MENU_PAD_X: f32 = 6.0;
    const MENU_PAD_Y: f32 = 4.0;
    const POP_W: f32 = 334.0; // `332px` `#303030` interior + `1px` border on each side
    const ROW_H: f32 = 46.0;  // `VEShortcutMenuItem.qml:40`: `tip.length > 0 ? 46 : ...`
    const ITEM_W: f32 = POP_W - MENU_PAD_X * 2.0; // 322.0

    let pop_h = MENU_PAD_Y + ROW_H * 4.0 + MENU_PAD_Y; // 192.0 (`190px` interior)
    let row_at = |idx: usize| {
        Rect::from_min_size(
            Pos2::new(origin.x + MENU_PAD_X, origin.y + MENU_PAD_Y + (idx as f32) * ROW_H),
            Vec2::new(ITEM_W, ROW_H),
        )
    };
    PlayerQualityPopupLayout {
        size: Vec2::new(POP_W, pop_h),
        rows: [row_at(0), row_at(1), row_at(2), row_at(3)],
        check_center_x: origin.x + 23.0, // `rel_x = 22.0` inside `#303030`
        text_x: origin.x + 42.0,         // `rel_x = 41.0` inside `#303030`
        title_offset_y: 14.5,            // `rel_y = 17.5, 63.5, 109.5, 155.5` inside `#303030`
        subtext_offset_y: 32.0,          // `rel_y = 35.0, 81.0, 127.0, 173.0` inside `#303030`
    }
}

/// CapCut 10.0 `VEPlayerViewModel::previewQualityMenu` (`VECreator.dll` `0x22da4b2` + `VEShortcutMenuItem.qml`):
/// Full / High / Medium / Low quality (`334×192`, `r=8`, `row_h=46`, left centered cyan check, `#FAFAFA` + `#747478`).
pub(super) fn show_player_quality_popup(
    ui: &egui::Ui,
    anchor: Rect,
    window_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let pop_size = compute_player_quality_popup_layout(Pos2::ZERO).size;
    let pop_x = (anchor.center().x - pop_size.x * 0.5)
        .clamp(
            window_rect.min.x + 8.0,
            (window_rect.max.x - pop_size.x - 8.0).max(window_rect.min.x + 8.0),
        )
        .round();
    let pop_y = (anchor.min.y - pop_size.y - 6.0)
        .clamp(
            window_rect.min.y + 8.0,
            (window_rect.max.y - pop_size.y - 8.0).max(window_rect.min.y + 8.0),
        )
        .round();
    let pop_pos = Pos2::new(pop_x, pop_y);
    let pop_rect = Rect::from_min_size(pop_pos, pop_size);
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_player_quality_popup"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_size, Sense::hover());
            let layout = compute_player_quality_popup_layout(rect.min);
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            let hover_bg = Color32::from_rgb(0x40, 0x40, 0x40); // `LVColor.Alpha8W_White_008` over `#303030`
            let title_fg = Color32::from_rgb(0xFA, 0xFA, 0xFA); // `LVColor.White0_Text_Primary`
            let sub_fg = Color32::from_rgb(0x74, 0x74, 0x78);   // `LVColor.Grey1` (`max_r ≈ 113`)
            paint_lv_menu_surface(ui.painter(), rect, 8);

            for (idx, &mode) in PlayerPlaybackQuality::ALL.iter().enumerate() {
                let row = layout.rows[idx];
                let bg_rect = row.shrink2(Vec2::new(0.0, 2.0)); // `menuSpacing / 2 = 2`
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_pqual_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(bg_rect, CornerRadius::same(4), hover_bg);
                    hover_bg
                } else {
                    menu_bg
                };
                if ui_state.player_quality == mode {
                    let chk_rect = Rect::from_center_size(
                        Pos2::new(layout.check_center_x.round(), row.center().y.round()),
                        Vec2::splat(28.0),
                    );
                    ui.painter()
                        .image(editor_icons.menu_check_cyan.id(), chk_rect, uv, Color32::WHITE);
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(layout.text_x, (row.min.y + layout.title_offset_y).round()),
                    mode.menu_title(),
                    12.0,
                    CtWeight::Medium,
                    title_fg,
                    rbg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(layout.text_x, (row.min.y + layout.subtext_offset_y).round()),
                    mode.menu_subtext(),
                    11.0,
                    CtWeight::Regular,
                    sub_fg,
                    rbg,
                );
                if resp.clicked() {
                    if ui_state.player_quality != mode {
                        ui_state.player_quality = mode;
                        ui_state.player_still_req_key = None;
                        ui_state.timeline_still_key = None;
                    }
                    close = true;
                }
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.player_bar_popup = None;
    }
}

/// Exact CapCut 10.0 `EditPanel.qml:115-145` + `VECreator.dll` `MiniMapView`:
/// - `initGlobalAreaSize` (`0x1823c0680`): `maxEdge = 64.0` sized to the video canvas aspect ratio
///   (e.g. `9:16` -> `36×64`, `16:9` -> `64×36`), anchored at `rightMargin: 8, bottomMargin: 8`.
/// - `initScopeAreaSize` (`0x1823c0750`): inner teal scope sized by visible viewport ratio
///   `(canvas_rect / zoomed_frame_rect)` clamped to `[0, 1]`.
/// - `paint` (`0x1823be810`/`0x1823bef20`/`0x1823bf5d0`): `#4D6C6C6C` + `Transparency_White_012`
///   fill & `1px` border (`#3B3B3B` / `#505050` over black) + `#6600C1CD` teal scope (`#237075`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerMiniMapLayout {
    pub(super) global_rect: Rect,
    pub(super) scope_rect: Rect,
}

pub(super) fn compute_player_minimap_layout(
    canvas_rect: Rect,
    zoomed_frame_rect: Rect,
    zoom_factor: f32,
    pan_norm: Vec2,
) -> Option<PlayerMiniMapLayout> {
    if zoom_factor <= 1.0 + 1e-4 || !canvas_rect.is_positive() || !zoomed_frame_rect.is_positive() {
        return None;
    }
    const MAX_EDGE: f32 = 64.0;
    const MARGIN: f32 = 8.0;
    let ratio = (zoomed_frame_rect.width() / zoomed_frame_rect.height().max(1.0)).max(0.1);
    let (gw, gh) = if ratio >= 1.0 {
        (MAX_EDGE, (MAX_EDGE / ratio).round().clamp(12.0, MAX_EDGE))
    } else {
        ((MAX_EDGE * ratio).round().clamp(12.0, MAX_EDGE), MAX_EDGE)
    };
    let global_rect = Rect::from_min_size(
        Pos2::new(
            (canvas_rect.max.x - MARGIN - gw).round(),
            (canvas_rect.max.y - MARGIN - gh).round(),
        ),
        Vec2::new(gw, gh),
    );
    let vis_x = (canvas_rect.width() / zoomed_frame_rect.width().max(1.0)).clamp(0.0, 1.0);
    let vis_y = (canvas_rect.height() / zoomed_frame_rect.height().max(1.0)).clamp(0.0, 1.0);
    let sw = (gw * vis_x).clamp(6.0, gw).round();
    let sh = (gh * vis_y).clamp(6.0, gh).round();
    let travel_x = (gw - sw).max(0.0);
    let travel_y = (gh - sh).max(0.0);
    let px = pan_norm.x.clamp(-1.0, 1.0);
    let py = pan_norm.y.clamp(-1.0, 1.0);
    let sx = (global_rect.min.x + travel_x * (0.5 + 0.5 * px)).round();
    let sy = (global_rect.min.y + travel_y * (0.5 + 0.5 * py)).round();
    let scope_rect = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(sw, sh));
    Some(PlayerMiniMapLayout { global_rect, scope_rect })
}

/// Applies `MiniMapView`'s normalized `pan_norm` (`[-1.0..=1.0]`) translation to the zoomed Player
/// frame rect around `canvas_rect` (`EditPanel.qml:178-181`), clamped strictly to overflowing axes
/// and snapped to integer physical pixels.
pub(super) fn apply_player_zoom_pan(
    frame_rect: Rect,
    canvas_rect: Rect,
    zoom_factor: f32,
    pan_norm: Vec2,
    ppp: f32,
) -> Rect {
    if zoom_factor <= 1.0 + 1e-4 {
        return frame_rect;
    }
    let max_dx = ((frame_rect.width() - canvas_rect.width()) * 0.5).max(0.0);
    let max_dy = ((frame_rect.height() - canvas_rect.height()) * 0.5).max(0.0);
    let dx = ((-pan_norm.x.clamp(-1.0, 1.0) * max_dx) * ppp).round() / ppp;
    let dy = ((-pan_norm.y.clamp(-1.0, 1.0) * max_dy) * ppp).round() / ppp;
    frame_rect.translate(Vec2::new(dx, dy))
}

pub(super) fn paint_and_interact_player_minimap(
    ui: &egui::Ui,
    canvas_rect: Rect,
    zoomed_frame_rect: Rect,
    zoom_factor: f32,
    pan_norm: &mut Vec2,
) {
    let Some(mut mm) =
        compute_player_minimap_layout(canvas_rect, zoomed_frame_rect, zoom_factor, *pan_norm)
    else {
        return;
    };
    let resp = ui.interact(
        mm.global_rect,
        egui::Id::NULL.with("ed_player_minimap"),
        Sense::click_and_drag(),
    );
    if resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let sw = mm.scope_rect.width();
            let sh = mm.scope_rect.height();
            let travel_x = (mm.global_rect.width() - sw).max(0.0);
            let travel_y = (mm.global_rect.height() - sh).max(0.0);
            let nx = if travel_x > 0.5 {
                (((pos.x - mm.global_rect.min.x - sw * 0.5) / travel_x).clamp(0.0, 1.0) - 0.5) * 2.0
            } else {
                0.0
            };
            let ny = if travel_y > 0.5 {
                (((pos.y - mm.global_rect.min.y - sh * 0.5) / travel_y).clamp(0.0, 1.0) - 0.5) * 2.0
            } else {
                0.0
            };
            *pan_norm = Vec2::new(nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0));
            if let Some(updated) = compute_player_minimap_layout(
                canvas_rect,
                zoomed_frame_rect,
                zoom_factor,
                *pan_norm,
            ) {
                mm = updated;
            }
        }
    }
    // Middle-button drag anywhere on the zoomed Player canvas also pans (`EditPanel.qml:196`).
    let mid_drag = ui.input(|i| {
        i.pointer.button_down(egui::PointerButton::Middle)
            && i.pointer.hover_pos().is_some_and(|p| canvas_rect.contains(p))
    });
    if mid_drag {
        let delta = ui.input(|i| i.pointer.delta());
        let max_dx = ((zoomed_frame_rect.width() - canvas_rect.width()) * 0.5).max(0.0);
        let max_dy = ((zoomed_frame_rect.height() - canvas_rect.height()) * 0.5).max(0.0);
        if max_dx > 0.5 {
            pan_norm.x = (pan_norm.x - delta.x / max_dx).clamp(-1.0, 1.0);
        }
        if max_dy > 0.5 {
            pan_norm.y = (pan_norm.y - delta.y / max_dy).clamp(-1.0, 1.0);
        }
        if let Some(updated) =
            compute_player_minimap_layout(canvas_rect, zoomed_frame_rect, zoom_factor, *pan_norm)
        {
            mm = updated;
        }
    }

    let painter = ui.painter().with_clip_rect(canvas_rect);
    // Exact CapCut 10.0 `VECreator.dll` `MiniMapView::paint` (`0x1823c0b70`):
    // 1. `#4D6C6C6C` base fill (`0x1823be810`),
    // 2. `LVColor::Transparency_White_012` overlay fill + `1px` border (`0x1823bef20`),
    // 3. `#6600C1CD` teal viewport scope rect (`0x1823bf5d0`).
    painter.rect_filled(
        mm.global_rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0x6C, 0x6C, 0x6C, 0x4D),
    );
    painter.rect(
        mm.global_rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 29),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 29)),
        StrokeKind::Inside,
    );
    painter.rect_filled(
        mm.scope_rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 0x66),
    );
}

/// CapCut 10.0 `EditControl.qml` + `EditPanel.qml` interactive Player canvas transform constants.
pub(super) const PLAYER_EDIT_ABSOR_DISTANCE_PX: f32 = 5.0; // EditControl.qml:44 `absorDistance: 5`
pub(super) const PLAYER_EDIT_ABSOR_ANGLE_DEG: f32 = 4.0; // EditControl.qml:43 `absorAngle: 4`
pub(super) const PLAYER_EDIT_DOT_WIDTH: f32 = 9.0; // EditControl.qml:45 `dotWidth: 9`
pub(super) const PLAYER_EDIT_CLOSE_DOT_WIDTH: f32 = 16.0; // EditControl.qml:50 `closeDotWidth: 16`
pub(super) const PLAYER_EDIT_CLOSE_ICON_SIZE: f32 = 10.0; // EditControl.qml:1564-1565 `width: 10; height: 10`
pub(super) const PLAYER_EDIT_ROT_BTN_WIDTH: f32 = 16.0; // EditControl.qml:1885 `width: 16`
pub(super) const PLAYER_EDIT_ROT_TOP_MARGIN: f32 = 11.0; // EditControl.qml:53 `rotationTopMargin: 11`
pub(super) const PLAYER_EDIT_DOT_HIT_MARGIN: f32 = 4.0; // EditControl.qml:1451, 1906 `anchors.margins: -4`
pub(super) const PLAYER_EDIT_ROT_PILL_MIN_W: f32 = 70.0; // EditControl.qml:2166 `width: 70`
pub(super) const PLAYER_EDIT_ROT_PILL_H: f32 = 24.0; // EditControl.qml:2167 `height: 24`
pub(super) const PLAYER_EDIT_ROT_PILL_TOP_MARGIN: f32 = 12.0; // EditControl.qml:2170 `anchors.topMargin: 12`
pub(super) const PLAYER_EDIT_MIN_SIZE_PX: f32 = 10.0; // EditControl.qml:149-150 `minWidth/minHeight: 10`
pub(super) const PLAYER_EDIT_DOT_VISIBLE_MIN_PX: f32 = 20.0; // EditControl.qml:147 `>= 20`
pub(super) const PLAYER_EDIT_DOT_COLOR: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0); // LVColor.Text_Primary
pub(super) const PLAYER_EDIT_BORDER_COLOR: Color32 = Color32::from_rgb(0xC8, 0xC8, 0xC8); // EditControl.qml:1071 Qt antialiased 1px silver-white border (`#C7C7C7` on black, softer than `#E0E0E0` corner dots)
pub(super) const PLAYER_EDIT_HANDLE_COLOR: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA); // EditControl.qml:51 `LVColor.White0`
pub(super) const PLAYER_EDIT_SNAP_LINE_COLOR: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD); // LVColor.Brand_Primary_Default
pub(super) const PLAYER_EDIT_SCALE_MIN_PCT: f32 = 1.0; // EditControl.qml:514 `0.01`
pub(super) const PLAYER_EDIT_SCALE_MAX_PCT: f32 = 5000.0; // CapCut 10.0 50x max scale
pub(super) const PLAYER_EDIT_ROT_MIN_DEG: f32 = -9999.0; // EditControl.qml:110
pub(super) const PLAYER_EDIT_ROT_MAX_DEG: f32 = 9999.0; // EditControl.qml:109
pub(super) const PLAYER_EDIT_CURSOR_W: f32 = 30.0; // EditControl.qml:1537 `sourceSize: Qt.size(30, 20)`
pub(super) const PLAYER_EDIT_CURSOR_H: f32 = 20.0;

/// Paints a textured quad rotated clockwise by `angle_rad` around `center` using 4 explicit
/// corner UVs `[LT, RT, RB, LB]`, enabling single-draw-call GPU rendering of arbitrarily rotated
/// + cropped clips (`Edit > Crop`, CapCut 10.1 `VideoCuttingDialog.qml`) + optional horizontal
/// mirror flip.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_rotated_image_quad_uv(
    painter: &egui::Painter,
    texture_id: egui::TextureId,
    center: Pos2,
    size: Vec2,
    angle_rad: f32,
    mirror_h: bool,
    uv_corners: [(f32, f32); 4],
    tint: Color32,
) {
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let hw = size.x * 0.5;
    let hh = size.y * 0.5;
    let (s, c) = angle_rad.sin_cos();
    let rot = |lx: f32, ly: f32| -> Pos2 {
        Pos2::new(center.x + lx * c - ly * s, center.y + lx * s + ly * c)
    };
    let [lt, rt, rb, lb] = if mirror_h {
        [uv_corners[1], uv_corners[0], uv_corners[3], uv_corners[2]]
    } else {
        uv_corners
    };
    let mut mesh = egui::Mesh::with_texture(texture_id);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(-hw, -hh),
        uv: Pos2::new(lt.0, lt.1),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(hw, -hh),
        uv: Pos2::new(rt.0, rt.1),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(hw, hh),
        uv: Pos2::new(rb.0, rb.1),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(-hw, hh),
        uv: Pos2::new(lb.0, lb.1),
        color: tint,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// Paints a textured quad rotated clockwise by `angle_rad` around `center`, with optional
/// horizontal mirror flip (`Mirror`, `mirror_1.svg`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_rotated_image_cropped_mirrored(
    painter: &egui::Painter,
    texture_id: egui::TextureId,
    center: Pos2,
    size: Vec2,
    angle_rad: f32,
    mirror_h: bool,
    crop_uv: Rect,
    tint: Color32,
) {
    paint_rotated_image_quad_uv(
        painter,
        texture_id,
        center,
        size,
        angle_rad,
        mirror_h,
        [
            (crop_uv.min.x, crop_uv.min.y),
            (crop_uv.max.x, crop_uv.min.y),
            (crop_uv.max.x, crop_uv.max.y),
            (crop_uv.min.x, crop_uv.max.y),
        ],
        tint,
    );
}

pub(super) fn paint_rotated_image_mirrored(
    painter: &egui::Painter,
    texture_id: egui::TextureId,
    center: Pos2,
    size: Vec2,
    angle_rad: f32,
    mirror_h: bool,
    tint: Color32,
) {
    paint_rotated_image_cropped_mirrored(
        painter,
        texture_id,
        center,
        size,
        angle_rad,
        mirror_h,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
}

/// Paints a textured quad rotated clockwise by `angle_rad` around `center`.
pub(super) fn paint_rotated_image(
    painter: &egui::Painter,
    texture_id: egui::TextureId,
    center: Pos2,
    size: Vec2,
    angle_rad: f32,
    tint: Color32,
) {
    paint_rotated_image_mirrored(painter, texture_id, center, size, angle_rad, false, tint);
}

/// Rotated screen-space geometry of CapCut 10.0 `EditControl.qml` (`editArea`, `segmentOverArea`,
/// `dotLT`/`dotRT`/`dotLB`/`dotRB`, and `rotationBtn`).
#[derive(Debug, Clone, Copy)]
pub(super) struct PlayerEditControlGeometry {
    pub(super) center: Pos2,
    pub(super) size: Vec2,
    pub(super) rotation_deg: f32,
    pub(super) lt: Pos2,
    pub(super) rt: Pos2,
    pub(super) rb: Pos2,
    pub(super) lb: Pos2,
    pub(super) rot_btn_center: Pos2,
    pub(super) dots_visible: bool,
}

impl PlayerEditControlGeometry {
    #[must_use]
    const fn corner_pos(self, corner: PlayerEditCorner) -> Pos2 {
        match corner {
            PlayerEditCorner::Rt => self.rt,
            PlayerEditCorner::Lb => self.lb,
            PlayerEditCorner::Rb => self.rb,
        }
    }
}

/// Computes exact CapCut 10.0 `EditControl.qml` corner and rotation handle screen coordinates.
#[must_use]
pub(super) fn compute_player_edit_geometry(draw_rect: Rect, rotation_deg: f32) -> PlayerEditControlGeometry {
    let center = draw_rect.center();
    let size = draw_rect.size();
    let hw = size.x * 0.5;
    let hh = size.y * 0.5;
    let (s, c) = rotation_deg.to_radians().sin_cos();
    let rot = |lx: f32, ly: f32| -> Pos2 {
        Pos2::new(center.x + lx * c - ly * s, center.y + lx * s + ly * c)
    };
    let rot_btn_offset_y =
        hh + PLAYER_EDIT_DOT_WIDTH * 0.5 + PLAYER_EDIT_ROT_TOP_MARGIN + PLAYER_EDIT_ROT_BTN_WIDTH * 0.5;
    PlayerEditControlGeometry {
        center,
        size,
        rotation_deg,
        lt: rot(-hw, -hh),
        rt: rot(hw, -hh),
        rb: rot(hw, hh),
        lb: rot(-hw, hh),
        rot_btn_center: rot(0.0, rot_btn_offset_y),
        dots_visible: size.x >= PLAYER_EDIT_DOT_VISIBLE_MIN_PX
            && size.y >= PLAYER_EDIT_DOT_VISIBLE_MIN_PX,
    }
}

/// Tests whether screen point `p` falls inside the rotated rectangle centered at `center`.
#[must_use]
pub(super) fn point_in_rotated_box(p: Pos2, center: Pos2, size: Vec2, rotation_deg: f32) -> bool {
    if size.x <= 0.0 || size.y <= 0.0 {
        return false;
    }
    let d = p - center;
    let (s, c) = rotation_deg.to_radians().sin_cos();
    let lx = d.x * c + d.y * s;
    let ly = -d.x * s + d.y * c;
    lx.abs() <= size.x * 0.5 && ly.abs() <= size.y * 0.5
}

#[must_use]
pub(super) fn is_right_angle_rotation(deg: f32) -> bool {
    let r = deg.rem_euclid(90.0);
    r < 0.05 || (90.0 - r) < 0.05
}

#[must_use]
pub(super) fn is_half_turn_rotation(deg: f32) -> bool {
    let r = deg.rem_euclid(180.0);
    r < 0.05 || (180.0 - r) < 0.05
}

/// CapCut 10.0 `EditControl.qml:857-943` drag-move magnetic snapping (`absorDistance: 5px`,
/// `lineV`/`lineH` canvas center, `lineL`/`lineR`/`lineT`/`lineB` canvas edges when `rot % 90 == 0`,
/// optional 5%/10% operator safe-area guides, `±0.004` center deadzone, and `Ctrl` bypass).
#[must_use]
pub(super) fn apply_player_edit_move_snap(
    candidate_center: Pos2,
    clip_size: Vec2,
    rotation_deg: f32,
    base_rect: Rect,
    operator_safe_area: bool,
    ctrl_held: bool,
) -> (Pos2, PlayerEditSnapGuides) {
    let mut guides = PlayerEditSnapGuides::default();
    if ctrl_held || !base_rect.is_positive() {
        return (candidate_center, guides);
    }

    let mut offset_x = 0.0_f32;
    let mut offset_y = 0.0_f32;
    let mut has_x = false;
    let mut has_y = false;

    let cx = base_rect.center().x;
    if (candidate_center.x - cx).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
        offset_x = cx - candidate_center.x;
        guides.line_v = true;
        has_x = true;
    }
    let cy = base_rect.center().y;
    if (candidate_center.y - cy).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
        offset_y = cy - candidate_center.y;
        guides.line_h = true;
        has_y = true;
    }

    if operator_safe_area {
        for frac in [0.05_f32, 0.10, 0.90, 0.95] {
            if !has_x {
                let lx = base_rect.min.x + base_rect.width() * frac;
                if (candidate_center.x - lx).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_x = lx - candidate_center.x;
                    has_x = true;
                }
            }
            if !has_y {
                let ly = base_rect.min.y + base_rect.height() * frac;
                if (candidate_center.y - ly).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_y = ly - candidate_center.y;
                    has_y = true;
                }
            }
        }
    }

    if is_right_angle_rotation(rotation_deg) {
        let (eff_w, eff_h) = if is_half_turn_rotation(rotation_deg) {
            (clip_size.x, clip_size.y)
        } else {
            (clip_size.y, clip_size.x)
        };
        let p1_x = candidate_center.x - eff_w * 0.5;
        let p4_x = candidate_center.x + eff_w * 0.5;
        let p1_y = candidate_center.y - eff_h * 0.5;
        let p4_y = candidate_center.y + eff_h * 0.5;

        for edge_x in [p1_x, p4_x] {
            if !has_x {
                if (edge_x - base_rect.max.x).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_x = base_rect.max.x - edge_x;
                    guides.line_r = true;
                    has_x = true;
                } else if (edge_x - base_rect.min.x).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_x = base_rect.min.x - edge_x;
                    guides.line_l = true;
                    has_x = true;
                } else if operator_safe_area {
                    for frac in [0.05_f32, 0.10, 0.90, 0.95] {
                        let lx = base_rect.min.x + base_rect.width() * frac;
                        if (edge_x - lx).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                            offset_x = lx - edge_x;
                            has_x = true;
                            break;
                        }
                    }
                }
            }
        }
        for edge_y in [p1_y, p4_y] {
            if !has_y {
                if (edge_y - base_rect.min.y).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_y = base_rect.min.y - edge_y;
                    guides.line_t = true;
                    has_y = true;
                } else if (edge_y - base_rect.max.y).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    offset_y = base_rect.max.y - edge_y;
                    guides.line_b = true;
                    has_y = true;
                } else if operator_safe_area {
                    for frac in [0.05_f32, 0.10, 0.90, 0.95] {
                        let ly = base_rect.min.y + base_rect.height() * frac;
                        if (edge_y - ly).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                            offset_y = ly - edge_y;
                            has_y = true;
                            break;
                        }
                    }
                }
            }
        }

        // Light up any coincident edge guides after the final offset is chosen (e.g. centered full-size clip).
        let final_l = p1_x + offset_x;
        let final_r = p4_x + offset_x;
        let final_t = p1_y + offset_y;
        let final_b = p4_y + offset_y;
        if (final_l - base_rect.min.x).abs() <= 0.5 || (final_r - base_rect.min.x).abs() <= 0.5 {
            guides.line_l = true;
        }
        if (final_r - base_rect.max.x).abs() <= 0.5 || (final_l - base_rect.max.x).abs() <= 0.5 {
            guides.line_r = true;
        }
        if (final_t - base_rect.min.y).abs() <= 0.5 || (final_b - base_rect.min.y).abs() <= 0.5 {
            guides.line_t = true;
        }
        if (final_b - base_rect.max.y).abs() <= 0.5 || (final_t - base_rect.max.y).abs() <= 0.5 {
            guides.line_b = true;
        }
    }

    let mut snapped = candidate_center + Vec2::new(offset_x, offset_y);
    if is_right_angle_rotation(rotation_deg) {
        if ((snapped.x - base_rect.center().x) / base_rect.width().max(1.0)).abs() < 0.004 {
            snapped.x = base_rect.center().x;
        }
        if ((snapped.y - base_rect.center().y) / base_rect.height().max(1.0)).abs() < 0.004 {
            snapped.y = base_rect.center().y;
        }
    }
    (snapped, guides)
}

/// CapCut 10.0 `EditControl.qml:511-628` corner-scale snapping (`99%..101% -> 100%`,
/// `absorDistance: 5px` canvas edge snapping on `lineL`/`lineR`/`lineT`/`lineB`, uniform aspect
/// preservation, `minWidth/minHeight >= 10px`, and `Ctrl` bypass).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub(super) fn apply_player_edit_scale_snap(
    raw_scale_x_pct: f32,
    raw_scale_y_pct: f32,
    uniform_scale: bool,
    center: Pos2,
    orig_fit_size: Vec2,
    rotation_deg: f32,
    base_rect: Rect,
    operator_safe_area: bool,
    ctrl_held: bool,
) -> (f32, f32, PlayerEditSnapGuides) {
    let min_x_pct =
        ((PLAYER_EDIT_MIN_SIZE_PX / orig_fit_size.x.max(1.0)) * 100.0).max(PLAYER_EDIT_SCALE_MIN_PCT);
    let min_y_pct =
        ((PLAYER_EDIT_MIN_SIZE_PX / orig_fit_size.y.max(1.0)) * 100.0).max(PLAYER_EDIT_SCALE_MIN_PCT);
    let mut sx = raw_scale_x_pct.clamp(min_x_pct, PLAYER_EDIT_SCALE_MAX_PCT);
    let mut sy = if uniform_scale {
        sx
    } else {
        raw_scale_y_pct.clamp(min_y_pct, PLAYER_EDIT_SCALE_MAX_PCT)
    };
    let mut guides = PlayerEditSnapGuides::default();

    if ctrl_held || !base_rect.is_positive() || !is_right_angle_rotation(rotation_deg) {
        return (sx, sy, guides);
    }

    if sx > 99.0 && sx < 101.0 {
        sx = 100.0;
        if uniform_scale {
            sy = 100.0;
        }
    }
    if !uniform_scale && sy > 99.0 && sy < 101.0 {
        sy = 100.0;
    }

    let half_turn = is_half_turn_rotation(rotation_deg);
    let extents = |scale_x: f32, scale_y: f32| -> (f32, f32, f32, f32) {
        let w = orig_fit_size.x * (scale_x / 100.0);
        let h = orig_fit_size.y * (scale_y / 100.0);
        let (ew, eh) = if half_turn { (w, h) } else { (h, w) };
        (
            center.x - ew * 0.5,
            center.x + ew * 0.5,
            center.y - eh * 0.5,
            center.y + eh * 0.5,
        )
    };

    let (l, r, t, b) = extents(sx, sy);
    let denom_x = if half_turn { orig_fit_size.x } else { orig_fit_size.y }.max(1.0);
    let denom_y = if half_turn { orig_fit_size.y } else { orig_fit_size.x }.max(1.0);

    let find_snap_x = |edge: f32| -> Option<f32> {
        if (edge - base_rect.max.x).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
            return Some(base_rect.max.x);
        }
        if (edge - base_rect.min.x).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
            return Some(base_rect.min.x);
        }
        if operator_safe_area {
            for frac in [0.05_f32, 0.10, 0.90, 0.95] {
                let gx = base_rect.min.x + base_rect.width() * frac;
                if (edge - gx).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    return Some(gx);
                }
            }
        }
        None
    };
    let find_snap_y = |edge: f32| -> Option<f32> {
        if (edge - base_rect.min.y).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
            return Some(base_rect.min.y);
        }
        if (edge - base_rect.max.y).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
            return Some(base_rect.max.y);
        }
        if operator_safe_area {
            for frac in [0.05_f32, 0.10, 0.90, 0.95] {
                let gy = base_rect.min.y + base_rect.height() * frac;
                if (edge - gy).abs() <= PLAYER_EDIT_ABSOR_DISTANCE_PX {
                    return Some(gy);
                }
            }
        }
        None
    };

    // Exact priority order matching `EditControl.qml:570-612`: p1.x -> p1.y -> p4.x -> p4.y.
    let mut snapped_axis: Option<(bool, f32)> = None; // (is_x_axis_snapped, new_pct_on_that_axis)
    if let Some(gx) = find_snap_x(l) {
        let pct = ((center.x - gx) * 2.0 / denom_x) * 100.0;
        snapped_axis = Some((true, pct));
    } else if let Some(gy) = find_snap_y(t) {
        let pct = ((center.y - gy) * 2.0 / denom_y) * 100.0;
        snapped_axis = Some((false, pct));
    } else if let Some(gx) = find_snap_x(r) {
        let pct = ((gx - center.x) * 2.0 / denom_x) * 100.0;
        snapped_axis = Some((true, pct));
    } else if let Some(gy) = find_snap_y(b) {
        let pct = ((gy - center.y) * 2.0 / denom_y) * 100.0;
        snapped_axis = Some((false, pct));
    }

    if let Some((is_x_axis, new_pct)) = snapped_axis {
        let clamped = new_pct.clamp(
            if is_x_axis == half_turn { min_x_pct } else { min_y_pct },
            PLAYER_EDIT_SCALE_MAX_PCT,
        );
        if uniform_scale {
            sx = clamped.clamp(min_x_pct, PLAYER_EDIT_SCALE_MAX_PCT);
            sy = sx;
        } else if is_x_axis == half_turn {
            sx = clamped;
        } else {
            sy = clamped;
        }
    }

    // Re-evaluate all 4 edges (`retryHandleAbsor`, `EditControl.qml:556-562, 609`) to display
    // every coincident cyan guide line (`lineL`/`lineR`/`lineT`/`lineB`).
    let (fl, fr, ft, fb) = extents(sx, sy);
    if (fl - base_rect.min.x).abs() <= 0.75 || (fr - base_rect.min.x).abs() <= 0.75 {
        guides.line_l = true;
    }
    if (fr - base_rect.max.x).abs() <= 0.75 || (fl - base_rect.max.x).abs() <= 0.75 {
        guides.line_r = true;
    }
    if (ft - base_rect.min.y).abs() <= 0.75 || (fb - base_rect.min.y).abs() <= 0.75 {
        guides.line_t = true;
    }
    if (fb - base_rect.max.y).abs() <= 0.75 || (ft - base_rect.max.y).abs() <= 0.75 {
        guides.line_b = true;
    }

    (sx, sy, guides)
}

/// CapCut 10.0 `EditControl.qml:1989-2012` rotation magnetic snapping (`absorAngle: 4°` to any
/// exact multiple of `90°`, clamped to `[-9999°, 9999°]`, bypassed while holding `Ctrl`).
#[must_use]
pub(super) fn apply_player_edit_rotate_snap(raw_deg: f32, ctrl_held: bool) -> f32 {
    let mut deg = raw_deg.clamp(PLAYER_EDIT_ROT_MIN_DEG, PLAYER_EDIT_ROT_MAX_DEG);
    if !ctrl_held {
        let rem = deg % 90.0;
        let abs_rem_round = rem.abs().round();
        if rem.abs() > 1e-4 {
            if abs_rem_round < PLAYER_EDIT_ABSOR_ANGLE_DEG {
                deg -= rem;
            } else if abs_rem_round > 90.0 - PLAYER_EDIT_ABSOR_ANGLE_DEG {
                if rem < 0.0 {
                    deg -= 90.0 + rem;
                } else {
                    deg += 90.0 - rem;
                }
            }
        }
    }
    let clamped = deg.clamp(PLAYER_EDIT_ROT_MIN_DEG, PLAYER_EDIT_ROT_MAX_DEG);
    if clamped.abs() < 1e-4 {
        0.0
    } else {
        clamped
    }
}

/// Exact CapCut 10.0 `EditControl.qml:2899-2911` `getRealPlayerRotation(rotation) + "°"` formatter
/// shown inside the floating `70×24` white rotation angle pill (`rotationInfo`).
#[must_use]
pub(super) fn format_capcut_player_rotation(deg: f32) -> String {
    let clamped = deg.clamp(PLAYER_EDIT_ROT_MIN_DEG, PLAYER_EDIT_ROT_MAX_DEG);
    if clamped.abs() < 0.005 {
        return "0.00°".to_owned();
    }
    let sign = if clamped < 0.0 { "-" } else { "" };
    let abs_deg = clamped.abs();
    let turns = (abs_deg / 360.0).floor() as i32;
    let rem = abs_deg - (turns as f32) * 360.0;
    if turns > 0 {
        format!("{sign}{turns} | {rem:.2}°")
    } else {
        format!("{sign}{rem:.2}°")
    }
}

/// Applies a border-free CapCut 10.0 `Video > Basic > Stabilize` UV crop + pan compensation
/// strictly within `base_uv`, keeping the clip's Player transform bounding box (`EditControl`)
/// completely unchanged with zero black edges.
pub(super) fn apply_stabilize_uv_crop(
    base_uv: Rect,
    offset: ::timeline::StabilizeFrameOffset,
) -> Rect {
    let u0 = base_uv.min.x;
    let v0 = base_uv.min.y;
    let u1 = base_uv.max.x;
    let v1 = base_uv.max.y;
    let w = (u1 - u0).max(1e-4);
    let h = (v1 - v0).max(1e-4);
    let scale = offset.scale_mul.clamp(1.0, 2.5);
    let cw = w / scale;
    let ch = h / scale;
    let cx = 0.5 * (u0 + u1);
    let cy = 0.5 * (v0 + v1);
    let max_dx = 0.5 * (w - cw);
    let max_dy = 0.5 * (h - ch);
    let dx = (offset.dx_norm * w).clamp(-max_dx, max_dx);
    let dy = (offset.dy_norm * h).clamp(-max_dy, max_dy);
    let u_min = (cx - 0.5 * cw - dx).clamp(u0, u1 - cw);
    let v_min = (cy - 0.5 * ch - dy).clamp(v0, v1 - ch);
    Rect::from_min_size(Pos2::new(u_min, v_min), Vec2::new(cw, ch))
}

/// Composites ALL active visible visual (`Video` / `Photo`) Timeline layers bottom-to-top
/// (`Track 0 -> Track 1 -> Track 2 -> ...`) inside `base_rect` (strictly clipped to
/// `visible_canvas_clip`), matching CapCut 10.0 `render_index_track_mode_on` multi-layer
/// compositing (`videoeditor.dll` `0x3369140`). Each layer independently fits inside `base_rect`,
/// applies its own Transform (`Scale` / `Position` / `Rotate` / `Mirror`), and requests its own
/// per-clip `ScrubCacheManager` / `SeekFrameWorker` slot when paused or scrubbing.
#[allow(clippy::too_many_arguments)]
fn paint_timeline_composited_layers(
    ui: &egui::Ui,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    active_layers: &[(TimelineClip, ImportedMediaAsset)],
    display_sample_secs: f64,
    base_rect: Rect,
    visible_canvas_clip: Rect,
    canvas_w: f32,
    canvas_h: f32,
    frame_phys: (u32, u32),
    scrubbing_now: bool,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui_state.prune_dead_timeline_clip_caches(state);

    if scrubbing_now {
        ui_state.clear_timeline_still_keys();
        ui_state.timeline_seek_dirty = false;
    } else if !state.is_playing && ui_state.timeline_still_key.is_none() {
        // Any external invalidation (`timeline_still_key = None`) refreshes all active video layers.
        ui_state.timeline_clip_still_keys.clear();
    }

    let topmost_video_clip_id = active_layers
        .iter()
        .rev()
        .find(|(_, a)| a.kind == MediaAssetKind::Video)
        .map(|(c, _)| c.id);
    let mut active_video_slots: Vec<u64> = Vec::new();
    let mut topmost_still_key: Option<(u64, u32, u32, i64)> = None;

    let mut prev_layer_img: Option<Arc<egui::ColorImage>> = None;
    let mut active_canvas_solid = Color32::BLACK;

    for (clip, asset) in active_layers {
        if asset.path.starts_with("fx://") {
            continue;
        }
        let src_time = timeline_clip_effective_source_secs(clip, display_sample_secs);
        let mirror_primary = topmost_video_clip_id == Some(clip.id);
        let motion_sig = clip.stabilize_motion_signature(&asset.path);
        // Lazily hydrate cached `.trf` trajectory off-thread if a stabilized project was reopened
        // (checked once per `motion_sig` so missing `.trf` files never stat NTFS every frame).
        if clip.quick_tools.stabilize
            && asset.kind != MediaAssetKind::Photo
            && !ui_state.stabilize_trajectories.contains_key(&motion_sig)
            && !ui_state.stabilize_in_flight.contains(&motion_sig)
            && ui_state.stabilize_trf_checked.insert(motion_sig)
        {
            if ui_state.stabilize_trf_tx.is_none() {
                let (tx, rx) = std::sync::mpsc::channel();
                ui_state.stabilize_trf_tx = Some(tx);
                ui_state.stabilize_trf_rx = Some(rx);
            }
            if let Some(tx) = ui_state.stabilize_trf_tx.clone() {
                let trf_path = stabilize_trf_cache_path(motion_sig);
                let aw = asset.width;
                let ah = asset.height;
                let afps = asset.fps;
                let ctx_bg = ui.ctx().clone();
                let _ = std::thread::Builder::new()
                    .name("alur-trf-load".to_owned())
                    .spawn(move || {
                        let traj = if trf_path.is_file()
                            && let Ok(raw) = std::fs::read_to_string(&trf_path)
                            && raw.starts_with("VID.STAB")
                        {
                            Some(::timeline::StabilizeTrajectory::from_vidstab_ascii_trf(
                                &raw, aw, ah, afps,
                            ))
                        } else {
                            None
                        };
                        let _ = tx.send((motion_sig, traj));
                        ctx_bg.request_repaint();
                    });
            }
        }
        let rmbg_stroke = state.current_remove_bg_stroke_style();
        ui_state.active_remove_bg_stroke = rmbg_stroke;
        let rmbg_sig = clip
            .quick_tools
            .auto_removal
            .then(|| clip.auto_removal_signature(&asset.path, rmbg_stroke));
        let prev_rmbg_sig = ui_state.timeline_clip_rmbg_sigs.insert(clip.id, rmbg_sig);
        if prev_rmbg_sig.is_some() && prev_rmbg_sig != Some(rmbg_sig) {
            ui_state.timeline_clip_still_keys.remove(&clip.id);
            ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
            if let Some(sig) = rmbg_sig {
                let in_flight = ui_state.auto_removal_in_flight.contains(&(clip.id, sig));
                let has_cache = ui_state.auto_removal_cache.contains_key(&sig);
                if !in_flight && !has_cache {
                    trigger_auto_removal_for_clip(
                        clip,
                        asset,
                        rmbg_stroke,
                        ui_state,
                        ui.ctx(),
                        ui.input(|i| i.time),
                    );
                }
            } else {
                if let Some(flag) = ui_state.auto_removal_cancel_flags.remove(&clip.id) {
                    flag.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                ui_state.auto_removal_progress.remove(&clip.id);
                ui_state.auto_removal_progress_exact.remove(&clip.id);
                ui_state
                    .auto_removal_in_flight
                    .retain(|(cid, _)| *cid != clip.id);
            }
        }
        let fx_sig = clip.video_fx_processing_signature(&asset.path);
        let prev_sig = ui_state.timeline_clip_fx_sigs.insert(clip.id, fx_sig);
        if prev_sig.is_some() && prev_sig != Some(fx_sig) {
            ui_state.timeline_clip_still_keys.remove(&clip.id);
            ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
            if !clip.quick_tools.stabilize {
                if let Some(flag) = ui_state.stabilize_cancel_flags.remove(&clip.id) {
                    flag.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                ui_state.stabilize_queued_clips.remove(&clip.id);
                ui_state.stabilize_progress_pct.remove(&clip.id);
                ui_state.stabilize_in_flight.remove(&motion_sig);
                dequeue_pending_clip_visual_tasks(
                    clip.id,
                    state,
                    ui_state,
                    ui.ctx(),
                    ui.input(|i| i.time),
                );
            }
            if !clip.quick_tools.enhance_quality {
                if let Some(flag) = ui_state.enhance_quality_cancel_flags.remove(&clip.id) {
                    flag.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                ui_state.enhance_quality_queued_clips.remove(&clip.id);
                ui_state.enhance_quality_progress.remove(&clip.id);
                ui_state
                    .enhance_quality_in_flight
                    .retain(|(cid, _)| *cid != clip.id);
                dequeue_pending_clip_visual_tasks(
                    clip.id,
                    state,
                    ui_state,
                    ui.ctx(),
                    ui.input(|i| i.time),
                );
            }
            if fx_sig.is_some() {
                let is_photo = asset.kind == MediaAssetKind::Photo;
                let has_other_fx = has_other_combined_video_fx(clip, is_photo);
                let eq_sig = clip.enhance_quality_signature(&asset.path);
                let stabilize_handled = !clip.quick_tools.stabilize
                    || is_photo
                    || ui_state.stabilize_trajectories.contains_key(&motion_sig)
                    || ui_state.stabilize_in_flight.contains(&motion_sig)
                    || ui_state.stabilize_queued_clips.contains(&clip.id);
                let enhance_handled = !clip.quick_tools.enhance_quality
                    || ui_state.enhance_quality_in_flight.contains(&(clip.id, eq_sig))
                    || ui_state.enhance_quality_queued_clips.contains(&clip.id)
                    || ui_state.enhance_quality_cache.contains_key(&eq_sig)
                    || enhance_quality_cache_path(eq_sig, is_photo).is_file();
                if has_other_fx {
                    trigger_video_fx_processing_for_clip(clip, asset, ui_state, ui.ctx());
                } else {
                    if !enhance_handled {
                        trigger_enhance_quality_for_clip(
                            clip,
                            asset,
                            ui_state,
                            ui.ctx(),
                            ui.input(|i| i.time),
                        );
                    }
                    if !stabilize_handled {
                        trigger_stabilize_analysis_for_clip(
                            clip,
                            asset,
                            ui_state,
                            ui.ctx(),
                            ui.input(|i| i.time),
                        );
                    }
                }
            }
        }
        let effective_path = resolve_clip_effective_video_path(clip, asset, ui_state);
        let using_processed = effective_path != asset.path;
        let keep_cpu_img = clip_needs_cpu_frame_image(state, clip.id);

        if asset.kind == MediaAssetKind::Video {
            active_video_slots.push(clip.id);
            if !keep_cpu_img {
                ui_state.timeline_clip_images.remove(&clip.id);
            } else if !state.is_playing
                && !scrubbing_now
                && !ui_state
                    .timeline_clip_images
                    .get(&clip.id)
                    .is_some_and(|(aid, _, _)| *aid == asset.id)
            {
                // Clip just enabled a CPU pixel effect while paused: force one exact frame decode
                // so `timeline_clip_images` hydrates cleanly on the next frame.
                ui_state.timeline_clip_still_keys.remove(&clip.id);
            }
            if !state.is_playing {
                let target_phys = media_playback::compute_viewport_playback_dimensions(
                    asset.width,
                    asset.height,
                    frame_phys.0,
                    frame_phys.1,
                );
                // Pre-warm the ultra-compact (`<= 24 MB`, ~580ms) YUV420p scrub cache as soon as a
                // video is on the Timeline so hovering, clicking, or dragging anywhere across the
                // clip delivers instantaneous 0ms visual feedback from the very first pixel moved.
                if !using_processed {
                    ui_state
                        .scrub_cache
                        .ensure_cached(asset, frame_phys, ui.ctx().clone());
                }
                if scrubbing_now {
                    // Two-tier CapCut realtime scrubbing:
                    // 1) Synchronous 0ms GPU texture swap from `ScrubCacheManager` whenever closer
                    //    than the currently loaded frame (eliminates all stutter on rapid whip/back-scrub).
                    // 2) Live coalesced `FastScrub` via persistent warm `MfVideoReader` whenever the
                    //    displayed frame is > 45ms away (2–20ms frame-exact refinement in-GOP).
                    let best_delta = if !using_processed {
                        ui_state.apply_cached_scrub_frame_for_clip_if_closer(
                            ui.ctx(),
                            clip.id,
                            asset.id,
                            src_time,
                            0.60,
                            mirror_primary,
                            keep_cpu_img,
                        )
                    } else {
                        None
                    };
                    if using_processed || best_delta.is_none_or(|d| d > 0.045) {
                        let bucket = (src_time * 30.0).round() as i64;
                        if ui_state.timeline_clip_fast_scrub_keys.get(&clip.id) != Some(&bucket) {
                            ui_state.timeline_clip_fast_scrub_keys.insert(clip.id, bucket);
                            if mirror_primary {
                                ui_state.last_fast_scrub_key = Some((asset.id, bucket));
                            }
                            ui_state.seek_worker.request_for_slot(
                                clip.id,
                                asset.id,
                                effective_path.clone(),
                                src_time,
                                target_phys,
                                SeekMode::FastScrub,
                                ui.ctx().clone(),
                            );
                        }
                    }
                } else {
                    let src_ms = (src_time * 1000.0).round() as i64;
                    let per_clip_key = (target_phys.0, target_phys.1, src_ms);
                    if mirror_primary {
                        topmost_still_key = Some((clip.id, target_phys.0, target_phys.1, src_ms));
                    }
                    if ui_state.timeline_clip_still_keys.get(&clip.id) != Some(&per_clip_key) {
                        ui_state
                            .timeline_clip_still_keys
                            .insert(clip.id, per_clip_key);
                        ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
                        if mirror_primary {
                            ui_state.last_fast_scrub_key = None;
                        }
                        if !using_processed {
                            // Always swap in the nearest cached frame in 0ms on any click/jump/
                            // hover-exit if it's closer than the currently painted texture, then
                            // refine to the exact 1:1 native frame via persistent `MfVideoReader`.
                            let _ = ui_state.apply_cached_scrub_frame_for_clip_if_closer(
                                ui.ctx(),
                                clip.id,
                                asset.id,
                                src_time,
                                0.60,
                                mirror_primary,
                                keep_cpu_img,
                            );
                        }
                        ui_state.seek_worker.request_for_slot(
                            clip.id,
                            asset.id,
                            effective_path.clone(),
                            src_time,
                            target_phys,
                            SeekMode::Exact,
                            ui.ctx().clone(),
                        );
                    }
                }
            }
        }

        let custom_rmbg_sig = (clip.meta.basic_fx.custom_removal_enabled
            && clip.meta.basic_fx.custom_removal_applied
            && !clip.meta.basic_fx.custom_removal_strokes.is_empty())
            .then(|| clip.custom_removal_mask_signature(&asset.path));
        if let Some(csig) = custom_rmbg_sig
            && asset.kind == MediaAssetKind::Photo
            && !ui_state
                .custom_removal_photo_textures
                .contains_key(&(clip.id, csig))
        {
            let png_path = super::custom_removal_engine::custom_removal_photo_path(csig);
            if super::auto_removal_engine::has_valid_auto_removal_cache(&png_path) {
                load_custom_removal_photo_texture(ui.ctx(), ui_state, clip.id, csig, &png_path);
            }
        }
        if let Some(rsig) = rmbg_sig
            && asset.kind == MediaAssetKind::Photo
            && !ui_state
                .auto_removal_photo_textures
                .contains_key(&(clip.id, rsig))
        {
            let png_path = super::auto_removal_engine::auto_removal_cache_path(rsig, true);
            if super::auto_removal_engine::has_valid_auto_removal_cache(&png_path) {
                ui_state.auto_removal_cache.insert(rsig, png_path.clone());
                load_auto_removal_photo_texture(ui.ctx(), ui_state, clip.id, rsig, &png_path);
            } else if !ui_state.auto_removal_in_flight.contains(&(clip.id, rsig)) {
                trigger_auto_removal_for_clip(
                    clip,
                    asset,
                    rmbg_stroke,
                    ui_state,
                    ui.ctx(),
                    ui.input(|i| i.time),
                );
            }
        }
        let mut shape_canvas_draw_dims: Option<[f32; 2]> = None;
        let preview_tex: Option<egui::TextureHandle> = if let Some(shape) = clip.shape_spec() {
            if shape.is_awaiting_custom_draw() {
                None
            } else {
                // Live parametric CapCut `10.2.0.4372` Fundamental Shape GPU texture (updates at 60 FPS
                // as user edits Size, Fill, Gradient, Stroke, Caps, Corner Radius, Shadow, or Opacity).
                let (tex, _, dims) =
                    super::shape_render::resolve_shape_texture(ui.ctx(), clip.id, shape, canvas_w);
                shape_canvas_draw_dims = Some(dims);
                Some(tex)
            }
        } else if asset.kind == MediaAssetKind::Photo {
            let animated_sticker_tex = if clip.is_sticker_clip()
                && let Some(ref sm) = clip.meta.sticker_meta
                && let Some(ref anim_p) = sm.anim_source_path
            {
                let local_secs = (display_sample_secs - clip.start_secs).max(0.0);
                super::sticker_catalog_win::with_sticker_anim_cache(ui.ctx(), |ac| {
                    ac.sample_frame(
                        ui.ctx(),
                        &sm.effect_id,
                        std::path::Path::new(anim_p),
                        local_secs,
                    )
                })
                .map(|(tex, _, is_multi)| {
                    if is_multi && state.is_playing && !cfg!(test) {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(33));
                    }
                    tex
                })
            } else {
                None
            };
            animated_sticker_tex
                .or_else(|| {
                    custom_rmbg_sig.and_then(|s| {
                        ui_state
                            .custom_removal_photo_textures
                            .get(&(clip.id, s))
                            .cloned()
                    })
                })
                .or_else(|| {
                    rmbg_sig.and_then(|s| {
                        ui_state
                            .auto_removal_photo_textures
                            .get(&(clip.id, s))
                            .cloned()
                    })
                })
                .or_else(|| {
                    fx_sig.and_then(|s| ui_state.video_fx_photo_textures.get(&(clip.id, s)).cloned())
                })
                .or_else(|| ui_state.media_textures.get(&asset.id).cloned())
                .or_else(|| {
                    if clip.is_sticker_clip() {
                        // Hydrate full-resolution (`512px`) transparent sticker PNG directly into
                        // `media_textures` so both static stickers and frame-0 animated stickers
                        // render razor-sharp on the first frame (never blurry card thumbnails).
                        if std::path::Path::new(&asset.path).is_file()
                            && let Some(dec) = super::font_preview_wic::decode_image_rgba_fitted(
                                std::path::Path::new(&asset.path),
                                512,
                            )
                        {
                            let ci = egui::ColorImage::from_rgba_unmultiplied(
                                [dec.width, dec.height],
                                &dec.rgba,
                            );
                            let tex = ui.ctx().load_texture(
                                format!("ed_sticker_hi_{}", asset.id),
                                ci,
                                egui::TextureOptions::LINEAR,
                            );
                            ui_state.media_textures.insert(asset.id, tex.clone());
                            return Some(tex);
                        }
                        let key = clip
                            .meta
                            .sticker_meta
                            .as_ref()
                            .map_or_else(|| format!("clip_{}", clip.id), |sm| sm.effect_id.clone());
                        let src_path = clip
                            .meta
                            .sticker_meta
                            .as_ref()
                            .and_then(|sm| sm.thumb_source_path.as_deref())
                            .unwrap_or(asset.path.as_str());
                        super::sticker_catalog_win::with_sticker_texture_cache(ui.ctx(), |c| {
                            c.get_or_request_thumb(ui.ctx(), &key, std::path::Path::new(src_path))
                        })
                        .map(|(tex, _)| tex)
                    } else {
                        None
                    }
                })
        } else {
            ui_state
                .timeline_clip_textures
                .get(&clip.id)
                .and_then(|(id, tex)| (*id == asset.id).then_some(tex.clone()))
                .or_else(|| {
                    ui_state
                        .player_live_texture
                        .as_ref()
                        .and_then(|(id, tex)| (*id == asset.id).then_some(tex.clone()))
                })
                .or_else(|| ui_state.media_textures.get(&asset.id).cloned())
        };

        let (src_w, src_h) = if let Some(shape) = clip.shape_spec() {
            shape.effective_dimensions()
        } else if asset.width > 0 && asset.height > 0 {
            (asset.width as f32, asset.height as f32)
        } else if let Some(ref tex) = preview_tex {
            let ts = tex.resolution_vec2();
            if ts.x > 0.0 && ts.y > 0.0 {
                (ts.x, ts.y)
            } else {
                (canvas_w, canvas_h)
            }
        } else {
            (canvas_w, canvas_h)
        };

        let crop = clip.meta.crop.clamped();
        let (eff_src_w, eff_src_h) = crop.cropped_dimensions(src_w, src_h);
        let media_fit = fit_clip_base_rect_in_canvas(
            clip,
            base_rect,
            eff_src_w,
            eff_src_h,
            canvas_w,
            canvas_h,
        );
        let mut eff_tf = clip.effective_transform_at(display_sample_secs);
        // Compose procedural `Video > Basic > AI movement` curve live during scrub & playback.
        let ai_mv = ::timeline::effective_ai_movement_offset(clip, display_sample_secs);
        if ai_mv != ::timeline::AiMovementOffset::default() {
            eff_tf.scale_x = (eff_tf.scale_x * ai_mv.scale_mul).clamp(1.0, 2000.0);
            eff_tf.scale_y = (eff_tf.scale_y * ai_mv.scale_mul).clamp(1.0, 2000.0);
            eff_tf.rotate_deg += ai_mv.rotate_deg;
            eff_tf.pos_x += ai_mv.pos_x;
            eff_tf.pos_y += ai_mv.pos_y;
        }
        let eff_blend = clip.effective_blend_at(display_sample_secs);
        let eff_mode = eff_blend.effective_mode();
        let mut eff_opacity = eff_blend.effective_opacity();
        // Evaluate CapCut `10.2.0.4372` Sticker `In` / `Out` / `Loop` animation live on Player.
        let sticker_anim_offset = if let Some(ref sm) = clip.meta.sticker_meta
            && sm.has_animation()
        {
            let anim = ::timeline::evaluate_sticker_animation(
                clip.start_secs,
                clip.end_secs(),
                display_sample_secs,
                sm,
            );
            eff_tf.scale_x = (eff_tf.scale_x * anim.scale_mul).clamp(1.0, 2000.0);
            eff_tf.scale_y = (eff_tf.scale_y * anim.scale_mul).clamp(1.0, 2000.0);
            eff_tf.rotate_deg += anim.rotation_delta_deg;
            eff_opacity = (eff_opacity * anim.alpha_mul).clamp(0.0, 1.0);
            if state.is_playing && !cfg!(test) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
            Vec2::new(
                anim.offset_norm[0] * base_rect.width(),
                anim.offset_norm[1] * base_rect.height(),
            )
        } else {
            Vec2::ZERO
        };
        let eff_draw_rect = apply_clip_transform_rect(
            clip,
            media_fit,
            base_rect,
            eff_src_w,
            canvas_w,
            canvas_h,
            &eff_tf,
        )
        .translate(sticker_anim_offset);
        let mut crop_uv_corners = if crop.is_full() {
            [
                (uv.min.x, uv.min.y),
                (uv.max.x, uv.min.y),
                (uv.max.x, uv.max.y),
                (uv.min.x, uv.max.y),
            ]
        } else {
            crop.corner_uvs(src_w, src_h)
        };
        let mut stab_roll_deg = 0.0_f32;
        let using_vidstab_video_fx = using_processed
            && has_other_combined_video_fx(clip, asset.kind == MediaAssetKind::Photo)
            && fx_sig.is_some_and(|sig| {
                ui_state
                    .video_fx_cache
                    .get(&(clip.id, sig))
                    .is_some_and(|p| p.to_string_lossy() == effective_path)
            });
        if clip.quick_tools.stabilize
            && asset.kind != MediaAssetKind::Photo
            && !using_vidstab_video_fx
            && let Some(traj) = ui_state.stabilize_trajectories.get(&motion_sig)
        {
            let local_secs = (src_time - clip.trim_in_secs).max(0.0);
            let stab = traj.sample_offset(local_secs, clip.quick_tools.stabilize_level);
            let sub = apply_stabilize_uv_crop(
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                stab,
            );
            let bilerp = |u: f32, v: f32| -> (f32, f32) {
                let [lt, rt, rb, lb] = crop_uv_corners;
                let top_x = lt.0 + (rt.0 - lt.0) * u;
                let top_y = lt.1 + (rt.1 - lt.1) * u;
                let bot_x = lb.0 + (rb.0 - lb.0) * u;
                let bot_y = lb.1 + (rb.1 - lb.1) * u;
                (top_x + (bot_x - top_x) * v, top_y + (bot_y - top_y) * v)
            };
            crop_uv_corners = [
                bilerp(sub.min.x, sub.min.y),
                bilerp(sub.max.x, sub.min.y),
                bilerp(sub.max.x, sub.max.y),
                bilerp(sub.min.x, sub.max.y),
            ];
            stab_roll_deg = stab.rotate_deg;
        }
        if visible_canvas_clip.is_positive() {
            let clip_painter = ui.painter().with_clip_rect(visible_canvas_clip);
            // `Video > Basic > Canvas` backdrop (`Blur`, `Color`, `Pattern`, `Brand`) behind Track 0 / clip.
            if clip.meta.basic_fx.canvas_enabled {
                if clip.meta.basic_fx.canvas_mode_idx == 2 {
                    let [r, g, b] = clip.meta.basic_fx.canvas_color_rgb;
                    active_canvas_solid = Color32::from_rgb(r, g, b);
                }
                paint_clip_canvas_background(
                    ui.ctx(),
                    &clip_painter,
                    clip,
                    preview_tex.as_ref(),
                    base_rect,
                    ui_state,
                );
            }
            // Grab or lazily load high-resolution CPU ColorImage strictly when this clip (or an
            // overlapping higher layer) needs per-pixel compositing or grading (`Blend != Default`,
            // `Auto adjust`, `Color match`, `Auto removal`, `Custom removal`).
            let cur_layer_img: Option<(u64, Arc<egui::ColorImage>)> =
                if !keep_cpu_img {
                    None
                } else if asset.kind == MediaAssetKind::Photo {
                    custom_rmbg_sig
                        .and_then(|s| {
                            ui_state
                                .custom_removal_photo_images
                                .get(&(clip.id, s))
                                .map(|img| (s ^ 0x4352_4d42_4731_u64, Arc::clone(img)))
                        })
                        .or_else(|| {
                            rmbg_sig.and_then(|s| {
                                ui_state
                                    .auto_removal_photo_images
                                    .get(&(clip.id, s))
                                    .map(|img| (s ^ 0x4152_4d42_4731_u64, Arc::clone(img)))
                            })
                        })
                        .or_else(|| {
                            fx_sig.and_then(|s| {
                                ui_state
                                    .video_fx_photo_images
                                    .get(&(clip.id, s))
                                    .map(|img| (s ^ 0x5646_5850_4831_u64, Arc::clone(img)))
                            })
                        })
                        .or_else(|| {
                            if !ui_state.media_photo_images.contains_key(&asset.id)
                                && !ui_state.media_photo_image_in_flight.contains(&asset.id)
                                && !ui_state.media_photo_image_failed.contains(&asset.id)
                            {
                                ui_state.media_photo_image_in_flight.insert(asset.id);
                                if ui_state.media_photo_image_tx.is_none() {
                                    let (tx, rx) = std::sync::mpsc::channel();
                                    ui_state.media_photo_image_tx = Some(tx);
                                    ui_state.media_photo_image_rx = Some(rx);
                                }
                                if let Some(tx) = ui_state.media_photo_image_tx.clone() {
                                    let asset_id = asset.id;
                                    let path = std::path::PathBuf::from(&asset.path);
                                    let target_dims = if asset.width > 1440 || asset.height > 1440 {
                                        ::media::fit_even_dimensions(asset.width, asset.height, 1440)
                                    } else {
                                        None
                                    };
                                    let ctx_bg = ui.ctx().clone();
                                    let _ = std::thread::Builder::new()
                                        .name("alur-photo-decode".to_owned())
                                        .spawn(move || {
                                            let img = if path.is_file() {
                                                super::font_preview_wic::decode_image_rgba_fitted(
                                                    &path, 1440,
                                                )
                                                .map(|dec| {
                                                    egui::ColorImage::from_rgba_unmultiplied(
                                                        [dec.width, dec.height],
                                                        &dec.rgba,
                                                    )
                                                })
                                                .or_else(|| {
                                                    ::media::decode_video_frame_at(
                                                        &path,
                                                        0.0,
                                                        target_dims,
                                                    )
                                                    .map(|frame| {
                                                        egui::ColorImage::from_rgba_unmultiplied(
                                                            frame.dimensions(),
                                                            &frame.rgba,
                                                        )
                                                    })
                                                })
                                            } else {
                                                None
                                            };
                                            let _ = tx.send((asset_id, img));
                                            ctx_bg.request_repaint();
                                        });
                                }
                            }
                            ui_state.media_photo_images.get(&asset.id).map(|img| {
                                let [iw, ih] = img.resolution();
                                let sig = asset.id
                                    ^ ((iw as u64) << 32)
                                    ^ ((ih as u64) << 16);
                                (sig, Arc::clone(img))
                            })
                        })
                } else {
                    ui_state
                        .timeline_clip_images
                        .get(&clip.id)
                        .and_then(|(aid, fgen, img)| {
                            (*aid == asset.id).then_some((*fgen, Arc::clone(img)))
                        })
                };

            if let Some(ref tex) = preview_tex {
                let auto_adj_int = (clip.quick_tools.auto_adjust
                    && clip.quick_tools.auto_adjust_intensity > 0)
                    .then_some(clip.quick_tools.auto_adjust_intensity);
                let color_match_ref = if clip.quick_tools.color_match
                    && clip.quick_tools.color_match_intensity > 0
                    && let Some(ref ref_path) = state.color_match_reference_path
                {
                    resolve_color_match_ref_feature(ui_state, ref_path)
                        .map(|(rsig, feat)| (rsig, feat, clip.quick_tools.color_match_intensity))
                } else {
                    None
                };
                let needs_color_grade = auto_adj_int.is_some() || color_match_ref.is_some();
                let has_visible_canvas = clip.meta.basic_fx.canvas_enabled
                    && clip.meta.basic_fx.canvas_mode_idx > 0;
                let needs_custom_rmbg_alpha = custom_rmbg_sig.is_some()
                    && asset.kind == MediaAssetKind::Video;
                let needs_rmbg_alpha = clip.quick_tools.auto_removal
                    && asset.kind == MediaAssetKind::Video
                    && using_processed
                    && (prev_layer_img.is_some() || has_visible_canvas);
                if auto_adj_int.is_none() {
                    ui_state.auto_adjust_textures.remove(&clip.id);
                }
                if color_match_ref.is_none() {
                    ui_state.color_match_textures.remove(&clip.id);
                    ui_state.color_match_luts.remove(&clip.id);
                }
                if !needs_rmbg_alpha {
                    ui_state.auto_removal_alpha_textures.remove(&clip.id);
                }
                if !needs_custom_rmbg_alpha {
                    ui_state.custom_removal_alpha_textures.remove(&clip.id);
                }
                let (paint_tex_id, paint_tint) = if eff_mode != capcut_core::editor::VideoBlendMode::Default
                    && let Some((fgen, ref src_ci)) = cur_layer_img
                {
                    let graded_owned = needs_color_grade.then(|| {
                        let cm_arg = color_match_ref
                            .as_ref()
                            .map(|(rsig, feat, ci)| (*rsig, feat, *ci));
                        build_color_graded_color_image(
                            ui_state,
                            clip.id,
                            asset.id,
                            src_ci,
                            auto_adj_int,
                            cm_arg,
                        )
                    });
                    let blend_src = graded_owned.as_ref().unwrap_or(src_ci.as_ref());
                    let blend_sig = color_grade_cache_sig(
                        fgen,
                        auto_adj_int,
                        color_match_ref.as_ref().map(|(rsig, _, ci)| (*rsig, *ci)),
                    );
                    let blended_id = resolve_blended_clip_texture(
                        ui.ctx(),
                        ui_state,
                        clip.id,
                        blend_src,
                        prev_layer_img.as_deref(),
                        active_canvas_solid,
                        eff_mode,
                        eff_opacity,
                        blend_sig,
                    );
                    (blended_id, Color32::WHITE)
                } else if needs_custom_rmbg_alpha
                    && let Some((fgen, ref src_ci)) = cur_layer_img
                    && let Some(alpha_id) = {
                        let graded_owned = needs_color_grade.then(|| {
                            let cm_arg = color_match_ref
                                .as_ref()
                                .map(|(rsig, feat, ci)| (*rsig, feat, *ci));
                            build_color_graded_color_image(
                                ui_state,
                                clip.id,
                                asset.id,
                                src_ci,
                                auto_adj_int,
                                cm_arg,
                            )
                        });
                        let src_ref = graded_owned.as_ref().unwrap_or(src_ci.as_ref());
                        let adj_sig = color_grade_cache_sig(
                            fgen,
                            auto_adj_int,
                            color_match_ref.as_ref().map(|(rsig, _, ci)| (*rsig, *ci)),
                        );
                        resolve_custom_removal_alpha_texture(
                            ui.ctx(),
                            ui_state,
                            clip,
                            &asset.path,
                            src_ref,
                            adj_sig,
                            src_time,
                        )
                    }
                {
                    (
                        alpha_id,
                        Color32::from_white_alpha((eff_opacity * 255.0).round() as u8),
                    )
                } else if needs_rmbg_alpha
                    && let Some((fgen, ref src_ci)) = cur_layer_img
                    && let Some(alpha_id) = {
                        let graded_owned = needs_color_grade.then(|| {
                            let cm_arg = color_match_ref
                                .as_ref()
                                .map(|(rsig, feat, ci)| (*rsig, feat, *ci));
                            build_color_graded_color_image(
                                ui_state,
                                clip.id,
                                asset.id,
                                src_ci,
                                auto_adj_int,
                                cm_arg,
                            )
                        });
                        let src_ref = graded_owned.as_ref().unwrap_or(src_ci.as_ref());
                        let adj_sig = color_grade_cache_sig(
                            fgen,
                            auto_adj_int,
                            color_match_ref.as_ref().map(|(rsig, _, ci)| (*rsig, *ci)),
                        );
                        resolve_auto_removal_alpha_texture(
                            ui.ctx(),
                            ui_state,
                            clip,
                            &asset.path,
                            src_ref,
                            adj_sig,
                            src_time,
                        )
                    }
                {
                    (
                        alpha_id,
                        Color32::from_white_alpha((eff_opacity * 255.0).round() as u8),
                    )
                } else if let Some((rsig, ref ref_feat, cm_int)) = color_match_ref
                    && let Some((fgen, ref src_ci)) = cur_layer_img
                {
                    let cm_id = resolve_color_match_clip_texture(
                        ui.ctx(),
                        ui_state,
                        clip.id,
                        asset.id,
                        src_ci,
                        fgen,
                        auto_adj_int,
                        rsig,
                        ref_feat,
                        cm_int,
                    );
                    (
                        cm_id,
                        Color32::from_white_alpha((eff_opacity * 255.0).round() as u8),
                    )
                } else if let Some(aa_int) = auto_adj_int
                    && let Some((fgen, ref src_ci)) = cur_layer_img
                {
                    let adj_id = resolve_auto_adjust_clip_texture(
                        ui.ctx(),
                        ui_state,
                        clip.id,
                        src_ci,
                        fgen,
                        aa_int,
                    );
                    (
                        adj_id,
                        Color32::from_white_alpha((eff_opacity * 255.0).round() as u8),
                    )
                } else {
                    (
                        tex.id(),
                        Color32::from_white_alpha((eff_opacity * 255.0).round() as u8),
                    )
                };
                let total_rotate_deg = eff_tf.rotate_deg + stab_roll_deg;
                let paint_draw_rect = if let Some([dw, dh]) = shape_canvas_draw_dims {
                    let (eff_sx, eff_sy) = eff_tf.effective_scales();
                    let sw = ((dw / canvas_w.max(1.0)) * base_rect.width() * (eff_sx / 100.0))
                        .max(2.0);
                    let sh = ((dh / canvas_h.max(1.0)) * base_rect.height() * (eff_sy / 100.0))
                        .max(2.0);
                    Rect::from_center_size(eff_draw_rect.center(), Vec2::new(sw, sh))
                } else {
                    eff_draw_rect
                };
                if total_rotate_deg.abs() < 1e-4
                    && crop.rotate_deg.abs() < 1e-4
                    && !clip.quick_tools.mirror_h
                {
                    let axis_uv = Rect::from_min_max(
                        Pos2::new(crop_uv_corners[0].0, crop_uv_corners[0].1),
                        Pos2::new(crop_uv_corners[2].0, crop_uv_corners[2].1),
                    );
                    clip_painter.image(paint_tex_id, paint_draw_rect, axis_uv, paint_tint);
                } else if stab_roll_deg.abs() > 1e-3 {
                    let roll_rad = stab_roll_deg.to_radians().abs();
                    let roll_scale = 1.0 + roll_rad * 0.75;
                    let roll_clip = visible_canvas_clip.intersect(paint_draw_rect);
                    let roll_painter = ui.painter().with_clip_rect(roll_clip);
                    paint_rotated_image_quad_uv(
                        &roll_painter,
                        paint_tex_id,
                        paint_draw_rect.center(),
                        paint_draw_rect.size() * roll_scale,
                        total_rotate_deg.to_radians(),
                        clip.quick_tools.mirror_h,
                        crop_uv_corners,
                        paint_tint,
                    );
                } else {
                    paint_rotated_image_quad_uv(
                        &clip_painter,
                        paint_tex_id,
                        paint_draw_rect.center(),
                        paint_draw_rect.size(),
                        total_rotate_deg.to_radians(),
                        clip.quick_tools.mirror_h,
                        crop_uv_corners,
                        paint_tint,
                    );
                }
                // `Video > Basic > Relight` live multi-light shader mesh overlay.
                paint_clip_relight_overlay(
                    ui,
                    clip,
                    display_sample_secs,
                    eff_draw_rect,
                    visible_canvas_clip,
                );
            }
            if let Some((_, ci)) = cur_layer_img {
                prev_layer_img = Some(ci);
            }
        }
    }

    if !state.is_playing {
        ui_state.seek_worker.retain_slots(&active_video_slots);
        if !scrubbing_now {
            ui_state.timeline_seek_dirty = false;
            ui_state.timeline_still_key = topmost_still_key;
        }
    }
}

/// Collects visible visual (`Video`/`Photo`) Timeline clips spanning `sample_secs`, ordered
/// topmost-track first (Audio clips are excluded so they never draw a transform box on the canvas).
pub(super) fn active_visible_clips_at(state: &EditorWorkspaceState, sample_secs: f64) -> Vec<u64> {
    state
        .active_visible_video_clips_at(sample_secs)
        .into_iter()
        .rev()
        .map(|(c, _)| c.id)
        .collect()
}

/// Collects visible visual (`Video`/`Photo`) Timeline clips spanning the current playhead, ordered
/// topmost-track first.
pub(super) fn active_visible_clips_at_playhead(state: &EditorWorkspaceState) -> Vec<u64> {
    active_visible_clips_at(state, state.timeline_playhead_secs)
}

/// Computes the base canvas rect for `clip` at `Scale = 100%`:
/// - Regular Video/Photo layers preserve aspect ratio to fill `base_rect`.
/// - CapCut `10.2.0.4372` Sticker clips (`frame_006.png`, `frame_011.png`) fit proportionally
///   within `42%` of `base_rect`'s shorter side so `Scale = 100%` is natural compact size and
///   the white `EditControl.qml` selection frame hugs the sticker tightly.
pub(super) fn fit_clip_base_rect_in_canvas(
    clip: &TimelineClip,
    base_rect: Rect,
    eff_src_w: f32,
    eff_src_h: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> Rect {
    if let Some(shape) = clip.shape_spec() {
        // Exact CapCut `10.2.0.4372` `Vector image` (`ContourVectorView`) 1:1 canvas-pixel sizing:
        // e.g. `569×569` on `1920×1080` renders at `569/1920` width × `569/1080` height at `Scale = 100%`.
        let (sw, sh) = shape.effective_dimensions();
        let w = ((sw / canvas_w.max(1.0)) * base_rect.width()).max(2.0);
        let h = ((sh / canvas_h.max(1.0)) * base_rect.height()).max(2.0);
        return Rect::from_center_size(base_rect.center(), Vec2::new(w, h));
    }
    if clip.is_sticker_clip() {
        let max_side = (base_rect.width().min(base_rect.height()) * 0.42).max(24.0);
        let aspect = eff_src_w.max(1.0) / eff_src_h.max(1.0);
        let (w, h) = if aspect >= 1.0 {
            (max_side, (max_side / aspect).max(1.0))
        } else {
            ((max_side * aspect).max(1.0), max_side)
        };
        return Rect::from_center_size(base_rect.center(), Vec2::new(w, h));
    }
    fit_media_rect_in_canvas(base_rect, eff_src_w, eff_src_h)
}

/// Returns `(unit_x, unit_y)` screen pixels per Inspector `Position X/Y` unit for `clip`:
/// - CapCut `10.2.0.4372` Sticker clips (`draft_content.json`: `pos_x = transform.x * canvas_w`,
///   where `transform.x = ±1.0` maps to half-canvas extent `±base_rect.width()/2`) use exact
///   canvas half-extent units `(base_rect.width() / (2 * canvas_w), base_rect.height() / (2 * canvas_h))`.
/// - Regular Video/Photo clips use `media_fit.width() / eff_src_w`.
pub(super) fn clip_transform_position_units(
    clip: &TimelineClip,
    media_fit: Rect,
    base_rect: Rect,
    eff_src_w: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> (f32, f32) {
    if clip.is_sticker_clip() {
        let ux = (base_rect.width() / (2.0 * canvas_w.max(1.0))).max(1e-5);
        let uy = (base_rect.height() / (2.0 * canvas_h.max(1.0))).max(1e-5);
        (ux, uy)
    } else {
        let u = (media_fit.width() / eff_src_w.max(1.0)).max(1e-5);
        (u, u)
    }
}

/// Applies a clip's `Transform` (`Scale`, `Position X/Y`) respecting CapCut's exact coordinate
/// units for both regular Video/Photo layers and Sticker clips.
pub(super) fn apply_clip_transform_rect(
    clip: &TimelineClip,
    media_fit: Rect,
    base_rect: Rect,
    eff_src_w: f32,
    canvas_w: f32,
    canvas_h: f32,
    tf: &VideoTransform,
) -> Rect {
    let sx = tf.scale_x / 100.0;
    let sy = if tf.uniform_scale { sx } else { tf.scale_y / 100.0 };
    let (ux, uy) =
        clip_transform_position_units(clip, media_fit, base_rect, eff_src_w, canvas_w, canvas_h);
    let center = media_fit.center() + Vec2::new(tf.pos_x * ux, -tf.pos_y * uy);
    Rect::from_center_size(center, Vec2::new(media_fit.width() * sx, media_fit.height() * sy))
}

/// Paints the live CapCut `10.2.0.4372` hovered or single-clicked Sticker card preview
/// (`Previewing — Stickers`) centered inside `target_rect` at `42%` of the frame short side,
/// scrubbing or animating `.awebp` frames live.
#[allow(clippy::too_many_arguments)]
fn paint_previewing_sticker_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    stage_rect: Rect,
    target_rect: Rect,
    preview: &super::stickers_panel_ui::StickerPreviewState,
    now: f64,
    uv: Rect,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let max_side = (target_rect.width().min(target_rect.height()) * 0.42).max(28.0);
    let elapsed = preview
        .scrub_secs
        .unwrap_or_else(|| (now - preview.started_at).max(0.0));

    let anim_tex = preview.anim_path.as_deref().and_then(|ap| {
        super::sticker_catalog_win::with_sticker_anim_cache(ui.ctx(), |ac| {
            ac.sample_frame(ui.ctx(), &preview.id, ap, elapsed)
        })
        .map(|(tex, sz, is_multi)| {
            if is_multi
                && preview.scrub_secs.is_none()
                && !cfg!(test)
                && ui.input(|i| i.focused)
            {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
            (tex, sz)
        })
    });
    let resolved = anim_tex.or_else(|| {
        let tp = preview.thumb_path.as_deref()?;
        super::sticker_catalog_win::with_sticker_texture_cache(ui.ctx(), |tc| {
            tc.get_or_request_thumb(ui.ctx(), &preview.id, tp)
        })
    });

    if let Some((tex, [tw, th])) = resolved {
        let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
        let (w, h) = if aspect >= 1.0 {
            (max_side, (max_side / aspect).max(1.0))
        } else {
            ((max_side * aspect).max(1.0), max_side)
        };
        let dst = Rect::from_center_size(target_rect.center(), Vec2::new(w, h));
        painter.image(tex.id(), dst, uv, Color32::WHITE);
    } else if let Some((motif, accent)) = preview.builtin_motif {
        if let ::timeline::StickerVisualMotif::ShapeOutline(shape_kind) = motif {
            if shape_kind == ::timeline::StickerShapeKind::AnchorBox {
                // CapCut `10.2.0.4372` `pc_shape_player_custom_preview`: clicking the `Custom`
                // shape card shows the clean white capsule hint without drawing a fake grey box.
                let stage_painter = ui.painter().with_clip_rect(stage_rect);
                super::custom_shape_pen::paint_vector_drawing_toast(
                    ui,
                    &stage_painter,
                    stage_rect,
                    "Click \"+\" to start drawing",
                    false,
                    cleartype_text,
                );
                return;
            }
            let spec = ::timeline::ClipShapeSpec::default_for(shape_kind);
            let (tex, [tw, th], _) =
                super::shape_render::resolve_shape_texture(ui.ctx(), u64::MAX - 7, &spec, 1920.0);
            let aspect = (tw.max(1) as f32) / (th.max(1) as f32);
            let (w, h) = if aspect >= 1.0 {
                (max_side, (max_side / aspect).max(1.0))
            } else {
                ((max_side * aspect).max(1.0), max_side)
            };
            let dst = Rect::from_center_size(target_rect.center(), Vec2::new(w, h));
            painter.image(tex.id(), dst, uv, Color32::WHITE);
        } else {
            let dst = Rect::from_center_size(target_rect.center(), Vec2::splat(max_side));
            super::sticker_raster::paint_sticker_card_artwork(painter, dst, motif, accent);
        }
    }
}

/// Resolves a clip's `(src_w, media_fit, draw_rect, geometry)` on the Player canvas at
/// `sample_secs` (evaluating any active Transform keyframes).
pub(super) fn resolve_clip_edit_layout(
    state: &EditorWorkspaceState,
    clip: &TimelineClip,
    sample_secs: f64,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
) -> (f32, Rect, Rect, PlayerEditControlGeometry) {
    let (src_w, src_h) = if let Some(shape) = clip.shape_spec() {
        shape.effective_dimensions()
    } else {
        state
            .media_by_id(clip.media_id)
            .filter(|a| a.width > 0 && a.height > 0)
            .map_or((canvas_w, canvas_h), |a| (a.width as f32, a.height as f32))
    };
    let (eff_src_w, eff_src_h) = clip.meta.crop.cropped_dimensions(src_w, src_h);
    let media_fit = fit_clip_base_rect_in_canvas(
        clip,
        base_rect,
        eff_src_w,
        eff_src_h,
        canvas_w,
        canvas_h,
    );
    let eff_tf = clip.effective_transform_at(sample_secs);
    let draw_rect = apply_clip_transform_rect(
        clip,
        media_fit,
        base_rect,
        eff_src_w,
        canvas_w,
        canvas_h,
        &eff_tf,
    );
    let geom = compute_player_edit_geometry(draw_rect, eff_tf.rotate_deg);
    (eff_src_w, media_fit, draw_rect, geom)
}

/// Helper geometry for CapCut `10.2.0.4372` `ContourVectorView` Shape gizmo handles.
#[inline]
fn shape_gizmo_axes(rot_deg: f32) -> (Vec2, Vec2) {
    let rad = rot_deg.to_radians();
    (Vec2::new(rad.cos(), rad.sin()), Vec2::new(-rad.sin(), rad.cos()))
}

/// Exact CapCut `10.2.0.4372` `ContourVectorBrush::paint` (`VECreator.dll` `0x182611d48`):
/// `QRectF(-8.0, 16.0, 16.0, 16.0)` -> center sits `24.0px` perpendicular (`+90° CW`) from midpoint.
const LINE_ROT_BTN_OFFSET: f32 = 24.0;

/// Computes `(p0_screen, p1_screen, rot_btn_center)` for CapCut `10.2.0.4372` two-point
/// `Line` / `Arrow` (`isTwoPointsLine`), matching `frame_004` / `frame_016` / `frame_021`.
pub(super) fn compute_line_endpoints_screen(
    center: Pos2,
    spec: &::timeline::ClipShapeSpec,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    eff_tf: &VideoTransform,
) -> (Pos2, Pos2, Pos2) {
    let (dx, dy) = spec.line_vector_px();
    let (eff_sx, eff_sy) = eff_tf.effective_scales();
    let kx = (base_rect.width() / canvas_w.max(1.0)) * (eff_sx / 100.0);
    let ky = (base_rect.height() / canvas_h.max(1.0)) * (eff_sy / 100.0);
    let (ux, uy) = shape_gizmo_axes(eff_tf.rotate_deg);
    let half = ux * (dx * 0.5 * kx) + uy * (dy * 0.5 * ky);
    let p0 = center - half;
    let p1 = center + half;
    let seg = p1 - p0;
    let seg_dir = if seg.length_sq() > 1e-4 {
        seg.normalized()
    } else {
        ux
    };
    // +90° CW perpendicular in screen Y-down coords (below midpoint at 0°, rotating with segment).
    let seg_normal = Vec2::new(-seg_dir.y, seg_dir.x);
    let rot_btn_center = center + seg_normal * LINE_ROT_BTN_OFFSET;
    (p0, p1, rot_btn_center)
}

#[inline]
fn dist_point_to_segment_2d(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let denom = ab.length_sq();
    let t = if denom > 1e-6 {
        ((p - a).dot(ab) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

#[inline]
fn shape_gizmo_corner_pos(geom: PlayerEditControlGeometry, corner_idx: u8) -> Pos2 {
    match corner_idx {
        0 => geom.lt,
        1 => geom.rt,
        2 => geom.rb,
        _ => geom.lb,
    }
}

#[inline]
fn shape_gizmo_edge_pos(geom: PlayerEditControlGeometry, edge_idx: u8) -> Pos2 {
    match edge_idx {
        0 => Pos2::new((geom.lt.x + geom.rt.x) * 0.5, (geom.lt.y + geom.rt.y) * 0.5),
        1 => Pos2::new((geom.rt.x + geom.rb.x) * 0.5, (geom.rt.y + geom.rb.y) * 0.5),
        2 => Pos2::new((geom.lb.x + geom.rb.x) * 0.5, (geom.lb.y + geom.rb.y) * 0.5),
        _ => Pos2::new((geom.lt.x + geom.lb.x) * 0.5, (geom.lt.y + geom.lb.y) * 0.5),
    }
}

/// Computes the exact screen positions of ALL interior corner-radius white dots for `spec` on
/// CapCut `10.2.0.4372` `ContourVectorView`:
/// - `Rectangle`: 4 dots along the 45° corner diagonals (merging to 2 dots on full capsule)
/// - `Triangle`: 3 dots strictly inside its 3 polygon vertices (top apex + BL + BR)
/// - `Parallelogram` / `Trapezoid` / `Custom`: N dots strictly inside each polygon vertex
/// - `Circle` / `Line` / `Arrow`: 0 dots
fn shape_gizmo_corner_radius_dots(
    spec: &::timeline::ClipShapeSpec,
    geom: PlayerEditControlGeometry,
) -> Vec<(u8, Pos2, f32)> {
    if !spec.supports_corner_radius() || geom.size.x.min(geom.size.y) < 24.0 {
        return Vec::new();
    }
    let (ux, uy) = shape_gizmo_axes(geom.rotation_deg);
    let (r_max, fillet_verts) = spec.polygon_fillet_geometry(geom.size.x * 0.5, geom.size.y * 0.5);
    if fillet_verts.is_empty() || r_max <= 1.0 {
        return Vec::new();
    }
    fillet_verts
        .into_iter()
        .enumerate()
        .map(|(i, (v, bis, sin_ht))| {
            let idx = i as u8;
            let rad_pct = shape_corner_radius_for(spec, idx);
            let max_bis_d = r_max / sin_ht.max(0.15);
            let min_bis_d = (14.0 / sin_ht.max(0.35)).min(max_bis_d * 0.45);
            let frac = (rad_pct / 100.0).clamp(0.0, 1.0);
            let dist = min_bis_d + frac * (max_bis_d - min_bis_d).max(0.0);
            let lx = v[0] + bis[0] * dist;
            let ly = v[1] + bis[1] * dist;
            let screen_p = geom.center + ux * lx + uy * ly;
            (idx, screen_p, rad_pct)
        })
        .collect()
}

/// Returns the active radius percentage (`0..=100`) for corner `corner_idx` (`0=TL, 1=TR, 2=BR, 3=BL`).
#[inline]
fn shape_corner_radius_for(spec: &::timeline::ClipShapeSpec, corner_idx: u8) -> f32 {
    if !spec.radius_enabled {
        0.0
    } else if spec.supports_per_corner_radius() && spec.per_corner_enabled {
        spec.corner_radii[(corner_idx as usize).min(3)].clamp(0.0, 100.0)
    } else {
        spec.corner_radius.clamp(0.0, 100.0)
    }
}

/// Paints a rotated rounded capsule pill (`w × h`, `r = min(w,h)/2`) for `ContourVectorView`
/// edge midpoint resize handles (`frame_005`, `frame_023`, `frame_024`, `frame_026`).
fn paint_rotated_capsule_pill(
    painter: &egui::Painter,
    center: Pos2,
    width: f32,
    height: f32,
    rot_deg: f32,
    fill: Color32,
    stroke: Stroke,
) {
    if rot_deg.abs() < 1e-3 {
        let r = Rect::from_center_size(center, Vec2::new(width, height));
        let cr = CornerRadius::same((width.min(height) * 0.5).round().max(1.0) as u8);
        painter.rect_filled(r, cr, fill);
        if stroke.width > 0.0 {
            painter.rect_stroke(r, cr, stroke, StrokeKind::Outside);
        }
        return;
    }
    let (ux, uy) = shape_gizmo_axes(rot_deg);
    let hw = width * 0.5;
    let hh = height * 0.5;
    let pts = vec![
        center - ux * hw - uy * hh,
        center + ux * hw - uy * hh,
        center + ux * hw + uy * hh,
        center - ux * hw + uy * hh,
    ];
    painter.add(Shape::convex_polygon(pts, fill, stroke));
}

/// Runs CapCut 10.0 `EditControl.qml` + `10.2.0.4372` `ContourVectorView` pointer interaction
/// (drag-move, corner/edge resize, interior corner-radius dots, rotate, top-left close/delete on
/// non-shape clips, and canvas click-to-select/deselect).
#[allow(clippy::too_many_arguments)]
pub(super) fn update_player_edit_control_interaction(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    minimap_rect: Option<Rect>,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> Option<PlayerEditHoverTarget> {
    let (pointer_pos, primary_pressed, primary_down, ctrl_held, shift_held, alt_held, esc_pressed) =
        ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.ctrl || i.modifiers.command,
                i.modifiers.shift,
                i.modifiers.alt,
                i.key_pressed(egui::Key::Escape),
            )
        });

    // 1. Continue, cancel, or commit an active Player EditControl / ContourVectorView drag.
    if let Some(mut drag) = ui_state.player_edit_drag.take() {
        if esc_pressed {
            state.timeline_clips = drag.undo_snapshot;
            ui.ctx().request_repaint();
            return None;
        }
        let clip_exists = state.timeline_clips.iter().any(|c| c.id == drag.clip_id);
        if !clip_exists {
            return None;
        }
        if !primary_down {
            let moved = match drag.mode {
                PlayerEditDragMode::Move { moved, .. }
                | PlayerEditDragMode::Scale { moved, .. }
                | PlayerEditDragMode::Rotate { moved, .. }
                | PlayerEditDragMode::ShapeResizeCorner { moved, .. }
                | PlayerEditDragMode::ShapeResizeEdge { moved, .. }
                | PlayerEditDragMode::ShapeCornerRadius { moved, .. }
                | PlayerEditDragMode::ShapeLineEndpoint { moved, .. } => moved,
            };
            if moved && state.timeline_clips != drag.undo_snapshot {
                state.timeline_undo_stack.push(drag.undo_snapshot);
                state.timeline_redo_stack.clear();
            }
            ui.ctx().request_repaint();
            return None;
        }

        if let Some(pos) = pointer_pos {
            let clip_snapshot = state
                .timeline_clips
                .iter()
                .find(|c| c.id == drag.clip_id)
                .cloned();
            if let Some(clip_snap) = clip_snapshot {
                let playhead_t = state.timeline_playhead_secs;
                let eff_tf = clip_snap.effective_transform_at(playhead_t);
                let (src_w, media_fit, draw_rect, geom) = resolve_clip_edit_layout(
                    state,
                    &clip_snap,
                    playhead_t,
                    base_rect,
                    canvas_w,
                    canvas_h,
                );
                let (unit_x, unit_y) = clip_transform_position_units(
                    &clip_snap,
                    media_fit,
                    base_rect,
                    src_w,
                    canvas_w,
                    canvas_h,
                );
                let uniform_scale = eff_tf.uniform_scale;
                let cur_rot = eff_tf.rotate_deg;

                match &mut drag.mode {
                    PlayerEditDragMode::Move {
                        grab_offset,
                        press_pos,
                        moved,
                    } => {
                        if *moved || (pos - *press_pos).length() >= 1.5 {
                            *moved = true;
                            let candidate_center = pos - *grab_offset;
                            let (snapped_center, guides) = apply_player_edit_move_snap(
                                candidate_center,
                                draw_rect.size(),
                                cur_rot,
                                base_rect,
                                ui_state.player_operator_safe_area,
                                ctrl_held,
                            );
                            drag.guides = guides;
                            if let Some(c) =
                                state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                            {
                                let nx = ((snapped_center.x - media_fit.center().x) / unit_x)
                                    .clamp(-9999.0, 9999.0);
                                let ny = (-(snapped_center.y - media_fit.center().y) / unit_y)
                                    .clamp(-9999.0, 9999.0);
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::PosX,
                                    nx,
                                    playhead_t,
                                );
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::PosY,
                                    ny,
                                    playhead_t,
                                );
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                    PlayerEditDragMode::Scale {
                        start_pos,
                        center_pos,
                        offset_pos,
                        overturn,
                        start_scale_x,
                        start_scale_y,
                        moved,
                        ..
                    } => {
                        if *moved || (pos - *start_pos).length() >= 0.5 {
                            *moved = true;
                            let radio_w = (pos.x - start_pos.x) * overturn.x / offset_pos.x.max(1.0);
                            let radio_h = (pos.y - start_pos.y) * overturn.y / offset_pos.y.max(1.0);
                            let (raw_sx, raw_sy) = if uniform_scale {
                                let radio = (radio_w + radio_h) * 0.5;
                                (*start_scale_x * (1.0 + radio), *start_scale_y * (1.0 + radio))
                            } else {
                                (
                                    *start_scale_x * (1.0 + radio_w),
                                    *start_scale_y * (1.0 + radio_h),
                                )
                            };
                            let (sx, sy, guides) = apply_player_edit_scale_snap(
                                raw_sx,
                                raw_sy,
                                uniform_scale,
                                *center_pos,
                                media_fit.size(),
                                cur_rot,
                                base_rect,
                                ui_state.player_operator_safe_area,
                                ctrl_held,
                            );
                            drag.guides = guides;
                            if let Some(c) =
                                state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                            {
                                let sy_eff = if uniform_scale { sx } else { sy };
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::ScaleX,
                                    sx,
                                    playhead_t,
                                );
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::ScaleY,
                                    sy_eff,
                                    playhead_t,
                                );
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                    PlayerEditDragMode::Rotate {
                        center_pos,
                        last_vec,
                        base_deg,
                        unwrapped_delta_deg,
                        moved,
                    } => {
                        let cur_vec = pos - *center_pos;
                        if cur_vec.length_sq() > 4.0 && last_vec.length_sq() > 4.0 {
                            let cross = last_vec.x * cur_vec.y - last_vec.y * cur_vec.x;
                            let dot = last_vec.x * cur_vec.x + last_vec.y * cur_vec.y;
                            let step_deg = cross.atan2(dot).to_degrees();
                            if step_deg.abs() > 1e-4 {
                                *moved = true;
                                *unwrapped_delta_deg += step_deg;
                                *last_vec = cur_vec;
                                let raw_deg = *base_deg + *unwrapped_delta_deg;
                                let snapped_deg = apply_player_edit_rotate_snap(raw_deg, ctrl_held);
                                if let Some(c) =
                                    state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                                {
                                    ::timeline::write_clip_transform_channel(
                                        c,
                                        capcut_core::editor::TransformChannel::RotateDeg,
                                        snapped_deg,
                                        playhead_t,
                                    );
                                }
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                    PlayerEditDragMode::ShapeResizeCorner {
                        center_pos,
                        start_w_px,
                        start_h_px,
                        scale_x_ratio,
                        scale_y_ratio,
                        lock_aspect,
                        moved,
                        ..
                    } => {
                        // Exact CapCut `ContourVectorView` symmetric corner resize:
                        // directly updates `Size W / H` while keeping `Scale = 100%` & `Position` pinned!
                        let (ux, uy) = shape_gizmo_axes(cur_rot);
                        let rel = pos - *center_pos;
                        let mut half_w_scr = rel.dot(ux).abs().max(2.0);
                        let mut half_h_scr = rel.dot(uy).abs().max(2.0);
                        let mut guides = PlayerEditSnapGuides::default();
                        if !ctrl_held && cur_rot.abs() < 1e-3 {
                            let snap_eps = 4.5_f32;
                            if ((center_pos.x - half_w_scr) - base_rect.min.x).abs() <= snap_eps {
                                half_w_scr = (center_pos.x - base_rect.min.x).abs().max(2.0);
                                guides.line_l = true;
                            } else if ((center_pos.x + half_w_scr) - base_rect.max.x).abs() <= snap_eps {
                                half_w_scr = (base_rect.max.x - center_pos.x).abs().max(2.0);
                                guides.line_r = true;
                            }
                            if ((center_pos.y - half_h_scr) - base_rect.min.y).abs() <= snap_eps {
                                half_h_scr = (center_pos.y - base_rect.min.y).abs().max(2.0);
                                guides.line_t = true;
                            } else if ((center_pos.y + half_h_scr) - base_rect.max.y).abs() <= snap_eps {
                                half_h_scr = (base_rect.max.y - center_pos.y).abs().max(2.0);
                                guides.line_b = true;
                            }
                            if (center_pos.x - base_rect.center().x).abs() <= 1.5 {
                                guides.line_v = guides.line_l || guides.line_r;
                            }
                            if (center_pos.y - base_rect.center().y).abs() <= 1.5 {
                                guides.line_h = guides.line_t || guides.line_b;
                            }
                        }
                        drag.guides = guides;
                        let px_per_cx = ((base_rect.width() / canvas_w.max(1.0)) * *scale_x_ratio).max(1e-5);
                        let px_per_cy = ((base_rect.height() / canvas_h.max(1.0)) * *scale_y_ratio).max(1e-5);
                        let mut new_w = (2.0 * half_w_scr / px_per_cx).clamp(1.0, 9999.0);
                        let mut new_h = (2.0 * half_h_scr / px_per_cy).clamp(1.0, 9999.0);
                        if *lock_aspect || shift_held {
                            let ar = (*start_w_px / start_h_px.max(1.0)).max(0.01);
                            if (new_w / start_w_px.max(1.0) - 1.0).abs()
                                >= (new_h / start_h_px.max(1.0) - 1.0).abs()
                            {
                                new_h = (new_w / ar).clamp(1.0, 9999.0);
                            } else {
                                new_w = (new_h * ar).clamp(1.0, 9999.0);
                            }
                        }
                        if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                            && let Some(sh) = c.shape_spec_mut()
                        {
                            let rw = new_w.round().clamp(1.0, 9999.0);
                            let rh = new_h.round().clamp(1.0, 9999.0);
                            if (sh.width_px - rw).abs() > 0.5 || (sh.height_px - rh).abs() > 0.5 {
                                sh.width_px = rw;
                                sh.height_px = rh;
                                *moved = true;
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                    PlayerEditDragMode::ShapeResizeEdge {
                        edge_idx,
                        center_pos,
                        scale_x_ratio,
                        scale_y_ratio,
                        moved,
                    } => {
                        // Exact CapCut `ContourVectorView` edge pill resize:
                        // Top/Bottom updates `H` only; Left/Right updates `W` only; `Scale` stays `100%`!
                        let (ux, uy) = shape_gizmo_axes(cur_rot);
                        let rel = pos - *center_pos;
                        let mut guides = PlayerEditSnapGuides::default();
                        let is_vertical = *edge_idx == 0 || *edge_idx == 2;
                        if is_vertical {
                            let mut half_h_scr = rel.dot(uy).abs().max(2.0);
                            if !ctrl_held && cur_rot.abs() < 1e-3 {
                                let snap_eps = 4.5_f32;
                                if ((center_pos.y - half_h_scr) - base_rect.min.y).abs() <= snap_eps {
                                    half_h_scr = (center_pos.y - base_rect.min.y).abs().max(2.0);
                                    guides.line_t = true;
                                } else if ((center_pos.y + half_h_scr) - base_rect.max.y).abs() <= snap_eps {
                                    half_h_scr = (base_rect.max.y - center_pos.y).abs().max(2.0);
                                    guides.line_b = true;
                                }
                                if (center_pos.x - base_rect.center().x).abs() <= 1.5 {
                                    guides.line_v = true;
                                }
                            }
                            drag.guides = guides;
                            let px_per_cy =
                                ((base_rect.height() / canvas_h.max(1.0)) * *scale_y_ratio).max(1e-5);
                            let rh = (2.0 * half_h_scr / px_per_cy).round().clamp(1.0, 9999.0);
                            if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                                && let Some(sh) = c.shape_spec_mut()
                                && (sh.height_px - rh).abs() > 0.5
                            {
                                sh.height_px = rh;
                                *moved = true;
                            }
                        } else {
                            let mut half_w_scr = rel.dot(ux).abs().max(2.0);
                            if !ctrl_held && cur_rot.abs() < 1e-3 {
                                let snap_eps = 4.5_f32;
                                if ((center_pos.x - half_w_scr) - base_rect.min.x).abs() <= snap_eps {
                                    half_w_scr = (center_pos.x - base_rect.min.x).abs().max(2.0);
                                    guides.line_l = true;
                                } else if ((center_pos.x + half_w_scr) - base_rect.max.x).abs() <= snap_eps {
                                    half_w_scr = (base_rect.max.x - center_pos.x).abs().max(2.0);
                                    guides.line_r = true;
                                }
                                if (center_pos.y - base_rect.center().y).abs() <= 1.5 {
                                    guides.line_h = true;
                                }
                            }
                            drag.guides = guides;
                            let px_per_cx =
                                ((base_rect.width() / canvas_w.max(1.0)) * *scale_x_ratio).max(1e-5);
                            let rw = (2.0 * half_w_scr / px_per_cx).round().clamp(1.0, 9999.0);
                            if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                                && let Some(sh) = c.shape_spec_mut()
                                && (sh.width_px - rw).abs() > 0.5
                            {
                                sh.width_px = rw;
                                *moved = true;
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                    PlayerEditDragMode::ShapeCornerRadius {
                        corner_idx,
                        per_corner,
                        moved,
                    } => {
                        // Exact CapCut `ContourVectorView` polygon vertex bisector corner-radius drag (`0..=100`).
                        if let Some(shape_ref) = clip_snap.shape_spec() {
                            let (ux, uy) = shape_gizmo_axes(cur_rot);
                            let rel = pos - geom.center;
                            let loc_x = rel.dot(ux);
                            let loc_y = rel.dot(uy);
                            let (r_max, fillet_verts) = shape_ref
                                .polygon_fillet_geometry(geom.size.x * 0.5, geom.size.y * 0.5);
                            if let Some(&(v, bis, sin_ht)) =
                                fillet_verts.get((*corner_idx as usize).min(fillet_verts.len().saturating_sub(1)))
                                && r_max > 1.0
                            {
                                let max_bis_d = r_max / sin_ht.max(0.15);
                                let min_bis_d = (14.0 / sin_ht.max(0.35)).min(max_bis_d * 0.45);
                                let proj = (loc_x - v[0]) * bis[0] + (loc_y - v[1]) * bis[1];
                                let frac =
                                    ((proj - min_bis_d) / (max_bis_d - min_bis_d).max(1.0)).clamp(0.0, 1.0);
                                let new_rad = (frac * 100.0).round().clamp(0.0, 100.0);

                                // Show vertical/horizontal cyan axis guide when active vertex bisector sits on canvas centerline (`frame_006`/`frame_008`).
                                let mut guides = PlayerEditSnapGuides::default();
                                if cur_rot.abs() < 1e-3 {
                                    if v[0].abs() < 1.0 && (geom.center.x - base_rect.center().x).abs() <= 1.5 {
                                        guides.line_v = true;
                                    }
                                    if v[1].abs() < 1.0 && (geom.center.y - base_rect.center().y).abs() <= 1.5 {
                                        guides.line_h = true;
                                    }
                                }
                                drag.guides = guides;

                                if let Some(c) =
                                    state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                                    && let Some(sh) = c.shape_spec_mut()
                                {
                                    sh.radius_enabled = true;
                                    if *per_corner && sh.supports_per_corner_radius() {
                                        if !sh.per_corner_enabled {
                                            sh.corner_radii = [sh.corner_radius; 4];
                                            sh.per_corner_enabled = true;
                                        }
                                        let idx = (*corner_idx as usize).min(3);
                                        if (sh.corner_radii[idx] - new_rad).abs() > 0.5 {
                                            sh.corner_radii[idx] = new_rad;
                                            *moved = true;
                                        }
                                    } else {
                                        sh.per_corner_enabled = false;
                                        if (sh.corner_radius - new_rad).abs() > 0.5 {
                                            sh.corner_radius = new_rad;
                                            sh.corner_radii = [new_rad; 4];
                                            *moved = true;
                                        }
                                    }
                                }
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                    PlayerEditDragMode::ShapeLineEndpoint {
                        endpoint_idx,
                        anchor_screen,
                        scale_x_ratio,
                        scale_y_ratio,
                        moved,
                    } => {
                        // Exact CapCut `10.2.0.4372` two-point `Line`/`Arrow` (`isTwoPointsLine`) drag:
                        // pins the opposite endpoint `anchor_screen`, updates `(line_dx, line_dy)`,
                        // `Size W/H`, and midpoint `Position X/Y` live while snapping to canvas center/edges!
                        let mut snapped = pos;
                        let mut guides = PlayerEditSnapGuides::default();
                        if !ctrl_held {
                            let snap_eps = 4.5_f32;
                            if (snapped.x - base_rect.center().x).abs() <= snap_eps {
                                snapped.x = base_rect.center().x;
                                guides.line_v = true;
                            } else if (snapped.x - base_rect.min.x).abs() <= snap_eps {
                                snapped.x = base_rect.min.x;
                                guides.line_l = true;
                            } else if (snapped.x - base_rect.max.x).abs() <= snap_eps {
                                snapped.x = base_rect.max.x;
                                guides.line_r = true;
                            }
                            if (snapped.y - base_rect.center().y).abs() <= snap_eps {
                                snapped.y = base_rect.center().y;
                                guides.line_h = true;
                            } else if (snapped.y - base_rect.min.y).abs() <= snap_eps {
                                snapped.y = base_rect.min.y;
                                guides.line_t = true;
                            } else if (snapped.y - base_rect.max.y).abs() <= snap_eps {
                                snapped.y = base_rect.max.y;
                                guides.line_b = true;
                            }
                        }
                        if shift_held {
                            let delta = snapped - *anchor_screen;
                            let len = delta.length();
                            if len > 1.0 {
                                let step = std::f32::consts::FRAC_PI_4;
                                let ang = (delta.y.atan2(delta.x) / step).round() * step;
                                snapped = *anchor_screen + Vec2::new(ang.cos() * len, ang.sin() * len);
                            }
                        }
                        drag.guides = guides;

                        if (snapped - *anchor_screen).length() >= 2.0 {
                            let new_center = Pos2::new(
                                (snapped.x + anchor_screen.x) * 0.5,
                                (snapped.y + anchor_screen.y) * 0.5,
                            );
                            let dv_scr = if *endpoint_idx == 0 {
                                *anchor_screen - snapped
                            } else {
                                snapped - *anchor_screen
                            };
                            let (ux, uy) = shape_gizmo_axes(cur_rot);
                            let px_per_cx =
                                ((base_rect.width() / canvas_w.max(1.0)) * *scale_x_ratio).max(1e-5);
                            let px_per_cy =
                                ((base_rect.height() / canvas_h.max(1.0)) * *scale_y_ratio).max(1e-5);
                            let new_dx = (dv_scr.dot(ux) / px_per_cx).clamp(-9999.0, 9999.0);
                            let new_dy = (dv_scr.dot(uy) / px_per_cy).clamp(-9999.0, 9999.0);
                            let nx = ((new_center.x - media_fit.center().x) / unit_x)
                                .clamp(-9999.0, 9999.0);
                            let ny = (-(new_center.y - media_fit.center().y) / unit_y)
                                .clamp(-9999.0, 9999.0);
                            if let Some(c) =
                                state.timeline_clips.iter_mut().find(|c| c.id == drag.clip_id)
                            {
                                if let Some(sh) = c.shape_spec_mut() {
                                    sh.line_dx = new_dx;
                                    sh.line_dy = new_dy;
                                    sh.width_px = new_dx.abs().round().clamp(0.0, 9999.0);
                                    sh.height_px = new_dy.abs().round().clamp(0.0, 9999.0);
                                }
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::PosX,
                                    nx,
                                    playhead_t,
                                );
                                ::timeline::write_clip_transform_channel(
                                    c,
                                    capcut_core::editor::TransformChannel::PosY,
                                    ny,
                                    playhead_t,
                                );
                                *moved = true;
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                }
            }
        }

        let active_cursor = state
            .timeline_clips
            .iter()
            .find(|c| c.id == drag.clip_id)
            .and_then(|c| {
                let rot = c
                    .effective_transform_at(state.timeline_playhead_secs)
                    .rotate_deg;
                match drag.mode {
                    PlayerEditDragMode::Scale { corner, .. } => {
                        Some(PlayerEditHoverTarget::ScaleCorner(corner, rot))
                    }
                    PlayerEditDragMode::ShapeResizeCorner { corner_idx, .. } => Some(
                        PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::Corner(corner_idx), rot),
                    ),
                    PlayerEditDragMode::ShapeResizeEdge { edge_idx, .. } => Some(
                        PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::Edge(edge_idx), rot),
                    ),
                    PlayerEditDragMode::ShapeCornerRadius { corner_idx, .. } => Some(
                        PlayerEditHoverTarget::ShapeHandle(
                            ShapeGizmoHandle::CornerRadius(corner_idx),
                            rot,
                        ),
                    ),
                    PlayerEditDragMode::ShapeLineEndpoint { endpoint_idx, .. } => Some(
                        PlayerEditHoverTarget::ShapeHandle(
                            ShapeGizmoHandle::LineEndpoint(endpoint_idx),
                            rot,
                        ),
                    ),
                    _ => None,
                }
            });
        ui_state.player_edit_drag = Some(drag);
        return active_cursor;
    }

    // 2. Idle state: check hover & press inside `canvas_rect` (respecting popups, minimap, and other drags).
    let blocked = ui_state.player_menu_open
        || ui_state.player_bar_popup.is_some()
        || ui_state.font_picker.open
        || ui_state.menu_open
        || ui_state.modify_dialog_open
        || ui_state.shortcuts_dialog_open
        || ui_state.linkage_dialog_open
        || ui_state.playhead_scrubbing
        || ui_state.dragging_media_id.is_some()
        || ui_state.dragging_timeline_clip.is_some()
        || ui_state.dragging_timeline_caption.is_some()
        || ui_state.trimming_clip.is_some()
        || ui_state.trimming_caption.is_some()
        || ui_state.dragging_volume_clip_id.is_some()
        || ui_state.dragging_fade_clip.is_some()
        || ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active);
    if blocked {
        return None;
    }

    let Some(pos) = pointer_pos else {
        return None;
    };
    if !canvas_rect.contains(pos)
        || minimap_rect.is_some_and(|r| r.contains(pos))
        || ui_state.voiceover_dialog.contains_point(pos)
    {
        return None;
    }

    let active_ids = active_visible_clips_at_playhead(state);
    let selected_clip = active_ids
        .iter()
        .copied()
        .find(|id| state.is_timeline_clip_selected(*id))
        .and_then(|id| state.timeline_clips.iter().find(|c| c.id == id).cloned());

    let dot_hit_r = PLAYER_EDIT_DOT_WIDTH * 0.5 + PLAYER_EDIT_DOT_HIT_MARGIN;
    let close_hit_r = PLAYER_EDIT_CLOSE_DOT_WIDTH * 0.5 + 2.0;
    let rot_hit_r = PLAYER_EDIT_ROT_BTN_WIDTH * 0.5 + PLAYER_EDIT_DOT_HIT_MARGIN;

    let mut hovered_target: Option<PlayerEditHoverTarget> = None;
    if let Some(ref sel) = selected_clip {
        if !state.is_track_locked(sel.track_index) {
            let (_, _, _, geom) = resolve_clip_edit_layout(
                state,
                sel,
                state.timeline_playhead_secs,
                base_rect,
                canvas_w,
                canvas_h,
            );
            if let Some(shape) = sel.shape_spec() {
                if shape.is_line_shape() {
                    // CapCut `10.2.0.4372` `isTwoPointsLine`: ONLY 2 endpoint handles (no box/edges/radii).
                    let sel_eff = sel.effective_transform_at(state.timeline_playhead_secs);
                    let (p0, p1, _) = compute_line_endpoints_screen(
                        geom.center,
                        shape,
                        base_rect,
                        canvas_w,
                        canvas_h,
                        &sel_eff,
                    );
                    if pos.distance(p0) <= 9.0 {
                        hovered_target = Some(PlayerEditHoverTarget::ShapeHandle(
                            ShapeGizmoHandle::LineEndpoint(0),
                            geom.rotation_deg,
                        ));
                    } else if pos.distance(p1) <= 9.0 {
                        hovered_target = Some(PlayerEditHoverTarget::ShapeHandle(
                            ShapeGizmoHandle::LineEndpoint(1),
                            geom.rotation_deg,
                        ));
                    }
                } else {
                    // CapCut `10.2.0.4372` `ContourVectorView` closed-shape handle hit-test priority:
                    // 1) All 4 corners (`TL`, `TR`, `BR`, `BL`), 2) 4 edge midpoint pills,
                    // 3) N interior polygon-vertex corner-radius white dots.
                    for cidx in 0..4u8 {
                        if pos.distance(shape_gizmo_corner_pos(geom, cidx)) <= dot_hit_r {
                            hovered_target = Some(PlayerEditHoverTarget::ShapeHandle(
                                ShapeGizmoHandle::Corner(cidx),
                                geom.rotation_deg,
                            ));
                            break;
                        }
                    }
                    if hovered_target.is_none() && geom.dots_visible {
                        for eidx in 0..4u8 {
                            let ep = shape_gizmo_edge_pos(geom, eidx);
                            let pill_sz = if eidx == 0 || eidx == 2 {
                                Vec2::new(20.0, 12.0)
                            } else {
                                Vec2::new(12.0, 20.0)
                            };
                            if point_in_rotated_box(pos, ep, pill_sz, geom.rotation_deg) {
                                hovered_target = Some(PlayerEditHoverTarget::ShapeHandle(
                                    ShapeGizmoHandle::Edge(eidx),
                                    geom.rotation_deg,
                                ));
                                break;
                            }
                        }
                    }
                    if hovered_target.is_none() {
                        for (cidx, dp, _) in shape_gizmo_corner_radius_dots(shape, geom) {
                            if pos.distance(dp) <= 8.5 {
                                hovered_target = Some(PlayerEditHoverTarget::ShapeHandle(
                                    ShapeGizmoHandle::CornerRadius(cidx),
                                    geom.rotation_deg,
                                ));
                                break;
                            }
                        }
                    }
                }
            } else if geom.dots_visible && pos.distance(geom.lt) > close_hit_r {
                for corner in [
                    PlayerEditCorner::Rb,
                    PlayerEditCorner::Rt,
                    PlayerEditCorner::Lb,
                ] {
                    if pos.distance(geom.corner_pos(corner)) <= dot_hit_r {
                        hovered_target =
                            Some(PlayerEditHoverTarget::ScaleCorner(corner, geom.rotation_deg));
                        break;
                    }
                }
            }
        }
    }

    if !primary_pressed {
        return hovered_target;
    }

    let pause_playback = |state: &mut EditorWorkspaceState, ui_state: &mut EditorUiState| {
        if state.is_playing {
            state.is_playing = false;
            ui_state.timeline_follow_suppressed = false;
            ui_state.stop_playback();
            ui_state.scrub_cache.set_playback_active(false);
        }
    };

    // Priority 1–3: active selected clip's handles (`ContourVectorView` for Shapes; `EditControl` for others).
    if let Some(ref sel) = selected_clip {
        let (_, _, _, geom) = resolve_clip_edit_layout(
            state,
            sel,
            state.timeline_playhead_secs,
            base_rect,
            canvas_w,
            canvas_h,
        );
        let locked = state.is_track_locked(sel.track_index);

        if let Some(shape) = sel.shape_spec() {
            if !locked && let Some(PlayerEditHoverTarget::ShapeHandle(handle, rot_deg)) = hovered_target {
                pause_playback(state, ui_state);
                let sel_eff = sel.effective_transform_at(state.timeline_playhead_secs);
                let (eff_sx, eff_sy) = sel_eff.effective_scales();
                let sx_r = (eff_sx / 100.0).max(0.01);
                let sy_r = (eff_sy / 100.0).max(0.01);
                let (sw, sh) = shape.effective_dimensions();
                let mode = match handle {
                    ShapeGizmoHandle::Corner(corner_idx) => PlayerEditDragMode::ShapeResizeCorner {
                        corner_idx,
                        center_pos: geom.center,
                        start_w_px: sw,
                        start_h_px: sh,
                        scale_x_ratio: sx_r,
                        scale_y_ratio: sy_r,
                        lock_aspect: shape.lock_aspect,
                        moved: false,
                    },
                    ShapeGizmoHandle::Edge(edge_idx) => PlayerEditDragMode::ShapeResizeEdge {
                        edge_idx,
                        center_pos: geom.center,
                        scale_x_ratio: sx_r,
                        scale_y_ratio: sy_r,
                        moved: false,
                    },
                    ShapeGizmoHandle::CornerRadius(corner_idx) => {
                        PlayerEditDragMode::ShapeCornerRadius {
                            corner_idx,
                            per_corner: alt_held && shape.supports_per_corner_radius(),
                            moved: false,
                        }
                    }
                    ShapeGizmoHandle::LineEndpoint(endpoint_idx) => {
                        let (p0, p1, _) = compute_line_endpoints_screen(
                            geom.center,
                            shape,
                            base_rect,
                            canvas_w,
                            canvas_h,
                            &sel_eff,
                        );
                        let anchor_screen = if endpoint_idx == 0 { p1 } else { p0 };
                        PlayerEditDragMode::ShapeLineEndpoint {
                            endpoint_idx,
                            anchor_screen,
                            scale_x_ratio: sx_r,
                            scale_y_ratio: sy_r,
                            moved: false,
                        }
                    }
                };
                ui_state.player_edit_drag = Some(PlayerEditDragState {
                    clip_id: sel.id,
                    undo_snapshot: state.timeline_clips.clone(),
                    mode,
                    guides: PlayerEditSnapGuides::default(),
                });
                ui.ctx().request_repaint();
                return Some(PlayerEditHoverTarget::ShapeHandle(handle, rot_deg));
            }
        } else {
            if !locked && pos.distance(geom.lt) <= close_hit_r {
                // CapCut `EditControl.qml:1574`: top-left `×` button deletes selected clip with undo.
                if state.delete_selected_timeline_clip() {
                    if state.timeline_clips.is_empty() {
                        pause_playback(state, ui_state);
                    }
                    ui_state.clear_timeline_still_keys();
                    ui.ctx().request_repaint();
                }
                return None;
            }

            if !locked && geom.dots_visible {
                if let Some(PlayerEditHoverTarget::ScaleCorner(corner, rot_deg)) = hovered_target {
                    pause_playback(state, ui_state);
                    let d = pos - geom.center;
                    let overturn = Vec2::new(
                        if d.x > 0.0 { 1.0 } else { -1.0 },
                        if d.y > 0.0 { 1.0 } else { -1.0 },
                    );
                    let mut offset = Vec2::new(d.x.abs(), d.y.abs());
                    if offset.x > offset.y {
                        offset.y += offset.x;
                    } else {
                        offset.x += offset.y;
                    }
                    offset.x = offset.x.max(1.0);
                    offset.y = offset.y.max(1.0);
                    let sel_eff = sel.effective_transform_at(state.timeline_playhead_secs);
                    let (eff_sx, eff_sy) = sel_eff.effective_scales();
                    ui_state.player_edit_drag = Some(PlayerEditDragState {
                        clip_id: sel.id,
                        undo_snapshot: state.timeline_clips.clone(),
                        mode: PlayerEditDragMode::Scale {
                            corner,
                            start_pos: pos,
                            center_pos: geom.center,
                            offset_pos: offset,
                            overturn,
                            start_scale_x: eff_sx,
                            start_scale_y: eff_sy,
                            moved: false,
                        },
                        guides: PlayerEditSnapGuides::default(),
                    });
                    ui.ctx().request_repaint();
                    return Some(PlayerEditHoverTarget::ScaleCorner(corner, rot_deg));
                }
            }
        }

        let active_rot_btn_center = if let Some(shape) = sel.shape_spec()
            && shape.is_line_shape()
        {
            let sel_eff = sel.effective_transform_at(state.timeline_playhead_secs);
            compute_line_endpoints_screen(geom.center, shape, base_rect, canvas_w, canvas_h, &sel_eff).2
        } else {
            geom.rot_btn_center
        };

        if !locked && pos.distance(active_rot_btn_center) <= rot_hit_r {
            pause_playback(state, ui_state);
            let mut init_vec = pos - geom.center;
            if init_vec.length_sq() < 4.0 {
                init_vec = Vec2::new(0.0, 24.0);
            }
            let sel_eff = sel.effective_transform_at(state.timeline_playhead_secs);
            ui_state.player_edit_drag = Some(PlayerEditDragState {
                clip_id: sel.id,
                undo_snapshot: state.timeline_clips.clone(),
                mode: PlayerEditDragMode::Rotate {
                    center_pos: geom.center,
                    last_vec: init_vec,
                    base_deg: sel_eff.rotate_deg,
                    unwrapped_delta_deg: 0.0,
                    moved: false,
                },
                guides: PlayerEditSnapGuides::default(),
            });
            ui.ctx().request_repaint();
            return None;
        }
    }

    // Priority 4: top-to-bottom body hit-test across all visible layers at the playhead
    // (`EditControl.qml:657` `panelViewModel.panePressed`): clicking an upper overlay selects &
    // drags it even if a lower track was previously selected; clicking an exposed lower-track
    // area selects & drags that lower layer; clicking empty canvas space deselects.
    let mut hit_clip: Option<(u64, Pos2, bool)> = None;
    for cid in active_ids {
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid) {
            let (_, _, _, geom) = resolve_clip_edit_layout(
                state,
                clip,
                state.timeline_playhead_secs,
                base_rect,
                canvas_w,
                canvas_h,
            );
            let hit = if let Some(shape) = clip.shape_spec()
                && shape.is_line_shape()
            {
                let eff_tf = clip.effective_transform_at(state.timeline_playhead_secs);
                let (p0, p1, _) = compute_line_endpoints_screen(
                    geom.center,
                    shape,
                    base_rect,
                    canvas_w,
                    canvas_h,
                    &eff_tf,
                );
                dist_point_to_segment_2d(pos, p0, p1) <= 10.0
            } else if clip.is_shape_clip() {
                let hit_size = Vec2::new(geom.size.x.max(16.0), geom.size.y.max(16.0));
                point_in_rotated_box(pos, geom.center, hit_size, geom.rotation_deg)
            } else {
                point_in_rotated_box(pos, geom.center, geom.size, geom.rotation_deg)
            };
            if hit {
                hit_clip = Some((cid, geom.center, state.is_track_locked(clip.track_index)));
                break;
            }
        }
    }

    if let Some((cid, center, locked)) = hit_clip {
        state.select_single_timeline_clip(cid);
        if !locked {
            pause_playback(state, ui_state);
            ui_state.player_edit_drag = Some(PlayerEditDragState {
                clip_id: cid,
                undo_snapshot: state.timeline_clips.clone(),
                mode: PlayerEditDragMode::Move {
                    grab_offset: pos - center,
                    press_pos: pos,
                    moved: false,
                },
                guides: PlayerEditSnapGuides::default(),
            });
        }
        ui.ctx().request_repaint();
    } else if state.selected_timeline_clip().is_some()
        || state.has_selected_caption_clips()
    {
        state.clear_timeline_selection();
        state.project_inspector_tab = ProjectInspectorTab::Project;
        ui.ctx().request_repaint();
    }
    None
}

/// Paints CapCut 10.0 `EditControl.qml` + `10.2.0.4372` `ContourVectorView` overlays on the Player.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_player_edit_control_overlay(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    sample_secs: f64,
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
    hovered_target: Option<PlayerEditHoverTarget>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let edit_painter = ui.painter().with_clip_rect(canvas_rect);

    // 1. Cyan `1px #00C1CD` magnetic snap guide lines (`EditPanel.qml:647-711`).
    if let Some(ref drag) = ui_state.player_edit_drag {
        let g = drag.guides;
        if g.line_l {
            edit_painter.rect_filled(
                Rect::from_min_size(base_rect.left_top(), Vec2::new(1.0, base_rect.height())),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_r {
            edit_painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(base_rect.max.x - 1.0, base_rect.min.y),
                    Vec2::new(1.0, base_rect.height()),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_t {
            edit_painter.rect_filled(
                Rect::from_min_size(base_rect.left_top(), Vec2::new(base_rect.width(), 1.0)),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_b {
            edit_painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(base_rect.min.x, base_rect.max.y - 1.0),
                    Vec2::new(base_rect.width(), 1.0),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_h {
            edit_painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(
                        base_rect.min.x,
                        (base_rect.min.y + (base_rect.height() - 1.0) * 0.5).round(),
                    ),
                    Vec2::new(base_rect.width(), 1.0),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
        if g.line_v {
            edit_painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(
                        (base_rect.min.x + (base_rect.width() - 1.0) * 0.5).round(),
                        base_rect.min.y,
                    ),
                    Vec2::new(1.0, base_rect.height()),
                ),
                CornerRadius::ZERO,
                PLAYER_EDIT_SNAP_LINE_COLOR,
            );
        }
    }

    // 2. Active selected visible clip bounding frame & handles (`EditControl.qml` / `ContourVectorView`).
    let active_ids = active_visible_clips_at(state, sample_secs);
    let selected_clip = active_ids
        .iter()
        .copied()
        .find(|id| state.is_timeline_clip_selected(*id))
        .and_then(|id| state.timeline_clips.iter().find(|c| c.id == id));

    let Some(sel) = selected_clip else {
        return;
    };
    let (_, _, draw_rect, geom) =
        resolve_clip_edit_layout(state, sel, sample_secs, base_rect, canvas_w, canvas_h);
    let rot_rad = geom.rotation_deg.to_radians();
    let is_two_point_line = sel.shape_spec().is_some_and(|s| s.is_line_shape());

    if !is_two_point_line {
        if geom.rotation_deg.abs() < 1e-4 {
            edit_painter.rect_stroke(
                draw_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0, PLAYER_EDIT_BORDER_COLOR),
                StrokeKind::Inside,
            );
        } else {
            edit_painter.add(Shape::closed_line(
                vec![geom.lt, geom.rt, geom.rb, geom.lb],
                Stroke::new(1.0, PLAYER_EDIT_BORDER_COLOR),
            ));
        }
    }

    let dragging_rotate = ui_state.player_edit_drag.as_ref().is_some_and(|d| {
        d.clip_id == sel.id && matches!(d.mode, PlayerEditDragMode::Rotate { .. })
    });

    if let Some(shape) = sel.shape_spec()
        && shape.is_line_shape()
    {
        // Exact CapCut `10.2.0.4372` `ContourVectorBrush::paint` (`VECreator.dll` `0x1826119d0..0x182611e05`):
        // NO rectangular box; draws 1.0px white spine `[p0, p1]`, two 9.0px (`r = 4.5px`) white
        // endpoint dots (hiding the actively dragged endpoint under the 4-way Move cursor so the tip
        // stays cleanly visible as in `frame_009`/`frame_015`), and a 16×16 white Rotate button at
        // `24.0px` perpendicular from midpoint rotated by `atan2(p1.y - p0.y, p1.x - p0.x)`.
        let sel_eff = sel.effective_transform_at(sample_secs);
        let (p0, p1, rot_btn_center) = compute_line_endpoints_screen(
            geom.center,
            shape,
            base_rect,
            canvas_w,
            canvas_h,
            &sel_eff,
        );
        let dragging_ep = ui_state.player_edit_drag.as_ref().and_then(|d| {
            if d.clip_id == sel.id {
                match d.mode {
                    PlayerEditDragMode::ShapeLineEndpoint { endpoint_idx, .. } => Some(endpoint_idx),
                    _ => None,
                }
            } else {
                None
            }
        });
        let handle_outline = Stroke::new(0.75, Color32::from_black_alpha(90));
        edit_painter.line_segment([p0, p1], Stroke::new(1.0, PLAYER_EDIT_BORDER_COLOR));
        for (idx, pt) in [(0u8, p0), (1u8, p1)] {
            if dragging_ep != Some(idx) {
                edit_painter.circle(pt, 4.5, Color32::WHITE, handle_outline);
            }
        }
        let seg = p1 - p0;
        let seg_rot_rad = if seg.length_sq() > 1e-4 {
            seg.y.atan2(seg.x)
        } else {
            rot_rad
        };
        edit_painter.circle_filled(
            rot_btn_center,
            PLAYER_EDIT_ROT_BTN_WIDTH * 0.5,
            Color32::WHITE,
        );
        paint_rotated_image(
            &edit_painter,
            editor_icons.player_edit_rotate.id(),
            rot_btn_center,
            Vec2::splat(PLAYER_EDIT_ROT_BTN_WIDTH),
            seg_rot_rad,
            Color32::WHITE,
        );
    } else if let Some(shape) = sel.shape_spec() {
        // Exact CapCut `10.2.0.4372` `ContourVectorView` Shape gizmo:
        // - 4 white circular corner resize dots (NO top-left `×` button!)
        // - 4 white rounded capsule edge midpoint handles (`14×4` / `4×14`)
        // - 4 interior white corner-radius dots (merging smoothly to 2 horizontal dots at `100%`)
        // - Active corner/edge drag hides all other handles and turns ONLY the active handle `#00C1CD`!
        // - Hovering or dragging a corner-radius dot shows `#00000099` `"Corner radius N"` pill!
        let active_shape_drag = ui_state.player_edit_drag.as_ref().and_then(|d| {
            if d.clip_id == sel.id {
                match d.mode {
                    PlayerEditDragMode::ShapeResizeCorner { corner_idx, .. } => {
                        Some(ShapeGizmoHandle::Corner(corner_idx))
                    }
                    PlayerEditDragMode::ShapeResizeEdge { edge_idx, .. } => {
                        Some(ShapeGizmoHandle::Edge(edge_idx))
                    }
                    PlayerEditDragMode::ShapeCornerRadius { corner_idx, .. } => {
                        Some(ShapeGizmoHandle::CornerRadius(corner_idx))
                    }
                    _ => None,
                }
            } else {
                None
            }
        });
        let hovered_cr_dot = match active_shape_drag {
            Some(ShapeGizmoHandle::CornerRadius(cidx)) => Some(cidx),
            None => match hovered_target {
                Some(PlayerEditHoverTarget::ShapeHandle(
                    ShapeGizmoHandle::CornerRadius(cidx),
                    _,
                )) => Some(cidx),
                _ => None,
            },
            _ => None,
        };
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        let handle_outline = Stroke::new(0.75, Color32::from_black_alpha(90));

        // 4 Corner dots (`frame_005`, `frame_007`, `frame_008`, `frame_013`).
        for cidx in 0..4u8 {
            let show = match active_shape_drag {
                None => true,
                Some(ShapeGizmoHandle::Corner(active)) => active == cidx,
                Some(ShapeGizmoHandle::Edge(_))
                | Some(ShapeGizmoHandle::CornerRadius(_))
                | Some(ShapeGizmoHandle::LineEndpoint(_)) => false,
            };
            if show {
                let is_active = active_shape_drag == Some(ShapeGizmoHandle::Corner(cidx));
                let pos = shape_gizmo_corner_pos(geom, cidx);
                let fill = if is_active { cyan } else { Color32::WHITE };
                edit_painter.circle(
                    pos,
                    if is_active { 4.2 } else { 3.6 },
                    fill,
                    if is_active { Stroke::NONE } else { handle_outline },
                );
            }
        }

        // 4 Edge midpoint capsule pills (`frame_005`, `frame_013`, `frame_023`, `frame_024`, `frame_026`).
        if geom.dots_visible {
            for eidx in 0..4u8 {
                let show = match active_shape_drag {
                    None => true,
                    Some(ShapeGizmoHandle::Edge(active)) => active == eidx,
                    Some(ShapeGizmoHandle::Corner(_))
                    | Some(ShapeGizmoHandle::CornerRadius(_))
                    | Some(ShapeGizmoHandle::LineEndpoint(_)) => false,
                };
                if show {
                    let is_active = active_shape_drag == Some(ShapeGizmoHandle::Edge(eidx));
                    let ep = shape_gizmo_edge_pos(geom, eidx);
                    let (pw, ph) = if eidx == 0 || eidx == 2 {
                        (14.0, 4.0)
                    } else {
                        (4.0, 14.0)
                    };
                    paint_rotated_capsule_pill(
                        &edit_painter,
                        ep,
                        pw,
                        ph,
                        geom.rotation_deg,
                        if is_active { cyan } else { Color32::WHITE },
                        if is_active { Stroke::NONE } else { handle_outline },
                    );
                }
            }
        }

        // Interior Corner-Radius white dots positioned strictly inside each polygon vertex
        // (3 dots on Triangle, 4 on Rectangle/Parallelogram/Trapezoid, N on Custom; 0 on Circle/Line/Arrow).
        let cr_dots = shape_gizmo_corner_radius_dots(shape, geom);
        let show_cr_dots = !cr_dots.is_empty()
            && matches!(
                active_shape_drag,
                None | Some(ShapeGizmoHandle::CornerRadius(_))
            );
        if show_cr_dots {
            for &(_, dp, _) in &cr_dots {
                edit_painter.circle(dp, 3.2, Color32::WHITE, handle_outline);
            }
        }

        // Bottom-center rotate handle (`rotation.svg`) stays visible on Shapes (`frame_007`, `frame_023`).
        edit_painter.circle_filled(
            geom.rot_btn_center,
            PLAYER_EDIT_ROT_BTN_WIDTH * 0.5,
            Color32::WHITE,
        );
        paint_rotated_image(
            &edit_painter,
            editor_icons.player_edit_rotate.id(),
            geom.rot_btn_center,
            Vec2::splat(PLAYER_EDIT_ROT_BTN_WIDTH),
            rot_rad,
            Color32::WHITE,
        );

        // Exact CapCut `ContourVectorView` `roundnessInfo` dark translucent pill (`Corner radius N`):
        // `#000000` at 60% opacity (`alpha 153`), `radius: 4`, `#CCCCCC` 10px text, `20px` above active dot.
        if let Some(cidx) = hovered_cr_dot
            && let Some(&(_, dot_pos, rad_f)) = cr_dots.iter().find(|&&(i, _, _)| i == cidx)
        {
            let rad_val = rad_f.round() as i32;
            let pill_label = format!("Corner radius {rad_val}");
            let pill_bg = Color32::from_black_alpha(153);
            let pill_fg = Color32::from_rgb(0xCC, 0xCC, 0xCC);
            let tw = cleartype_text.measure_width(
                ui,
                &pill_label,
                10.0,
                CtWeight::Regular,
                pill_fg,
                Color32::from_rgb(0x28, 0x28, 0x28),
            );
            let pw = (tw + 16.0).max(42.0).round();
            let ph = 18.0_f32;
            let px = (dot_pos.x - pw * 0.5)
                .clamp(canvas_rect.min.x + 4.0, (canvas_rect.max.x - pw - 4.0).max(canvas_rect.min.x + 4.0))
                .round();
            let py = (dot_pos.y - ph - 20.0)
                .clamp(canvas_rect.min.y + 4.0, (canvas_rect.max.y - ph - 4.0).max(canvas_rect.min.y + 4.0))
                .round();
            let pill_r = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pw, ph));
            edit_painter.rect_filled(pill_r, CornerRadius::same(4), pill_bg);
            cleartype_text.paint_center_w(
                ui,
                pill_r.center(),
                &pill_label,
                10.0,
                CtWeight::Regular,
                pill_fg,
                Color32::from_rgb(0x28, 0x28, 0x28),
            );
        }
    } else {
        let dragging_scale_corner = ui_state.player_edit_drag.as_ref().and_then(|d| {
            if d.clip_id == sel.id {
                match d.mode {
                    PlayerEditDragMode::Scale { corner, .. } => Some(corner),
                    _ => None,
                }
            } else {
                None
            }
        });

        // Top-left `dotLT`: `16×16` `#E0E0E0` circle + `10×10` `close2.svg` (always visible, `EditControl.qml:1546-1579`).
        edit_painter.circle_filled(
            geom.lt,
            PLAYER_EDIT_CLOSE_DOT_WIDTH * 0.5,
            PLAYER_EDIT_DOT_COLOR,
        );
        paint_rotated_image(
            &edit_painter,
            editor_icons.player_edit_close.id(),
            geom.lt,
            Vec2::splat(PLAYER_EDIT_CLOSE_ICON_SIZE),
            rot_rad,
            Color32::WHITE,
        );

        // 3 corner scale dots (`dotRT`, `dotLB`, `dotRB`, `9×9` `#E0E0E0`): while dragging ONE corner,
        // hide the other 2 corners (`EditControl.qml:1581-1624` + `changeDotState`).
        if geom.dots_visible {
            for corner in [
                PlayerEditCorner::Rt,
                PlayerEditCorner::Lb,
                PlayerEditCorner::Rb,
            ] {
                let visible = match dragging_scale_corner {
                    Some(active) => active == corner,
                    None => true,
                };
                if visible {
                    edit_painter.circle_filled(
                        geom.corner_pos(corner),
                        PLAYER_EDIT_DOT_WIDTH * 0.5,
                        PLAYER_EDIT_DOT_COLOR,
                    );
                }
            }
        }

        // Bottom-center `rotationBtn` (`16×16` `#FFFFFF` circle + `rotation.svg`, `EditControl.qml:1876-1902`):
        // hidden while dragging a scale corner dot (`!root.duringDotPressed`).
        if dragging_scale_corner.is_none() {
            edit_painter.circle_filled(
                geom.rot_btn_center,
                PLAYER_EDIT_ROT_BTN_WIDTH * 0.5,
                Color32::WHITE,
            );
            paint_rotated_image(
                &edit_painter,
                editor_icons.player_edit_rotate.id(),
                geom.rot_btn_center,
                Vec2::splat(PLAYER_EDIT_ROT_BTN_WIDTH),
                rot_rad,
                Color32::WHITE,
            );
        }
    }

    // 3. Floating white rotation angle pill (`rotationInfo`, `EditControl.qml:2163-2184` / `ContourVectorView`).
    if dragging_rotate {
        let label = format_capcut_player_rotation(geom.rotation_deg);
        let text_w = cleartype_text.measure_width(
            ui,
            &label,
            12.0,
            CtWeight::Regular,
            Color32::BLACK,
            Color32::WHITE,
        );
        let pill_w = (text_w + 18.0).max(PLAYER_EDIT_ROT_PILL_MIN_W).round();
        let pill_rect = Rect::from_min_size(
            Pos2::new(
                (canvas_rect.center().x - pill_w * 0.5).round(),
                (canvas_rect.min.y + PLAYER_EDIT_ROT_PILL_TOP_MARGIN).round(),
            ),
            Vec2::new(pill_w, PLAYER_EDIT_ROT_PILL_H),
        );
        edit_painter.rect_filled(pill_rect, CornerRadius::same(12), Color32::WHITE);
        cleartype_text.paint_center_w(
            ui,
            pill_rect.center(),
            &label,
            12.0,
            CtWeight::Regular,
            Color32::BLACK,
            Color32::WHITE,
        );
    }

    // 4. Custom cursors for scale corners, shape edge pills, and shape corner-radius dots.
    if let Some(target) = hovered_target
        && let Some(pointer) = ui.input(|i| i.pointer.latest_pos())
    {
        let cursor_painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::NULL.with("ed_player_edit_cursor"),
        ));
        match target {
            PlayerEditHoverTarget::ScaleCorner(corner, clip_rot_deg) => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                let cursor_deg =
                    clip_rot_deg + if corner.is_diag_nwse() { 45.0 } else { -45.0 };
                paint_rotated_image(
                    &cursor_painter,
                    editor_icons.player_edit_cursor_scale.id(),
                    Pos2::new(pointer.x.round(), pointer.y.round()),
                    Vec2::new(PLAYER_EDIT_CURSOR_W, PLAYER_EDIT_CURSOR_H),
                    cursor_deg.to_radians(),
                    Color32::WHITE,
                );
            }
            PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::Corner(cidx), clip_rot_deg) => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                let cursor_deg =
                    clip_rot_deg + if cidx == 0 || cidx == 2 { 45.0 } else { -45.0 };
                paint_rotated_image(
                    &cursor_painter,
                    editor_icons.player_edit_cursor_scale.id(),
                    Pos2::new(pointer.x.round(), pointer.y.round()),
                    Vec2::new(PLAYER_EDIT_CURSOR_W, PLAYER_EDIT_CURSOR_H),
                    cursor_deg.to_radians(),
                    Color32::WHITE,
                );
            }
            PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::Edge(eidx), clip_rot_deg) => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                let cursor_deg =
                    clip_rot_deg + if eidx == 0 || eidx == 2 { 90.0 } else { 0.0 };
                paint_rotated_image(
                    &cursor_painter,
                    editor_icons.player_edit_cursor_scale.id(),
                    Pos2::new(pointer.x.round(), pointer.y.round()),
                    Vec2::new(PLAYER_EDIT_CURSOR_W, PLAYER_EDIT_CURSOR_H),
                    cursor_deg.to_radians(),
                    Color32::WHITE,
                );
            }
            PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::CornerRadius(_), _) => {
                // CapCut `ContourVectorView` curved-arc corner-radius glyph below-right of arrow (`frame_015..029`).
                let arc_c = Pos2::new(pointer.x + 7.0, pointer.y + 18.0);
                let arc_pts: Vec<Pos2> = (0..=8)
                    .map(|i| {
                        let a = std::f32::consts::PI + (i as f32 / 8.0) * std::f32::consts::PI;
                        Pos2::new(arc_c.x + a.cos() * 4.5, arc_c.y + a.sin() * 4.5)
                    })
                    .collect();
                cursor_painter.add(Shape::line(
                    arc_pts.clone(),
                    Stroke::new(3.0, Color32::WHITE),
                ));
                cursor_painter.add(Shape::line(arc_pts, Stroke::new(1.4, Color32::BLACK)));
            }
            PlayerEditHoverTarget::ShapeHandle(ShapeGizmoHandle::LineEndpoint(_), _) => {
                ui.ctx().set_cursor_icon(CursorIcon::Move);
            }
        }
    }
}

/// Computes CapCut `ControlItem.qml:343-351` `180×37` Zoom popup position: displays **below** the
/// `[🔍]` button by default (`let y = scale.height; scale.mapToGlobal(x, y)`) and flips **above**
/// (`pos.y - nHeight - scale.height`) when near the bottom edge of the window.
pub(super) fn compute_player_zoom_popup_pos(anchor: Rect, window_rect: Rect) -> Pos2 {
    const POP_W: f32 = 180.0;
    const POP_H: f32 = 37.0;
    let pop_x = (anchor.center().x - POP_W * 0.5)
        .clamp(
            window_rect.min.x + 8.0,
            (window_rect.max.x - POP_W - 8.0).max(window_rect.min.x + 8.0),
        )
        .round();
    let below_y = anchor.max.y;
    let pop_y = if below_y + POP_H + 6.0 <= window_rect.max.y {
        below_y
    } else {
        (anchor.min.y - POP_H)
            .clamp(
                window_rect.min.y + 8.0,
                (window_rect.max.y - POP_H - 8.0).max(window_rect.min.y + 8.0),
            )
    }
    .round();
    Pos2::new(pop_x, pop_y)
}

/// CapCut 10.0 `ControlItem.qml:365-511` + `VEDegreeSlider.qml`: exact `180×37` zoom slider popup
/// (`radius: 8`, `down.svg` `-10%`, linear `50%..=400%` track with `1×8` `100%` snap tick,
/// `8×12` `#FFFFFF` `button.svg` thumb & right-click reset, `up.svg` `+10%`).
pub(super) fn show_player_zoom_popup(
    ui: &egui::Ui,
    anchor: Rect,
    window_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let pop_w = 180.0_f32;
    let pop_h = 37.0_f32;
    let pop_pos = compute_player_zoom_popup_pos(anchor, window_rect);
    let pop_size = Vec2::new(pop_w, pop_h);
    let pop_rect = Rect::from_min_size(pop_pos, pop_size);
    let mut sub_tip: Option<(Pos2, String)> = None;

    egui::Area::new(egui::Id::NULL.with("ed_player_zoom_popup"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_size, Sense::hover());
            paint_lv_menu_surface(ui.painter(), rect, 8);

            // Left `-` zoom-out button (`ControlItem.qml:400-432`: `24×24`, `leftMargin: 10`, `topMargin: 6`).
            let down_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + 10.0, (rect.center().y - 12.0).round()),
                Vec2::splat(24.0),
            );
            let down_resp = ui.interact(down_rect, egui::Id::NULL.with("ed_pzoom_down"), Sense::click());
            if down_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(
                    down_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x42, 0x42, 0x46),
                );
                sub_tip = Some((
                    Pos2::new(down_rect.center().x, rect.min.y - 35.0),
                    "Zoom out player Alt+Shift+-".to_owned(),
                ));
            }
            ui.painter()
                .image(editor_icons.player_scale_down.id(), down_rect, uv, Color32::WHITE);
            if down_resp.clicked() {
                ui_state.player_zoom.step(-PlayerZoomPct::BUTTON_STEP);
                if ui_state.player_zoom.factor() <= 1.0 {
                    ui_state.player_pan_norm = Vec2::ZERO;
                }
            }

            // Right `+` zoom-in button (`ControlItem.qml:476-508`: `24×24`, `rightMargin: 10`).
            let up_rect = Rect::from_min_size(
                Pos2::new(rect.max.x - 10.0 - 24.0, (rect.center().y - 12.0).round()),
                Vec2::splat(24.0),
            );
            let up_resp = ui.interact(up_rect, egui::Id::NULL.with("ed_pzoom_up"), Sense::click());
            if up_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(
                    up_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x42, 0x42, 0x46),
                );
                sub_tip = Some((
                    Pos2::new(up_rect.center().x, rect.min.y - 35.0),
                    "Zoom in player Alt+Shift++".to_owned(),
                ));
            }
            ui.painter()
                .image(editor_icons.player_scale_up.id(), up_rect, uv, Color32::WHITE);
            if up_resp.clicked() {
                ui_state.player_zoom.step(PlayerZoomPct::BUTTON_STEP);
            }

            // Center `VEDegreeSlider` (`leftMargin: 38`, `rightMargin: 38`, `50..=400`, tick @ `100%`).
            let track_left = rect.min.x + 38.0;
            let track_right = rect.max.x - 38.0;
            let track_w = (track_right - track_left).max(16.0);
            let track_cy = rect.center().y.round();
            let slider_hit = Rect::from_min_max(
                Pos2::new(track_left - 4.0, rect.min.y + 4.0),
                Pos2::new(track_right + 4.0, rect.max.y - 4.0),
            );
            let slider_resp = ui.interact(
                slider_hit,
                egui::Id::NULL.with("ed_pzoom_slider"),
                Sense::click_and_drag(),
            );
            let base_t = (PlayerZoomPct::BASE - PlayerZoomPct::MIN)
                / (PlayerZoomPct::MAX - PlayerZoomPct::MIN);
            let base_x = track_left + track_w * base_t;

            if slider_resp.secondary_clicked() {
                ui_state.player_zoom.reset();
                ui_state.player_pan_norm = Vec2::ZERO;
            } else if slider_resp.clicked() || slider_resp.dragged() {
                if let Some(pos) = slider_resp.interact_pointer_pos() {
                    let shift = ui.input(|i| i.modifiers.shift);
                    let mut mx = pos.x.clamp(track_left, track_right);
                    if !shift && (mx - base_x).abs() <= 5.0 {
                        mx = base_x;
                    }
                    let t = ((mx - track_left) / track_w).clamp(0.0, 1.0);
                    let val = (PlayerZoomPct::MIN
                        + t * (PlayerZoomPct::MAX - PlayerZoomPct::MIN))
                        .round();
                    ui_state.player_zoom.set(val);
                    if ui_state.player_zoom.factor() <= 1.0 {
                        ui_state.player_pan_norm = Vec2::ZERO;
                    }
                }
            }
            if slider_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.5 {
                    let step = (scroll_y / 12.0).round();
                    if step.abs() >= 1.0 {
                        ui_state.player_zoom.set(ui_state.player_zoom.get() + step * 5.0);
                        if ui_state.player_zoom.factor() <= 1.0 {
                            ui_state.player_pan_norm = Vec2::ZERO;
                        }
                    }
                }
            }

            let cur_pct = ui_state.player_zoom.get();
            let cur_t = (cur_pct - PlayerZoomPct::MIN) / (PlayerZoomPct::MAX - PlayerZoomPct::MIN);
            let thumb_x = (track_left + track_w * cur_t).round();

            // `VEDegreeSlider.qml:51-55`: `sliderHeight: 2`, bg `Transparency_White_012`, fg `White0`.
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(track_left, track_cy - 1.0),
                    Pos2::new(track_right, track_cy + 1.0),
                ),
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(255, 255, 255, 31),
            );
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(track_left, track_cy - 1.0),
                    Pos2::new(thumb_x.max(track_left), track_cy + 1.0),
                ),
                CornerRadius::same(1),
                Color32::WHITE,
            );
            // `100%` tick mark (`markWidth: 1, markHeight: 8`, `#FFFFFF`).
            ui.painter().rect_filled(
                Rect::from_center_size(Pos2::new(base_x.round(), track_cy), Vec2::new(1.0, 8.0)),
                CornerRadius::ZERO,
                Color32::WHITE,
            );
            // Slider thumb (`GeneralBizUI/resources/controls/slider/button.svg`, `8×12`, `#FFFFFF`).
            let thumb_rect = Rect::from_center_size(Pos2::new(thumb_x, track_cy), Vec2::new(8.0, 12.0));
            ui.painter()
                .image(editor_icons.player_scale_slider.id(), thumb_rect, uv, Color32::WHITE);

            if slider_resp.dragged() || slider_resp.hovered() {
                sub_tip = Some((
                    Pos2::new(thumb_x, rect.min.y - 35.0),
                    format!("{:.0}%", cur_pct),
                ));
            }
        });

    if let Some((tip_pos, tip_text)) = sub_tip {
        paint_instant_lv_tooltip(ui, tip_pos, window_rect, &tip_text, cleartype_text);
    }

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
    });
    if clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.player_bar_popup = None;
    }
}

/// Exact CapCut 10.0 `RatioSelectMenu.qml` + `PopupItem.qml` + `LVMenu.qml` (`180×320`, `radius: 8`,
/// `left/rightPadding: 6`, `top/bottom: 5` incl. `1px` border, `11 × 28px` rows + `2 × 1px`
/// `#18FAFAFA` dividers at `y=61` & `y=202`, `12×12` `combobox/hook.svg` at `+12`, `11px` Regular
/// text at `+34`, right preview box centered at `max.x - 26` with `#20FAFAFA` fill + `1px #CCCCCC`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlayerRatioPopupLayout {
    pub(super) popup_rect: Rect,
    pub(super) divider_ys: [f32; 2],
    pub(super) row_rects: [Rect; 11],
    pub(super) check_x: f32,
    pub(super) text_x: f32,
    pub(super) preview_cx: f32,
}

pub(super) const PLAYER_RATIO_MENU_ITEMS: &[(&str, Option<(f32, f32)>)] = &[
    ("Original", None),
    ("Custom", None),
    ("16:9", Some((16.0, 9.0))),
    ("4:3", Some((16.0, 12.0))),
    ("2.35:1", Some((16.0, 7.0))),
    ("2:1", Some((16.0, 8.0))),
    ("1.85:1", Some((16.0, 9.0))),
    ("9:16", Some((9.0, 16.0))),
    ("3:4", Some((12.0, 16.0))),
    ("5.8-inch", Some((8.0, 16.0))),
    ("1:1", Some((16.0, 16.0))),
];

pub(super) fn compute_player_ratio_popup_layout(anchor: Rect, window_rect: Rect) -> PlayerRatioPopupLayout {
    const POP_W: f32 = 180.0;
    const PAD_X: f32 = 6.0;
    // CapCut 10.0 pixel-verified (`180×318`, dividers at `+60` & `+201`): `3px` inner top/bottom pad + `1px` border.
    const PAD_Y: f32 = 4.0;
    const ROW_H: f32 = 28.0; // `RatioSelectMenu.qml:12` (`canvasRateItemHeight: 28`)
    const DIV_H: f32 = 1.0; // `RatioSelectMenu.qml:201,292` (`splitLine1/2 height: 1`)
    let pop_h = PAD_Y * 2.0 + ROW_H * 11.0 + DIV_H * 2.0; // `318.0`
    let pop_x = (anchor.center().x - POP_W * 0.5)
        .clamp(
            window_rect.min.x + 8.0,
            (window_rect.max.x - POP_W - 8.0).max(window_rect.min.x + 8.0),
        )
        .round();
    let pop_y = (anchor.min.y - pop_h - 6.0)
        .clamp(
            window_rect.min.y + 8.0,
            (window_rect.max.y - pop_h - 8.0).max(window_rect.min.y + 8.0),
        )
        .round();
    let popup_rect = Rect::from_min_size(Pos2::new(pop_x, pop_y), Vec2::new(POP_W, pop_h));
    let content_x = popup_rect.min.x + PAD_X;
    let content_w = POP_W - PAD_X * 2.0;
    let mut cy = popup_rect.min.y + PAD_Y;
    let mut row_rects = [Rect::NOTHING; 11];
    let mut divider_ys = [0.0; 2];
    for (idx, slot) in row_rects.iter_mut().enumerate() {
        if idx == 2 {
            divider_ys[0] = cy;
            cy += DIV_H;
        } else if idx == 7 {
            divider_ys[1] = cy;
            cy += DIV_H;
        }
        *slot = Rect::from_min_size(Pos2::new(content_x, cy), Vec2::new(content_w, ROW_H));
        cy += ROW_H;
    }
    PlayerRatioPopupLayout {
        popup_rect,
        divider_ys,
        row_rects,
        // `PopupItem.qml:51,55,68,82`: `leftMargin: 6`, `hook: 12×12`, `text leftMargin: 10`, `preview cx: right - 20`.
        check_x: content_x + 6.0,
        text_x: content_x + 28.0,
        preview_cx: content_x + content_w - 20.0,
    }
}

/// CapCut 10.0 `RatioSelectMenu.qml` + `PopupItem.qml` (`180×320`, `itemHeight: 28`,
/// 3 groups with proportional preview rectangles and `combobox/hook.svg` cyan checkmarks).
pub(super) fn show_player_ratio_popup(
    ui: &egui::Ui,
    anchor: Rect,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let layout = compute_player_ratio_popup_layout(anchor, window_rect);
    let pop_rect = layout.popup_rect;
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_player_ratio_popup"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_rect.size(), Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            let hover_fill = Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x18); // `PopupItem.qml:120`
            let hover_blend_bg = Color32::from_rgb(0x43, 0x43, 0x43); // `#18FAFAFA` over `#303030`
            let divider_color = Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x18); // `RatioSelectMenu.qml:200,291`
            let preview_fill = Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x20); // `PopupItem.qml:86`
            let preview_border = Color32::from_rgb(0xCC, 0xCC, 0xCC); // `PopupItem.qml:89` (`LVColor.Text_Secondary`)
            paint_lv_menu_surface(ui.painter(), rect, 8);

            // `RatioSelectMenu.qml:198-207, 289-298`: 2 crisp `1px` `#18FAFAFA` dividers spanning `content` width.
            for div_y in layout.divider_ys {
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rect.min.x + 6.0, div_y),
                        Vec2::new(rect.width() - 12.0, 1.0),
                    ),
                    CornerRadius::ZERO,
                    divider_color,
                );
            }

            for (idx, &(opt, icon_dims)) in PLAYER_RATIO_MENU_ITEMS.iter().enumerate() {
                let row = layout.row_rects[idx];
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_pratio_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(row, CornerRadius::same(4), hover_fill);
                    hover_blend_bg
                } else {
                    menu_bg
                };
                let is_custom_active = state.details.resolution == "Custom"
                    || matches!(state.details.aspect_ratio.as_str(), "Custom" | "Customized");
                let is_selected = if opt == "Custom" {
                    is_custom_active
                } else if is_custom_active {
                    false
                } else {
                    state.details.aspect_ratio == opt
                        || (opt == "Original" && state.details.aspect_ratio == "Adapted")
                };
                if is_selected {
                    // `PopupItem.qml:47-60`: `12×12` `combobox/hook.svg` at `leftMargin: 6`, vertically centered.
                    let chk_rect = Rect::from_min_size(
                        Pos2::new(layout.check_x, (row.center().y - 6.0).round()),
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
                    Pos2::new(layout.text_x, row.center().y.round()),
                    opt,
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xFA, 0xFA, 0xFA),
                    rbg,
                );
                if let Some((iw, ih)) = icon_dims {
                    let ir = Rect::from_center_size(
                        Pos2::new(layout.preview_cx, row.center().y.round()),
                        Vec2::new(iw, ih),
                    );
                    ui.painter().rect(
                        ir,
                        CornerRadius::ZERO,
                        preview_fill,
                        Stroke::new(1.0, preview_border),
                        StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    if opt == "Custom" {
                        ui_state.modify_dialog_open = true;
                        ui_state.modify_draft =
                            Some(ModifyDialogDraft::from_workspace_state_custom_ratio(state));
                    } else {
                        state.details.aspect_ratio = opt.to_owned();
                        state.details.resolution = "Adapted".to_owned();
                        ui_state.timeline_still_key = None;
                        if let Some((cw, ch)) = state.timeline_canvas_dimensions() {
                            if !is_draft_ratio_valid_for_safe_area(cw as f64, ch as f64) {
                                ui_state.player_safe_area = PlayerSocialSafeArea::None;
                            }
                        }
                    }
                    close = true;
                }
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.player_bar_popup = None;
    }
}

/// CapCut 10.0 `FullScreenToolBar.qml` + `VECreator.dll` (`0x1823ce924`/`0x1823ce92e`) constants:
/// `577×44`, `bottomMargin: 66`, `radius: 6`, `#E6070709` (`Black0A`), auto-hide `1000ms`.
pub(super) const FULLSCREEN_TOOLBAR_WIDTH: f32 = 577.0;
pub(super) const FULLSCREEN_TOOLBAR_HEIGHT: f32 = 44.0;
pub(super) const FULLSCREEN_TOOLBAR_BOTTOM_MARGIN: f32 = 66.0;
pub(super) const FULLSCREEN_TOOLBAR_RADIUS: u8 = 6;
pub(super) const FULLSCREEN_TOOLBAR_HIDE_TIMEOUT_SECS: f64 = 1.0;
pub(super) const FULLSCREEN_TOOLBAR_BG_RGBA: [u8; 4] = [0x07, 0x07, 0x09, 0xE6];
pub(super) const FULLSCREEN_TOOLBAR_TRACK_BG: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
pub(super) const FULLSCREEN_TOOLBAR_SEP_FG: Color32 = Color32::from_rgb(0x6C, 0x6C, 0x6C);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FullScreenToolBarLayout {
    pub(super) bar_rect: Rect,
    pub(super) play_rect: Rect,
    pub(super) cur_tc_x: f32,
    pub(super) slash_x: f32,
    pub(super) total_tc_x: f32,
    pub(super) track_rect: Rect,
    pub(super) sep2_x: f32,
    pub(super) quit_rect: Rect,
}

pub(super) fn compute_fullscreen_toolbar_layout(
    screen_rect: Rect,
    cur_tc_w: f32,
    slash_w: f32,
    total_tc_w: f32,
) -> FullScreenToolBarLayout {
    let bar_w = FULLSCREEN_TOOLBAR_WIDTH
        .min((screen_rect.width() - 40.0).max(260.0))
        .round();
    let bar_h = FULLSCREEN_TOOLBAR_HEIGHT;
    let bar_x = (screen_rect.center().x - bar_w * 0.5).round();
    let bar_y = (screen_rect.max.y - FULLSCREEN_TOOLBAR_BOTTOM_MARGIN - bar_h)
        .clamp(screen_rect.min.y + 8.0, (screen_rect.max.y - bar_h - 8.0).max(screen_rect.min.y + 8.0))
        .round();
    let bar_rect = Rect::from_min_size(Pos2::new(bar_x, bar_y), Vec2::new(bar_w, bar_h));
    let cy = bar_rect.center().y.round();

    // `FullScreenToolBar.qml:462-544, 711-720, 804-827`
    let play_rect = Rect::from_min_size(
        Pos2::new(bar_rect.min.x + 8.0, (cy - 14.0).round()),
        Vec2::splat(28.0),
    );
    let cur_tc_x = play_rect.max.x + 4.0;
    let slash_x = cur_tc_x + cur_tc_w + 4.0;
    let total_tc_x = slash_x + slash_w + 8.0;
    let total_tc_right = total_tc_x + total_tc_w + 15.0;

    let quit_rect = Rect::from_min_size(
        Pos2::new(bar_rect.max.x - 8.0 - 28.0, (cy - 14.0).round()),
        Vec2::splat(28.0),
    );
    let sep2_x = quit_rect.min.x - 8.0 - 1.0;

    let track_left = (total_tc_right + 8.0).round();
    let track_right = (sep2_x - 8.0).max(track_left + 16.0).round();
    let track_rect = Rect::from_min_max(
        Pos2::new(track_left, cy - 1.0),
        Pos2::new(track_right, cy + 1.0),
    );
    FullScreenToolBarLayout {
        bar_rect,
        play_rect,
        cur_tc_x,
        slash_x,
        total_tc_x,
        track_rect,
        sep2_x,
        quit_rect,
    }
}

pub(super) fn enter_player_fullscreen(ui: &egui::Ui, ui_state: &mut EditorUiState) {
    ui_state.player_fullscreen_prev_window_fs = ui_state.fullscreen_active;
    ui_state.player_fullscreen_active = true;
    ui_state.player_fullscreen_seeking = false;
    ui_state.player_fullscreen_last_activity = ui.input(|i| i.time);
    ui_state.player_bar_popup = None;
    ui_state.player_menu_open = false;
    ui_state.player_edit_drag = None;
    ui_state.preview_axis_hover_secs = None;
    ui_state.media_preview_axis_hover = None;
    ui_state.media_preview_still_key = None;
    ui_state.timeline_still_key = None;
    ui_state.player_still_req_key = None;
    ui.send_viewport_cmd(ViewportCommand::Fullscreen(true));
}

pub(super) fn exit_player_fullscreen(ui: &egui::Ui, ui_state: &mut EditorUiState) {
    ui_state.player_fullscreen_active = false;
    ui_state.player_fullscreen_seeking = false;
    ui_state.timeline_still_key = None;
    ui_state.player_still_req_key = None;
    ui.send_viewport_cmd(ViewportCommand::Fullscreen(
        ui_state.player_fullscreen_prev_window_fs,
    ));
}

/// CapCut 10.0 Fullscreen Video Preview (`Player.qml:938` `videoEntity.showFullScreen(true)` +
/// `FullScreenToolBar.qml` floating bottom bar over a pure `#000000` full-screen stage).
pub(super) fn show_player_fullscreen_overlay(
    ui: &mut egui::Ui,
    full: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);
    ui.painter().rect_filled(full, CornerRadius::ZERO, Color32::BLACK);

    let selected_asset = state.selected_media().cloned();
    let has_timeline = state.has_any_timeline_content();
    let display_timeline_secs = ui_state
        .preview_axis_hover_secs
        .unwrap_or(state.timeline_playhead_secs);
    let active_layers: Vec<(TimelineClip, ImportedMediaAsset)> = if selected_asset.is_none() {
        state
            .active_unoccluded_video_clips_at(display_timeline_secs)
            .into_iter()
            .map(|(c, a)| (c.clone(), a.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let active_timeline = active_layers.last().cloned();

    // CapCut `FullScreenToolBar.qml:180-278` shortcuts (`Esc`, `Ctrl+Shift+F`, `Ctrl+F`,
    // `Space`, `Left`/`Right`, `J`/`K`/`L`).
    let sc = ui_state.shortcuts_state.clone();
    let pressed = |id: &str| ui.input(|i| sc.matches_pressed(i, id));
    if pressed("ba_exit_full_screen") || pressed("pl_fullscreen") || pressed("ba_full_screen") {
        exit_player_fullscreen(ui, ui_state);
        return;
    }
    if pressed("pl_play_pause") {
        ui_state.shuttle_speed = 0.0;
        ui_state.player_fullscreen_last_activity = now;
        if selected_asset.is_some() {
            toggle_media_preview_playback(state, ui_state, ui.ctx());
        } else if has_timeline {
            toggle_timeline_playback(state, ui_state, ui.ctx());
        }
    } else if pressed("tl_shuttle_stop") {
        ui_state.shuttle_speed = 0.0;
        ui_state.player_fullscreen_last_activity = now;
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
    } else if pressed("tl_shuttle_right") {
        ui_state.player_fullscreen_last_activity = now;
        ui_state.shuttle_speed = match ui_state.shuttle_speed as i32 {
            ..=0 => 1.0,
            1 => 2.0,
            _ => 4.0,
        };
        if !state.is_playing {
            if selected_asset.is_some() {
                toggle_media_preview_playback(state, ui_state, ui.ctx());
            } else if has_timeline {
                toggle_timeline_playback(state, ui_state, ui.ctx());
            }
        }
    } else if pressed("tl_shuttle_left") {
        ui_state.player_fullscreen_last_activity = now;
        ui_state.shuttle_speed = match ui_state.shuttle_speed as i32 {
            0.. => -1.0,
            -1 => -2.0,
            _ => -4.0,
        };
    } else if pressed("tl_prev_frame") || pressed("tl_next_frame") {
        let dir = if pressed("tl_next_frame") { 1.0 } else { -1.0 };
        ui_state.player_fullscreen_last_activity = now;
        ui_state.shuttle_speed = 0.0;
        if state.is_playing {
            state.is_playing = false;
            ui_state.stop_playback();
        }
        if let Some(ref asset) = selected_asset {
            let fps = f64::from(asset.fps.max(1.0));
            state.preview_time_secs =
                (state.preview_time_secs + dir / fps).clamp(0.0, asset.duration_secs.max(0.0));
            ui_state.player_still_req_key = None;
        } else if has_timeline {
            let fps = f64::from(active_timeline_fps(state)).max(1.0);
            let total = state.timeline_duration_secs();
            state.timeline_playhead_secs =
                (state.timeline_playhead_secs + dir / fps).clamp(0.0, total);
            ui_state.timeline_seek_dirty = true;
        }
        ui.ctx().request_repaint();
    }

    // 1. Full-screen video stage (`1:1` physical pixel fit over `#000000`).
    let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
    if full.is_positive() {
        ui_state.player_canvas_phys_size = (
            ((full.width() * ppp).floor() as u32).max(2),
            ((full.height() * ppp).floor() as u32).max(2),
        );
    }
    if let Some(ref asset) = selected_asset {
        ui_state.player_edit_drag = None;
        if asset.kind == MediaAssetKind::Audio {
            paint_player_audio_cover(ui.painter(), full);
        } else {
            let (src_w, src_h) = if asset.width > 0 && asset.height > 0 {
                (asset.width as f32, asset.height as f32)
            } else {
                ui_state
                    .player_live_texture
                    .as_ref()
                    .and_then(|(id, tex)| (*id == asset.id).then_some(tex))
                    .or_else(|| ui_state.media_textures.get(&asset.id))
                    .map_or((0.0, 0.0), |tex| {
                        let ts = tex.resolution_vec2();
                        (ts.x, ts.y)
                    })
            };
            if src_w > 0.0 && src_h > 0.0 && full.is_positive() {
                let (frame_rect, raw_phys) =
                    compute_player_frame_rect_zoomed(full, src_w, src_h, 1.0, ppp);
                let frame_phys = apply_playback_quality_dims(raw_phys, ui_state.player_quality);
                ui_state.player_target_phys_size = frame_phys;
                if asset.kind == MediaAssetKind::Video && !state.is_playing {
                    let target_phys = media_playback::compute_viewport_playback_dimensions(
                        asset.width,
                        asset.height,
                        frame_phys.0,
                        frame_phys.1,
                    );
                    if ui_state.player_fullscreen_seeking {
                        ui_state
                            .scrub_cache
                            .ensure_cached(asset, frame_phys, ui.ctx().clone());
                        ui_state.player_still_req_key = None;
                        let best_delta = ui_state.apply_cached_scrub_frame_if_closer(
                            ui.ctx(),
                            asset.id,
                            state.preview_time_secs,
                            0.60,
                        );
                        if best_delta.is_none_or(|d| d > 0.045) {
                            let bucket = (state.preview_time_secs * 30.0).round() as i64;
                            if ui_state.last_fast_scrub_key != Some((asset.id, bucket)) {
                                ui_state.last_fast_scrub_key = Some((asset.id, bucket));
                                ui_state.seek_worker.request(
                                    asset.id,
                                    asset.path.clone(),
                                    state.preview_time_secs,
                                    target_phys,
                                    SeekMode::FastScrub,
                                    ui.ctx().clone(),
                                );
                            }
                        }
                    } else {
                        let req_key = (asset.id, target_phys.0, target_phys.1);
                        let live_matches = ui_state.player_live_texture.as_ref().is_some_and(|(id, tex)| {
                            if *id != asset.id {
                                return false;
                            }
                            let [tw, th] = tex.resolution();
                            (tw as i32 - target_phys.0 as i32).abs() <= 4
                                && (th as i32 - target_phys.1 as i32).abs() <= 4
                        });
                        if (!live_matches && ui_state.player_still_req_key != Some(req_key))
                            || ui_state.player_still_req_key.is_none()
                        {
                            ui_state.player_still_req_key = Some(req_key);
                            ui_state.last_fast_scrub_key = None;
                            ui_state.seek_worker.request(
                                asset.id,
                                asset.path.clone(),
                                state.preview_time_secs,
                                target_phys,
                                SeekMode::Exact,
                                ui.ctx().clone(),
                            );
                        }
                    }
                }
                let preview_tex = ui_state
                    .player_live_texture
                    .as_ref()
                    .and_then(|(id, tex)| (*id == asset.id).then_some(tex))
                    .or_else(|| ui_state.media_textures.get(&asset.id));
                if let Some(tex) = preview_tex {
                    let stage_painter = ui.painter().with_clip_rect(full);
                    stage_painter.image(tex.id(), frame_rect, uv, Color32::WHITE);
                    if ui_state.player_operator_safe_area {
                        paint_player_safe_area_overlay(&stage_painter, frame_rect, full, true, None);
                    }
                }
            }
        }
    } else if has_timeline {
        let canvas_dims = state
            .timeline_canvas_dimensions()
            .or_else(|| {
                active_layers
                    .first()
                    .and_then(|(_, a)| (a.width > 0 && a.height > 0).then_some((a.width, a.height)))
            })
            .or_else(|| (!state.caption_clips.is_empty()).then_some((1920, 1080)));
        let (canvas_w, canvas_h) = canvas_dims.map_or((0.0, 0.0), |(w, h)| (w as f32, h as f32));
        let safe_area_valid =
            is_draft_ratio_valid_for_safe_area(canvas_w as f64, canvas_h as f64);
        if canvas_w > 0.0 && canvas_h > 0.0 && full.is_positive() {
            let (base_rect, raw_phys) =
                compute_player_frame_rect_zoomed(full, canvas_w, canvas_h, 1.0, ppp);
            let frame_phys = apply_playback_quality_dims(raw_phys, ui_state.player_quality);
            ui_state.player_target_phys_size = frame_phys;
            let visible_clip = base_rect.intersect(full);
            let stage_painter = ui.painter().with_clip_rect(full);
            stage_painter.rect_filled(base_rect, CornerRadius::ZERO, Color32::BLACK);

            paint_timeline_composited_layers(
                ui,
                state,
                ui_state,
                &active_layers,
                display_timeline_secs,
                base_rect,
                visible_clip,
                canvas_w,
                canvas_h,
                frame_phys,
                ui_state.player_fullscreen_seeking,
            );
            super::text_ai_avatar_ui::paint_player_ai_avatar_overlay(
                &stage_painter,
                base_rect,
                display_timeline_secs,
                state,
            );
            paint_player_caption_overlay(
                ui,
                &stage_painter,
                full,
                base_rect,
                display_timeline_secs,
                state,
                ui_state,
                None,
                editor_icons,
                cleartype_text,
                true,
            );
            let active_social = if safe_area_valid {
                ui_state.player_safe_area
            } else {
                PlayerSocialSafeArea::None
            };
            let social_tex = ui_state.social_safe_area_texture(ui.ctx(), active_social);
            if ui_state.player_operator_safe_area || social_tex.is_some() {
                paint_player_safe_area_overlay(
                    &stage_painter,
                    base_rect,
                    full,
                    ui_state.player_operator_safe_area,
                    social_tex,
                );
            }
        }
    }

    // 2. Compute `FullScreenToolBar` geometry (`577×44`, `bottomMargin: 66`, auto-hide `1000ms`).
    let (cur_secs, total_secs, fps) = if let Some(ref asset) = selected_asset {
        (state.preview_time_secs, asset.duration_secs.max(0.0), asset.fps.max(1.0))
    } else if has_timeline {
        let fps = active_timeline
            .as_ref()
            .map_or_else(|| active_timeline_fps(state), |(_, a)| a.fps.max(1.0));
        (state.timeline_playhead_secs, state.timeline_duration_secs(), fps)
    } else {
        (0.0, 0.0, 30.0)
    };
    let cur_str = ImportedMediaAsset::format_timecode(cur_secs, fps);
    let total_str = ImportedMediaAsset::format_timecode(total_secs, fps);
    let bar_blend_bg = Color32::from_rgb(0x07, 0x07, 0x09);
    let cur_w = cleartype_text.measure_width_tabular(
        ui,
        "00:00:00:00",
        11.0,
        CtWeight::Regular,
        PLAYER_TIMECODE_CURRENT_FG,
        bar_blend_bg,
    );
    let slash_w = cleartype_text.measure_width(
        ui,
        "/",
        11.0,
        CtWeight::Regular,
        FULLSCREEN_TOOLBAR_SEP_FG,
        bar_blend_bg,
    );
    let total_w = cleartype_text.measure_width_tabular(
        ui,
        &total_str,
        11.0,
        CtWeight::Regular,
        PLAYER_TIMECODE_TOTAL_FG,
        bar_blend_bg,
    );
    let layout = compute_fullscreen_toolbar_layout(full, cur_w, slash_w, total_w);

    let (pointer_pos, pointer_moved, any_pressed) = ui.input(|i| {
        (
            i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()),
            i.pointer.delta().length_sq() > 0.25,
            i.pointer.any_pressed(),
        )
    });
    let pointer_in_bar = pointer_pos.is_some_and(|p| layout.bar_rect.contains(p));
    if pointer_moved || pointer_in_bar || any_pressed || ui_state.player_fullscreen_seeking {
        ui_state.player_fullscreen_last_activity = now;
    }
    let toolbar_visible = ui_state.player_fullscreen_seeking
        || pointer_in_bar
        || (now - ui_state.player_fullscreen_last_activity) <= FULLSCREEN_TOOLBAR_HIDE_TIMEOUT_SECS;

    if toolbar_visible {
        if !ui_state.player_fullscreen_seeking && !pointer_in_bar {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }

        let bar = layout.bar_rect;
        let cy = bar.center().y.round();
        let [br, bg, bb, ba] = FULLSCREEN_TOOLBAR_BG_RGBA;
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(FULLSCREEN_TOOLBAR_RADIUS),
            Color32::from_rgba_unmultiplied(br, bg, bb, ba),
        );

        // Play / Pause (`FullScreenToolBar.qml:462-483`: `28×28`, `leftMargin: 8`).
        let play_resp = ui.interact(
            layout.play_rect,
            egui::Id::NULL.with("ed_fs_play"),
            Sense::click(),
        );
        if play_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let play_tex = if state.is_playing {
            &editor_icons.player_pause
        } else {
            &editor_icons.player_play
        };
        ui.painter().image(
            play_tex.id(),
            layout.play_rect,
            uv,
            Color32::WHITE,
        );
        if play_resp.clicked() {
            if selected_asset.is_some() {
                toggle_media_preview_playback(state, ui_state, ui.ctx());
            } else if has_timeline {
                toggle_timeline_playback(state, ui_state, ui.ctx());
            }
        }

        // Timecode `00:00:00:00 / 00:00:11:00` (`FullScreenToolBar.qml:485-529`).
        cleartype_text.paint_left_center_tabular_w(
            ui,
            Pos2::new(layout.cur_tc_x.round(), cy),
            &cur_str,
            11.0,
            CtWeight::Regular,
            PLAYER_TIMECODE_CURRENT_FG,
            bar_blend_bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(layout.slash_x.round(), cy),
            "/",
            11.0,
            CtWeight::Regular,
            FULLSCREEN_TOOLBAR_SEP_FG,
            bar_blend_bg,
        );
        cleartype_text.paint_left_center_tabular_w(
            ui,
            Pos2::new(layout.total_tc_x.round(), cy),
            &total_str,
            11.0,
            CtWeight::Regular,
            PLAYER_TIMECODE_TOTAL_FG,
            bar_blend_bg,
        );

        // Seekbar (`FullScreenToolBar.qml:531-670`: `height: 2`, `#252528` bg, `#00C1CD` fill, `8×8` `progressbtn.svg`).
        let track = layout.track_rect;
        let track_hit = Rect::from_min_max(
            Pos2::new(track.min.x - 4.0, bar.min.y + 8.0),
            Pos2::new(track.max.x + 4.0, bar.max.y - 8.0),
        );
        let seek_resp = ui.interact(
            track_hit,
            egui::Id::NULL.with("ed_fs_seekbar"),
            Sense::click_and_drag(),
        );
        if seek_resp.hovered() || seek_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let dragging_now = seek_resp.dragged();
        let clicked_now = seek_resp.clicked();
        if dragging_now || clicked_now {
            if let Some(pos) = seek_resp.interact_pointer_pos() {
                let frac = f64::from(((pos.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0));
                let target_t = (frac * total_secs).clamp(0.0, total_secs);
                if state.is_playing {
                    state.is_playing = false;
                    ui_state.stop_playback();
                    ui_state.scrub_cache.set_playback_active(false);
                }
                if selected_asset.is_some() {
                    state.preview_time_secs = target_t;
                    ui_state.player_still_req_key = None;
                } else if has_timeline {
                    state.timeline_playhead_secs = target_t;
                    ui_state.timeline_seek_dirty = true;
                }
                ui.ctx().request_repaint();
            }
        }
        ui_state.player_fullscreen_seeking = dragging_now;

        let cur_for_bar = if selected_asset.is_some() {
            state.preview_time_secs
        } else {
            state.timeline_playhead_secs
        };
        let progress = if total_secs > 1e-6 {
            (cur_for_bar / total_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let fill_x = (track.min.x + progress * track.width()).round();
        ui.painter()
            .rect_filled(track, CornerRadius::same(1), FULLSCREEN_TOOLBAR_TRACK_BG);
        if fill_x > track.min.x {
            ui.painter().rect_filled(
                Rect::from_min_max(track.min, Pos2::new(fill_x, track.max.y)),
                CornerRadius::same(1),
                PLAYER_TIMECODE_CURRENT_FG,
            );
        }
        let dot_rect = Rect::from_center_size(Pos2::new(fill_x, cy), Vec2::splat(8.0));
        ui.painter()
            .image(editor_icons.player_progress_dot.id(), dot_rect, uv, Color32::WHITE);

        // Right separator `|` (`FullScreenToolBar.qml:711-720`: `#6C6C6C`).
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(layout.sep2_x.round(), cy - 6.0), Vec2::new(1.0, 12.0)),
            CornerRadius::ZERO,
            FULLSCREEN_TOOLBAR_SEP_FG,
        );

        // Exit Fullscreen button (`FullScreenToolBar.qml:804-827`: `28×28`, `quitfullscreen.svg`).
        let quit_resp = ui.interact(
            layout.quit_rect,
            egui::Id::NULL.with("ed_fs_quit"),
            Sense::click(),
        );
        if quit_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            paint_instant_lv_tooltip(
                ui,
                Pos2::new(layout.quit_rect.center().x, bar.min.y - 35.0),
                full,
                "Exit full screen",
                cleartype_text,
            );
        }
        ui.painter().image(
            editor_icons.player_quit_fullscreen.id(),
            layout.quit_rect,
            uv,
            if quit_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xE0, 0xE0, 0xE6)
            },
        );
        if quit_resp.clicked() {
            exit_player_fullscreen(ui, ui_state);
        }
    }
}

pub(super) fn show_player_menu_popup(
    ui: &egui::Ui,
    anchor: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let items = ["Preview quality", "Export still frame", "Show safe area"];
    let popup_size = Vec2::new(164.0, (items.len() as f32) * 28.0 + 10.0);
    let popup_pos = Pos2::new((anchor.max.x - popup_size.x).round(), anchor.max.y + 4.0);
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_player_menu_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            let menu_bg = Color32::from_rgb(0x2E, 0x2E, 0x32);
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                menu_bg,
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
                StrokeKind::Inside,
            );
            for (idx, label) in items.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, rect.min.y + 5.0 + (idx as f32) * 28.0),
                    Vec2::new(rect.width() - 8.0, 28.0),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_pm_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let h = Color32::from_rgb(0x3E, 0x3E, 0x44);
                    ui.painter().rect_filled(row, CornerRadius::same(4), h);
                    h
                } else {
                    menu_bg
                };
                if idx == 2 && ui_state.player_operator_safe_area {
                    let chk_rect = Rect::from_min_size(
                        Pos2::new(row.min.x + 2.0, (row.center().y - 14.0).round()),
                        Vec2::splat(28.0),
                    );
                    ui.painter()
                        .image(editor_icons.menu_check_cyan.id(), chk_rect, uv, Color32::WHITE);
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row.min.x + 28.0, row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    rbg,
                );
                if resp.clicked() {
                    match idx {
                        0 => {
                            ui_state.player_bar_popup = Some(PlayerBarPopup::PlaybackQuality);
                        }
                        2 => {
                            ui_state.player_operator_safe_area = !ui_state.player_operator_safe_area;
                        }
                        _ => {
                            ui_state.show_toast(*label, now);
                        }
                    }
                    close = true;
                }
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
        ui_state.player_menu_open = false;
    }
}

/// Floating bottom-right `EditPilot` capsule (`CommonAgentCollapsedBubble.qml`: `pillHeight: 48`, `radius: 24`).
pub(super) fn show_editpilot_pill(
    ui: &mut egui::Ui,
    window_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let now = ui.input(|i| i.time);
    let pill_h = EditorLayoutMetrics::EDITPILOT_PILL_HEIGHT;
    let quick_half_w = 40.5_f32;
    let label = "EditPilot";
    let pill_bg = Color32::from_rgb(0x34, 0x36, 0x3A);
    let label_w = cleartype_text.measure_width(ui, label, 12.0, CtWeight::Medium, Color32::WHITE, pill_bg);
    let pill_w = (86.5 + label_w).round();

    let default_pos = Pos2::new(
        (window_rect.max.x - pill_w - 14.0).round(),
        (window_rect.max.y - pill_h - 14.0).round(),
    );
    let min_x = window_rect.min.x + 16.0;
    let max_x = (window_rect.max.x - pill_w - 14.0).max(min_x);
    let min_y = window_rect.min.y + EditorLayoutMetrics::TITLEBAR_HEIGHT + 12.0;
    let max_y = (window_rect.max.y - pill_h - 14.0).max(min_y);

    let pos = Pos2::new(
        (default_pos.x + ui_state.editpilot_offset.x).clamp(min_x, max_x).round(),
        (default_pos.y + ui_state.editpilot_offset.y).clamp(min_y, max_y).round(),
    );
    let pill_rect = Rect::from_min_size(pos, Vec2::new(pill_w, pill_h));
    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pill_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }

    // Soft ambient drop shadow behind the floating capsule.
    for (expand, dy, alpha) in [(6.0, 6.0, 34), (3.0, 3.0, 56), (1.0, 1.0, 72)] {
        ui.painter().rect_filled(
            pill_rect.translate(Vec2::new(0.0, dy)).expand(expand),
            CornerRadius::same(24 + expand as u8),
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
        );
    }

    let resp = ui.interact(
        pill_rect,
        egui::Id::NULL.with("ed_editpilot_pill"),
        Sense::click_and_drag(),
    );
    if resp.dragged() {
        ui_state.editpilot_offset += resp.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // Pill base fill + soft cyan-teal inner sheen on the right EditPilot half + crisp rim stroke.
    let fill = if resp.hovered() && !resp.dragged() {
        Color32::from_rgb(0x3B, 0x3E, 0x43)
    } else {
        pill_bg
    };
    ui.painter().rect_filled(pill_rect, CornerRadius::same(24), fill);
    // Subtle cyan glow centered around the EditPilot emblem (matches CapCut's `collapsed_bubble_mask_with_quick_edit.png`).
    let glow_center = Pos2::new(pill_rect.min.x + quick_half_w + 20.0, pill_rect.center().y);
    ui.painter().circle_filled(
        glow_center,
        18.0,
        Color32::from_rgba_unmultiplied(0x00, 0xC8, 0xDC, 24),
    );
    ui.painter().circle_filled(
        glow_center,
        11.0,
        Color32::from_rgba_unmultiplied(0x00, 0xD8, 0xEC, 26),
    );
    ui.painter().rect_stroke(
        pill_rect,
        CornerRadius::same(24),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 58)),
        StrokeKind::Inside,
    );

    // Left Quick Edit icon (`quickEditHalf`: `32×32`, `leftMargin: 6`, `20×20` icon at 0.4 opacity).
    let qe_center = Pos2::new((pill_rect.min.x + 22.0).round(), pill_rect.center().y.round());
    let pointer_in_left = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| pill_rect.contains(p) && p.x < pill_rect.min.x + quick_half_w);
    if pointer_in_left && !resp.dragged() {
        ui.painter().circle_filled(
            qe_center,
            16.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
        );
    }
    ui.painter().image(
        editor_icons.quick_edit_entry.id(),
        Rect::from_center_size(qe_center, Vec2::splat(19.0)),
        uv,
        Color32::from_rgba_unmultiplied(255, 255, 255, 118),
    );

    // Subtle vertical divider (`x = pill_rect.min.x + quick_half_w`).
    let div_x = (pill_rect.min.x + quick_half_w).round();
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(div_x, (pill_rect.min.y + 8.0).round()),
            Vec2::new(1.0, pill_h - 16.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(255, 255, 255, 34),
    );

    // Right EditPilot cyan logo (`20×20`) + `"EditPilot"` (`12px` Medium `#FFFFFF`).
    let logo_cx = (div_x + 19.0).round();
    ui.painter().image(
        editor_icons.editpilot_logo.id(),
        Rect::from_center_size(Pos2::new(logo_cx, pill_rect.center().y.round()), Vec2::splat(20.0)),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((logo_cx + 15.0).round(), pill_rect.center().y.round()),
        label,
        12.0,
        CtWeight::Medium,
        Color32::WHITE,
        fill,
    );

    if resp.clicked() {
        if pointer_in_left {
            ui_state.show_toast("Quick Edit activates once media is added", now);
        } else {
            ui_state.show_toast("EditPilot assistant ready", now);
        }
    }
}

/// Paints a horizontal dashed `[2, 2]` CapCut `AudioIndicatorPanel.qml` `ShapePath` line.
fn paint_dashed_hline_2x2(painter: &egui::Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    let mut x = x0.round();
    let end = x1.round();
    let yy = y.round();
    while x < end {
        let seg_end = (x + 2.0).min(end);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x, yy), Pos2::new(seg_end, yy + 1.0)),
            CornerRadius::ZERO,
            color,
        );
        x += 4.0;
    }
}

/// Docked CapCut 10.0 stereo dB meter panel (`MainMultiTimelineLayout.qml:164-180` +
/// `AudioIndicatorPanel.qml:15-324`), toggled by clicking the `22×16` `AudioIndicatorIcon`
/// beside the Player timecode (`122px` default width, resizable `90..=280px`).
pub(super) fn show_audio_indicator_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    ui_state: &EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !rect.is_positive() {
        return;
    }
    let panel_bg = rgb(EditorPalette::PANEL_BG); // `MainMultiTimelineLayout.qml:172` `Fill_Background_Level3`
    let font_fg = Color32::from_rgb(0x6C, 0x6C, 0x6C); // `AudioIndicatorPanel.qml:25` / `LVColor.Grey1`
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(
        rect,
        CornerRadius::same(EditorLayoutMetrics::PANEL_RADIUS),
        panel_bg,
    );

    // Geometry (`AudioIndicatorPanel.qml:107-295`):
    // - `coordinateNumbers`: `width: 25` on the left
    // - `audioIndicatorItem`: `leftMargin: 6` (x + 31), `rightMargin: 10` (max.x - 10)
    // - Top number (`topMargin: 8`, `height: 14`), `barChart` (`topMargin: 4`), bottom `"L"/"R"` (`height: 30`)
    let coord_right_x = (rect.min.x + 25.0).round();
    let area_min_x = (coord_right_x + 6.0).round();
    let area_max_x = (rect.max.x - 10.0).round().max(area_min_x + 16.0);
    let area_mid_x = ((area_min_x + area_max_x) * 0.5).round();

    let top_num_min_y = (rect.min.y + 8.0).round();
    let top_num_h = 14.0;
    let bar_top = (top_num_min_y + top_num_h + 4.0).round();
    let bottom_label_h = 30.0;
    let bar_bottom = (rect.max.y - bottom_label_h).round().max(bar_top + 16.0);
    let bar_h = (bar_bottom - bar_top).max(1.0);
    let peak_level_h = (bar_h * 0.15).round(); // `peakLevelRatio: 0.15` (0..+6 dB red overload band)
    let below_top = bar_top + peak_level_h;
    let below_h = (bar_bottom - below_top).max(1.0);

    let channel_specs: [(f32, f32, &str, usize); 2] = [
        (area_min_x, (area_mid_x - 1.0).max(area_min_x + 4.0), "L", 0),
        ((area_mid_x + 1.0).min(area_max_x - 4.0), area_max_x, "R", 1),
    ];

    let mut first_bar_min_x = area_min_x;
    let mut last_bar_max_x = area_max_x;

    // Gradient stops (`AudioIndicatorPanel.qml:189-193`): `#BE8515` @ 0.0 -> `#20751F` @ 0.1927 -> `#075210` @ 1.0.
    const GRAD_STOPS: [(f32, [u8; 3]); 3] = [
        (0.0, [0xBE, 0x85, 0x15]),
        (0.1927, [0x20, 0x75, 0x1F]),
        (1.0, [0x07, 0x52, 0x10]),
    ];
    let sample_grad = |t: f32| -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let (t0, c0, t1, c1) = if t <= GRAD_STOPS[1].0 {
            (GRAD_STOPS[0].0, GRAD_STOPS[0].1, GRAD_STOPS[1].0, GRAD_STOPS[1].1)
        } else {
            (GRAD_STOPS[1].0, GRAD_STOPS[1].1, GRAD_STOPS[2].0, GRAD_STOPS[2].1)
        };
        let u = ((t - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| -> u8 { (f32::from(a) + (f32::from(b) - f32::from(a)) * u).round() as u8 };
        Color32::from_rgb(lerp(c0[0], c1[0]), lerp(c0[1], c1[1]), lerp(c0[2], c1[2]))
    };

    for (col_min_x, col_max_x, ch_label, ch_idx) in channel_specs {
        let col_w = (col_max_x - col_min_x).max(4.0);
        let inner_w = (col_w * 0.92).round().max(4.0);
        let bar_min_x = (col_min_x + (col_w - inner_w) * 0.5).round();
        let bar_max_x = bar_min_x + inner_w;
        if ch_idx == 0 {
            first_bar_min_x = bar_min_x;
        } else {
            last_bar_max_x = bar_max_x;
        }

        let bar_ratio = ui_state.audio_panel_levels[ch_idx].clamp(0.0, 1.0);
        let peak_ratio = ui_state.audio_peak_hold_ratios[ch_idx].clamp(0.0, 1.0);
        let peak_db = audio::capcut_meter_ratio_to_db(peak_ratio);
        let peak_text = format_audio_indicator_peak_db(peak_db);

        // Top numeric peak readout (`AudioIndicatorPanel.qml:116-132`).
        let col_cx = ((bar_min_x + bar_max_x) * 0.5).round();
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(col_cx, (top_num_min_y + top_num_h * 0.5).round()),
            &peak_text,
            9.0,
            CtWeight::Regular,
            font_fg,
            panel_bg,
        );

        // Above-peak red overload band (`#AE1C1C`, top 15%).
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(bar_min_x, bar_top), Pos2::new(bar_max_x, below_top)),
            CornerRadius::ZERO,
            Color32::from_rgb(0xAE, 0x1C, 0x1C),
        );

        // Below-peak yellow-green gradient band (bottom 85%).
        let mut mesh = egui::Mesh::default();
        let split_y = below_top + below_h * GRAD_STOPS[1].0;
        let top_col = sample_grad(0.0);
        let mid_col = sample_grad(GRAD_STOPS[1].0);
        let bot_col = sample_grad(1.0);
        let v0 = mesh.vertices.len() as u32;
        mesh.colored_vertex(Pos2::new(bar_min_x, below_top), top_col);
        mesh.colored_vertex(Pos2::new(bar_max_x, below_top), top_col);
        mesh.colored_vertex(Pos2::new(bar_min_x, split_y), mid_col);
        mesh.colored_vertex(Pos2::new(bar_max_x, split_y), mid_col);
        mesh.colored_vertex(Pos2::new(bar_min_x, bar_bottom), bot_col);
        mesh.colored_vertex(Pos2::new(bar_max_x, bar_bottom), bot_col);
        mesh.add_triangle(v0, v0 + 1, v0 + 2);
        mesh.add_triangle(v0 + 1, v0 + 3, v0 + 2);
        mesh.add_triangle(v0 + 2, v0 + 3, v0 + 4);
        mesh.add_triangle(v0 + 3, v0 + 5, v0 + 4);
        painter.add(Shape::mesh(mesh));

        // Top black mask covering the unlit upper portion (`AudioIndicatorPanel.qml:196-207`).
        let lit_top = (bar_bottom - bar_h * bar_ratio).clamp(bar_top, bar_bottom);
        if lit_top > bar_top {
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(bar_min_x, bar_top), Pos2::new(bar_max_x, lit_top)),
                CornerRadius::ZERO,
                Color32::BLACK,
            );
        }

        // Dashed `[2, 2]` peak-hold line (`AudioIndicatorPanel.qml:210-219`, `#AE1C1C` if > 0 dB else `#FFFFFF`).
        if peak_ratio > 0.001 {
            let peak_y = (bar_top + bar_h * (1.0 - peak_ratio)).clamp(bar_top, bar_bottom - 1.0);
            let peak_col = if peak_ratio > audio::capcut_db_to_meter_ratio(0.0) {
                Color32::from_rgb(0xAE, 0x1C, 0x1C)
            } else {
                Color32::WHITE
            };
            paint_dashed_hline_2x2(&painter, bar_min_x, bar_max_x, peak_y, peak_col);
        }

        // Bottom `"L"` / `"R"` channel label (`AudioIndicatorPanel.qml:135-153`).
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(col_cx, (bar_bottom + bottom_label_h * 0.5).round()),
            ch_label,
            9.0,
            CtWeight::Regular,
            font_fg,
            panel_bg,
        );
    }

    // Left dB axis labels + `[2, 2]` dashed horizontal grid ticks (`AudioIndicatorPanel.qml:265-323`).
    let tick_col = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 43); // `rgba(255,255,255,0.17)`
    for &db in &AUDIO_INDICATOR_PANEL_SCALE_DBS {
        let ratio = if db < -100.0 {
            0.0
        } else {
            audio::capcut_db_to_meter_ratio(db)
        };
        let tick_y = (bar_top + (1.0 - ratio) * bar_h).clamp(bar_top, bar_bottom - 1.0);
        let label = if db < -100.0 {
            "-∞".to_owned()
        } else {
            format!("{}", db as i32)
        };
        let lw = cleartype_text.measure_width(ui, &label, 9.0, CtWeight::Regular, font_fg, panel_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((coord_right_x - lw).max(rect.min.x + 2.0).round(), tick_y.round()),
            &label,
            9.0,
            CtWeight::Regular,
            font_fg,
            panel_bg,
        );
        paint_dashed_hline_2x2(&painter, first_bar_min_x, last_bar_max_x, tick_y, tick_col);
    }
}
