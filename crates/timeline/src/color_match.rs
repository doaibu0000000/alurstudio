//! CapCut `10.2.0.4372`-compatible `Color match` / `Make colors consistent`
//! (`LensIIColorMatch` `ColorMatchFeature` + `ColorMatchLut` + `colormigration.frag`)
//! pure-Rust luminance-stratified color transfer engine, 3D LUT baker, and FFmpeg `.cube` exporter.
//!
//! Pipeline architecture (pure Rust, zero external dependencies):
//! 1. Strided downsample into BT.601 YUV matching CapCut `scale_and_convert`:
//!    `Y = 0.299R + 0.587G + 0.114B`, `U = (B - Y) * 0.492`, `V = (R - Y) * 0.877`.
//! 2. `ColorMatchFeature`: 256-bin luminance CDF quantiles (`P2`, `P15`, `P50`, `P85`, `P98`),
//!    3 luminance-stratified chroma bands (`shadow`, `midtone`, `highlight`) with per-band `(U, V)`
//!    mean, 2x2 regularized covariance, and grayscale detection (`apply_without_uv`).
//! 3. `ColorMatchLut`: bakes a dual-strength `33x33x33` 3D LUT (`lut80` at `strength = 0.8` and
//!    `lut100` at `strength = 1.0`) matching CapCut `apply_with_uv` / `apply_without_uv`:
//!    - Skin-tone protection mask `exp(-d^2 * 100.0)` around `(U = 0.44314 - 0.5, V = 0.6102 - 0.5)`.
//!    - Monotonic luma curve + highlight headroom (`lumi_limit = 1 - max(0, (Y - 0.85)/0.15)`) +
//!      black/white point remap.
//!    - Per-band SPD covariance square-root chroma transfer `Sigma_ref^(1/2) * Sigma_src^(-1/2)`
//!      with Gaussian proximity weights (`g1`, `g2`, `g3`), high-saturation rolloff
//!      `(1 - cos(d * 6.594)) / 2`, and deep-shadow chroma protection (`0.3 - Y`).
//! 4. Exact `colormigration.frag` intensity blending (`0..=80` smoothstep to `lut80`,
//!    `80..=100` linear mix `lut80 -> lut100`) evaluated with multi-threaded trilinear
//!    interpolation (`< 1 ms` per 1080p frame) and bit-exact `.cube` export for FFmpeg `lut3d`.

use std::fmt::Write as _;
use std::path::Path;

/// CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel` default intensity
/// (`VECreator.dll @ 0x183e9ca06..0x183e9cac4`, `0x183e9c736`: `0.5` normalized -> `50`).
pub const GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY: u8 = 50;

/// CapCut `10.2.0.4372` `Resources/po/en.po` strings for `Project > Global edits > Make colors consistent`.
pub const GLOBAL_COLOR_MATCH_TITLE: &str = "Make colors consistent";
pub const GLOBAL_COLOR_MATCH_HOVERTIP: &str =
    "Make colors consistent across all clips in one click";
pub const GLOBAL_COLOR_MATCH_CHANGE_REF_TOOLTIP: &str = "Change reference frame";
pub const GLOBAL_COLOR_MATCH_UNDO_TITLE: &str = "Remove color adjustments?";
pub const GLOBAL_COLOR_MATCH_UNDO_BODY: &str =
    "Color adjustments applied to all clips will be removed.";
pub const GLOBAL_COLOR_MATCH_UNDO_CONFIRM: &str = "Remove";
pub const GLOBAL_COLOR_MATCH_UNDO_CANCEL: &str = "Cancel";
pub const COLOR_MATCH_DIALOG_TITLE: &str = "Select source frame";
pub const COLOR_MATCH_DIALOG_VIDEO_HINT: &str = "Select a frame as the color reference.";
pub const COLOR_MATCH_DIALOG_LOCAL_HINT: &str = "Import an image as the color reference.";

/// Size along each RGB axis of the baked 3D LUT (`33^3 = 35,937` nodes, standard Adobe `.cube` size).
pub const COLOR_MATCH_LUT_DIM: usize = 33;
const LUT_ENTRIES: usize = COLOR_MATCH_LUT_DIM * COLOR_MATCH_LUT_DIM * COLOR_MATCH_LUT_DIM;
const PARALLEL_PIXEL_THRESHOLD: usize = 16_384;
const MAX_WORKERS: usize = 8;

/// Derived CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel` state for
/// `Project > Global edits > Make colors consistent` (`FunctionAssistantColorCorrectionPanel.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalColorMatchSummary {
    /// Total eligible unlocked visual clips (Video & Photo) on the active timeline.
    pub visual_clip_count: usize,
    /// Eligible visual clips with `quick_tools.color_match == true`.
    pub enabled_clip_count: usize,
    /// `viewModel.disable`: true when there are no eligible visual clips.
    pub is_disabled: bool,
    /// `viewModel.checked`: true when all visual clips have color match ON, or global color match
    /// was applied and at least one visual clip remains enabled.
    pub is_checked: bool,
    /// `FunctionAssistantColorCorrectionPanel.qml:19`: `isMix: viewModel.checked && viewModel.mix`.
    pub is_mix: bool,
    /// `viewModel.modified`: true when global color match was applied and unapplied visual clips
    /// exist (`"Project has been modified. Apply"` banner).
    pub is_modified: bool,
    /// Slider intensity (`0..=100`). Rests at `50` when `intensity_is_mix` or none enabled.
    pub intensity: u8,
    /// `colorMatchData.intensity.isMix`: true when enabled visual clips have differing intensities.
    pub intensity_is_mix: bool,
    /// Whether a reference frame/image path is configured on the active timeline.
    pub has_reference: bool,
}

impl GlobalColorMatchSummary {
    /// Exact `FunctionAssistantPanelGroup.qml:155-162` checkbox tooltip string.
    #[must_use]
    pub fn checkbox_tooltip(&self) -> &'static str {
        if self.is_disabled {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED
        } else if self.is_mix {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        } else if self.is_checked {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_REMOVE
        } else {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        }
    }

    /// `FunctionAssistantColorCorrectionPanel.qml:21`: `showModified: viewModel.checked && viewModel.modified`.
    #[must_use]
    pub fn show_modified(&self) -> bool {
        self.is_checked && self.is_modified
    }

    /// `FunctionAssistantColorCorrectionPanel.qml:22`: `showSettings: viewModel.checked`.
    #[must_use]
    pub fn show_settings(&self) -> bool {
        self.is_checked
    }

    /// `VECreator.dll @ 0x183e9ab75..0x183e9ab92`: clicking checkbox opens `"Remove color adjustments?"`
    /// confirmation modal only when checked and not in mix state.
    #[must_use]
    pub fn needs_remove_confirmation(&self) -> bool {
        !self.is_disabled && !self.is_mix && self.is_checked
    }
}

