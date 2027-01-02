//! Pure-Rust domain model, geometry, countdown state machine, timecode formatters,
//! and trim range math for CapCut Desktop 10.0.0.4298's built-in Screen Recorder
//! (`RecordArea.qml`, `VideoRecordSystemWindow.qml`, `VideoRecordPanel.qml`,
//! `RecordPlaybackWindow.qml`).
//!
//! All numeric formulas are verified bit-for-bit against the CapCut QML reference
//! implementation using Rust Anything (`bridge` + `record --from-tests`).

/// Exact CapCut 10.0 `en.po` / QML UI strings for the Screen Recorder workflow.
pub const SCREEN_RECORD_MODAL_TITLE: &str = "Screen recording";
pub const SCREEN_RECORD_START_BTN: &str = "Start recording";
pub const SCREEN_RECORD_STOP_BTN: &str = "Stop recording";
pub const SCREEN_RECORD_PAUSE_BTN: &str = "Pause";
pub const SCREEN_RECORD_RESUME_BTN: &str = "Resume";
pub const SCREEN_RECORD_DOWNLOAD_BTN: &str = "Download";
pub const SCREEN_RECORD_EDIT_MORE_BTN: &str = "Edit more";
pub const SCREEN_RECORD_RECOMMENDED_TITLE: &str = "Recommended tools for your recording";
pub const SCREEN_RECORD_AUTO_CAPTIONS_TITLE: &str = "Auto captions";
pub const SCREEN_RECORD_AUTO_CAPTIONS_SUBTITLE: &str = "Automatically generate captions.";
pub const SCREEN_RECORD_RETOUCH_TITLE: &str = "Retouch";
pub const SCREEN_RECORD_RETOUCH_SUBTITLE: &str = "Retouch face and body in one click.";
pub const SCREEN_RECORD_ENHANCE_VOICE_TITLE: &str = "Enhance voice";
pub const SCREEN_RECORD_ENHANCE_VOICE_SUBTITLE: &str = "Improve sound quality.";
pub const SCREEN_RECORD_CHANGE_VOICE_TITLE: &str = "Change voice";
pub const SCREEN_RECORD_CHANGE_VOICE_SUBTITLE: &str = "Choose from a wide variety of voices.";
pub const SCREEN_RECORD_TTS_TITLE: &str = "Text to speech";
pub const SCREEN_RECORD_TTS_SUBTITLE: &str = "Convert text into human-like speech.";
pub const SCREEN_RECORD_CAMERA_OFF_TIP: &str = "Camera is off";
pub const SCREEN_RECORD_MIC_OFF_TIP: &str = "Microphone is off";
pub const SCREEN_RECORD_CAMERA_LABEL: &str = "Camera";
pub const SCREEN_RECORD_MIC_LABEL: &str = "Microphone";
pub const SCREEN_RECORD_MODE_HEADER: &str = "Recording mode";
pub const SCREEN_RECORD_MODE_SEPARATE: &str = "Camera & screen separate tracks (recommended)";
pub const SCREEN_RECORD_MODE_SINGLE: &str = "Camera & screen single track";
pub const SCREEN_RECORD_TOOL_SHORTCUT: &str = "Shift+Ctrl+R";
pub const HEAD_FRAME_DEFAULT_SIZE_PX: i32 = 240;
pub const HEAD_FRAME_MIN_SIZE_PX: i32 = 100;
pub const HEAD_FRAME_RESIZE_MIN_PX: i32 = 160;
pub const HEAD_FRAME_INSET_PX: i32 = 10;
pub const SCREEN_RECORD_MAX_DURATION_SECS: u64 = 7200; // 02:00:00
pub const SCREEN_RECORD_MAX_DURATION_LABEL: &str = "02:00:00";
pub const SCREEN_RECORD_DEFAULT_FPS: u32 = 30;
pub const SCREEN_RECORD_MIN_REGION_PX: i32 = 64;
/// CapCut 10.0 `VEBoxFrame.qml:32-33` exact white handle geometry (`16×16` corners, `48×16` side pills).
pub const VE_BOX_FRAME_DOT_WIDTH_PX: f32 = 16.0;
pub const VE_BOX_FRAME_DOT_LENGTH_PX: f32 = 48.0;
/// CapCut 10.0 `RecordArea.qml:147` click-vs-marquee drag threshold in logical pixels.
pub const SCREEN_RECORD_CLICK_THRESHOLD_PX: f64 = 10.0;
/// CapCut 10.0 `VideoRecordPanel.qml:82` sleek Init & Recording control bar widths (no extra close button).
pub const VIDEO_RECORD_PANEL_INIT_WIDTH: f32 = 350.0;
pub const VIDEO_RECORD_PANEL_RECORDING_WIDTH: f32 = 429.0;

