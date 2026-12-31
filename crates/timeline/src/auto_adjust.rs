//! CapCut `10.1.0.4336`-compatible `Auto adjust` (`smart_color` / `VideoVHDRPipelineV4`)
//! local adaptive HDR tone-mapping, saturation, detail preservation, and FFmpeg export filter.
//!
//! Pipeline architecture (pure Rust, zero external dependencies):
//! 1. Area/bilinear downsample to `480×272` (landscape, `16×8` blocks) or `272×480`
//!    (portrait, `8×16` blocks) with simultaneous RGB->HSV conversion.
//! 2. `10×10`-per-block (`12,800` samples) 5×5 local variance & block statistics (`mean_v`,
//!    textured-midtone weight `cnt0`, high-saturation weight `cnt1`, skin-hue protection `cnt2`,
//!    and highlight protection `cnt3`).
//! 3. Per-block piecewise-linear V-curves targeting `luminance_target = 200.0` (`lum_factor = 0.92`),
//!    3×3 spatially smoothed across neighboring blocks, plus skin-protected saturation curve
//!    (`saturation = 0.10`) and analytic filmic shadow-toe + highlight-shoulder finish.
//! 4. Row-hoisted separable bilinear detail-preserving upsample (`sharpen = 0.10`) blended with
//!    source by UI `intensity` (`0..=100`), parallelized across CPU cores via `std::thread::scope`.

use std::cell::RefCell;

/// CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel` default intensity
/// (`VECreator.dll @ 0x183e93811`, `0x183e9009c`: `0.5` normalized -> `50` on `0..=100` UI scale).
pub const GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY: u8 = 50;

/// CapCut `10.2.0.4372` `Resources/po/en.po` copy for `Project > Global edits > Make colors better`.
pub const GLOBAL_AUTO_ADJUST_TITLE: &str = "Make colors better";
pub const GLOBAL_AUTO_ADJUST_HOVERTIP: &str = "Enhance colors for all clips in one click";
pub const GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED: &str = "No further improvements needed";
pub const GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY: &str = "Apply";
pub const GLOBAL_AUTO_ADJUST_TOOLTIP_REMOVE: &str = "Remove";
pub const GLOBAL_AUTO_ADJUST_MODIFIED_PREFIX: &str = "Project has been modified. ";
pub const GLOBAL_AUTO_ADJUST_MODIFIED_APPLY: &str = "Apply";
pub const GLOBAL_AUTO_ADJUST_UNDO_TITLE: &str = "Remove color adjustments?";
pub const GLOBAL_AUTO_ADJUST_UNDO_BODY: &str =
    "Color adjustments that were applied automatically will be removed.";
pub const GLOBAL_AUTO_ADJUST_UNDO_CONFIRM: &str = "Remove";
pub const GLOBAL_AUTO_ADJUST_UNDO_CANCEL: &str = "Cancel";

/// Derived CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel` state for
/// `Project > Global edits > Make colors better` (`FunctionAssistantAutoAdjustPanel.qml` &
/// `FunctionAssistantPanelGroup.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalAutoAdjustSummary {
    /// Total eligible unlocked visual clips (Video & Photo) on the active timeline.
    pub visual_clip_count: usize,
    /// Eligible visual clips with `quick_tools.auto_adjust == true`.
    pub enabled_clip_count: usize,
    /// `viewModel.disable`: true when there are no eligible visual clips.
    pub is_disabled: bool,
    /// `viewModel.checked`: true when all visual clips are enabled, or global auto-adjust was
    /// applied and at least one visual clip remains enabled (expanded card with slider).
    pub is_checked: bool,
    /// `viewModel.mix`: true when some (but not all) eligible visual clips have `auto_adjust` ON.
    pub is_mix: bool,
    /// `viewModel.modified`: true when global auto-adjust was applied and unapplied visual clips
    /// exist (`"Project has been modified. Apply"` banner).
    pub is_modified: bool,
    /// Slider intensity (`0..=100`). Rests at `50` when `intensity_is_mix` or none enabled.
    pub intensity: u8,
    /// `smartColorData.intensity.isMix`: true when enabled visual clips have differing intensities.
    pub intensity_is_mix: bool,
}

impl GlobalAutoAdjustSummary {
    /// Exact `FunctionAssistantPanelGroup.qml:155-162` checkbox tooltip string.
    #[must_use]
    pub fn checkbox_tooltip(&self) -> &'static str {
        if self.is_disabled {
            GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED
        } else if self.is_mix {
            GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        } else if self.is_checked {
            GLOBAL_AUTO_ADJUST_TOOLTIP_REMOVE
        } else {
            GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        }
    }

    /// `FunctionAssistantAutoAdjustPanel.qml:26`: `showModified: viewModel.checked && viewModel.modified`.
    #[must_use]
    pub fn show_modified(&self) -> bool {
        self.is_checked && self.is_modified
    }

    /// `FunctionAssistantAutoAdjustPanel.qml:27`: `showSettings: viewModel.checked`.
    #[must_use]
    pub fn show_settings(&self) -> bool {
        self.is_checked
    }

    /// `VECreator.dll @ 0x183e9258b..0x183e925a8`: clicking the checkbox opens the
    /// `"Remove color adjustments?"` confirmation dialog only when checked and not in mix state.
    #[must_use]
    pub fn needs_remove_confirmation(&self) -> bool {
        !self.is_disabled && !self.is_mix && self.is_checked
    }
}

const MAX_WORK_DIM: usize = 480;
const WORK_PIXELS: usize = 480 * 272;
const NUM_BLOCKS: usize = 128;
const PARALLEL_PIXEL_THRESHOLD: usize = 16_384;
const MAX_WORKERS: usize = 8;

struct VhdrScratch {
    src_rgban: Vec<[f32; 3]>,
    work_v: Vec<f32>,
    work_s: Vec<f32>,
    work_h_ch: Vec<f32>,
    work_v_out: Vec<f32>,
    nc_work: Vec<[f32; 6]>,
    curve_v: Vec<[f32; 256]>,
    curve_v_s: Vec<[f32; 256]>,
    x_spans: Vec<AreaSpanX>,
    x_blk_lut: Vec<(usize, usize, f32)>,
    x_up: Vec<UpX>,
}

impl VhdrScratch {
    fn new() -> Self {
        Self {
            src_rgban: vec![[0.0_f32; 3]; WORK_PIXELS],
            work_v: vec![0.0_f32; WORK_PIXELS],
            work_s: vec![0.0_f32; WORK_PIXELS],
            work_h_ch: vec![0.0_f32; WORK_PIXELS],
            work_v_out: vec![0.0_f32; WORK_PIXELS],
            nc_work: vec![[0.0_f32; 6]; WORK_PIXELS],
            curve_v: vec![[0.0_f32; 256]; NUM_BLOCKS],
            curve_v_s: vec![[0.0_f32; 256]; NUM_BLOCKS],
            x_spans: Vec::with_capacity(MAX_WORK_DIM),
            x_blk_lut: Vec::with_capacity(MAX_WORK_DIM),
            x_up: Vec::with_capacity(1920),
        }
    }
}

thread_local! {
    static VHDR_SCRATCH: RefCell<VhdrScratch> = RefCell::new(VhdrScratch::new());
}