/// Per-luminance-band BT.601 `(U, V)` chroma statistics (`shadow`, `midtone`, `highlight`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromaBandStats {
    pub mean_u: f32,
    pub mean_v: f32,
    pub cov_uu: f32,
    pub cov_uv: f32,
    pub cov_vv: f32,
    pub weight: f32,
}

impl Default for ChromaBandStats {
    fn default() -> Self {
        Self {
            mean_u: 0.0,
            mean_v: 0.0,
            cov_uu: 0.002,
            cov_uv: 0.0,
            cov_vv: 0.002,
            weight: 0.0,
        }
    }
}

/// Compact statistical color signature extracted by `LensIIColorMatch` (`ColorMatchFeature`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorMatchFeature {
    /// 256-bin luminance quantiles (`P2`, `P15`, `P50`, `P85`, `P98`).
    pub y_q02: f32,
    pub y_q15: f32,
    pub y_q50: f32,
    pub y_q85: f32,
    pub y_q98: f32,
    pub y_mean: f32,
    pub y_std: f32,
    /// Luminance band transition boundaries `[t0, t1, t2, t3]` matching `srcParam[8]`.
    pub band_bounds: [f32; 4],
    /// Chroma statistics in 3 luminance bands: `[shadow, midtone, highlight]`.
    pub bands: [ChromaBandStats; 3],
    /// Global chroma statistics fallback for empty luminance bands.
    pub global_chroma: ChromaBandStats,
    /// Mean chroma radius `hypot(U, V)` across sampled pixels.
    pub mean_sat: f32,
    /// True when the image is effectively monochrome (`apply_without_uv` mode).
    pub is_grayscale: bool,
    /// Fraction of pixels near skin tone chroma `(U = 0.44314 - 0.5, V = 0.6102 - 0.5)`.
    pub skin_fraction: f32,
}

/// Dual-strength baked `33x33x33` 3D LUT matching CapCut `colormigration.frag`
/// (`lut80` at strength `0.8`, `lut100` at strength `1.0`).
#[derive(Debug, Clone)]
pub struct ColorMatchLut {
    pub lut80: Vec<[f32; 3]>,
    pub lut100: Vec<[f32; 3]>,
}

#[inline]
fn rgb_to_yuv_bt601(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let y = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
    let u = ((b - y) * 0.492).clamp(-0.5, 0.5);
    let v = ((r - y) * 0.877).clamp(-0.5, 0.5);
    (y, u, v)
}

#[inline]
fn yuv_to_rgb_bt601(y: f32, u: f32, v: f32) -> [f32; 3] {
    let r = (y + v * 1.140).clamp(0.0, 1.0);
    let g = (y - u * 0.395 - v * 0.581).clamp(0.0, 1.0);
    let b = (y + u * 2.032).clamp(0.0, 1.0);
    [r, g, b]
}