/// Even-dimension desktop capture rectangle in logical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRecordRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ScreenRecordRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Formats the exact CapCut `RecordArea.qml` size badge label (`"{w}*{h}"`).
    pub fn badge_label(&self) -> String {
        format!("{}*{}", self.w, self.h)
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

/// The 8 resize handles of CapCut's `RecordArea.qml` selection frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScreenRecordHandle {
    TopLeft = 0,
    Top = 1,
    TopRight = 2,
    Right = 3,
    BottomRight = 4,
    Bottom = 5,
    BottomLeft = 6,
    Left = 7,
}

/// Phase reported by `countdown_state_at` matching `VideoRecordSystemWindow.qml:291-326`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownPhase {
    Countdown,
    Recording,
}

/// Snapshot of the `3 -> 2 -> 1` countdown overlay at a given millisecond offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRecordCountdownState {
    pub phase: CountdownPhase,
    pub number: u8,
    pub visible: bool,
}

/// Verified trim range for `RecordPlaybackWindow.qml` (`rangeSliderLeft` / `rangeSliderRight`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenRecordTrimRange {
    pub left_frac: f64,
    pub right_frac: f64,
    pub start_secs: f64,
    pub end_secs: f64,
    pub trimmed_secs: f64,
    pub needs_trim: bool,
}

/// Clamps a capture rectangle inside `[0..screen_w, 0..screen_h]` with even pixel width/height
/// (`>= 64px`) so FFmpeg `gdigrab` + `yuv420p` encoding never rejects odd dimensions.
pub fn clamp_even_capture_rect(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    screen_w: f64,
    screen_h: f64,
) -> ScreenRecordRect {
    let sw = screen_w.floor().max(SCREEN_RECORD_MIN_REGION_PX as f64) as i32;
    let sh = screen_h.floor().max(SCREEN_RECORD_MIN_REGION_PX as f64) as i32;
    let max_even_w = ((sw / 2) * 2).max(SCREEN_RECORD_MIN_REGION_PX);
    let max_even_h = ((sh / 2) * 2).max(SCREEN_RECORD_MIN_REGION_PX);

    let rounded_w = w.round().max(SCREEN_RECORD_MIN_REGION_PX as f64) as i32;
    let rounded_h = h.round().max(SCREEN_RECORD_MIN_REGION_PX as f64) as i32;
    let even_w = ((rounded_w / 2) * 2).clamp(SCREEN_RECORD_MIN_REGION_PX, max_even_w);
    let even_h = ((rounded_h / 2) * 2).clamp(SCREEN_RECORD_MIN_REGION_PX, max_even_h);

    let max_x = (sw - even_w).max(0) as f64;
    let max_y = (sh - even_h).max(0) as f64;
    let cx = x.clamp(0.0, max_x).round() as i32;
    let cy = y.clamp(0.0, max_y).round() as i32;

    ScreenRecordRect::new(cx, cy, even_w, even_h)
}

/// Translates the capture box by `(dx, dy)` while clamping cleanly within screen bounds
/// (`RecordArea.qml:297-318`).
pub fn move_capture_rect(
    rect: ScreenRecordRect,
    dx: f64,
    dy: f64,
    screen_w: f64,
    screen_h: f64,
) -> ScreenRecordRect {
    let max_x = (screen_w - rect.w as f64).max(0.0);
    let max_y = (screen_h - rect.h as f64).max(0.0);
    let nx = (rect.x as f64 + dx).clamp(0.0, max_x).round() as i32;
    let ny = (rect.y as f64 + dy).clamp(0.0, max_y).round() as i32;
    ScreenRecordRect::new(nx, ny, rect.w, rect.h)
}