const LUM_TARGET: f32 = 200.0;
const LUM_FACTOR: f32 = 0.92;
const SATURATION_STRENGTH: f32 = 0.10;
const SHARPEN_STRENGTH: f32 = 0.10;
const INV_255: f32 = 1.0 / 255.0;

#[inline(always)]
fn mirror_idx(v: i32, max_v: i32) -> usize {
    let m = if v < 0 {
        -v
    } else if v > max_v {
        2 * max_v - v
    } else {
        v
    };
    m.clamp(0, max_v) as usize
}

#[inline(always)]
fn worker_count(pixel_count: usize) -> usize {
    if pixel_count < PARALLEL_PIXEL_THRESHOLD {
        return 1;
    }
    std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, MAX_WORKERS)
}

#[inline(always)]
fn rgb_to_hsv_unit(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let vmax = r.max(g).max(b);
    let vmin = r.min(g).min(b);
    let delta = vmax - vmin;
    if delta <= 0.0 {
        return (0.0, 0.0, vmax);
    }
    let mut h_raw = if vmax == r {
        ((g - b) / delta) % 6.0
    } else if vmax == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    if h_raw < 0.0 {
        h_raw += 6.0;
    }
    let s = if vmax > 0.0 { delta / vmax } else { 0.0 };
    (h_raw, s, vmax)
}

/// Filmic shadow-toe + highlight-shoulder transfer curve matching the VHDR V4 tone response:
/// crushes `[0..15]/255` to pure black so dark night skies never wash out to grey, smoothly
/// transitions `[15..45]/255 -> [0..29]/255`, and applies a gentle midtone/highlight S-curve.
#[inline(always)]
fn vhdr_filmic_tone_1d(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    const TOE_LO: f32 = 15.0 / 255.0;
    const TOE_HI: f32 = 45.0 / 255.0;
    if x <= TOE_LO {
        0.0
    } else if x < TOE_HI {
        let t = (x - TOE_LO) * (255.0 / 30.0);
        ((11.0 + 18.0 * t) * t * INV_255).clamp(0.0, 1.0)
    } else {
        let delta = -0.17326 + x * (1.05271 + x * (-3.15906 + x * (4.13088 - 1.84739 * x)));
        (x + delta).clamp(0.0, 1.0)
    }
}

/// Blends per-channel filmic tone with toe- and ceiling-gated RMS-luminance shift so deep blacks
/// (`<= 15/255`) stay pure black, pure saturated primaries stay crisp at `255`, and midtone
/// highlights (orange, skin tones, yellow paint, foliage) keep clean hue separation matching
/// CapCut `10.1.0.4336`'s `VideoVHDRPipelineV4` 3D LUT finish.
#[inline(always)]
fn apply_vhdr_color_finish(r: f32, g: f32, b: f32) -> [f32; 3] {
    const TOE_LO: f32 = 15.0 / 255.0;
    const TOE_SPAN: f32 = 30.0 / 255.0;
    const HI_SPAN: f32 = 15.0 / 255.0;
    const BETA_MAX: f32 = 0.45;
    let rc = vhdr_filmic_tone_1d(r);
    let gc = vhdr_filmic_tone_1d(g);
    let bc = vhdr_filmic_tone_1d(b);
    let y = (0.299 * r * r + 0.587 * g * g + 0.114 * b * b).sqrt();
    let dy = vhdr_filmic_tone_1d(y) - y;
    let blend_ch = |c: f32, cc: f32| -> f32 {
        if c <= TOE_LO {
            return 0.0;
        }
        if c >= 1.0 {
            return 1.0;
        }
        let toe_w = ((c - TOE_LO) / TOE_SPAN).min(1.0);
        let hi_w = ((1.0 - c) / HI_SPAN).min(1.0);
        let w_luma = BETA_MAX * toe_w * hi_w;
        ((1.0 - w_luma) * cc + w_luma * (c + dy).clamp(0.0, 1.0)).clamp(0.0, 1.0)
    };
    [blend_ch(r, rc), blend_ch(g, gc), blend_ch(b, bc)]
}

fn build_v_curve(target_v: f32, mean_v: f32, cnt0: f32) -> [f32; 256] {
    let mut curve = [0.0_f32; 256];
    let levels = 255.0_f32;
    let eps = 1e-8_f32;
    let (x0, y0) = if (mean_v - target_v).abs() < 0.001 {
        (128.0_f32, 128.0_f32)
    } else if target_v > mean_v {
        let m = f64::from(mean_v).max(1e-8) as f32;
        let t = f64::from(target_v).min(f64::from(levels - eps)) as f32;
        let x0 = (levels - m) * 0.3 + m;
        let log256 = (256.0_f64).ln();
        let gamma =
            ((f64::from(t + 1.0).ln() - log256) / (f64::from(m + 1.0).ln() - log256)) as f32;
        let y0 = (x0 / levels).powf(gamma) * levels;
        (x0, y0)
    } else {
        let m = f64::from(mean_v).min(f64::from(levels - eps)) as f32;
        let t = f64::from(target_v).max(1e-8) as f32;
        let x0 = (m - 0.3 * m) * cnt0;
        let log256 = (256.0_f64).ln();
        let gamma = ((f64::from(levels - t + 1.0).ln() - log256)
            / (f64::from(levels - m + 1.0).ln() - log256)) as f32;
        let y0 = levels - ((levels - x0) / levels).powf(gamma) * levels;
        (x0, y0)
    };
    let slope_lo = y0 / (x0 + eps);
    let slope_hi = (levels - y0) / (levels - x0 + eps);
    for (i, slot) in curve.iter_mut().enumerate() {
        let xf = i as f32;
        *slot = if xf < x0 {
            slope_lo * (xf + eps)
        } else {
            slope_hi * (xf - x0 + eps) + y0
        };
    }
    curve
}

#[derive(Clone, Copy)]
struct AreaSpanX {
    sx0: usize,
    sx1: usize,
    ax0: f32,
    ax1: f32,
    inv_span_x: f32,
}

#[derive(Clone, Copy)]
struct UpX {
    ix0: u16,
    ix1: u16,
    fx: f32,
    bx: u8,
}

