//! CapCut 10.0 `Text > Basic > Font size` domain math (`VECreator.dll` REA parity).
//!
//! Ground truth extracted from CapCut Desktop `10.0.0.4298`:
//! - `Text > Basic` `fontSizeSlider` (`VECreator.dll @ 0x9d18cfa`):
//!   `minValue: 5`, `maxValue: 300`, `defaultFontSize: 15`,
//!   `separateEditLimit: true`, `minEditValue: 5`, `maxEditValue: 9999`.
//! - `VESlider.qml` (`VECreator.dll @ 0x9340596`):
//!   `thumb: 8×12` vertical white capsule (`radius: 4`), `trackHeight: 2`.
//! - Player text canvas scaling (`16:9` `382×215` & `9:16` `276×491` measurements with CapCut
//!   `SystemFont/en.ttf` `Metropolis Medium`):
//!   Text overlays scale linearly with canvas width (`0.00584 * ref_w * font_size * scale`)
//!   with no `220/260px` clamp, while rasterization buckets above `96px` into fixed high-res
//!   glyph atlas tiers (`128px`, `192px`) paired with GPU vertex scale for smooth 144fps drag.

/// Minimum CapCut `Text > Basic > Font size` value (`VECreator.dll @ 0x9d18cfa`: `minValue: 5`).
pub const TEXT_FONT_SIZE_MIN: f32 = 5.0;

/// Maximum CapCut `Text > Basic > Font size` slider drag value (`maxValue: 300`).
pub const TEXT_FONT_SIZE_SLIDER_MAX: f32 = 300.0;

/// Maximum CapCut `Text > Basic > Font size` numeric/stepper value (`maxEditValue: 9999`).
pub const TEXT_FONT_SIZE_EDIT_MAX: f32 = 9999.0;

/// Default CapCut `Text > Basic > Font size` (`defaultFontSize: 15`).
pub const TEXT_FONT_SIZE_DEFAULT: f32 = 15.0;

/// Minimum Caption subtitle font size.
pub const CAPTION_FONT_SIZE_MIN: f32 = 4.0;

/// Maximum Caption subtitle font size.
pub const CAPTION_FONT_SIZE_SLIDER_MAX: f32 = 36.0;

/// Default Caption subtitle font size.
pub const CAPTION_FONT_SIZE_DEFAULT: f32 = 10.0;

/// CapCut `VESlider.qml:51-53` thumb & track geometry (logical px).
pub const VE_SLIDER_THUMB_WIDTH: f32 = 8.0;
pub const VE_SLIDER_THUMB_HEIGHT: f32 = 12.0;
pub const VE_SLIDER_TRACK_HEIGHT: f32 = 2.0;

/// Linear em-size factor relative to effective canvas reference width for CapCut Text overlays.
///
/// Verified against CapCut `10.0.0.4298` pixel captures with `SystemFont/en.ttf` (`Metropolis Medium`,
/// `sCapHeight = 0.687`, `asc - desc = 1.000`, `adv("Default text") = 5.706em`):
/// - `16:9` (`382×215`): `sz=8 -> 17.85px em`, `sz=15 -> 33.46px em (23px 'D' cap, 203×45 "Default text"
///   box, 348×45 "Default text asgksdg" box)`, `sz=38 -> 84.77px em`, `sz=56 -> 124.9px em`,
///   `sz=300 -> 669.3px em`.
/// - `9:16` (`276×491`): `sz=15 -> 24.18px em`.
pub const TEXT_OVERLAY_WIDTH_EM_FACTOR: f32 = 0.00584;

/// Native rasterization ceiling before switching to high-res GPU-scaled atlas buckets.
pub const TEXT_RASTER_NATIVE_MAX_PX: f32 = 96.0;

/// Medium high-res glyph atlas bucket (`96 < desired <= 200`).
pub const TEXT_RASTER_MID_BUCKET_PX: f32 = 128.0;

/// Threshold above which the large glyph atlas bucket is used.
pub const TEXT_RASTER_MID_MAX_PX: f32 = 200.0;

/// Large high-res glyph atlas bucket (`desired > 200`, supports up to `font_size = 9999`
/// without overflowing the GPU font atlas even on 2x HiDPI displays).
pub const TEXT_RASTER_LARGE_BUCKET_PX: f32 = 192.0;