/// Resizes the capture rectangle from one of the 8 handles (`RecordArea.qml:319-396`),
/// enforcing `SCREEN_RECORD_MIN_REGION_PX` and even output dimensions.
pub fn resize_capture_rect(
    handle: ScreenRecordHandle,
    rect: ScreenRecordRect,
    pointer_x: f64,
    pointer_y: f64,
    screen_w: f64,
    screen_h: f64,
) -> ScreenRecordRect {
    let min_size = SCREEN_RECORD_MIN_REGION_PX as f64;
    let mut left = rect.x as f64;
    let mut top = rect.y as f64;
    let mut right = rect.right() as f64;
    let mut bottom = rect.bottom() as f64;
    let px = pointer_x.clamp(0.0, screen_w.max(min_size));
    let py = pointer_y.clamp(0.0, screen_h.max(min_size));

    if matches!(
        handle,
        ScreenRecordHandle::TopLeft | ScreenRecordHandle::BottomLeft | ScreenRecordHandle::Left
    ) {
        left = px.clamp(0.0, (right - min_size).max(0.0));
    }
    if matches!(
        handle,
        ScreenRecordHandle::TopRight | ScreenRecordHandle::Right | ScreenRecordHandle::BottomRight
    ) {
        right = px.clamp(left + min_size, screen_w.max(left + min_size));
    }
    if matches!(
        handle,
        ScreenRecordHandle::TopLeft | ScreenRecordHandle::Top | ScreenRecordHandle::TopRight
    ) {
        top = py.clamp(0.0, (bottom - min_size).max(0.0));
    }
    if matches!(
        handle,
        ScreenRecordHandle::BottomRight | ScreenRecordHandle::Bottom | ScreenRecordHandle::BottomLeft
    ) {
        bottom = py.clamp(top + min_size, screen_h.max(top + min_size));
    }

    clamp_even_capture_rect(left, top, right - left, bottom - top, screen_w, screen_h)
}

/// Computes the top-left `(x, y)` of the white `"{w}*{h}"` dimension pill (`RecordArea.qml:234-239`).
/// Places the badge `8px` above the selection top edge, flipping `8px` inside if `op_y < 33`.
pub fn compute_size_badge_pos(
    op_x: f64,
    op_y: f64,
    badge_w: f64,
    badge_h: f64,
    screen_w: f64,
) -> (i32, i32) {
    let x = op_x.clamp(0.0, (screen_w - badge_w).max(0.0)).round() as i32;
    let y = if op_y < 33.0 {
        op_y + 8.0
    } else {
        op_y - (badge_h + 8.0)
    }
    .round() as i32;
    (x, y)
}

/// Computes the initial top-left `(x, y)` of the floating `VideoRecordPanel` control bar
/// (`VideoRecordSystemWindow.qml:157-169`), centered `16px` below the capture box or
/// tucked `16px` inside the bottom edge when near the bottom of the screen.
pub fn compute_record_panel_pos(
    rect: ScreenRecordRect,
    panel_w: f64,
    panel_h: f64,
    screen_w: f64,
    screen_h: f64,
) -> (i32, i32) {
    let x = (rect.x as f64 + (rect.w as f64 - panel_w) / 2.0)
        .clamp(0.0, (screen_w - panel_w).max(0.0))
        .round() as i32;
    let mut y = rect.bottom() as f64 + 16.0;
    if y + panel_h > screen_h {
        y = rect.bottom() as f64 - 16.0 - panel_h;
    }
    let y = y.clamp(0.0, (screen_h - panel_h).max(0.0)).round() as i32;
    (x, y)
}

/// Evaluates CapCut's exact `3 -> 2 -> 1` countdown state machine (`VideoRecordSystemWindow.qml:291-326`).
/// Numeral `1` vanishes `400ms` into its second (`t = 2400ms`) so it is never captured on frame 0 at `t = 3000ms`.
pub fn countdown_state_at(elapsed_ms: u64) -> ScreenRecordCountdownState {
    if elapsed_ms < 1000 {
        ScreenRecordCountdownState {
            phase: CountdownPhase::Countdown,
            number: 3,
            visible: true,
        }
    } else if elapsed_ms < 2000 {
        ScreenRecordCountdownState {
            phase: CountdownPhase::Countdown,
            number: 2,
            visible: true,
        }
    } else if elapsed_ms < 2400 {
        ScreenRecordCountdownState {
            phase: CountdownPhase::Countdown,
            number: 1,
            visible: true,
        }
    } else if elapsed_ms < 3000 {
        ScreenRecordCountdownState {
            phase: CountdownPhase::Countdown,
            number: 1,
            visible: false,
        }
    } else {
        ScreenRecordCountdownState {
            phase: CountdownPhase::Recording,
            number: 0,
            visible: false,
        }
    }
}

/// Formats recording elapsed duration as `HH:MM:SS` clamped to `02:00:00` (`VideoRecordPanel.qml:332`).
pub fn format_record_elapsed(total_secs: f64) -> String {
    let clamped = if total_secs.is_finite() {
        (total_secs.max(0.0).floor() as u64).min(SCREEN_RECORD_MAX_DURATION_SECS)
    } else {
        0
    };
    let hh = clamped / 3600;
    let mm = (clamped % 3600) / 60;
    let ss = clamped % 60;
    format!("{hh:02}:{mm:02}:{ss:02}")
}

