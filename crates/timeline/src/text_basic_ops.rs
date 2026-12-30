//! CapCut 10.0 `Text > Basic` domain rules (`VECreator.dll` REA parity):
//! - `Character` (`letterSpacingSpinBox`) & `Line` (`lineSpacingSpinBox`) bounds (`-10..=100`, default `0`).
//! - `Color` keyframe track (`KFTypeTextColor`): add/toggle, upsert, prev/next navigation, and smooth
//!   linear RGBA interpolation across playhead time.
//! - Multi-line `Title` case transformation preserving explicit `\n` newlines & whitespace.
//! - Proportional em-based character tracking & line pitch scaling across arbitrary `font_size`.
//! - Multi-column vertical typesetting layout (`Typesetting.Vertical` + `Up` / `Center` / `Down`).

use crate::clip::{CaptionStyle, CaptionTextAlignment};

/// Minimum CapCut `Text > Basic > Character` spacing (`letterSpacingSpinBox.minValue`).
pub const TEXT_CHAR_SPACING_MIN: i32 = -10;
/// Maximum CapCut `Text > Basic > Character` spacing (`letterSpacingSpinBox.maxValue`).
pub const TEXT_CHAR_SPACING_MAX: i32 = 100;
/// Default CapCut `Text > Basic > Character` spacing (`defaultLetterSpace`).
pub const TEXT_CHAR_SPACING_DEFAULT: i32 = 0;

/// Minimum CapCut `Text > Basic > Line` spacing (`lineSpacingSpinBox.minValue`).
pub const TEXT_LINE_SPACING_MIN: i32 = -10;
/// Maximum CapCut `Text > Basic > Line` spacing (`lineSpacingSpinBox.maxValue`).
pub const TEXT_LINE_SPACING_MAX: i32 = 100;
/// Default CapCut `Text > Basic > Line` spacing (`defaultLineSpace`).
pub const TEXT_LINE_SPACING_DEFAULT: i32 = 0;

/// Default CapCut `Text > Basic > Color` fill (`#FFFFFF`).
pub const TEXT_COLOR_DEFAULT_RGBA: [u8; 4] = [255, 255, 255, 255];

/// Epsilon (in seconds) used when matching or deduplicating Text color keyframes at the playhead.
pub const TEXT_COLOR_KF_TIME_EPS_SECS: f64 = 0.03;

/// Single CapCut `KFTypeTextColor` keyframe stored at a clip-local offset (`0.0..=duration`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextColorKeyframe {
    /// Clip-local offset in seconds (`playhead_secs - clip.start_secs`).
    pub time_secs: f64,
    /// Unmultiplied RGBA fill color at `time_secs`.
    pub rgba: [u8; 4],
}

/// Clamps an integer `Character` spacing edit to CapCut's exact `-10..=100` range.
#[must_use]
pub const fn clamp_text_char_spacing(val: i32) -> i32 {
    if val < TEXT_CHAR_SPACING_MIN {
        TEXT_CHAR_SPACING_MIN
    } else if val > TEXT_CHAR_SPACING_MAX {
        TEXT_CHAR_SPACING_MAX
    } else {
        val
    }
}

/// Clamps an integer `Line` spacing edit to CapCut's exact `-10..=100` range.
#[must_use]
pub const fn clamp_text_line_spacing(val: i32) -> i32 {
    if val < TEXT_LINE_SPACING_MIN {
        TEXT_LINE_SPACING_MIN
    } else if val > TEXT_LINE_SPACING_MAX {
        TEXT_LINE_SPACING_MAX
    } else {
        val
    }
}