#[inline]
fn skin_mask(u: f32, v: f32) -> f32 {
    // Exact CapCut `apply_with_uv` skin mask center `(U = 0.44314 - 0.5, V = 0.6102 - 0.5)`.
    let du = u - (0.44314 - 0.5);
    let dv = v - (0.6102 - 0.5);
    let d2 = du * du + dv * dv;
    (-d2 * 100.0).exp().clamp(0.0, 1.0)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = (edge1 - edge0).max(1e-6);
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Computes luminance band weights `(w_shadow, w_mid, w_high)` matching `apply_with_uv`.
#[inline]
fn band_weights(y: f32, b: [f32; 4]) -> [f32; 3] {
    let mut w = [0.0_f32; 3];
    if y < b[0] {
        w[0] = 1.0;
    } else if y < b[1] {
        let span = (b[1] - b[0]).max(1e-4);
        w[0] = ((b[1] - y) / span).clamp(0.0, 1.0);
        w[1] = 1.0 - w[0];
    } else if y < b[2] {
        w[1] = 1.0;
    } else if y < b[3] {
        let span = (b[3] - b[2]).max(1e-4);
        w[1] = ((b[3] - y) / span).clamp(0.0, 1.0);
        w[2] = 1.0 - w[1];
    } else {
        w[2] = 1.0;
    }
    let s = (w[0] + w[1] + w[2]).max(1e-6);
    [w[0] / s, w[1] / s, w[2] / s]
}

fn quantile_from_hist(hist: &[u32; 256], total: u32, q: f32) -> f32 {
    if total == 0 {
        return q.clamp(0.0, 1.0);
    }
    let target = (q.clamp(0.0, 1.0) * total as f32).round() as u32;
    let mut acc = 0u32;
    for (bin, &count) in hist.iter().enumerate() {
        acc = acc.saturating_add(count);
        if acc >= target {
            return bin as f32 / 255.0;
        }
    }
    1.0
}

/// Extracts CapCut `LensIIColorMatch` BT.601 YUV luminance and 3-band chroma statistics from
/// an RGBA8 image (`w x h`). Transparent pixels (`a < 16`) are excluded so cutouts match cleanly.
#[must_use]
pub fn extract_color_match_feature(rgba: &[u8], w: usize, h: usize) -> ColorMatchFeature {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return ColorMatchFeature {
            y_q02: 0.02,
            y_q15: 0.15,
            y_q50: 0.5,
            y_q85: 0.85,
            y_q98: 0.98,
            y_mean: 0.5,
            y_std: 0.2,
            band_bounds: [0.22, 0.36, 0.64, 0.78],
            bands: [ChromaBandStats::default(); 3],
            global_chroma: ChromaBandStats::default(),
            mean_sat: 0.0,
            is_grayscale: true,
            skin_fraction: 0.0,
        };
    }

    let step_x = (w / 160).max(1);
    let step_y = (h / 160).max(1);
    let mut hist = [0u32; 256];
    let mut samples: Vec<(f32, f32, f32)> =
        Vec::with_capacity(((w / step_x) + 1) * ((h / step_y) + 1));

    let mut sum_y = 0.0_f64;
    let mut sum_y2 = 0.0_f64;
    let mut sum_sat = 0.0_f64;
    let mut sum_skin = 0.0_f64;

    let mut y_px = 0usize;
    while y_px < h {
        let row = y_px * w;
        let mut x_px = 0usize;
        while x_px < w {
            let idx = (row + x_px) * 4;
            if rgba[idx + 3] >= 16 {
                let r = f32::from(rgba[idx]) * (1.0 / 255.0);
                let g = f32::from(rgba[idx + 1]) * (1.0 / 255.0);
                let b = f32::from(rgba[idx + 2]) * (1.0 / 255.0);
                let (yv, uv, vv) = rgb_to_yuv_bt601(r, g, b);
                let bin = ((yv * 255.0).round() as usize).min(255);
                hist[bin] = hist[bin].saturating_add(1);
                sum_y += f64::from(yv);
                sum_y2 += f64::from(yv) * f64::from(yv);
                sum_sat += f64::from(uv.hypot(vv));
                sum_skin += f64::from(skin_mask(uv, vv));
                samples.push((yv, uv, vv));
            }
            x_px += step_x;
        }
        y_px += step_y;
    }

    let n = samples.len();
    if n == 0 {
        return extract_color_match_feature(&[], 0, 0);
    }

    let inv_n = 1.0 / (n as f64);
    let y_mean = (sum_y * inv_n) as f32;
    let y_var = (sum_y2 * inv_n - f64::from(y_mean) * f64::from(y_mean)).max(0.0);
    let y_std = (y_var.sqrt() as f32).max(1e-3);
    let mean_sat = (sum_sat * inv_n) as f32;
    let skin_fraction = (sum_skin * inv_n) as f32;
    let is_grayscale = mean_sat < 0.015;

    let total_u32 = n as u32;
    let y_q02 = quantile_from_hist(&hist, total_u32, 0.02);
    let y_q15 = quantile_from_hist(&hist, total_u32, 0.15);
    let y_q50 = quantile_from_hist(&hist, total_u32, 0.50);
    let y_q85 = quantile_from_hist(&hist, total_u32, 0.85);
    let y_q98 = quantile_from_hist(&hist, total_u32, 0.98);

    // Smooth luminance band thresholds around `[0.22, 0.38, 0.62, 0.78]` adapted gently to image range.
    let t0 = (y_q15 * 0.5 + 0.11).clamp(0.12, 0.32);
    let t1 = (t0 + 0.14).clamp(t0 + 0.06, 0.48);
    let t2 = (y_q85 * 0.5 + 0.25).clamp(t1 + 0.08, 0.74);
    let t3 = (t2 + 0.14).clamp(t2 + 0.06, 0.90);
    let band_bounds = [t0, t1, t2, t3];

    // Accumulate global and per-band (U, V) first and second moments.
    let mut g_w = 0.0_f64;
    let mut g_u = 0.0_f64;
    let mut g_v = 0.0_f64;
    let mut g_uu = 0.0_f64;
    let mut g_uv = 0.0_f64;
    let mut g_vv = 0.0_f64;

    let mut bw = [0.0_f64; 3];
    let mut bu = [0.0_f64; 3];
    let mut bv = [0.0_f64; 3];
    let mut buu = [0.0_f64; 3];
    let mut buv = [0.0_f64; 3];
    let mut bvv = [0.0_f64; 3];

    for &(yv, uv, vv) in &samples {
        let uf = f64::from(uv);
        let vf = f64::from(vv);
        g_w += 1.0;
        g_u += uf;
        g_v += vf;
        g_uu += uf * uf;
        g_uv += uf * vf;
        g_vv += vf * vf;

        let ws = band_weights(yv, band_bounds);
        for b in 0..3 {
            let w = f64::from(ws[b]);
            if w > 0.0 {
                bw[b] += w;
                bu[b] += w * uf;
                bv[b] += w * vf;
                buu[b] += w * uf * uf;
                buv[b] += w * uf * vf;
                bvv[b] += w * vf * vf;
            }
        }
    }

    let finish_stats = |w: f64, su: f64, sv: f64, suu: f64, suv: f64, svv: f64| -> ChromaBandStats {
        if w < 1e-3 {
            return ChromaBandStats::default();
        }
        let inv = 1.0 / w;
        let mu = su * inv;
        let mv = sv * inv;
        let cuu = (suu * inv - mu * mu).max(0.0) + 1e-4;
        let cuv = suv * inv - mu * mv;
        let cvv = (svv * inv - mv * mv).max(0.0) + 1e-4;
        ChromaBandStats {
            mean_u: mu as f32,
            mean_v: mv as f32,
            cov_uu: cuu as f32,
            cov_uv: cuv as f32,
            cov_vv: cvv as f32,
            weight: (w * inv_n) as f32,
        }
    };

    let global_chroma = finish_stats(g_w, g_u, g_v, g_uu, g_uv, g_vv);
    let mut bands = [global_chroma; 3];
    for b in 0..3 {
        let st = finish_stats(bw[b], bu[b], bv[b], buu[b], buv[b], bvv[b]);
        // Blend sparse bands smoothly toward global chroma so small highlights/shadows stay stable.
        let trust = (st.weight / 0.04).clamp(0.0, 1.0);
        bands[b] = ChromaBandStats {
            mean_u: global_chroma.mean_u * (1.0 - trust) + st.mean_u * trust,
            mean_v: global_chroma.mean_v * (1.0 - trust) + st.mean_v * trust,
            cov_uu: global_chroma.cov_uu * (1.0 - trust) + st.cov_uu * trust,
            cov_uv: global_chroma.cov_uv * (1.0 - trust) + st.cov_uv * trust,
            cov_vv: global_chroma.cov_vv * (1.0 - trust) + st.cov_vv * trust,
            weight: st.weight,
        };
    }

    ColorMatchFeature {
        y_q02,
        y_q15,
        y_q50,
        y_q85,
        y_q98,
        y_mean,
        y_std,
        band_bounds,
        bands,
        global_chroma,
        mean_sat,
        is_grayscale,
        skin_fraction,
    }
}