/// Formats review-modal playback timecode as `HH:MM:SS:FF` at `fps` (`RecordPlaybackWindow.qml:405-440`).
pub fn format_playback_timecode(secs: f64, fps: u32) -> String {
    let rate = fps.max(1) as u64;
    let clamped = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    let total_frames = (clamped * rate as f64 + 1e-6).floor() as u64;
    let ff = total_frames % rate;
    let total_secs = total_frames / rate;
    let ss = total_secs % 60;
    let mm = (total_secs / 60) % 60;
    let hh = total_secs / 3600;
    format!("{hh:02}:{mm:02}:{ss:02}:{ff:02}")
}

/// Gesture classification in `RecordArea.qml:147` (`<10px` on either axis = single-click lock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionGestureKind {
    Click,
    Marquee,
}

/// CapCut 10.0 `VEBoxFrame.qml:32-33` & `RecordArea.qml:415-427` handle and crosshair visibility.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VeBoxFrameSpec {
    pub dot_width: f32,
    pub dot_length: f32,
    pub show_corners: bool,
    pub show_side_pills: bool,
    pub show_crosshair: bool,
}

/// Hit-tests a pointer `(px, py)` against top-to-bottom Z-ordered desktop windows (`RecordArea.qml:109-201`),
/// falling back to the full primary monitor rect when over bare desktop wallpaper or taskbar.
pub fn hit_test_desktop_window(
    windows: &[ScreenRecordRect],
    px: f64,
    py: f64,
    screen_w: f64,
    screen_h: f64,
) -> ScreenRecordRect {
    for win in windows {
        if px >= win.x as f64
            && px < win.right() as f64
            && py >= win.y as f64
            && py < win.bottom() as f64
        {
            return clamp_even_capture_rect(
                win.x as f64,
                win.y as f64,
                win.w as f64,
                win.h as f64,
                screen_w,
                screen_h,
            );
        }
    }
    clamp_even_capture_rect(0.0, 0.0, screen_w, screen_h, screen_w, screen_h)
}

/// Classifies a mouse press/release span in `RecordArea.qml:147`:
/// movement `< 10px` on either axis is treated as a single-click lock; otherwise a custom marquee drag.
pub fn classify_selection_gesture(
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
) -> SelectionGestureKind {
    let dx = (end_x - start_x).abs();
    let dy = (end_y - start_y).abs();
    if dx < SCREEN_RECORD_CLICK_THRESHOLD_PX || dy < SCREEN_RECORD_CLICK_THRESHOLD_PX {
        SelectionGestureKind::Click
    } else {
        SelectionGestureKind::Marquee
    }
}

/// Computes `VEBoxFrame.qml` handle sizes and visibility flags (`RecordArea.qml:415-427`).
pub fn box_frame_handle_spec(
    w: i32,
    h: i32,
    is_resizing: bool,
    is_recording: bool,
) -> VeBoxFrameSpec {
    let less_than_min_size = w < 100 || h < 100;
    VeBoxFrameSpec {
        dot_width: VE_BOX_FRAME_DOT_WIDTH_PX,
        dot_length: VE_BOX_FRAME_DOT_LENGTH_PX,
        show_corners: !is_recording,
        show_side_pills: !is_resizing && !less_than_min_size && !is_recording,
        show_crosshair: !is_recording,
    }
}

/// Returns the exact CapCut `VideoRecordPanel.qml:82` capsule width for Init vs Recording/Paused.
pub const fn record_panel_width(is_recording: bool) -> f32 {
    if is_recording {
        VIDEO_RECORD_PANEL_RECORDING_WIDTH
    } else {
        VIDEO_RECORD_PANEL_INIT_WIDTH
    }
}