/// Computes CapCut `Text > Basic > Character` extra glyph spacing in logical screen pixels.
///
/// CapCut QML transmits `curValue / 20.0` as an em-relative tracking delta so spacing scales
/// naturally with `desired_em_px` across `font_size = 5..=300+`.
#[must_use]
pub fn text_char_spacing_px(char_spacing: f32, desired_em_px: f32, scale: f32, is_text_overlay: bool) -> f32 {
    if !char_spacing.is_finite() || char_spacing.abs() < 1e-4 {
        return 0.0;
    }
    let clamped = char_spacing.clamp(TEXT_CHAR_SPACING_MIN as f32, TEXT_CHAR_SPACING_MAX as f32);
    if is_text_overlay {
        let em = desired_em_px.max(6.0);
        ((clamped / 20.0) * em * 0.42).clamp(-em * 0.35, em * 2.5)
    } else {
        (clamped * 0.28 * scale.max(0.2)).clamp(-18.0, 48.0)
    }
}

/// Computes CapCut `Text > Basic > Line` pitch in logical screen pixels.
#[must_use]
pub fn text_line_pitch_px(line_spacing: f32, desired_em_px: f32, scale: f32, is_text_overlay: bool) -> f32 {
    let em = desired_em_px.max(6.0);
    let clamped = if line_spacing.is_finite() {
        line_spacing.clamp(TEXT_LINE_SPACING_MIN as f32, TEXT_LINE_SPACING_MAX as f32)
    } else {
        0.0
    };
    if is_text_overlay {
        // CapCut `draft_content.json` default text `'line_spacing': 0.02` -> `1.02 * em` pitch
        // (verified `34.0px` on `382×215` 16:9 frame: 1-line `45px`, 2-line `79px`, 8-line `283px`).
        let base = em * 1.02;
        let delta = (clamped / 20.0) * em * 0.50;
        (base + delta).max(em * 0.55).round().max(6.0)
    } else {
        (em * 1.10 + clamped * 0.45 * scale.max(0.2)).round().max(6.0)
    }
}

/// Returns `true` if `keyframes` already contains a keyframe within `TEXT_COLOR_KF_TIME_EPS_SECS`
/// of `local_secs`.
#[must_use]
pub fn has_color_keyframe_at(keyframes: &[TextColorKeyframe], local_secs: f64) -> bool {
    let t = local_secs.max(0.0);
    keyframes
        .iter()
        .any(|kf| (kf.time_secs - t).abs() <= TEXT_COLOR_KF_TIME_EPS_SECS)
}

/// Inserts or updates a color keyframe at `local_secs` (keeping `keyframes` sorted by time).
pub fn upsert_color_keyframe_at(
    keyframes: &mut Vec<TextColorKeyframe>,
    local_secs: f64,
    rgba: [u8; 4],
) {
    let t = local_secs.max(0.0);
    if let Some(existing) = keyframes
        .iter_mut()
        .find(|kf| (kf.time_secs - t).abs() <= TEXT_COLOR_KF_TIME_EPS_SECS)
    {
        existing.rgba = rgba;
    } else {
        keyframes.push(TextColorKeyframe { time_secs: t, rgba });
        keyframes.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    }
}

/// Toggles a CapCut `KFTypeTextColor` keyframe at `local_secs`:
/// removes an existing keyframe within epsilon and returns `false`, or inserts `rgba` and returns `true`.
pub fn toggle_color_keyframe_at(
    keyframes: &mut Vec<TextColorKeyframe>,
    local_secs: f64,
    rgba: [u8; 4],
) -> bool {
    let t = local_secs.max(0.0);
    if let Some(idx) = keyframes
        .iter()
        .position(|kf| (kf.time_secs - t).abs() <= TEXT_COLOR_KF_TIME_EPS_SECS)
    {
        keyframes.remove(idx);
        false
    } else {
        keyframes.push(TextColorKeyframe { time_secs: t, rgba });
        keyframes.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
        true
    }
}

/// Returns the closest color keyframe strictly before `local_secs` (outside epsilon).
#[must_use]
pub fn prev_color_keyframe_before(keyframes: &[TextColorKeyframe], local_secs: f64) -> Option<f64> {
    let limit = local_secs.max(0.0) - TEXT_COLOR_KF_TIME_EPS_SECS;
    keyframes
        .iter()
        .filter(|kf| kf.time_secs < limit)
        .map(|kf| kf.time_secs)
        .fold(None, |acc, t| Some(acc.map_or(t, |cur: f64| cur.max(t))))
}