/// Bounds for the `Font size` `VESpinBoxSlider` control (`min`, `slider_max`, `edit_max`, `default`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSizeControlBounds {
    pub min: f32,
    pub slider_max: f32,
    pub edit_max: f32,
    pub default_value: f32,
}

/// Returns exact CapCut 10.0 `Font size` control bounds for Text overlays vs Captions.
#[must_use]
pub const fn font_size_control_bounds(is_text: bool) -> FontSizeControlBounds {
    if is_text {
        FontSizeControlBounds {
            min: TEXT_FONT_SIZE_MIN,
            slider_max: TEXT_FONT_SIZE_SLIDER_MAX,
            edit_max: TEXT_FONT_SIZE_EDIT_MAX,
            default_value: TEXT_FONT_SIZE_DEFAULT,
        }
    } else {
        FontSizeControlBounds {
            min: CAPTION_FONT_SIZE_MIN,
            slider_max: CAPTION_FONT_SIZE_SLIDER_MAX,
            edit_max: CAPTION_FONT_SIZE_SLIDER_MAX,
            default_value: CAPTION_FONT_SIZE_DEFAULT,
        }
    }
}

/// Converts a `font_size` value into normalized `[0.0, 1.0]` slider track position.
///
/// Values typed above `slider_max` (e.g. `500` in Text's `5..=9999` numeric box) clamp cleanly
/// to `1.0` matching CapCut `VESpinBoxSlider.qml` `separateEditLimit: true`.
#[must_use]
pub fn font_size_to_slider_norm(font_size: f32, is_text: bool) -> f32 {
    let b = font_size_control_bounds(is_text);
    let span = (b.slider_max - b.min).max(1.0);
    ((font_size - b.min) / span).clamp(0.0, 1.0)
}

/// Converts normalized `[0.0, 1.0]` slider track position into an integer `font_size` in
/// `[min, slider_max]`.
#[must_use]
pub fn slider_norm_to_font_size(t: f32, is_text: bool) -> f32 {
    let b = font_size_control_bounds(is_text);
    let clamped_t = t.clamp(0.0, 1.0);
    (b.min + clamped_t * (b.slider_max - b.min))
        .round()
        .clamp(b.min, b.slider_max)
}

/// Clamps numeric-box or up/down-stepper `font_size` edits to `[min, edit_max]`.
#[must_use]
pub fn clamp_font_size_edit(raw: f32, is_text: bool) -> f32 {
    let b = font_size_control_bounds(is_text);
    if !raw.is_finite() {
        return b.default_value;
    }
    raw.round().clamp(b.min, b.edit_max)
}

/// Computes CapCut 10.0's exact unclipped screen-space em-height in logical pixels for a
/// `TextOverlayKind::Text` overlay inside a Player frame of `(frame_width, frame_height)`.
#[must_use]
pub fn text_overlay_em_px(
    frame_width: f32,
    frame_height: f32,
    style_font_size: f32,
    scale: f32,
) -> f32 {
    let safe_w = frame_width.max(1.0);
    let safe_h = frame_height.max(1.0);
    // Keep 16:9 (1.778), 4:3 (1.333), 1:1 (1.0), and 9:16 (0.5625) exact by frame_width while
    // guarding extreme ultra-wide banner ratios (> 2:1) from oversized text.
    let ref_w = safe_w.min(safe_h * 2.0);
    let clamped_size = style_font_size.clamp(TEXT_FONT_SIZE_MIN, TEXT_FONT_SIZE_EDIT_MAX);
    let safe_scale = scale.max(0.05);
    (ref_w * TEXT_OVERLAY_WIDTH_EM_FACTOR * clamped_size * safe_scale).clamp(6.0, 20_000.0)
}

/// Computes CapCut 10.0 proportional `(pad_x, pad_y)` padding around a Text overlay's selection
/// box so top/bottom/side frame margins match CapCut across `font_size = 5..=300+`.
#[must_use]
pub fn text_overlay_box_padding(desired_em_px: f32, has_bubble: bool, scale: f32) -> (f32, f32) {
    if has_bubble {
        return (26.0 * scale, 18.0 * scale);
    }
    let pad_x = (desired_em_px * 0.36).clamp(10.0, 120.0);
    let pad_y = (desired_em_px * 0.345).clamp(8.0, 80.0);
    (pad_x, pad_y)
}