/// Clamps and evaluates `RecordPlaybackWindow`'s filmstrip trim handles (`rangeSliderLeft`/`Right`).
pub fn compute_trim_range(
    left_frac: f64,
    right_frac: f64,
    duration_secs: f64,
    min_trim_secs: f64,
) -> ScreenRecordTrimRange {
    let dur = duration_secs.max(0.1);
    let min_trim = if min_trim_secs > 0.0 {
        min_trim_secs
    } else {
        0.2
    };
    let min_span = (min_trim / dur).clamp(0.01, 0.95);
    let l = left_frac.clamp(0.0, (1.0 - min_span).max(0.0));
    let r = right_frac.clamp(l + min_span, 1.0);
    let start_secs = l * dur;
    let end_secs = r * dur;
    let trimmed_secs = (end_secs - start_secs).max(0.0);
    let needs_trim = l > 0.001 || r < 0.999;

    ScreenRecordTrimRange {
        left_frac: (l * 100_000.0).round() / 100_000.0,
        right_frac: (r * 100_000.0).round() / 100_000.0,
        start_secs: (start_secs * 1000.0).round() / 1000.0,
        end_secs: (end_secs * 1000.0).round() / 1000.0,
        trimmed_secs: (trimmed_secs * 1000.0).round() / 1000.0,
        needs_trim,
    }
}

/// CapCut 10.2 `VideoRecordViewModel::openPopupMenu(0)` camera recording mode (`recordCameraSeparately`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenRecordCameraMode {
    /// Records screen and camera into separate files imported onto Main + Overlay tracks.
    #[default]
    SeparateTracks,
    /// Composites camera PiP directly into the recorded screen video track.
    SingleTrack,
}

/// CapCut 10.2 `HeadFrameWindow.qml` webcam PiP silhouette (`isCircleHeadFrame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadFrameShape {
    #[default]
    Circle,
    Rectangle,
}

/// CapCut 10.2 `RecordPlaybackViewModel` recommended post-recording tools
/// (decompiled `VECreator.dll @ 0x181c07680..0x181c07f9f`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenRecordRecommendedTool {
    AutoCaptions,
    Retouch,
    EnhanceVoice,
    ChangeVoice,
    TextToSpeech,
}

impl ScreenRecordRecommendedTool {
    pub const fn title(self) -> &'static str {
        match self {
            Self::AutoCaptions => SCREEN_RECORD_AUTO_CAPTIONS_TITLE,
            Self::Retouch => SCREEN_RECORD_RETOUCH_TITLE,
            Self::EnhanceVoice => SCREEN_RECORD_ENHANCE_VOICE_TITLE,
            Self::ChangeVoice => SCREEN_RECORD_CHANGE_VOICE_TITLE,
            Self::TextToSpeech => SCREEN_RECORD_TTS_TITLE,
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::AutoCaptions => SCREEN_RECORD_AUTO_CAPTIONS_SUBTITLE,
            Self::Retouch => SCREEN_RECORD_RETOUCH_SUBTITLE,
            Self::EnhanceVoice => SCREEN_RECORD_ENHANCE_VOICE_SUBTITLE,
            Self::ChangeVoice => SCREEN_RECORD_CHANGE_VOICE_SUBTITLE,
            Self::TextToSpeech => SCREEN_RECORD_TTS_SUBTITLE,
        }
    }

    pub const fn feature_key(self) -> &'static str {
        match self {
            Self::AutoCaptions => "caption_auto_subtitles",
            Self::Retouch => "video_figure_beauty",
            Self::EnhanceVoice => "audio_vocal_beautify",
            Self::ChangeVoice => "voice_changer",
            Self::TextToSpeech => "text_to_speech",
        }
    }
}

/// Exact CapCut 10.2 `video_record_config.deeplink_order_map` 4-bucket mapping
/// (`VECreator.dll @ 0x181c01a44..0x181c01ef0`):
/// - `all` (camera + audio): `[AutoCaptions, Retouch, EnhanceVoice, ChangeVoice]`
/// - `only_human` (camera only): `[TextToSpeech, Retouch]`
/// - `only_vocal` (audio only): `[AutoCaptions, EnhanceVoice, ChangeVoice]`
/// - `none` (screen only): `[TextToSpeech]`
pub const fn recommended_tools_for_recording(
    has_camera: bool,
    has_audio: bool,
) -> &'static [ScreenRecordRecommendedTool] {
    use ScreenRecordRecommendedTool::*;
    match (has_camera, has_audio) {
        (true, true) => &[AutoCaptions, Retouch, EnhanceVoice, ChangeVoice],
        (true, false) => &[TextToSpeech, Retouch],
        (false, true) => &[AutoCaptions, EnhanceVoice, ChangeVoice],
        (false, false) => &[TextToSpeech],
    }
}