/// Returns the closest color keyframe strictly after `local_secs` (outside epsilon).
#[must_use]
pub fn next_color_keyframe_after(keyframes: &[TextColorKeyframe], local_secs: f64) -> Option<f64> {
    let limit = local_secs.max(0.0) + TEXT_COLOR_KF_TIME_EPS_SECS;
    keyframes
        .iter()
        .filter(|kf| kf.time_secs > limit)
        .map(|kf| kf.time_secs)
        .fold(None, |acc, t| Some(acc.map_or(t, |cur: f64| cur.min(t))))
}

/// Evaluates the active RGBA text fill color at clip-local `local_secs` using CapCut's linear
/// channel interpolation between surrounding `color_keyframes` (falling back to `style.color_rgba`
/// when no keyframes are present).
#[must_use]
pub fn evaluate_text_color_at(style: &CaptionStyle, local_secs: f64) -> [u8; 4] {
    let kfs = &style.color_keyframes;
    if kfs.is_empty() {
        return style.color_rgba;
    }
    let t = local_secs.max(0.0);
    if kfs.len() == 1 || t <= kfs[0].time_secs {
        return kfs[0].rgba;
    }
    let last = kfs.len() - 1;
    if t >= kfs[last].time_secs {
        return kfs[last].rgba;
    }
    let hi = kfs.partition_point(|k| k.time_secs <= t).min(last);
    let lo = hi.saturating_sub(1);
    let a = kfs[lo];
    let b = kfs[hi];
    let dt = (b.time_secs - a.time_secs).max(1e-6);
    let frac = ((t - a.time_secs) / dt).clamp(0.0, 1.0);
    let lerp = |c0: u8, c1: u8| -> u8 {
        ((c0 as f64) + ((c1 as f64) - (c0 as f64)) * frac)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [
        lerp(a.rgba[0], b.rgba[0]),
        lerp(a.rgba[1], b.rgba[1]),
        lerp(a.rgba[2], b.rgba[2]),
        lerp(a.rgba[3], b.rgba[3]),
    ]
}

/// Splits text into vertical columns for CapCut `Typesetting.Vertical` (`VerticalLeft` = Top,
/// `VerticalCenter` = Center, `VerticalRight` = Bottom): each explicit `\n` line becomes one
/// vertical column of single-character glyph strings.
#[must_use]
pub fn split_vertical_text_columns(text: &str) -> Vec<Vec<String>> {
    let cols: Vec<Vec<String>> = text
        .split('\n')
        .map(|line| line.chars().map(|ch| ch.to_string()).collect::<Vec<_>>())
        .collect();
    if cols.is_empty() {
        vec![vec![String::new()]]
    } else {
        cols
    }
}

/// Computes the top Y offset inside a vertical typesetting text block of height `max_col_h` for a
/// column of height `col_h` according to CapCut's 3 vertical alignment modes (`Top`, `Center`,
/// `Bottom`).
#[must_use]
pub fn vertical_column_top_offset(
    alignment: CaptionTextAlignment,
    max_col_h: f32,
    col_h: f32,
) -> f32 {
    let slack = (max_col_h - col_h).max(0.0);
    match alignment {
        CaptionTextAlignment::VerticalLeft => 0.0,
        CaptionTextAlignment::VerticalCenter => slack * 0.5,
        CaptionTextAlignment::VerticalRight => slack,
        _ => 0.0,
    }
}

/// Transforms a string to Title Case (`Tt` / `Capitalize first letter`) while preserving explicit
/// `\n` line breaks, spaces, and punctuation verbatim.
#[must_use]
pub fn transform_text_title_case(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut at_word_start = true;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            out.push(ch);
            at_word_start = true;
        } else if at_word_start {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            at_word_start = false;
        } else {
            for lo in ch.to_lowercase() {
                out.push(lo);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::CaptionCaseMode;

    #[test]
    fn capcut_10_char_and_line_spacing_clamping_and_em_scaling() {
        assert_eq!(clamp_text_char_spacing(-50), -10);
        assert_eq!(clamp_text_char_spacing(-10), -10);
        assert_eq!(clamp_text_char_spacing(0), 0);
        assert_eq!(clamp_text_char_spacing(42), 42);
        assert_eq!(clamp_text_char_spacing(200), 100);

        assert_eq!(clamp_text_line_spacing(-30), -10);
        assert_eq!(clamp_text_line_spacing(0), 0);
        assert_eq!(clamp_text_line_spacing(150), 100);

        // Positive Character spacing scales proportionally with desired em size on Text overlays.
        let sp_15 = text_char_spacing_px(10.0, 41.0, 1.0, true);
        let sp_60 = text_char_spacing_px(10.0, 164.0, 1.0, true);
        assert!(sp_15 > 5.0 && sp_60 > sp_15 * 3.5);
        assert!(text_char_spacing_px(-10.0, 41.0, 1.0, true) < -5.0);
        assert_eq!(text_char_spacing_px(0.0, 41.0, 1.0, true), 0.0);

        // Line pitch stays positive and tightens smoothly at -10 without collapsing lines.
        let lp_neg = text_line_pitch_px(-10.0, 40.0, 1.0, true);
        let lp_zero = text_line_pitch_px(0.0, 40.0, 1.0, true);
        let lp_pos = text_line_pitch_px(20.0, 40.0, 1.0, true);
        assert!(lp_neg >= 22.0 && lp_neg < lp_zero && lp_zero < lp_pos);
    }

    #[test]
    fn capcut_10_text_color_keyframe_toggle_navigation_and_interpolation() {
        let mut style = CaptionStyle::default();
        assert_eq!(evaluate_text_color_at(&style, 1.0), [255, 255, 255, 255]);
        assert!(!has_color_keyframe_at(&style.color_keyframes, 0.5));

        // Add white at 0.0s and red at 2.0s.
        assert!(toggle_color_keyframe_at(
            &mut style.color_keyframes,
            0.0,
            [255, 255, 255, 255]
        ));
        assert!(toggle_color_keyframe_at(
            &mut style.color_keyframes,
            2.0,
            [255, 0, 0, 255]
        ));
        assert!(has_color_keyframe_at(&style.color_keyframes, 0.01));
        assert!(has_color_keyframe_at(&style.color_keyframes, 2.0));
        assert!(!has_color_keyframe_at(&style.color_keyframes, 1.0));

        // Prev / Next navigation at midpoint `1.0s`.
        assert_eq!(prev_color_keyframe_before(&style.color_keyframes, 1.0), Some(0.0));
        assert_eq!(next_color_keyframe_after(&style.color_keyframes, 1.0), Some(2.0));
        assert_eq!(prev_color_keyframe_before(&style.color_keyframes, 0.0), None);
        assert_eq!(next_color_keyframe_after(&style.color_keyframes, 2.0), None);

        // Midpoint RGBA interpolation (white -> red => [255, 128, 128, 255]).
        let mid = evaluate_text_color_at(&style, 1.0);
        assert_eq!(mid, [255, 128, 128, 255]);
        assert_eq!(evaluate_text_color_at(&style, 0.0), [255, 255, 255, 255]);
        assert_eq!(evaluate_text_color_at(&style, 2.5), [255, 0, 0, 255]);

        // Upsert existing keyframe at 2.0s to pure blue without duplicating.
        upsert_color_keyframe_at(&mut style.color_keyframes, 2.01, [0, 0, 255, 255]);
        assert_eq!(style.color_keyframes.len(), 2);
        assert_eq!(evaluate_text_color_at(&style, 2.0), [0, 0, 255, 255]);

        // Toggling at existing keyframe removes it.
        assert!(!toggle_color_keyframe_at(
            &mut style.color_keyframes,
            2.0,
            [0, 0, 255, 255]
        ));
        assert_eq!(style.color_keyframes.len(), 1);
    }

    #[test]
    fn capcut_10_title_case_preserves_multiline_and_vertical_columns_align() {
        let mut st = CaptionStyle::default();
        st.case_mode = CaptionCaseMode::Title;
        assert_eq!(st.transform_text("default text"), "Default Text");
        assert_eq!(st.transform_text("hello world\nSECOND LINE"), "Hello World\nSecond Line");

        let cols = split_vertical_text_columns("Hi\nAlur");
        assert_eq!(cols.len(), 2);
        assert_eq!(cols[0], vec!["H", "i"]);
        assert_eq!(cols[1], vec!["A", "l", "u", "r"]);

        assert_eq!(vertical_column_top_offset(CaptionTextAlignment::VerticalLeft, 100.0, 40.0), 0.0);
        assert_eq!(vertical_column_top_offset(CaptionTextAlignment::VerticalCenter, 100.0, 40.0), 30.0);
        assert_eq!(vertical_column_top_offset(CaptionTextAlignment::VerticalRight, 100.0, 40.0), 60.0);
    }

    #[test]
    fn text_basic_ops_handle_empty_symbols_non_finite_spacing_and_vertical_overflow_edges() {
        // Title case on empty, whitespace-only, multi-whitespace, and punctuation/symbol strings.
        assert_eq!(transform_text_title_case(""), "");
        assert_eq!(transform_text_title_case("   \t\n  "), "   \t\n  ");
        assert_eq!(transform_text_title_case("--- !!! 123 #tag"), "--- !!! 123 #tag");
        assert_eq!(transform_text_title_case("a  \t  b\n\nc"), "A  \t  B\n\nC");
        assert_eq!(transform_text_title_case("hello! WORLD"), "Hello! World");

        // Non-finite & sub-epsilon spacing plus caption-mode clamps (`is_text_overlay = false`).
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-5, -1e-5] {
            assert_eq!(text_char_spacing_px(bad, 40.0, 1.0, true), 0.0);
            assert_eq!(text_char_spacing_px(bad, 40.0, 1.0, false), 0.0);
        }
        assert!(text_char_spacing_px(100.0, 40.0, 10.0, false) <= 48.0);
        assert!(text_char_spacing_px(-10.0, 40.0, 10.0, false) >= -18.0);

        let base_pitch = text_line_pitch_px(0.0, 40.0, 1.0, true);
        assert_eq!(text_line_pitch_px(f32::NAN, 40.0, 1.0, true), base_pitch);
        assert_eq!(text_line_pitch_px(f32::INFINITY, 40.0, 1.0, true), base_pitch);
        assert!(text_line_pitch_px(-100.0, 0.0, 0.0, true) >= 6.0);
        assert!(text_line_pitch_px(-100.0, 0.0, 0.0, false) >= 6.0);

        // Vertical column split on empty & Unicode emoji + overflow/horizontal alignment fallback.
        assert_eq!(split_vertical_text_columns(""), vec![Vec::<String>::new()]);
        assert_eq!(
            split_vertical_text_columns("A🎬\nB"),
            vec![vec!["A".to_owned(), "🎬".to_owned()], vec!["B".to_owned()]]
        );
        assert_eq!(vertical_column_top_offset(CaptionTextAlignment::VerticalRight, 40.0, 90.0), 0.0);
        assert_eq!(vertical_column_top_offset(CaptionTextAlignment::Center, 100.0, 40.0), 0.0);

        // Negative keyframe time clamps to `0.0`.
        let mut style = CaptionStyle::default();
        upsert_color_keyframe_at(&mut style.color_keyframes, -2.5, [10, 20, 30, 255]);
        assert_eq!(style.color_keyframes.len(), 1);
        assert_eq!(style.color_keyframes[0].time_secs, 0.0);
        assert_eq!(evaluate_text_color_at(&style, -1.0), [10, 20, 30, 255]);
    }
}