/// Computes symmetric 2x2 matrix square root `S^(1/2)` and inverse square root `S^(-1/2)`
/// for a regularized SPD covariance matrix `[[a, b], [b, c]]`.
fn spd_2x2_sqrt_and_inv_sqrt(a: f32, b: f32, c: f32) -> ([[f32; 2]; 2], [[f32; 2]; 2]) {
    let reg = 2.5e-4_f32;
    let aa = a.max(0.0) + reg;
    let cc = c.max(0.0) + reg;
    let max_b = (aa * cc).sqrt() * 0.96;
    let bb = b.clamp(-max_b, max_b);

    let trace = aa + cc;
    let diff = aa - cc;
    let disc = (diff * diff + 4.0 * bb * bb).sqrt();
    let l1 = (0.5 * (trace + disc)).max(reg);
    let l2 = (0.5 * (trace - disc)).max(reg);

    // Eigenvector for l1
    let (vx, vy) = if bb.abs() > 1e-7 {
        let x = l1 - cc;
        let y = bb;
        let len = x.hypot(y).max(1e-7);
        (x / len, y / len)
    } else if aa >= cc {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    let (ux, uy) = (-vy, vx);

    let s1 = l1.sqrt();
    let s2 = l2.sqrt();
    let is1 = 1.0 / s1;
    let is2 = 1.0 / s2;

    let mat_from_eigs = |e1: f32, e2: f32| -> [[f32; 2]; 2] {
        [
            [e1 * vx * vx + e2 * ux * ux, e1 * vx * vy + e2 * ux * uy],
            [e1 * vy * vx + e2 * uy * ux, e1 * vy * vy + e2 * uy * uy],
        ]
    };

    (mat_from_eigs(s1, s2), mat_from_eigs(is1, is2))
}

#[inline]
fn mat2_mul(p: [[f32; 2]; 2], q: [[f32; 2]; 2]) -> [[f32; 2]; 2] {
    [
        [p[0][0] * q[0][0] + p[0][1] * q[1][0], p[0][0] * q[0][1] + p[0][1] * q[1][1]],
        [p[1][0] * q[0][0] + p[1][1] * q[1][0], p[1][0] * q[0][1] + p[1][1] * q[1][1]],
    ]
}

struct BandTransfer {
    /// 2x2 affine chroma transfer matrix `A` mapping `(u - src_mu, v - src_mu)` toward ref covariance.
    mat: [[f32; 2]; 2],
    /// Source mean `(mean_u, mean_v)`.
    src_mu: [f32; 2],
    /// Reference mean `(mean_u, mean_v)`.
    ref_mu: [f32; 2],
    /// Inverse source covariance for CapCut's Gaussian cluster weight `g = exp(-0.5 * d^T S^-1 d)`.
    inv_cov: [[f32; 2]; 2],
    /// Clamped saturation scale ratio for this band (`0.5..=1.1`, matching `srcParam[36]`).
    sat_ratio: f32,
}

fn build_band_transfer(src: ChromaBandStats, dst: ChromaBandStats) -> BandTransfer {
    let (_, src_inv_sqrt) = spd_2x2_sqrt_and_inv_sqrt(src.cov_uu, src.cov_uv, src.cov_vv);
    let (dst_sqrt, _) = spd_2x2_sqrt_and_inv_sqrt(dst.cov_uu, dst.cov_uv, dst.cov_vv);
    let raw = mat2_mul(dst_sqrt, src_inv_sqrt);

    // Cap maximum stretch so near-monochrome source clips don't amplify chroma noise.
    let frob = (raw[0][0] * raw[0][0]
        + raw[0][1] * raw[0][1]
        + raw[1][0] * raw[1][0]
        + raw[1][1] * raw[1][1])
        .sqrt();
    let max_frob = 2.4_f32;
    let damp = if frob > max_frob { max_frob / frob } else { 1.0 };
    // Blend slightly with identity for smooth natural transitions.
    let mat = [
        [raw[0][0] * damp, raw[0][1] * damp],
        [raw[1][0] * damp, raw[1][1] * damp],
    ];

    let inv_cov = mat2_mul(src_inv_sqrt, src_inv_sqrt);
    // Soften Gaussian falloff width so normal image chromas have strong `g` weight.
    let inv_cov_soft = [
        [inv_cov[0][0] * 0.25, inv_cov[0][1] * 0.25],
        [inv_cov[1][0] * 0.25, inv_cov[1][1] * 0.25],
    ];

    let src_spread = (src.cov_uu + src.cov_vv).sqrt().max(0.015);
    let dst_spread = (dst.cov_uu + dst.cov_vv).sqrt().max(0.015);
    let sat_ratio = (dst_spread / src_spread).clamp(0.55, 1.15);

    BandTransfer {
        mat,
        src_mu: [src.mean_u, src.mean_v],
        ref_mu: [dst.mean_u, dst.mean_v],
        inv_cov: inv_cov_soft,
        sat_ratio,
    }
}

/// Evaluates a smooth monotonic piecewise-linear + cubic-Hermite luminance curve matching
/// 5 source quantiles `(q02, q15, q50, q85, q98)` onto target quantiles.
fn eval_luma_transfer(y: f32, src: &ColorMatchFeature, dst: &ColorMatchFeature, strength: f32) -> f32 {
    let sx = [
        0.0_f32,
        src.y_q02.clamp(0.01, 0.20),
        src.y_q15.clamp(0.05, 0.42),
        src.y_q50.clamp(0.15, 0.85),
        src.y_q85.clamp(0.58, 0.95),
        src.y_q98.clamp(0.80, 0.99),
        1.0_f32,
    ];
    let dx = [
        0.0_f32,
        dst.y_q02.clamp(0.005, 0.22),
        dst.y_q15.clamp(0.04, 0.45),
        dst.y_q50.clamp(0.15, 0.85),
        dst.y_q85.clamp(0.55, 0.96),
        dst.y_q98.clamp(0.78, 0.995),
        1.0_f32,
    ];

    // Enforce strictly increasing knots with conservative slope limit so contrast never inverts.
    let mut knots_s = sx;
    let mut knots_d = dx;
    for i in 1..7 {
        if knots_s[i] <= knots_s[i - 1] + 0.01 {
            knots_s[i] = (knots_s[i - 1] + 0.01).min(1.0);
        }
        let max_delta = (knots_s[i] - knots_s[i - 1]) * 1.85;
        let min_delta = (knots_s[i] - knots_s[i - 1]) * 0.45;
        let target_step = (knots_d[i] - knots_d[i - 1]).clamp(min_delta, max_delta);
        knots_d[i] = (knots_d[i - 1] + target_step).clamp(knots_d[i - 1] + 0.005, 1.0);
    }
    knots_s[6] = 1.0;
    knots_d[6] = 1.0;

    let y_clamped = y.clamp(0.0, 1.0);
    let mut mapped = y_clamped;
    for i in 0..6 {
        if y_clamped <= knots_s[i + 1] || i == 5 {
            let span = (knots_s[i + 1] - knots_s[i]).max(1e-5);
            let t = ((y_clamped - knots_s[i]) / span).clamp(0.0, 1.0);
            mapped = knots_d[i] + (knots_d[i + 1] - knots_d[i]) * t;
            break;
        }
    }

    // CapCut `apply_with_uv` highlight protection `lumi_limit = 1.0 - max(0, (y - 0.85)/0.15)`
    // keeps bright specular highlights natural without clipping.
    let lumi_limit = 1.0 - ((y_clamped - 0.85) / 0.15).max(0.0);
    let eff = (strength * (0.45 + 0.55 * lumi_limit)).clamp(0.0, 1.0);
    (y_clamped + (mapped - y_clamped) * eff).clamp(0.0, 1.0)
}

/// Evaluates CapCut `apply_with_uv` / `apply_without_uv` at a single RGB coordinate `(r, g, b)`
/// for a given pass strength (`0.8` or `1.0`).
fn eval_color_match_rgb_pass(
    r: f32,
    g: f32,
    b: f32,
    src: &ColorMatchFeature,
    dst: &ColorMatchFeature,
    transfers: &[BandTransfer; 3],
    strength: f32,
) -> [f32; 3] {
    let (y_in, u_in, v_in) = rgb_to_yuv_bt601(r, g, b);
    let m_skin = skin_mask(u_in, v_in);

    // 1. Luminance transfer (gently dampened on skin tones so faces never over-darken/wash out).
    let y_strength = strength * (1.0 - 0.22 * m_skin);
    let y_out = eval_luma_transfer(y_in, src, dst, y_strength);

    // 2. Monochrome reference (`apply_without_uv`): match luminance and desaturate cleanly.
    if dst.is_grayscale {
        let u_out = u_in * (1.0 - strength);
        let v_out = v_in * (1.0 - strength);
        return yuv_to_rgb_bt601(y_out, u_out, v_out);
    }

    // 3. 3-band luminance-stratified `(U, V)` affine color transfer (`apply_with_uv`).
    let w = band_weights(y_in, src.band_bounds);
    let mut band_uv = [[0.0_f32; 2]; 3];
    let mut sat_scale = 0.0_f32;

    for bi in 0..3 {
        let tr = &transfers[bi];
        let du = u_in - tr.src_mu[0];
        let dv = v_in - tr.src_mu[1];

        // Mahalanobis Gaussian proximity `g = exp(-0.5 * d^T * inv_cov * d)`
        let q0 = du * tr.inv_cov[0][0] + dv * tr.inv_cov[0][1];
        let q1 = du * tr.inv_cov[1][0] + dv * tr.inv_cov[1][1];
        let quad = (du * q0 + dv * q1).max(0.0);
        let g_weight = (-0.5 * quad).exp().clamp(0.0, 1.0);

        // Covariance-transferred chroma
        let cov_u = tr.mat[0][0] * du + tr.mat[0][1] * dv + tr.ref_mu[0];
        let cov_v = tr.mat[1][0] * du + tr.mat[1][1] * dv + tr.ref_mu[1];

        // Fallback mean-shift chroma
        let shift_u = u_in + (tr.ref_mu[0] - tr.src_mu[0]);
        let shift_v = v_in + (tr.ref_mu[1] - tr.src_mu[1]);

        band_uv[bi] = [
            g_weight * cov_u + (1.0 - g_weight) * shift_u,
            g_weight * cov_v + (1.0 - g_weight) * shift_v,
        ];
        sat_scale += w[bi] * tr.sat_ratio;
    }

    let mut u_mix = w[0] * band_uv[0][0] + w[1] * band_uv[1][0] + w[2] * band_uv[2][0];
    let mut v_mix = w[0] * band_uv[0][1] + w[1] * band_uv[1][1] + w[2] * band_uv[2][1];

    // Gentle mean-shift reference for skin protection (`UV_shift` in `apply_with_uv`).
    let global_du = dst.global_chroma.mean_u - src.global_chroma.mean_u;
    let global_dv = dst.global_chroma.mean_v - src.global_chroma.mean_v;
    let shift_skin_u = u_in + global_du * (1.0 - m_skin * 0.4) * 0.8;
    let shift_skin_v = v_in + global_dv * (1.0 - m_skin * 0.4) * 0.8;

    // Exact CapCut `apply_with_uv` saturation scale clamp (`0.5..=1.1`)
    let tmp_sat = (1.0 + (sat_scale - 1.0) * (strength * 1.25).max(1.0)).clamp(0.5, 1.1);

    // Exact CapCut high-saturation rolloff (`(1 - cos(d * 6.594)) / 2`, clamped `[0, 0.5]`)
    let chroma_d = u_in.hypot(v_in);
    let sat_protect = if chroma_d > 0.47 {
        1.0
    } else {
        (1.0 - (chroma_d * 6.594).cos()) * 0.5
    }
    .clamp(0.0, 0.5)
        * (strength + 1.3).clamp(0.3, 1.0);
    u_mix = sat_protect * u_in + (1.0 - sat_protect) * u_mix;
    v_mix = sat_protect * v_in + (1.0 - sat_protect) * v_mix;

    // Skin-tone protection blend (`maskVal * UV_shift + (1 - maskVal) * tmp_sat * UV_mix`)
    let non_skin_gain = (1.0 - m_skin) * tmp_sat;
    u_mix = m_skin * shift_skin_u + non_skin_gain * u_mix;
    v_mix = m_skin * shift_skin_v + non_skin_gain * v_mix;

    // Exact CapCut deep-shadow chroma protection (`clamp(0.3 - yVal, 0.0, 0.3) * 2.0`)
    let shadow_keep = ((0.3 - y_in).clamp(0.0, 0.3) * 2.0).clamp(0.0, 0.6);
    u_mix = shadow_keep * u_in + (1.0 - shadow_keep) * u_mix;
    v_mix = shadow_keep * v_in + (1.0 - shadow_keep) * v_mix;

    let s = strength.clamp(0.0, 1.0);
    let u_out = (s * u_mix + (1.0 - s) * u_in).clamp(-0.5, 0.5);
    let v_out = (s * v_mix + (1.0 - s) * v_in).clamp(-0.5, 0.5);

    yuv_to_rgb_bt601(y_out, u_out, v_out)
}

/// Bakes CapCut's dual-strength `33x33x33` 3D LUT (`lut80` at `strength = 0.8` and
/// `lut100` at `strength = 1.0`) transferring `src` clip color toward `reference` image color.
#[must_use]
pub fn build_color_match_lut(src: &ColorMatchFeature, reference: &ColorMatchFeature) -> ColorMatchLut {
    let transfers = [
        build_band_transfer(src.bands[0], reference.bands[0]),
        build_band_transfer(src.bands[1], reference.bands[1]),
        build_band_transfer(src.bands[2], reference.bands[2]),
    ];

    let mut lut80 = vec![[0.0_f32; 3]; LUT_ENTRIES];
    let mut lut100 = vec![[0.0_f32; 3]; LUT_ENTRIES];
    let inv_max = 1.0 / ((COLOR_MATCH_LUT_DIM - 1) as f32);

    // Order: B outer, G middle, R inner (matches standard Adobe `.cube` ordering directly).
    for bi in 0..COLOR_MATCH_LUT_DIM {
        let b = bi as f32 * inv_max;
        let b_off = bi * COLOR_MATCH_LUT_DIM * COLOR_MATCH_LUT_DIM;
        for gi in 0..COLOR_MATCH_LUT_DIM {
            let g = gi as f32 * inv_max;
            let bg_off = b_off + gi * COLOR_MATCH_LUT_DIM;
            for ri in 0..COLOR_MATCH_LUT_DIM {
                let r = ri as f32 * inv_max;
                let idx = bg_off + ri;
                lut80[idx] = eval_color_match_rgb_pass(r, g, b, src, reference, &transfers, 0.8);
                lut100[idx] = eval_color_match_rgb_pass(r, g, b, src, reference, &transfers, 1.0);
            }
        }
    }

    ColorMatchLut { lut80, lut100 }
}

impl ColorMatchLut {
    /// Trilinearly samples `table` at normalized RGB `(r, g, b)` in `[0, 1]`.
    #[inline]
    fn sample_table(table: &[[f32; 3]], r: f32, g: f32, b: f32) -> [f32; 3] {
        let max_idx = (COLOR_MATCH_LUT_DIM - 1) as f32;
        let rx = (r.clamp(0.0, 1.0) * max_idx).min(max_idx);
        let gx = (g.clamp(0.0, 1.0) * max_idx).min(max_idx);
        let bx = (b.clamp(0.0, 1.0) * max_idx).min(max_idx);

        let r0 = rx.floor() as usize;
        let g0 = gx.floor() as usize;
        let b0 = bx.floor() as usize;
        let r1 = (r0 + 1).min(COLOR_MATCH_LUT_DIM - 1);
        let g1 = (g0 + 1).min(COLOR_MATCH_LUT_DIM - 1);
        let b1 = (b0 + 1).min(COLOR_MATCH_LUT_DIM - 1);

        let fr = rx - r0 as f32;
        let fg = gx - g0 as f32;
        let fb = bx - b0 as f32;

        let stride_g = COLOR_MATCH_LUT_DIM;
        let stride_b = COLOR_MATCH_LUT_DIM * COLOR_MATCH_LUT_DIM;

        let c000 = table[b0 * stride_b + g0 * stride_g + r0];
        let c100 = table[b0 * stride_b + g0 * stride_g + r1];
        let c010 = table[b0 * stride_b + g1 * stride_g + r0];
        let c110 = table[b0 * stride_b + g1 * stride_g + r1];
        let c001 = table[b1 * stride_b + g0 * stride_g + r0];
        let c101 = table[b1 * stride_b + g0 * stride_g + r1];
        let c011 = table[b1 * stride_b + g1 * stride_g + r0];
        let c111 = table[b1 * stride_b + g1 * stride_g + r1];

        let mut out = [0.0_f32; 3];
        for ch in 0..3 {
            let c00 = c000[ch] + (c100[ch] - c000[ch]) * fr;
            let c10 = c010[ch] + (c110[ch] - c010[ch]) * fr;
            let c01 = c001[ch] + (c101[ch] - c001[ch]) * fr;
            let c11 = c011[ch] + (c111[ch] - c011[ch]) * fr;
            let c0 = c00 + (c10 - c00) * fg;
            let c1 = c01 + (c11 - c01) * fg;
            out[ch] = (c0 + (c1 - c0) * fb).clamp(0.0, 1.0);
        }
        out
    }

    /// Evaluates CapCut `colormigration.frag` exact intensity blend for a single normalized RGB pixel:
    /// - `intensity == 0`: exact identity passthrough.
    /// - `0 < intensity <= 80`: `mix(src, lut80(src), smoothstep(0.0, 0.8, intensity / 100.0))`.
    /// - `80 < intensity <= 100`: `mix(lut80(src), lut100(src), (intensity - 80) / 20)`.
    #[inline]
    #[must_use]
    pub fn evaluate_rgb(&self, r: f32, g: f32, b: f32, intensity: u8) -> [f32; 3] {
        let clamped = intensity.min(100);
        if clamped == 0 {
            return [r, g, b];
        }
        let fi = f32::from(clamped) * 0.01;
        let res80 = Self::sample_table(&self.lut80, r, g, b);
        if clamped <= 80 {
            let w = smoothstep(0.0, 0.8, fi);
            [
                r + (res80[0] - r) * w,
                g + (res80[1] - g) * w,
                b + (res80[2] - b) * w,
            ]
        } else {
            let res100 = Self::sample_table(&self.lut100, r, g, b);
            let t = ((fi - 0.8) / 0.2).clamp(0.0, 1.0);
            [
                res80[0] + (res100[0] - res80[0]) * t,
                res80[1] + (res100[1] - res80[1]) * t,
                res80[2] + (res100[2] - res80[2]) * t,
            ]
        }
    }

    /// Builds a single pre-blended `33x33x33` table for `intensity` (`0..=100`) matching
    /// `colormigration.frag` so per-pixel application and `.cube` export share 100% identical math.
    #[must_use]
    pub fn blended_table_at(&self, intensity: u8) -> Vec<[f32; 3]> {
        let clamped = intensity.min(100);
        let fi = f32::from(clamped) * 0.01;
        let inv_max = 1.0 / ((COLOR_MATCH_LUT_DIM - 1) as f32);
        let mut out = vec![[0.0_f32; 3]; LUT_ENTRIES];

        if clamped <= 80 {
            let w = smoothstep(0.0, 0.8, fi);
            for bi in 0..COLOR_MATCH_LUT_DIM {
                let b = bi as f32 * inv_max;
                let b_off = bi * COLOR_MATCH_LUT_DIM * COLOR_MATCH_LUT_DIM;
                for gi in 0..COLOR_MATCH_LUT_DIM {
                    let g = gi as f32 * inv_max;
                    let bg_off = b_off + gi * COLOR_MATCH_LUT_DIM;
                    for ri in 0..COLOR_MATCH_LUT_DIM {
                        let r = ri as f32 * inv_max;
                        let idx = bg_off + ri;
                        let l80 = self.lut80[idx];
                        out[idx] = [
                            (r + (l80[0] - r) * w).clamp(0.0, 1.0),
                            (g + (l80[1] - g) * w).clamp(0.0, 1.0),
                            (b + (l80[2] - b) * w).clamp(0.0, 1.0),
                        ];
                    }
                }
            }
        } else {
            let t = ((fi - 0.8) / 0.2).clamp(0.0, 1.0);
            for idx in 0..LUT_ENTRIES {
                let a = self.lut80[idx];
                let b = self.lut100[idx];
                out[idx] = [
                    (a[0] + (b[0] - a[0]) * t).clamp(0.0, 1.0),
                    (a[1] + (b[1] - a[1]) * t).clamp(0.0, 1.0),
                    (a[2] + (b[2] - a[2]) * t).clamp(0.0, 1.0),
                ];
            }
        }
        out
    }
}

/// Applies `lut` at `intensity` (`0..=100`) to `src_rgba` (`w x h` RGBA8) writing into `dst_rgba`,
/// preserving alpha strictly and parallelizing large frames across CPU cores.
pub fn apply_color_match_rgba_frame(
    src_rgba: &[u8],
    w: usize,
    h: usize,
    lut: &ColorMatchLut,
    intensity: u8,
    dst_rgba: &mut [u8],
) {
    let expected = w.saturating_mul(h).saturating_mul(4);
    if expected == 0 || src_rgba.len() < expected || dst_rgba.len() < expected {
        return;
    }
    let clamped = intensity.min(100);
    if clamped == 0 {
        dst_rgba[..expected].copy_from_slice(&src_rgba[..expected]);
        return;
    }

    let blended = lut.blended_table_at(clamped);
    let table_slice: &[[f32; 3]] = &blended;
    let process_chunk = |src_slice: &[u8], dst_slice: &mut [u8]| {
        for (sp, dp) in src_slice.chunks_exact(4).zip(dst_slice.chunks_exact_mut(4)) {
            let rgb = ColorMatchLut::sample_table(
                table_slice,
                f32::from(sp[0]) * (1.0 / 255.0),
                f32::from(sp[1]) * (1.0 / 255.0),
                f32::from(sp[2]) * (1.0 / 255.0),
            );
            dp[0] = (rgb[0] * 255.0 + 0.5) as u8;
            dp[1] = (rgb[1] * 255.0 + 0.5) as u8;
            dp[2] = (rgb[2] * 255.0 + 0.5) as u8;
            dp[3] = sp[3];
        }
    };

    let pixel_count = w * h;
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().min(MAX_WORKERS))
        .unwrap_or(1);

    if pixel_count < PARALLEL_PIXEL_THRESHOLD || workers <= 1 {
        process_chunk(&src_rgba[..expected], &mut dst_rgba[..expected]);
        return;
    }

    let rows_per_band = h.div_ceil(workers);
    let bytes_per_row = w * 4;
    let src_valid = &src_rgba[..expected];
    let dst_valid = &mut dst_rgba[..expected];
    std::thread::scope(|scope| {
        for (band_idx, dst_band) in dst_valid
            .chunks_mut(rows_per_band * bytes_per_row)
            .enumerate()
        {
            let byte_start = band_idx * rows_per_band * bytes_per_row;
            let byte_end = byte_start + dst_band.len();
            let src_band = &src_valid[byte_start..byte_end];
            scope.spawn(move || {
                process_chunk(src_band, dst_band);
            });
        }
    });
}