/// Computes CapCut `VideoRecordSystemWindow.qml:179-181` default bottom-left `HeadFrameWindow`
/// placement (`10px` inset, `240×240` shrunk cleanly if `capture` is smaller, returning `None`
/// if the capture region cannot fit `HEAD_FRAME_MIN_SIZE_PX + 2 * HEAD_FRAME_INSET_PX`).
pub fn default_head_frame_rect(capture: ScreenRecordRect) -> Option<ScreenRecordRect> {
    let max_side = (capture.w - HEAD_FRAME_INSET_PX * 2).min(capture.h - HEAD_FRAME_INSET_PX * 2);
    if max_side < HEAD_FRAME_MIN_SIZE_PX {
        return None;
    }
    let side = ((HEAD_FRAME_DEFAULT_SIZE_PX.min(max_side) / 2) * 2).max(HEAD_FRAME_MIN_SIZE_PX);
    let x = capture.x + HEAD_FRAME_INSET_PX;
    let y = capture.bottom() - side - HEAD_FRAME_INSET_PX;
    Some(ScreenRecordRect::new(x, y, side, side))
}

/// Clamps a moved or resized 1:1 `HeadFrameWindow` rect inside `capture` with `10px` inset
/// (`VideoRecordSystemWindow.qml:244-290`). Returns `None` when `capture` is too small.
pub fn clamp_head_frame_rect(
    desired: ScreenRecordRect,
    capture: ScreenRecordRect,
    is_resize: bool,
) -> Option<ScreenRecordRect> {
    let max_side = (capture.w - HEAD_FRAME_INSET_PX * 2).min(capture.h - HEAD_FRAME_INSET_PX * 2);
    if max_side < HEAD_FRAME_MIN_SIZE_PX {
        return None;
    }
    let min_side = if is_resize {
        HEAD_FRAME_RESIZE_MIN_PX.min(max_side)
    } else {
        HEAD_FRAME_MIN_SIZE_PX
    };
    let raw_side = desired.w.max(desired.h).clamp(min_side, max_side);
    let side = ((raw_side / 2) * 2).max(HEAD_FRAME_MIN_SIZE_PX).min(max_side);
    let min_x = capture.x + HEAD_FRAME_INSET_PX;
    let max_x = (capture.right() - HEAD_FRAME_INSET_PX - side).max(min_x);
    let min_y = capture.y + HEAD_FRAME_INSET_PX;
    let max_y = (capture.bottom() - HEAD_FRAME_INSET_PX - side).max(min_y);
    let x = desired.x.clamp(min_x, max_x);
    let y = desired.y.clamp(min_y, max_y);
    Some(ScreenRecordRect::new(x, y, side, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_even_capture_rect_matches_reference() {
        assert_eq!(
            clamp_even_capture_rect(271.0, 121.0, 1269.0, 651.0, 1920.0, 1080.0),
            ScreenRecordRect::new(271, 121, 1268, 650)
        );
        assert_eq!(
            clamp_even_capture_rect(-20.0, -10.0, 40.0, 30.0, 1920.0, 1080.0),
            ScreenRecordRect::new(0, 0, 64, 64)
        );
        assert_eq!(
            clamp_even_capture_rect(1900.0, 1050.0, 300.0, 200.0, 1920.0, 1080.0),
            ScreenRecordRect::new(1620, 880, 300, 200)
        );
        assert_eq!(ScreenRecordRect::new(271, 121, 1268, 650).badge_label(), "1268*650");
    }

    #[test]
    fn move_and_resize_capture_rect_match_reference() {
        let base = ScreenRecordRect::new(100, 100, 400, 300);
        assert_eq!(
            move_capture_rect(base, 50.0, -40.0, 1920.0, 1080.0),
            ScreenRecordRect::new(150, 60, 400, 300)
        );
        assert_eq!(
            move_capture_rect(base, -500.0, 2000.0, 1920.0, 1080.0),
            ScreenRecordRect::new(0, 780, 400, 300)
        );

        let r2 = ScreenRecordRect::new(200, 200, 400, 300);
        assert_eq!(
            resize_capture_rect(ScreenRecordHandle::TopLeft, r2, 150.0, 160.0, 1920.0, 1080.0),
            ScreenRecordRect::new(150, 160, 450, 340)
        );
        assert_eq!(
            resize_capture_rect(ScreenRecordHandle::BottomRight, r2, 651.0, 551.0, 1920.0, 1080.0),
            ScreenRecordRect::new(200, 200, 450, 350)
        );
        assert_eq!(
            resize_capture_rect(ScreenRecordHandle::Right, r2, 210.0, 300.0, 1920.0, 1080.0),
            ScreenRecordRect::new(200, 200, 64, 300)
        );
    }

    #[test]
    fn badge_and_panel_positions_match_capcut_qml() {
        assert_eq!(compute_size_badge_pos(271.0, 121.0, 76.0, 25.0, 1920.0), (271, 88));
        assert_eq!(compute_size_badge_pos(10.0, 12.0, 76.0, 25.0, 1920.0), (10, 20));

        assert_eq!(
            compute_record_panel_pos(
                ScreenRecordRect::new(271, 121, 1268, 650),
                392.0,
                60.0,
                1920.0,
                1080.0
            ),
            (709, 787)
        );
        assert_eq!(
            compute_record_panel_pos(
                ScreenRecordRect::new(0, 0, 1920, 1080),
                392.0,
                60.0,
                1920.0,
                1080.0
            ),
            (764, 1004)
        );
    }

    #[test]
    fn countdown_elapsed_timecode_and_trim_range_match_reference() {
        assert_eq!(
            countdown_state_at(0),
            ScreenRecordCountdownState {
                phase: CountdownPhase::Countdown,
                number: 3,
                visible: true,
            }
        );
        assert_eq!(
            countdown_state_at(1500),
            ScreenRecordCountdownState {
                phase: CountdownPhase::Countdown,
                number: 2,
                visible: true,
            }
        );
        assert_eq!(
            countdown_state_at(2200),
            ScreenRecordCountdownState {
                phase: CountdownPhase::Countdown,
                number: 1,
                visible: true,
            }
        );
        assert_eq!(
            countdown_state_at(2600),
            ScreenRecordCountdownState {
                phase: CountdownPhase::Countdown,
                number: 1,
                visible: false,
            }
        );
        assert_eq!(
            countdown_state_at(3000),
            ScreenRecordCountdownState {
                phase: CountdownPhase::Recording,
                number: 0,
                visible: false,
            }
        );

        assert_eq!(format_record_elapsed(0.0), "00:00:00");
        assert_eq!(format_record_elapsed(4.0), "00:00:04");
        assert_eq!(format_record_elapsed(3665.0), "01:01:05");
        assert_eq!(format_record_elapsed(9999.0), "02:00:00");

        assert_eq!(format_playback_timecode(0.0, 30), "00:00:00:00");
        assert_eq!(format_playback_timecode(13.1334, 30), "00:00:13:04");
        assert_eq!(format_playback_timecode(65.5, 30), "00:01:05:15");

        let full = compute_trim_range(0.0, 1.0, 13.133, 0.2);
        assert!(!full.needs_trim);
        assert_eq!(full.trimmed_secs, 13.133);

        let trimmed = compute_trim_range(0.2, 0.8, 10.0, 0.2);
        assert!(trimmed.needs_trim);
        assert_eq!(trimmed.start_secs, 2.0);
        assert_eq!(trimmed.end_secs, 8.0);
        assert_eq!(trimmed.trimmed_secs, 6.0);
    }

    #[test]
    fn hover_window_hit_test_gesture_and_veboxframe_match_audit_reference() {
        let windows = [
            ScreenRecordRect::new(594, 292, 1268, 650),
            ScreenRecordRect::new(112, 31, 1168, 648),
        ];
        assert_eq!(
            hit_test_desktop_window(&windows, 900.0, 500.0, 1920.0, 1080.0),
            ScreenRecordRect::new(594, 292, 1268, 650)
        );
        assert_eq!(
            hit_test_desktop_window(&windows, 250.0, 200.0, 1920.0, 1080.0),
            ScreenRecordRect::new(112, 31, 1168, 648)
        );
        assert_eq!(
            hit_test_desktop_window(&windows, 20.0, 20.0, 1920.0, 1080.0),
            ScreenRecordRect::new(0, 0, 1920, 1080)
        );

        assert_eq!(
            classify_selection_gesture(100.0, 100.0, 105.0, 108.0),
            SelectionGestureKind::Click
        );
        assert_eq!(
            classify_selection_gesture(100.0, 100.0, 250.0, 104.0),
            SelectionGestureKind::Click
        );
        assert_eq!(
            classify_selection_gesture(100.0, 100.0, 250.0, 220.0),
            SelectionGestureKind::Marquee
        );

        let locked = box_frame_handle_spec(1168, 648, false, false);
        assert_eq!(locked.dot_width, 16.0);
        assert_eq!(locked.dot_length, 48.0);
        assert!(locked.show_corners && locked.show_side_pills && locked.show_crosshair);

        let small = box_frame_handle_spec(80, 80, false, false);
        assert!(small.show_corners && !small.show_side_pills && small.show_crosshair);

        let marquee = box_frame_handle_spec(1168, 648, true, false);
        assert!(marquee.show_corners && !marquee.show_side_pills && marquee.show_crosshair);

        let rec = box_frame_handle_spec(1168, 648, false, true);
        assert!(!rec.show_corners && !rec.show_side_pills && !rec.show_crosshair);

        assert_eq!(record_panel_width(false), 350.0);
        assert_eq!(record_panel_width(true), 429.0);
    }

    #[test]
    fn capture_rect_trim_range_and_timecodes_handle_odd_zero_inverted_and_non_finite_edges() {
        // Odd/zero screen & capture dimensions clamp to >=64px even bounds.
        assert_eq!(
            clamp_even_capture_rect(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            ScreenRecordRect::new(0, 0, 64, 64)
        );
        assert_eq!(
            clamp_even_capture_rect(0.0, 0.0, 1367.0, 769.0, 1367.0, 769.0),
            ScreenRecordRect::new(0, 0, 1366, 768)
        );
        assert_eq!(
            clamp_even_capture_rect(5.0, 5.0, 65.0, 101.0, 1920.0, 1080.0),
            ScreenRecordRect::new(5, 5, 64, 100)
        );
        assert_eq!(
            hit_test_desktop_window(&[], 500.0, 500.0, 1367.0, 769.0),
            ScreenRecordRect::new(0, 0, 1366, 768)
        );

        // Inverted, out-of-range, and zero-duration trim ranges clamp safely with positive span.
        let inv = compute_trim_range(0.8, 0.2, 10.0, 0.2);
        assert!(inv.needs_trim);
        assert_eq!(inv.start_secs, 8.0);
        assert_eq!(inv.end_secs, 8.2);
        assert_eq!(inv.trimmed_secs, 0.2);

        let wide = compute_trim_range(-0.5, 1.5, 10.0, 0.2);
        assert!(!wide.needs_trim);
        assert_eq!(wide.left_frac, 0.0);
        assert_eq!(wide.right_frac, 1.0);

        let pinned_right = compute_trim_range(1.0, 1.0, 10.0, 0.5);
        assert!(pinned_right.right_frac == 1.0 && pinned_right.trimmed_secs >= 0.5);

        let zero_dur = compute_trim_range(0.5, 0.1, 0.0, -1.0);
        assert!(zero_dur.right_frac > zero_dur.left_frac);

        // Negative / non-finite elapsed & playback timecodes plus fps=0 guard.
        for bad in [-5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(format_record_elapsed(bad), "00:00:00");
            assert_eq!(format_playback_timecode(bad, 30), "00:00:00:00");
        }
        assert_eq!(format_playback_timecode(2.0, 0), "00:00:02:00");
    }

    #[test]
    fn capcut_10_2_recommended_tools_and_head_frame_geometry_match_rea() {
        use ScreenRecordRecommendedTool::*;
        assert_eq!(
            recommended_tools_for_recording(true, true),
            &[AutoCaptions, Retouch, EnhanceVoice, ChangeVoice]
        );
        assert_eq!(
            recommended_tools_for_recording(true, false),
            &[TextToSpeech, Retouch]
        );
        assert_eq!(
            recommended_tools_for_recording(false, true),
            &[AutoCaptions, EnhanceVoice, ChangeVoice]
        );
        assert_eq!(recommended_tools_for_recording(false, false), &[TextToSpeech]);

        assert_eq!(AutoCaptions.feature_key(), "caption_auto_subtitles");
        assert_eq!(Retouch.feature_key(), "video_figure_beauty");
        assert_eq!(EnhanceVoice.feature_key(), "audio_vocal_beautify");
        assert_eq!(ChangeVoice.feature_key(), "voice_changer");
        assert_eq!(TextToSpeech.feature_key(), "text_to_speech");

        // `HeadFrameWindow` default placement: bottom-left + 10px inset (`240×240`).
        let cap = ScreenRecordRect::new(200, 100, 1280, 720);
        let hf = default_head_frame_rect(cap).expect("fits in 1280x720");
        assert_eq!(hf, ScreenRecordRect::new(210, 570, 240, 240));

        // Moving outside capture bounds clamps strictly to `10px` inset.
        let moved = clamp_head_frame_rect(ScreenRecordRect::new(0, 0, 240, 240), cap, false)
            .expect("clamps inside cap");
        assert_eq!(moved, ScreenRecordRect::new(210, 110, 240, 240));

        // Tiny capture rect (< 120×120) disables HeadFrameWindow cleanly.
        assert_eq!(
            default_head_frame_rect(ScreenRecordRect::new(0, 0, 100, 100)),
            None
        );
    }
}