#[allow(clippy::too_many_arguments)]
fn downsample_area_band(
    src_rgba: &[u8],
    w: usize,
    h: usize,
    work_w: usize,
    scale_y: f32,
    y_start: usize,
    x_spans: &[AreaSpanX],
    out_rgban: &mut [[f32; 3]],
    out_v: &mut [f32],
    out_s: &mut [f32],
    out_h: &mut [f32],
) {
    let rows = out_v.len() / work_w;
    let h_max = (h as i32) - 1;
    let h_f = h as f32;
    let row_stride = w * 4;

    for local_y in 0..rows {
        let y = y_start + local_y;
        let yf0 = y as f32 * scale_y;
        let yf1 = (y + 1) as f32 * scale_y;
        let sy0 = (yf0 as i32).clamp(0, h_max) as usize;
        let sy1 = (yf1 as i32).clamp(0, h_max) as usize;
        let ay0 = 1.0 + sy0 as f32 - yf0;
        let ay1 = (yf1 - sy1 as f32).min(1.0);
        let inv_span_y = INV_255 / scale_y.min(h_f - yf0);

        let row_out = local_y * work_w;
        for (x, span) in x_spans.iter().enumerate() {
            let mut sr = 0.0_f32;
            let mut sg = 0.0_f32;
            let mut sb = 0.0_f32;
            for yy in sy0..=sy1 {
                let ay = if yy == sy0 {
                    ay0
                } else if yy == sy1 {
                    ay1
                } else {
                    1.0
                };
                let src_row = &src_rgba[yy * row_stride..(yy + 1) * row_stride];
                let p0 = span.sx0 * 4;
                let mut rr = f32::from(src_row[p0]) * span.ax0;
                let mut gg = f32::from(src_row[p0 + 1]) * span.ax0;
                let mut bb = f32::from(src_row[p0 + 2]) * span.ax0;
                if span.sx1 > span.sx0 {
                    if span.sx1 > span.sx0 + 1 {
                        let mid = &src_row[(span.sx0 + 1) * 4..span.sx1 * 4];
                        for px in mid.chunks_exact(4) {
                            rr += f32::from(px[0]);
                            gg += f32::from(px[1]);
                            bb += f32::from(px[2]);
                        }
                    }
                    let p1 = span.sx1 * 4;
                    rr += f32::from(src_row[p1]) * span.ax1;
                    gg += f32::from(src_row[p1 + 1]) * span.ax1;
                    bb += f32::from(src_row[p1 + 2]) * span.ax1;
                }
                sr += rr * ay;
                sg += gg * ay;
                sb += bb * ay;
            }
            let k = span.inv_span_x * inv_span_y;
            let r = (sr * k).clamp(0.0, 1.0);
            let g = (sg * k).clamp(0.0, 1.0);
            let b = (sb * k).clamp(0.0, 1.0);
            let idx = row_out + x;
            out_rgban[idx] = [r, g, b];
            let (hh, ss, vmax) = rgb_to_hsv_unit(r, g, b);
            out_v[idx] = vmax;
            out_s[idx] = ss;
            out_h[idx] = hh;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn upsample_blend_band(
    src_band: &[u8],
    dst_band: &mut [u8],
    w: usize,
    y_start: usize,
    work_w: usize,
    work_h: usize,
    blk_x: usize,
    blk_y: usize,
    blk_h: usize,
    inv_sy: f32,
    nc_work: &[[f32; 6]],
    enh_ratio: &[f32; 128],
    x_up: &[UpX],
    intensity: u8,
) {
    let row_stride = w * 4;
    let rows = dst_band.len() / row_stride;
    let max_wy = (work_h - 1) as f32;
    let max_wy_i = (work_h as i32) - 1;
    let k_ui = f32::from(intensity.min(100)) * 0.01;
    let inv_k_ui = 1.0 - k_ui;
    let full_strength = intensity >= 100;

    let mut row_interp = [[0.0_f32; 6]; MAX_WORK_DIM];
    let mut ratio_row = [1.0_f32; 16];

    for (local_y, (src_row, dst_row)) in src_band
        .chunks_exact(row_stride)
        .zip(dst_band.chunks_exact_mut(row_stride))
        .enumerate()
        .take(rows)
    {
        let y = y_start + local_y;
        let cy = ((y as f32 + 0.5) * inv_sy).clamp(0.0, max_wy);
        let v = cy - 0.5;
        let y0 = v.floor() as i32;
        let fy = v - y0 as f32;
        let iy0 = y0.clamp(0, max_wy_i) as usize;
        let iy1 = (y0 + 1).clamp(0, max_wy_i) as usize;
        let r0 = &nc_work[iy0 * work_w..(iy0 + 1) * work_w];
        let r1 = &nc_work[iy1 * work_w..(iy1 + 1) * work_w];
        for ((dst, a), b) in row_interp[..work_w]
            .iter_mut()
            .zip(r0.iter())
            .zip(r1.iter())
        {
            dst[0] = a[0] + (b[0] - a[0]) * fy;
            dst[1] = a[1] + (b[1] - a[1]) * fy;
            dst[2] = a[2] + (b[2] - a[2]) * fy;
            dst[3] = a[3] + (b[3] - a[3]) * fy;
            dst[4] = a[4] + (b[4] - a[4]) * fy;
            dst[5] = a[5] + (b[5] - a[5]) * fy;
        }

        let by = (((y as f32 * inv_sy) as usize) / blk_h).min(blk_y - 1);
        ratio_row[..blk_x].copy_from_slice(&enh_ratio[by * blk_x..(by + 1) * blk_x]);

        if full_strength {
            for ((spx, dpx), up) in src_row
                .chunks_exact(4)
                .zip(dst_row.chunks_exact_mut(4))
                .zip(x_up.iter())
            {
                let a = row_interp[usize::from(up.ix0)];
                let b = row_interp[usize::from(up.ix1)];
                let fx = up.fx;
                let ratio = ratio_row[usize::from(up.bx) & 15];
                let nr = a[0] + (b[0] - a[0]) * fx;
                let ng = a[1] + (b[1] - a[1]) * fx;
                let nb = a[2] + (b[2] - a[2]) * fx;
                let cr = a[3] + (b[3] - a[3]) * fx;
                let cg = a[4] + (b[4] - a[4]) * fx;
                let cb = a[5] + (b[5] - a[5]) * fx;
                dpx[0] = ((f32::from(spx[0]) - nr) * ratio + cr + 0.5).clamp(0.0, 255.0) as u8;
                dpx[1] = ((f32::from(spx[1]) - ng) * ratio + cg + 0.5).clamp(0.0, 255.0) as u8;
                dpx[2] = ((f32::from(spx[2]) - nb) * ratio + cb + 0.5).clamp(0.0, 255.0) as u8;
                dpx[3] = spx[3];
            }
        } else {
            for ((spx, dpx), up) in src_row
                .chunks_exact(4)
                .zip(dst_row.chunks_exact_mut(4))
                .zip(x_up.iter())
            {
                let a = row_interp[usize::from(up.ix0)];
                let b = row_interp[usize::from(up.ix1)];
                let fx = up.fx;
                let ratio = ratio_row[usize::from(up.bx) & 15];
                let pr = f32::from(spx[0]);
                let pg = f32::from(spx[1]);
                let pb = f32::from(spx[2]);
                let nr = a[0] + (b[0] - a[0]) * fx;
                let ng = a[1] + (b[1] - a[1]) * fx;
                let nb = a[2] + (b[2] - a[2]) * fx;
                let cr = a[3] + (b[3] - a[3]) * fx;
                let cg = a[4] + (b[4] - a[4]) * fx;
                let cb = a[5] + (b[5] - a[5]) * fx;
                let dr = ((pr - nr) * ratio + cr).clamp(0.0, 255.0);
                let dg = ((pg - ng) * ratio + cg).clamp(0.0, 255.0);
                let db = ((pb - nb) * ratio + cb).clamp(0.0, 255.0);
                dpx[0] = (pr * inv_k_ui + dr * k_ui + 0.5).clamp(0.0, 255.0) as u8;
                dpx[1] = (pg * inv_k_ui + dg * k_ui + 0.5).clamp(0.0, 255.0) as u8;
                dpx[2] = (pb * inv_k_ui + db * k_ui + 0.5).clamp(0.0, 255.0) as u8;
                dpx[3] = spx[3];
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_work_curves_band(
    work_w: usize,
    blk_x: usize,
    blk_y: usize,
    inv_bh: f32,
    y_start: usize,
    x_blk_lut: &[(usize, usize, f32)],
    curve_v_s: &[[f32; 256]],
    sat_gains: &[f32; NUM_BLOCKS],
    src_rgban_band: &[[f32; 3]],
    work_v_band: &[f32],
    work_s_band: &[f32],
    work_h_band: &[f32],
    work_v_out_band: &mut [f32],
    nc_work_band: &mut [[f32; 6]],
) {
    let rows = work_v_band.len() / work_w;
    let blk_y_max = (blk_y as i32) - 1;
    for local_y in 0..rows {
        let y = y_start + local_y;
        let bjf = y as f32 * inv_bh - 0.5;
        let bj = bjf.floor() as i32;
        let ay = bjf - bj as f32;
        let it = bj.clamp(0, blk_y_max) as usize;
        let ib = (bj + 1).clamp(0, blk_y_max) as usize;
        let it_row = it * blk_x;
        let ib_row = ib * blk_x;
        let row = local_y * work_w;
        let ay0 = 1.0 - ay;
        for (x, &(il, ir, ax)) in x_blk_lut.iter().enumerate() {
            let idx = row + x;
            let ax0 = 1.0 - ax;
            let w00 = ay0 * ax0;
            let w01 = ay0 * ax;
            let w10 = ay * ax0;
            let w11 = ay * ax;
            let b00 = it_row + il;
            let b01 = it_row + ir;
            let b10 = ib_row + il;
            let b11 = ib_row + ir;

            let vi = ((work_v_band[idx] * 255.0) as i32).clamp(0, 255) as usize;
            let v_out = (curve_v_s[b00][vi] * w00
                + curve_v_s[b01][vi] * w01
                + curve_v_s[b10][vi] * w10
                + curve_v_s[b11][vi] * w11)
                .clamp(0.0, 1.0);
            work_v_out_band[idx] = v_out;

            let s_in = work_s_band[idx];
            let s_gain = sat_gains[b00] * w00
                + sat_gains[b01] * w01
                + sat_gains[b10] * w10
                + sat_gains[b11] * w11;
            let s_out = (s_in + s_gain * s_in.min(1.0 - s_in)).clamp(0.0, 1.0);

            let hh = work_h_band[idx];
            let c = v_out * s_out;
            let m = v_out - c;
            let (rr, gg, bb) = if hh < 1.0 {
                (c, c * hh, 0.0)
            } else if hh < 2.0 {
                (c * (2.0 - hh), c, 0.0)
            } else if hh < 3.0 {
                (0.0, c, c * (hh - 2.0))
            } else if hh < 4.0 {
                (0.0, c * (4.0 - hh), c)
            } else if hh < 5.0 {
                (c * (hh - 4.0), 0.0, c)
            } else {
                (c, 0.0, c * (6.0 - hh).max(0.0))
            };
            let fin = apply_vhdr_color_finish(
                (rr + m).clamp(0.0, 1.0),
                (gg + m).clamp(0.0, 1.0),
                (bb + m).clamp(0.0, 1.0),
            );
            let n_orig = src_rgban_band[idx];
            nc_work_band[idx] = [
                n_orig[0] * 255.0,
                n_orig[1] * 255.0,
                n_orig[2] * 255.0,
                fin[0] * 255.0,
                fin[1] * 255.0,
                fin[2] * 255.0,
            ];
        }
    }
}

/// Applies CapCut `10.1.0.4336` `Auto adjust` (`smart_color` / `VideoVHDRPipelineV4`) to an
/// unmultiplied RGBA frame (`width × height`) scaled by `intensity` (`0..=100`, default `80`).
/// `intensity == 0` is a bit-identical passthrough.
pub fn apply_auto_adjust_rgba_frame(
    src_rgba: &[u8],
    width: usize,
    height: usize,
    intensity: u8,
    out_rgba: &mut [u8],
) {
    VHDR_SCRATCH.with(|cell| {
        if let Ok(mut scratch) = cell.try_borrow_mut() {
            apply_auto_adjust_rgba_frame_with_scratch(
                src_rgba,
                width,
                height,
                intensity,
                out_rgba,
                &mut scratch,
            );
        } else {
            let mut fallback = VhdrScratch::new();
            apply_auto_adjust_rgba_frame_with_scratch(
                src_rgba,
                width,
                height,
                intensity,
                out_rgba,
                &mut fallback,
            );
        }
    });
}

fn apply_auto_adjust_rgba_frame_with_scratch(
    src_rgba: &[u8],
    width: usize,
    height: usize,
    intensity: u8,
    out_rgba: &mut [u8],
    scratch: &mut VhdrScratch,
) {
    if width == 0 || height == 0 {
        return;
    }
    let row_stride = match width.checked_mul(4) {
        Some(s) if s > 0 => s,
        _ => return,
    };
    let avail_bytes = src_rgba.len().min(out_rgba.len());
    let h = height.min(avail_bytes / row_stride);
    if h == 0 {
        return;
    }
    let frame_bytes = h * row_stride;
    if intensity == 0 {
        out_rgba[..frame_bytes].copy_from_slice(&src_rgba[..frame_bytes]);
        return;
    }

    let w = width;
    let src_frame = &src_rgba[..frame_bytes];
    let dst_frame = &mut out_rgba[..frame_bytes];

    let (work_w, work_h, blk_x, blk_y) = if w > h {
        (480usize, 272usize, 16usize, 8usize)
    } else {
        (272usize, 480usize, 8usize, 16usize)
    };
    let blk_w = work_w / blk_x;
    let blk_h = work_h / blk_y;
    let n_blk = blk_x * blk_y;

    let scale_x = w as f32 / work_w as f32;
    let scale_y = h as f32 / work_h as f32;
    let is_area = w > work_w && h > work_h;
    let workers = worker_count(w.saturating_mul(h));

    // Step 1-1: Downsample to working resolution + RGB->HSV conversion.
    let src_rgban = &mut scratch.src_rgban;
    let work_v = &mut scratch.work_v;
    let work_s = &mut scratch.work_s;
    let work_h_ch = &mut scratch.work_h_ch;

    if is_area {
        let w_max = (w as i32) - 1;
        let w_f = w as f32;
        scratch.x_spans.clear();
        for x in 0..work_w {
            let xf0 = x as f32 * scale_x;
            let xf1 = (x + 1) as f32 * scale_x;
            let sx0 = (xf0 as i32).clamp(0, w_max) as usize;
            let sx1 = (xf1 as i32).clamp(0, w_max) as usize;
            let ax0 = 1.0 + sx0 as f32 - xf0;
            let ax1 = (xf1 - sx1 as f32).min(1.0);
            let inv_span_x = 1.0 / scale_x.min(w_f - xf0);
            scratch.x_spans.push(AreaSpanX {
                sx0,
                sx1,
                ax0,
                ax1,
                inv_span_x,
            });
        }
        let x_spans = &scratch.x_spans;
        if workers <= 1 {
            downsample_area_band(
                src_frame,
                w,
                h,
                work_w,
                scale_y,
                0,
                x_spans,
                src_rgban,
                work_v,
                work_s,
                work_h_ch,
            );
        } else {
            let chunk_rows = work_h.div_ceil(workers);
            let chunk_elems = chunk_rows * work_w;
            std::thread::scope(|scope| {
                for (t_idx, (((rgban_c, v_c), s_c), h_c)) in src_rgban
                    .chunks_mut(chunk_elems)
                    .zip(work_v.chunks_mut(chunk_elems))
                    .zip(work_s.chunks_mut(chunk_elems))
                    .zip(work_h_ch.chunks_mut(chunk_elems))
                    .enumerate()
                {
                    let y_start = t_idx * chunk_rows;
                    scope.spawn(move || {
                        downsample_area_band(
                            src_frame,
                            w,
                            h,
                            work_w,
                            scale_y,
                            y_start,
                            x_spans,
                            rgban_c,
                            v_c,
                            s_c,
                            h_c,
                        );
                    });
                }
            });
        }
    } else {
        let w_max = (w as i32) - 1;
        let h_max = (h as i32) - 1;
        for y in 0..work_h {
            let sy = (((y as f32 + 0.5) * scale_y) as i32).clamp(0, h_max) as usize;
            let row_in = sy * row_stride;
            let row_out = y * work_w;
            for x in 0..work_w {
                let sx = (((x as f32 + 0.5) * scale_x) as i32).clamp(0, w_max) as usize;
                let p = row_in + sx * 4;
                let r = f32::from(src_frame[p]) * INV_255;
                let g = f32::from(src_frame[p + 1]) * INV_255;
                let b = f32::from(src_frame[p + 2]) * INV_255;
                let idx = row_out + x;
                src_rgban[idx] = [r, g, b];
                let (hh, ss, vmax) = rgb_to_hsv_unit(r, g, b);
                work_v[idx] = vmax;
                work_s[idx] = ss;
                work_h_ch[idx] = hh;
            }
        }
    }

    // Step 1-2: 10×10 samples per block (always 12,800 pixels across 128 blocks).
    let small_w = blk_x * 10;
    let small_h = blk_y * 10;
    let s_sx = work_w as f32 / small_w as f32;
    let s_sy = work_h as f32 / small_h as f32;
    let mut small_v = [0.0_f32; 12_800];
    let mut small_s = [0.0_f32; 12_800];
    let mut small_h_ch = [0.0_f32; 12_800];
    let ww_max = (work_w as i32) - 1;
    let wh_max = (work_h as i32) - 1;
    for y in 0..small_h {
        let sy = ((y as f32 * s_sy) as i32).clamp(0, wh_max) as usize;
        let srow = sy * work_w;
        let drow = y * small_w;
        for x in 0..small_w {
            let sx = ((x as f32 * s_sx) as i32).clamp(0, ww_max) as usize;
            let si = srow + sx;
            let di = drow + x;
            small_v[di] = work_v[si] * 255.0;
            small_s[di] = work_s[si] * 255.0;
            small_h_ch[di] = work_h_ch[si];
        }
    }

    // Step 2-1 & 2-2: 5×5 local variance & per-block statistics.
    let mut mean_v = [0.0_f32; NUM_BLOCKS];
    let mut cnt0 = [0.0_f32; NUM_BLOCKS];
    let mut cnt1 = [0.0_f32; NUM_BLOCKS];
    let mut cnt2 = [0.0_f32; NUM_BLOCKS];
    let mut cnt3 = [0.0_f32; NUM_BLOCKS];
    let smax_x = (small_w as i32) - 1;
    let smax_y = (small_h as i32) - 1;
    for y in 0..small_h {
        let by = y / 10;
        let y_rows = [
            mirror_idx(y as i32 - 2, smax_y) * small_w,
            mirror_idx(y as i32 - 1, smax_y) * small_w,
            y * small_w,
            mirror_idx(y as i32 + 1, smax_y) * small_w,
            mirror_idx(y as i32 + 2, smax_y) * small_w,
        ];
        for x in 0..small_w {
            let bx = x / 10;
            let blk = by * blk_x + bx;
            let x_cols = [
                mirror_idx(x as i32 - 2, smax_x),
                mirror_idx(x as i32 - 1, smax_x),
                x,
                mirror_idx(x as i32 + 1, smax_x),
                mirror_idx(x as i32 + 2, smax_x),
            ];
            let mut sum25 = 0.0_f32;
            for &rr in &y_rows {
                for &cc in &x_cols {
                    sum25 += small_v[rr + cc];
                }
            }
            let di = y_rows[2] + x;
            let v = small_v[di];
            let s = small_s[di];
            let hh = small_h_ch[di];
            mean_v[blk] += v;
            let diff = (v - sum25 * 0.04).abs();
            if diff <= 0.1176 * 255.0 && (v > 0.392 * 255.0 || diff > 0.008 * 255.0) {
                cnt0[blk] += 1.0;
            }
            if s > 0.7 * 255.0 {
                cnt1[blk] += 1.0;
            }
            if hh < 0.5 && s > 0.059 * 255.0 && s < 0.588 * 255.0 {
                cnt2[blk] += 1.0;
            }
            if v > 0.8 * 255.0 {
                cnt3[blk] += 1.0;
            }
        }
    }
    for b in 0..n_blk {
        mean_v[b] *= 0.01;
        cnt0[b] *= 0.01;
        cnt1[b] *= 0.01;
        cnt2[b] *= 0.01;
        cnt3[b] *= 0.01;
    }

    // Step 2-4: Per-block adaptive V-curves (DX11 16-bit texture target = 200, factor = 0.92).
    let curve_v = &mut scratch.curve_v;
    for b in 0..n_blk {
        let mv = mean_v[b];
        let c0 = cnt0[b];
        let boost = if f64::from(mv) < 0.4 * 256.0 {
            (1.0 + 0.2 * (1.0 - f64::from(mv) / (0.4 * 256.0))) as f32
        } else {
            1.2_f32
        };
        let w_blk = (boost * c0).min(1.0);
        let mut tv = mv + (LUM_TARGET - mv) * LUM_FACTOR * w_blk;
        if tv > mv {
            let c3 = cnt3[b].min(1.0);
            tv = (1.0 - c3) * tv + c3 * mv;
        }
        if tv < mv {
            let c1 = cnt1[b].min(1.0);
            tv = (1.0 - c1) * tv + c1 * mv;
        }
        curve_v[b] = build_v_curve(tv, mv, c0);
    }

    // 3×3 clamped spatial smoothing of per-block V-curves + skin-protected saturation gains.
    let curve_v_s = &mut scratch.curve_v_s;
    let mut sat_gains = [0.0_f32; NUM_BLOCKS];
    for by in 0..blk_y {
        let yt = by.saturating_sub(1);
        let yb = (by + 1).min(blk_y - 1);
        for bx in 0..blk_x {
            let xl = bx.saturating_sub(1);
            let xr = (bx + 1).min(blk_x - 1);
            let b = by * blk_x + bx;
            let wc = 2.0 * cnt2[b] + 10.0 * cnt3[b];
            let inv_d = INV_255 / (wc + 8.0);
            let n0 = yt * blk_x + xl;
            let n1 = yt * blk_x + bx;
            let n2 = yt * blk_x + xr;
            let n3 = by * blk_x + xl;
            let n4 = by * blk_x + xr;
            let n5 = yb * blk_x + xl;
            let n6 = yb * blk_x + bx;
            let n7 = yb * blk_x + xr;
            for i in 0..256 {
                let sum = wc * curve_v[b][i]
                    + curve_v[n0][i]
                    + curve_v[n1][i]
                    + curve_v[n2][i]
                    + curve_v[n3][i]
                    + curve_v[n4][i]
                    + curve_v[n5][i]
                    + curve_v[n6][i]
                    + curve_v[n7][i];
                curve_v_s[b][i] = sum * inv_d;
            }
            let skin = (cnt2[b] * 8.0).min(1.0);
            sat_gains[b] = SATURATION_STRENGTH * (1.0 - skin);
        }
    }

    // Step 3 + 4-1/4-3 fused pass over working grid (`480×272` or `272×480`), parallelized across cores.
    let inv_bw = 1.0 / blk_w as f32;
    let inv_bh = 1.0 / blk_h as f32;
    scratch.x_blk_lut.clear();
    for x in 0..work_w {
        let bif = x as f32 * inv_bw - 0.5;
        let bi = bif.floor() as i32;
        let ax = bif - bi as f32;
        let il = bi.clamp(0, (blk_x as i32) - 1) as usize;
        let ir = (bi + 1).clamp(0, (blk_x as i32) - 1) as usize;
        scratch.x_blk_lut.push((il, ir, ax));
    }
    let work_v_out = &mut scratch.work_v_out;
    let nc_work = &mut scratch.nc_work;
    let x_blk_lut = &scratch.x_blk_lut;
    let curve_v_s_ref: &[[f32; 256]] = curve_v_s;
    let src_rgban_ref: &[[f32; 3]] = src_rgban;
    let work_v_ref: &[f32] = work_v;
    let work_s_ref: &[f32] = work_s;
    let work_h_ref: &[f32] = work_h_ch;

    if workers <= 1 {
        apply_work_curves_band(
            work_w,
            blk_x,
            blk_y,
            inv_bh,
            0,
            x_blk_lut,
            curve_v_s_ref,
            &sat_gains,
            src_rgban_ref,
            work_v_ref,
            work_s_ref,
            work_h_ref,
            work_v_out,
            nc_work,
        );
    } else {
        let chunk_rows = work_h.div_ceil(workers);
        let chunk_elems = chunk_rows * work_w;
        let sat_ref = &sat_gains;
        std::thread::scope(|scope| {
            for (t_idx, (((((rgban_b, v_b), s_b), h_b), vout_b), nc_b)) in src_rgban_ref
                .chunks(chunk_elems)
                .zip(work_v_ref.chunks(chunk_elems))
                .zip(work_s_ref.chunks(chunk_elems))
                .zip(work_h_ref.chunks(chunk_elems))
                .zip(work_v_out.chunks_mut(chunk_elems))
                .zip(nc_work.chunks_mut(chunk_elems))
                .enumerate()
            {
                let y_start = t_idx * chunk_rows;
                scope.spawn(move || {
                    apply_work_curves_band(
                        work_w,
                        blk_x,
                        blk_y,
                        inv_bh,
                        y_start,
                        x_blk_lut,
                        curve_v_s_ref,
                        sat_ref,
                        rgban_b,
                        v_b,
                        s_b,
                        h_b,
                        vout_b,
                        nc_b,
                    );
                });
            }
        });
    }

    // Step 3-5: Per-block detail enhancement gain ratio.
    let step_x = blk_w as f32 / 10.0;
    let step_y = blk_h as f32 / 10.0;
    let mut enh_ratio = [1.0_f32; NUM_BLOCKS];
    for by in 0..blk_y {
        for bx in 0..blk_x {
            let mut sum = 0.0_f32;
            for sy in 0..10 {
                let py = (((by * 10 + sy) as f32 * step_y) as usize).min(work_h - 1);
                let prow = py * work_w;
                for sx in 0..10 {
                    let px = (((bx * 10 + sx) as f32 * step_x) as usize).min(work_w - 1);
                    sum += work_v_out[prow + px] * 255.0;
                }
            }
            let b = by * blk_x + bx;
            enh_ratio[b] = (sum * 0.01 / mean_v[b].max(1e-5) + SHARPEN_STRENGTH).clamp(1.0, 4.0);
        }
    }

    // Step 4-4: Parallel row-hoisted separable bilinear detail-preserving upsample + UI blend.
    let inv_sx = 1.0 / scale_x;
    let inv_sy = 1.0 / scale_y;
    let max_wx = (work_w - 1) as f32;
    let max_wx_i = (work_w as i32) - 1;

    scratch.x_up.clear();
    for x in 0..w {
        let cx = ((x as f32 + 0.5) * inv_sx).clamp(0.0, max_wx);
        let u = cx - 0.5;
        let x0 = u.floor() as i32;
        let fx = u - x0 as f32;
        let ix0 = x0.clamp(0, max_wx_i) as u16;
        let ix1 = (x0 + 1).clamp(0, max_wx_i) as u16;
        let bx = ((((x as f32 * inv_sx) as usize) / blk_w).min(blk_x - 1)) as u8;
        scratch.x_up.push(UpX { ix0, ix1, fx, bx });
    }
    let x_up = &scratch.x_up;

    if workers <= 1 {
        upsample_blend_band(
            src_frame,
            dst_frame,
            w,
            0,
            work_w,
            work_h,
            blk_x,
            blk_y,
            blk_h,
            inv_sy,
            nc_work,
            &enh_ratio,
            x_up,
            intensity,
        );
    } else {
        let chunk_rows = h.div_ceil(workers);
        let chunk_bytes = chunk_rows * row_stride;
        let nc_ref: &[[f32; 6]] = nc_work;
        let ratio_ref = &enh_ratio;
        std::thread::scope(|scope| {
            for (t_idx, (src_band, dst_band)) in src_frame
                .chunks(chunk_bytes)
                .zip(dst_frame.chunks_mut(chunk_bytes))
                .enumerate()
            {
                let y_start = t_idx * chunk_rows;
                scope.spawn(move || {
                    upsample_blend_band(
                        src_band,
                        dst_band,
                        w,
                        y_start,
                        work_w,
                        work_h,
                        blk_x,
                        blk_y,
                        blk_h,
                        inv_sy,
                        nc_ref,
                        ratio_ref,
                        x_up,
                        intensity,
                    );
                });
            }
        });
    }
}

/// Builds the matching FFmpeg filter chain for `Auto adjust` export:
/// preserves deep blacks via a shadow-toe curve (never lifts night skies to grey), lifts
/// midtones smoothly with highlight shoulder protection, boosts saturation (`+10%` at `100`),
/// and applies subtle luma detail sharpening matching `VideoVHDRPipelineV4`.
#[must_use]
pub fn build_auto_adjust_ffmpeg_filter(intensity: u8) -> Option<String> {
    if intensity == 0 {
        return None;
    }
    let s = f32::from(intensity.min(100)) * 0.01;
    let y1 = 0.060 * (1.0 - s);
    let y2 = 0.140 + (0.095 - 0.140) * s;
    let y3 = 0.350 + (0.435 - 0.350) * s;
    let y4 = 0.650 + (0.745 - 0.650) * s;
    let y5 = 0.880 + (0.930 - 0.880) * s;
    let sat = 1.0 + SATURATION_STRENGTH * s;
    let sharp = 0.18 * s;
    Some(format!(
        "curves=all='0/0 0.06/{y1:.3} 0.14/{y2:.3} 0.35/{y3:.3} 0.65/{y4:.3} 0.88/{y5:.3} 1/1',eq=saturation={sat:.3},unsharp=5:5:{sharp:.3}:5:5:0.0"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_synthetic_night_road_frame(w: usize, h: usize) -> Vec<u8> {
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 4;
                let (r, g, b) = if y < h / 3 {
                    // Pitch-dark smooth night sky
                    (14u8, 21u8, 20u8)
                } else if x > (w * 3) / 4 {
                    // Pitch-dark right hillside
                    (6u8, 6u8, 6u8)
                } else if (x as i32 - (w / 4) as i32).abs() <= 3 {
                    // Bright yellow painted road line
                    (196u8, 206u8, 92u8)
                } else {
                    // Textured concrete road surface (local variance triggers VHDR midtone lift)
                    let tex = (((x * 13 + y * 29) % 17) as i16) - 8;
                    let base_r = (92i16 + tex).clamp(0, 255) as u8;
                    let base_g = (101i16 + tex).clamp(0, 255) as u8;
                    let base_b = (111i16 + tex).clamp(0, 255) as u8;
                    (base_r, base_g, base_b)
                };
                rgba[p] = r;
                rgba[p + 1] = g;
                rgba[p + 2] = b;
                rgba[p + 3] = 255;
            }
        }
        rgba
    }

    #[test]
    fn capcut_10_1_auto_adjust_vhdr_crushes_night_sky_and_lifts_textured_road() {
        let (w, h) = (160usize, 288usize);
        let src = make_synthetic_night_road_frame(w, h);
        let mut out100 = vec![0u8; src.len()];
        apply_auto_adjust_rgba_frame(&src, w, h, 100, &mut out100);

        // Smooth dark night sky must be crushed deeper black, NEVER lifted to grey.
        let sky_p = (24 * w + 80) * 4;
        assert!(
            out100[sky_p] <= 5 && out100[sky_p + 1] <= 10 && out100[sky_p + 2] <= 10,
            "night sky should stay deep black, got ({}, {}, {})",
            out100[sky_p],
            out100[sky_p + 1],
            out100[sky_p + 2]
        );

        // Dark hillside `(6,6,6)` must crush to pure black `(0,0,0)`.
        let hill_p = (200 * w + 145) * 4;
        assert_eq!(&out100[hill_p..hill_p + 3], &[0, 0, 0]);

        // Textured road midtones must lift crisply while preserving cool concrete hue order.
        let road_p = (200 * w + 80) * 4;
        let src_luma = u32::from(src[road_p]) + u32::from(src[road_p + 1]) + u32::from(src[road_p + 2]);
        let out_luma =
            u32::from(out100[road_p]) + u32::from(out100[road_p + 1]) + u32::from(out100[road_p + 2]);
        assert!(
            out_luma > src_luma + 50,
            "textured road should lift strongly: src={src_luma} out={out_luma}"
        );
        assert!(out100[road_p + 2] >= out100[road_p + 1] && out100[road_p + 1] >= out100[road_p]);

        // Yellow road stripe stays vivid and bright.
        let yellow_p = (200 * w + w / 4) * 4;
        assert!(out100[yellow_p] >= 185 && out100[yellow_p + 1] >= 195 && out100[yellow_p + 2] <= 125);
    }

    #[test]
    fn capcut_10_1_auto_adjust_intensity_blend_alpha_and_ffmpeg_filter() {
        assert_eq!(crate::clip::AUTO_ADJUST_DEFAULT_INTENSITY, 80);
        assert_eq!(
            crate::clip::ClipQuickTools::default().auto_adjust_intensity,
            80
        );
        assert!(build_auto_adjust_ffmpeg_filter(0).is_none());

        let f80 = build_auto_adjust_ffmpeg_filter(80).expect("filter active at 80");
        assert!(f80.contains("curves=all='0/0"));
        assert!(f80.contains("eq=saturation=1.080"));
        assert!(f80.contains("unsharp=5:5:0.144:5:5:0.0"));
        assert!(!f80.contains("brightness="), "must not apply global brightness lift");

        let f100 = build_auto_adjust_ffmpeg_filter(100).expect("filter active at 100");
        assert!(f100.contains("0.06/0.000"), "full intensity must crush [0..15] toe");
        assert!(f100.contains("eq=saturation=1.100"));

        let (w, h) = (64usize, 64usize);
        let mut src = make_synthetic_night_road_frame(w, h);
        for (i, px) in src.chunks_exact_mut(4).enumerate() {
            px[3] = ((i * 7) % 256) as u8;
        }
        let mut out0 = vec![0u8; src.len()];
        let mut out50 = vec![0u8; src.len()];
        let mut out100 = vec![0u8; src.len()];
        apply_auto_adjust_rgba_frame(&src, w, h, 0, &mut out0);
        apply_auto_adjust_rgba_frame(&src, w, h, 50, &mut out50);
        apply_auto_adjust_rgba_frame(&src, w, h, 100, &mut out100);

        assert_eq!(out0, src, "intensity=0 must be bit-identical passthrough");
        for i in 0..(w * h) {
            let p = i * 4;
            assert_eq!(out50[p + 3], src[p + 3], "alpha strictly preserved at 50");
            assert_eq!(out100[p + 3], src[p + 3], "alpha strictly preserved at 100");
            for ch in 0..3 {
                let mid = (i32::from(src[p + ch]) + i32::from(out100[p + ch]) + 1) / 2;
                let diff = (i32::from(out50[p + ch]) - mid).abs();
                assert!(
                    diff <= 1,
                    "intensity=50 must match linear midpoint between 0 and 100 (diff={diff})"
                );
            }
        }
    }

    #[test]
    fn capcut_10_1_auto_adjust_handles_landscape_parallel_and_edge_sizes() {
        // Large landscape frame exercises `is_area` + multi-threaded `std::thread::scope` bands.
        let (lw, lh) = (640usize, 360usize);
        let src_l = make_synthetic_night_road_frame(lw, lh);
        let mut out_l = vec![0u8; src_l.len()];
        apply_auto_adjust_rgba_frame(&src_l, lw, lh, 100, &mut out_l);
        assert_eq!(out_l[(10 * lw + 10) * 4 + 3], 255);
        assert!(out_l[(20 * lw + 320) * 4] <= 5, "landscape night sky stays black");

        // Edge sizes: 0x0, 1x1, 4x4 must never panic.
        let mut empty_out = [];
        apply_auto_adjust_rgba_frame(&[], 0, 0, 80, &mut empty_out);

        let one_px = [100u8, 110, 120, 200];
        let mut one_out = [0u8; 4];
        apply_auto_adjust_rgba_frame(&one_px, 1, 1, 80, &mut one_out);
        assert_eq!(one_out[3], 200);

        let small = [80u8; 4 * 4 * 4];
        let mut small_out = [0u8; 4 * 4 * 4];
        apply_auto_adjust_rgba_frame(&small, 4, 4, 80, &mut small_out);
        assert_eq!(small_out[3], 80);

        // Pure saturated primary `(255, 0, 0)` stays crisp at `255` and dark channels `<= 15`
        // inside bright highlights stay pure `0` (matching CapCut 10.1 `lens_vhdr_image_lut_rgb`).
        let pure_r = apply_vhdr_color_finish(1.0, 0.0, 0.0);
        assert_eq!((pure_r[0] * 255.0).round() as u8, 255);
        assert_eq!((pure_r[1] * 255.0).round() as u8, 0);
        assert_eq!((pure_r[2] * 255.0).round() as u8, 0);
        let yel_hi = apply_vhdr_color_finish(240.0 / 255.0, 210.0 / 255.0, 15.0 / 255.0);
        assert_eq!((yel_hi[2] * 255.0).round() as u8, 0);
    }

    #[test]
    fn capcut_10_2_global_make_colors_better_state_machine_undo_and_multitimeline() {
        let mut st = crate::EditorWorkspaceState::new_project("GlobalColorTest", "C:/Projects");

        // 1. Empty or audio-only timeline -> disabled (`No further improvements needed`).
        let empty_sum = st.global_auto_adjust_summary();
        assert!(empty_sum.is_disabled);
        assert!(!empty_sum.is_checked);
        assert!(!empty_sum.is_mix);
        assert!(!empty_sum.is_modified);
        assert_eq!(empty_sum.checkbox_tooltip(), GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED);
        assert!(!st.apply_global_auto_adjust());

        let (audio_mid, _) = st.upsert_imported_media(
            "C:/Media/bgm.mp3".to_owned(),
            "bgm.mp3".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            5.0,
            0,
            0,
            0.0,
            "12:00:00".to_owned(),
        );
        st.add_media_to_timeline(audio_mid, 0.0, 5.0, "12:00:00".to_owned())
            .expect("add audio clip");
        assert!(st.global_auto_adjust_summary().is_disabled);

        // 2. Add two visual clips (Video + Photo): unchecked, Apply tooltip, default 50.
        let (v1, _) = st.upsert_imported_media(
            "C:/Media/v1.mp4".to_owned(),
            "v1.mp4".to_owned(),
            capcut_core::editor::MediaAssetKind::Video,
            4.0,
            1920,
            1080,
            30.0,
            "12:00:01".to_owned(),
        );
        let (p1, _) = st.upsert_imported_media(
            "C:/Media/p1.png".to_owned(),
            "p1.png".to_owned(),
            capcut_core::editor::MediaAssetKind::Photo,
            3.0,
            1080,
            1920,
            30.0,
            "12:00:02".to_owned(),
        );
        let c1 = st
            .add_media_to_timeline(v1, 0.0, 4.0, "12:00:01".to_owned())
            .expect("add v1");
        let c2 = st
            .add_media_to_timeline(p1, 4.0, 3.0, "12:00:02".to_owned())
            .expect("add p1");

        let pre = st.global_auto_adjust_summary();
        assert!(!pre.is_disabled);
        assert_eq!(pre.visual_clip_count, 2);
        assert_eq!(pre.enabled_clip_count, 0);
        assert!(!pre.is_checked);
        assert!(!pre.is_mix);
        assert_eq!(pre.intensity, GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY);
        assert_eq!(pre.checkbox_tooltip(), GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY);
        assert!(!pre.needs_remove_confirmation());

        // 3. Single click Apply -> enables both visual clips at default 50 (leaves audio clip untouched).
        assert!(st.apply_global_auto_adjust());
        let on = st.global_auto_adjust_summary();
        assert!(on.is_checked);
        assert!(!on.is_mix);
        assert!(!on.is_modified);
        assert_eq!(on.intensity, 50);
        assert!(!on.intensity_is_mix);
        assert_eq!(on.checkbox_tooltip(), GLOBAL_AUTO_ADJUST_TOOLTIP_REMOVE);
        assert!(on.needs_remove_confirmation());
        assert!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.auto_adjust);
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.auto_adjust_intensity,
            50
        );
        assert!(st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.auto_adjust);
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.auto_adjust_intensity,
            50
        );

        // 4. Per-clip intensity edit creates `intensity_is_mix` (rests at 50, displays "-").
        st.select_single_timeline_clip(c1);
        assert!(st.set_auto_adjust_intensity(78, true));
        let mixed_int = st.global_auto_adjust_summary();
        assert!(mixed_int.intensity_is_mix);
        assert_eq!(mixed_int.intensity, 50);

        // Global slider sets uniform intensity across all visual clips & double-click resets to 50.
        assert!(st.set_global_auto_adjust_intensity(64, true));
        let uniform = st.global_auto_adjust_summary();
        assert!(!uniform.intensity_is_mix);
        assert_eq!(uniform.intensity, 64);
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.auto_adjust_intensity,
            64
        );
        assert!(st.reset_global_auto_adjust_intensity());
        assert_eq!(st.global_auto_adjust_summary().intensity, 50);

        // 5. Adding a 3rd visual clip after global apply triggers `is_mix + is_modified` banner.
        let c3 = st
            .add_media_to_timeline(v1, 7.0, 2.0, "12:00:03".to_owned())
            .expect("add v2");
        let modified = st.global_auto_adjust_summary();
        assert!(modified.is_checked);
        assert!(modified.is_mix);
        assert!(modified.is_modified);
        assert!(modified.show_modified());
        assert!(modified.show_settings());
        assert_eq!(modified.checkbox_tooltip(), GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY);
        assert!(!modified.needs_remove_confirmation());

        // Clicking `Apply` (or mix checkbox) applies to clip 3 and clears `modified` & `is_mix`.
        assert!(st.apply_global_auto_adjust());
        let reapplied = st.global_auto_adjust_summary();
        assert!(reapplied.is_checked);
        assert!(!reapplied.is_mix);
        assert!(!reapplied.is_modified);
        assert!(st.timeline_clips.iter().find(|c| c.id == c3).unwrap().quick_tools.auto_adjust);
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c3).unwrap().quick_tools.auto_adjust_intensity,
            50
        );

        // 6. Atomic Remove disables all visual clips; Undo restores all 3 cleanly!
        assert!(st.remove_global_auto_adjust());
        let removed = st.global_auto_adjust_summary();
        assert!(!removed.is_checked);
        assert!(!removed.is_mix);
        assert_eq!(removed.enabled_clip_count, 0);
        assert!(!st.global_edits[0]);

        assert!(st.undo_timeline());
        let restored = st.global_auto_adjust_summary();
        assert!(restored.is_checked);
        assert_eq!(restored.enabled_clip_count, 3);

        // 7. Multi-Timeline isolation: `add_new_timeline()` mounts fresh Timeline 02 and does NOT leak `global_edits[0]`.
        let t2 = st.add_new_timeline().expect("create timeline 02");
        assert_eq!(st.timelines.active_timeline_id, t2);
        assert!(!st.global_edits[0]);
        assert!(st.global_auto_adjust_summary().is_disabled);
        assert!(st.switch_to_timeline(1));
        assert_eq!(st.global_auto_adjust_summary().enabled_clip_count, 3);
    }
}