/// Splits a desired logical font pixel size into `(raster_px, gpu_scale)` so `desired_px ==
/// raster_px * gpu_scale` while bounding GPU font atlas entries to at most two large buckets.
#[must_use]
pub fn quantize_text_raster_px(desired_px: f32) -> (f32, f32) {
    let clamped = if desired_px.is_finite() {
        desired_px.clamp(4.0, 20_000.0)
    } else {
        16.0
    };
    if clamped <= TEXT_RASTER_NATIVE_MAX_PX {
        (clamped, 1.0)
    } else if clamped <= TEXT_RASTER_MID_MAX_PX {
        (
            TEXT_RASTER_MID_BUCKET_PX,
            clamped / TEXT_RASTER_MID_BUCKET_PX,
        )
    } else {
        (
            TEXT_RASTER_LARGE_BUCKET_PX,
            clamped / TEXT_RASTER_LARGE_BUCKET_PX,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_10_font_size_bounds_and_linear_slider_mapping_match_rea() {
        let tb = font_size_control_bounds(true);
        assert_eq!(tb.min, 5.0);
        assert_eq!(tb.slider_max, 300.0);
        assert_eq!(tb.edit_max, 9999.0);
        assert_eq!(tb.default_value, 15.0);

        let cb = font_size_control_bounds(false);
        assert_eq!(cb.min, 4.0);
        assert_eq!(cb.slider_max, 36.0);
        assert_eq!(cb.edit_max, 36.0);
        assert_eq!(cb.default_value, 10.0);

        // Exact endpoints and CapCut recorded values (`8, 15, 38, 56, 75, 300`).
        assert_eq!(slider_norm_to_font_size(0.0, true), 5.0);
        assert_eq!(slider_norm_to_font_size(1.0, true), 300.0);
        for &val in &[5.0, 8.0, 15.0, 38.0, 56.0, 75.0, 129.0, 189.0, 236.0, 300.0] {
            let t = font_size_to_slider_norm(val, true);
            assert_eq!(slider_norm_to_font_size(t, true), val);
        }

        // `separateEditLimit: true`: typed `500` stays `500` while slider thumb pins at `1.0`.
        assert_eq!(clamp_font_size_edit(500.0, true), 500.0);
        assert_eq!(clamp_font_size_edit(12_000.0, true), 9999.0);
        assert_eq!(clamp_font_size_edit(1.0, true), 5.0);
        assert_eq!(clamp_font_size_edit(f32::NAN, true), 15.0);
        assert_eq!(font_size_to_slider_norm(500.0, true), 1.0);
    }

    #[test]
    fn capcut_10_text_overlay_em_px_scales_linearly_on_16_9_and_9_16_without_260px_cap() {
        // 16:9 Player frame (`382×215`) measured from CapCut 10.0 captures (`en.ttf` `Metropolis Medium`):
        let em_8 = text_overlay_em_px(382.0, 215.0, 8.0, 1.0);
        let em_15 = text_overlay_em_px(382.0, 215.0, 15.0, 1.0);
        let em_38 = text_overlay_em_px(382.0, 215.0, 38.0, 1.0);
        let em_56 = text_overlay_em_px(382.0, 215.0, 56.0, 1.0);
        let em_300 = text_overlay_em_px(382.0, 215.0, 300.0, 1.0);

        assert!((em_8 - 17.85).abs() < 0.2, "sz=8 em_px={em_8}");
        assert!((em_15 - 33.46).abs() < 0.2, "sz=15 em_px={em_15}");
        assert!((em_38 - 84.77).abs() < 0.3, "sz=38 em_px={em_38}");
        assert!((em_56 - 124.93).abs() < 0.4, "sz=56 em_px={em_56}");
        assert!(
            em_300 > 650.0 && (em_300 / em_15 - 20.0).abs() < 0.01,
            "sz=300 must scale linearly 20x from sz=15 without premature clamp: em_300={em_300}"
        );

        // 9:16 Portrait frame (`276×491`) at `sz=15`: `em_px ≈ 24.18px`.
        let em_portrait_15 = text_overlay_em_px(276.0, 491.0, 15.0, 1.0);
        assert!(
            (em_portrait_15 - 24.18).abs() < 0.2,
            "9:16 sz=15 em_px={em_portrait_15}"
        );
    }

    #[test]
    fn quantize_text_raster_px_preserves_exact_product_and_bounds_atlas_buckets() {
        for &px in &[12.0, 33.46, 96.0, 104.5, 124.93, 200.0, 350.0, 669.3, 5000.0] {
            let (raster, gpu_scale) = quantize_text_raster_px(px);
            assert!(
                raster <= TEXT_RASTER_LARGE_BUCKET_PX,
                "atlas raster px {raster} exceeded cap for desired {px}"
            );
            assert!(
                (raster * gpu_scale - px).abs() < 1e-3,
                "raster({raster}) * gpu_scale({gpu_scale}) != desired({px})"
            );
        }
        assert_eq!(quantize_text_raster_px(33.46), (33.46, 1.0));
        assert_eq!(quantize_text_raster_px(124.93).0, TEXT_RASTER_MID_BUCKET_PX);
        assert_eq!(quantize_text_raster_px(669.3).0, TEXT_RASTER_LARGE_BUCKET_PX);
    }

    #[test]
    fn font_size_em_padding_and_raster_quantization_handle_non_finite_and_extreme_bounds() {
        // Non-finite & out-of-range edits clamp cleanly for both Text and Caption modes.
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(clamp_font_size_edit(bad, true), TEXT_FONT_SIZE_DEFAULT);
            assert_eq!(clamp_font_size_edit(bad, false), CAPTION_FONT_SIZE_DEFAULT);
        }
        assert_eq!(clamp_font_size_edit(-10.0, false), CAPTION_FONT_SIZE_MIN);
        assert_eq!(clamp_font_size_edit(500.0, false), CAPTION_FONT_SIZE_SLIDER_MAX);
        assert_eq!(clamp_font_size_edit(15.6, true), 16.0);
        assert_eq!(font_size_to_slider_norm(-100.0, true), 0.0);
        assert_eq!(slider_norm_to_font_size(-0.5, false), CAPTION_FONT_SIZE_MIN);
        assert_eq!(slider_norm_to_font_size(2.0, false), CAPTION_FONT_SIZE_SLIDER_MAX);

        // `text_overlay_em_px`: floor `6.0`, ceiling `20_000.0`, and >2:1 ultra-wide aspect guard.
        assert_eq!(text_overlay_em_px(0.0, 0.0, 5.0, 0.0), 6.0);
        assert_eq!(text_overlay_em_px(4000.0, 4000.0, 9999.0, 10.0), 20_000.0);
        let ultrawide = text_overlay_em_px(4000.0, 200.0, 15.0, 1.0);
        let capped_2_1 = text_overlay_em_px(400.0, 200.0, 15.0, 1.0);
        assert!((ultrawide - capped_2_1).abs() < 1e-4);

        // `text_overlay_box_padding`: bubble branch & non-bubble min/max clamps.
        assert_eq!(text_overlay_box_padding(50.0, true, 2.0), (52.0, 36.0));
        assert_eq!(text_overlay_box_padding(5.0, false, 1.0), (10.0, 8.0));
        assert_eq!(text_overlay_box_padding(1000.0, false, 1.0), (120.0, 80.0));

        // `quantize_text_raster_px`: non-finite fallback, min/max clamps, and exact tier cutoffs.
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(quantize_text_raster_px(bad), (16.0, 1.0));
        }
        assert_eq!(quantize_text_raster_px(-50.0), (4.0, 1.0));
        assert_eq!(quantize_text_raster_px(0.0), (4.0, 1.0));
        assert_eq!(quantize_text_raster_px(TEXT_RASTER_NATIVE_MAX_PX), (TEXT_RASTER_NATIVE_MAX_PX, 1.0));
        assert_eq!(quantize_text_raster_px(TEXT_RASTER_NATIVE_MAX_PX + 0.1).0, TEXT_RASTER_MID_BUCKET_PX);
        assert_eq!(quantize_text_raster_px(TEXT_RASTER_MID_MAX_PX).0, TEXT_RASTER_MID_BUCKET_PX);
        assert_eq!(quantize_text_raster_px(TEXT_RASTER_MID_MAX_PX + 0.1).0, TEXT_RASTER_LARGE_BUCKET_PX);
        let (max_raster, max_scale) = quantize_text_raster_px(100_000.0);
        assert_eq!(max_raster, TEXT_RASTER_LARGE_BUCKET_PX);
        assert!((max_raster * max_scale - 20_000.0).abs() < 1e-2);
    }
}