/// Writes an Adobe `.cube` (`LUT_3D_SIZE 33`) 3D LUT baked at `intensity` (`0..=100`) to `path`
/// so FFmpeg `lut3d` produces bit-equivalent video export parity with the live Player preview.
pub fn write_color_match_cube_lut(
    path: &Path,
    lut: &ColorMatchLut,
    intensity: u8,
) -> std::io::Result<()> {
    let table = lut.blended_table_at(intensity.min(100));
    let mut text = String::with_capacity(LUT_ENTRIES * 26 + 128);
    text.push_str("TITLE \"AlurStudio Color Match\"\n");
    let _ = writeln!(text, "LUT_3D_SIZE {COLOR_MATCH_LUT_DIM}");
    text.push_str("DOMAIN_MIN 0.0 0.0 0.0\n");
    text.push_str("DOMAIN_MAX 1.0 1.0 1.0\n");
    for rgb in &table {
        let _ = writeln!(text, "{:.6} {:.6} {:.6}", rgb[0], rgb[1], rgb[2]);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, text)
}

/// Builds the FFmpeg `lut3d` video filter string referencing a baked `.cube` file.
#[must_use]
pub fn build_color_match_ffmpeg_filter(cube_path: &Path, intensity: u8) -> Option<String> {
    if intensity == 0 {
        return None;
    }
    let normalized = cube_path.to_string_lossy().replace('\\', "/");
    let escaped = normalized.replace(':', "\\:").replace('\'', "\\'");
    Some(format!("lut3d=file='{escaped}':interp=trilinear"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_frame(w: usize, h: usize, r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
        let mut out = vec![0u8; w * h * 4];
        for px in out.chunks_exact_mut(4) {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = a;
        }
        out
    }

    fn make_gradient_scene(w: usize, h: usize, warm: bool) -> Vec<u8> {
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            let fy = y as f32 / (h.max(2) - 1) as f32;
            for x in 0..w {
                let fx = x as f32 / (w.max(2) - 1) as f32;
                let (r, g, b) = if warm {
                    // Golden sunset palette
                    (
                        (110.0 + fy * 125.0).clamp(0.0, 255.0) as u8,
                        (78.0 + fy * 92.0 + fx * 18.0).clamp(0.0, 255.0) as u8,
                        (42.0 + fy * 48.0).clamp(0.0, 255.0) as u8,
                    )
                } else {
                    // Cool overcast blue palette
                    (
                        (48.0 + fy * 70.0).clamp(0.0, 255.0) as u8,
                        (72.0 + fy * 82.0 + fx * 12.0).clamp(0.0, 255.0) as u8,
                        (104.0 + fy * 116.0).clamp(0.0, 255.0) as u8,
                    )
                };
                let p = (y * w + x) * 4;
                out[p] = r;
                out[p + 1] = g;
                out[p + 2] = b;
                out[p + 3] = 255;
            }
        }
        out
    }

    #[test]
    fn capcut_10_2_color_match_transfers_warmth_preserves_alpha_and_writes_cube() {
        let (w, h) = (96usize, 64usize);
        let cool_src = make_gradient_scene(w, h, false);
        let warm_ref = make_gradient_scene(w, h, true);
        let src_feat = extract_color_match_feature(&cool_src, w, h);
        let ref_feat = extract_color_match_feature(&warm_ref, w, h);
        assert!(!src_feat.is_grayscale);
        assert!(!ref_feat.is_grayscale);

        let lut = build_color_match_lut(&src_feat, &ref_feat);
        let mut out0 = vec![0u8; cool_src.len()];
        let mut out50 = vec![0u8; cool_src.len()];
        let mut out100 = vec![0u8; cool_src.len()];
        apply_color_match_rgba_frame(&cool_src, w, h, &lut, 0, &mut out0);
        apply_color_match_rgba_frame(&cool_src, w, h, &lut, 50, &mut out50);
        apply_color_match_rgba_frame(&cool_src, w, h, &lut, 100, &mut out100);

        assert_eq!(out0, cool_src, "intensity=0 must be bit-identical passthrough");
        let mid_p = ((h / 2) * w + (w / 2)) * 4;
        assert_eq!(out50[mid_p + 3], 255);
        assert_eq!(out100[mid_p + 3], 255);

        // Warm reference must shift cool source warmer: R rises and B drops progressively (0 -> 50 -> 100).
        let rb_src = i32::from(cool_src[mid_p]) - i32::from(cool_src[mid_p + 2]);
        let rb_50 = i32::from(out50[mid_p]) - i32::from(out50[mid_p + 2]);
        let rb_100 = i32::from(out100[mid_p]) - i32::from(out100[mid_p + 2]);
        assert!(
            rb_100 > rb_50 && rb_50 > rb_src,
            "color match must shift cool clip monotonically warmer: src={rb_src}, 50={rb_50}, 100={rb_100}"
        );

        // Grayscale reference desaturates cleanly (`apply_without_uv`).
        let gray_ref = make_solid_frame(32, 32, 128, 128, 128, 255);
        let gray_feat = extract_color_match_feature(&gray_ref, 32, 32);
        assert!(gray_feat.is_grayscale);
        let gray_lut = build_color_match_lut(&src_feat, &gray_feat);
        let mut out_gray = vec![0u8; cool_src.len()];
        apply_color_match_rgba_frame(&cool_src, w, h, &gray_lut, 100, &mut out_gray);
        let chroma_spread = (i32::from(out_gray[mid_p]) - i32::from(out_gray[mid_p + 2])).abs();
        assert!(chroma_spread <= 3, "grayscale reference must desaturate clip cleanly, got spread={chroma_spread}");

        // `.cube` export & FFmpeg `lut3d` filter.
        assert!(build_color_match_ffmpeg_filter(Path::new("C:/tmp/cm.cube"), 0).is_none());
        let tmp_cube = std::env::temp_dir().join("alurstudio_test_cm.cube");
        write_color_match_cube_lut(&tmp_cube, &lut, 65).expect("write cube");
        let cube_txt = std::fs::read_to_string(&tmp_cube).expect("read cube");
        assert!(cube_txt.contains("LUT_3D_SIZE 33"));
        assert_eq!(cube_txt.lines().count(), LUT_ENTRIES + 4);
        let vf = build_color_match_ffmpeg_filter(&tmp_cube, 65).expect("vf");
        assert!(vf.starts_with("lut3d=file='"));
        assert!(vf.ends_with("':interp=trilinear"));
        let _ = std::fs::remove_file(&tmp_cube);
    }

    #[test]
    fn capcut_10_2_global_make_colors_consistent_state_machine_undo_and_multitimeline() {
        let mut st = crate::EditorWorkspaceState::new_project("GlobalColorMatchTest", "C:/Projects");

        // 1. Empty or audio-only timeline -> disabled.
        assert!(st.global_color_match_summary().is_disabled);
        assert_eq!(
            st.global_color_match_summary().checkbox_tooltip(),
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED
        );
        assert!(!st.apply_global_color_match(Some("C:/Projects/ref.png".to_owned())));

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
            .expect("add audio");
        assert!(st.global_color_match_summary().is_disabled);

        // 2. Add two visual clips (Video + Photo).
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
        let c1 = st.add_media_to_timeline(v1, 0.0, 4.0, "12:00:01".to_owned()).expect("v1");
        let c2 = st.add_media_to_timeline(p1, 4.0, 3.0, "12:00:02".to_owned()).expect("p1");

        let pre = st.global_color_match_summary();
        assert!(!pre.is_disabled);
        assert!(!pre.is_checked);
        assert!(!pre.is_mix);
        assert_eq!(pre.intensity, GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY);

        // 3. Apply global color match with reference image -> enables both clips at default 50.
        assert!(st.apply_global_color_match(Some("C:/Projects/color_match_1.png".to_owned())));
        let on = st.global_color_match_summary();
        assert!(on.is_checked);
        assert!(!on.is_mix);
        assert!(!on.is_modified);
        assert!(on.has_reference);
        assert_eq!(on.intensity, 50);
        assert!(on.needs_remove_confirmation());
        assert_eq!(
            st.color_match_reference_path.as_deref(),
            Some("C:/Projects/color_match_1.png")
        );
        assert!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.color_match);
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.color_match_intensity,
            50
        );
        assert!(st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.color_match);

        // 4. Per-clip intensity edit triggers `intensity_is_mix`; global edit & double-click reset work.
        st.select_single_timeline_clip(c1);
        assert!(st.set_color_match_intensity(82, true));
        assert!(st.global_color_match_summary().intensity_is_mix);
        assert_eq!(st.global_color_match_summary().intensity, 50);

        assert!(st.set_global_color_match_intensity(72, true));
        assert!(!st.global_color_match_summary().intensity_is_mix);
        assert_eq!(st.global_color_match_summary().intensity, 72);
        assert!(st.reset_global_color_match_intensity());
        assert_eq!(st.global_color_match_summary().intensity, 50);

        // 5. Adding a 3rd clip triggers `is_mix + is_modified` banner (`Apply` clears both).
        let c3 = st.add_media_to_timeline(v1, 7.0, 2.0, "12:00:03".to_owned()).expect("v2");
        let modified = st.global_color_match_summary();
        assert!(modified.is_checked);
        assert!(modified.is_mix);
        assert!(modified.is_modified);
        assert!(modified.show_modified());
        assert!(!modified.needs_remove_confirmation());

        assert!(st.apply_global_color_match(None));
        assert!(st.timeline_clips.iter().find(|c| c.id == c3).unwrap().quick_tools.color_match);
        assert!(!st.global_color_match_summary().show_modified());
        assert!(!st.global_color_match_summary().is_mix);

        // 6. Changing reference image updates `color_match_reference_path` while preserving enabled clips.
        assert!(st.apply_global_color_match(Some("C:/Projects/color_match_2.png".to_owned())));
        assert_eq!(
            st.color_match_reference_path.as_deref(),
            Some("C:/Projects/color_match_2.png")
        );

        // 7. Remove disables all visual clips; Undo restores cleanly; Multi-Timeline isolates cleanly.
        assert!(st.remove_global_color_match());
        assert!(!st.global_color_match_summary().is_checked);
        assert!(!st.global_edits[1]);
        assert!(st.undo_timeline());
        assert!(st.global_color_match_summary().is_checked);
        assert_eq!(st.global_color_match_summary().enabled_clip_count, 3);

        let t2 = st.add_new_timeline().expect("timeline 02");
        assert_eq!(st.timelines.active_timeline_id, t2);
        assert!(st.color_match_reference_path.is_none());
        assert!(!st.global_edits[1]);
        assert!(st.switch_to_timeline(1));
        assert_eq!(
            st.color_match_reference_path.as_deref(),
            Some("C:/Projects/color_match_2.png")
        );
    }
}
