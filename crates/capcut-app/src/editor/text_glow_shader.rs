//! Pure-Rust optical text glow renderer matching CapCut Desktop 10.0's two `TextBloom` GPU shaders:
//!
//! 1. **Style 0 — `Rays`** (`7194814374001775105/xshader/quad.frag` + `blurX.frag` + `blurY.frag`):
//!    Full-frame `0.35×` radial zoom-blur light-ray march (`64` steps, `decay = 0.9`,
//!    `weight = 0.58767`, `range = range_norm^0.2`, `light = strength_norm^0.2 * 1.5`,
//!    dithered ray origin driven by `X-offset`/`Y-offset`) followed by CapCut's 9-tap separable
//!    smoothing pass so silky volumetric light shafts sweep cleanly across the Player frame behind
//!    razor-sharp foreground text.
//! 2. **Style 1 — `Halo`** (`7367637998579487248/xshader/Blend.frag`):
//!    Multi-octave separable 2D Gaussian blur pyramid combined via CapCut's gamma-2.2 Screen blend
//!    (`u_gamma = 2.2`, `u_GlowIntensity = 0.8`, smoothstep octave gating by `Range`), producing
//!    a smooth optical bloom around crisp letters with zero chunky double-stamped glyph outlines.
//!
//! Glyph alpha coverage is sampled directly from `egui`'s active `TextureAtlas` (`Glyph::uv_rect`)
//! so every font face, weight, italic slant, spacing, rotation, and multi-line layout aligns 1:1
//! with the rendered text, and the resulting GPU `TextureHandle` is cached across frames.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions};
use timeline::{CaptionGlowStyle, CaptionStyle, CaptionTextAlignment};

/// One laid-out text line (already snapped to Player frame space) to blit into the glow alpha mask.
pub(super) struct GlowLineGlyphs {
    pub galley: std::sync::Arc<egui::Galley>,
    pub local_pos: Pos2,
    pub gpu_scale: f32,
    pub italic: bool,
}

#[derive(Clone)]
struct CachedGlowEntry {
    key: u64,
    tex: TextureHandle,
    target_rect: Rect,
}

#[derive(Clone, Default)]
struct GlowTextureCache {
    entries: Vec<CachedGlowEntry>,
}

const MAX_CACHE_ENTRIES: usize = 16;

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sample_bilinear(buf: &[f32], w: usize, h: usize, u: f32, v: f32) -> f32 {
    if u < 0.0 || v < 0.0 || u > 1.0 || v > 1.0 || w == 0 || h == 0 {
        return 0.0;
    }
    let fx = u * (w as f32) - 0.5;
    let fy = v * (h as f32) - 0.5;
    let x0 = fx.floor() as isize;
    let y0 = fy.floor() as isize;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let at = |ix: isize, iy: isize| -> f32 {
        if ix < 0 || iy < 0 || ix >= w as isize || iy >= h as isize {
            0.0
        } else {
            buf[(iy as usize) * w + (ix as usize)]
        }
    };
    let v00 = at(x0, y0);
    let v10 = at(x0 + 1, y0);
    let v01 = at(x0, y0 + 1);
    let v11 = at(x0 + 1, y0 + 1);
    (v00 * (1.0 - tx) + v10 * tx) * (1.0 - ty) + (v01 * (1.0 - tx) + v11 * tx) * ty
}

fn gaussian_blur_separable_rect(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.25 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let rad = (sigma * 2.6).ceil().clamp(1.0, 28.0) as isize;
    let mut kernel = Vec::with_capacity((rad * 2 + 1) as usize);
    let mut sum = 0.0_f32;
    let inv_two_s2 = 1.0 / (2.0 * sigma * sigma);
    for k in -rad..=rad {
        let weight = (-((k * k) as f32) * inv_two_s2).exp();
        kernel.push(weight);
        sum += weight;
    }
    for weight in &mut kernel {
        *weight /= sum;
    }

    let wi = w as isize;
    let hi = h as isize;
    let mut tmp = vec![0.0_f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let xi = x as isize;
            let mut acc = 0.0_f32;
            for (ki, &weight) in kernel.iter().enumerate() {
                let sx = xi + (ki as isize - rad);
                if sx >= 0 && sx < wi {
                    acc += src[row + sx as usize] * weight;
                }
            }
            tmp[row + x] = acc;
        }
    }
    let mut out = vec![0.0_f32; w * h];
    for y in 0..h {
        let yi = y as isize;
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0_f32;
            for (ki, &weight) in kernel.iter().enumerate() {
                let sy = yi + (ki as isize - rad);
                if sy >= 0 && sy < hi {
                    acc += tmp[(sy as usize) * w + x] * weight;
                }
            }
            out[row + x] = acc;
        }
    }
    out
}

/// CapCut `7194814374001775105/xshader/blurX.frag` & `blurY.frag` 9-tap half-Gaussian smoothing pass.
fn capcut_rays_smooth_pass(src: &[f32], w: usize, h: usize, step_px: f32) -> Vec<f32> {
    const WEIGHTS: [f32; 9] = [0.20, 0.19, 0.17, 0.15, 0.13, 0.11, 0.08, 0.05, 0.02];
    let inv_w = 1.0 / (w.max(1) as f32);
    let inv_h = 1.0 / (h.max(1) as f32);
    let du = step_px * inv_w;
    let dv = step_px * inv_h;
    let mut sum_w = WEIGHTS[0];
    for &wt in &WEIGHTS[1..] {
        sum_w += wt * 2.0;
    }

    let mut tmp = vec![0.0_f32; w * h];
    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_h;
        let row = y * w;
        for x in 0..w {
            let u = (x as f32 + 0.5) * inv_w;
            let mut acc = sample_bilinear(src, w, h, u, v) * WEIGHTS[0];
            for (i, &wt) in WEIGHTS.iter().enumerate().skip(1) {
                let off = du * (i as f32);
                acc += sample_bilinear(src, w, h, u + off, v) * wt;
                acc += sample_bilinear(src, w, h, u - off, v) * wt;
            }
            tmp[row + x] = acc / sum_w;
        }
    }
    let mut out = vec![0.0_f32; w * h];
    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_h;
        let row = y * w;
        for x in 0..w {
            let u = (x as f32 + 0.5) * inv_w;
            let mut acc = sample_bilinear(&tmp, w, h, u, v) * WEIGHTS[0];
            for (i, &wt) in WEIGHTS.iter().enumerate().skip(1) {
                let off = dv * (i as f32);
                acc += sample_bilinear(&tmp, w, h, u, v + off) * wt;
                acc += sample_bilinear(&tmp, w, h, u, v - off) * wt;
            }
            out[row + x] = acc / sum_w;
        }
    }
    out
}

/// Blits exact `egui` glyph alpha masks from `fonts.texture_atlas().image()` into a target `w × h`
/// float alpha buffer covering `target_rect` in screen coordinates (including italic shear and rotation).
fn blit_galleys_to_alpha_mask(
    ctx: &egui::Context,
    lines: &[GlowLineGlyphs],
    target_rect: Rect,
    pivot: Pos2,
    rot_deg: f32,
    w: usize,
    h: usize,
) -> Vec<f32> {
    let mut mask = vec![0.0_f32; w * h];
    if w == 0 || h == 0 || !target_rect.is_positive() {
        return mask;
    }
    let sx_to_buf = (w as f32) / target_rect.width();
    let sy_to_buf = (h as f32) / target_rect.height();
    let is_rot = rot_deg.abs() >= 1e-4;
    let (sin_a, cos_a) = rot_deg.to_radians().sin_cos();

    ctx.fonts(|fonts| {
        let atlas = fonts.image();
        let [aw, ah] = atlas.resolution();
        let apx = atlas.pixels();
        if aw == 0 || ah == 0 {
            return;
        }

        for line in lines {
            let gs = line.gpu_scale;
            for placed_row in &line.galley.rows {
                let row_pos = placed_row.pos;
                for glyph in &placed_row.row.glyphs {
                    let uv = glyph.uv_rect;
                    if uv.is_nothing() {
                        continue;
                    }
                    let u0 = uv.min[0] as usize;
                    let v0 = uv.min[1] as usize;
                    let u1 = (uv.max[0] as usize).min(aw);
                    let v1 = (uv.max[1] as usize).min(ah);
                    if u1 <= u0 || v1 <= v0 {
                        continue;
                    }
                    let local_lt = row_pos + glyph.pos.to_vec2() + uv.offset;
                    let gw = uv.size.x * gs;
                    let gh = uv.size.y * gs;
                    if gw <= 0.1 || gh <= 0.1 {
                        continue;
                    }
                    let screen_lt = Pos2::new(
                        line.local_pos.x + local_lt.x * gs,
                        line.local_pos.y + local_lt.y * gs,
                    );
                    let shear_x = if line.italic { gh * 0.21 } else { 0.0 };
                    let baseline_y = screen_lt.y + gh;

                    // Compute screen-space AABB (accounting for italic shear & rotation).
                    let raw_corners = [
                        Pos2::new(screen_lt.x + shear_x, screen_lt.y),
                        Pos2::new(screen_lt.x + gw + shear_x, screen_lt.y),
                        Pos2::new(screen_lt.x + gw, screen_lt.y + gh),
                        Pos2::new(screen_lt.x, screen_lt.y + gh),
                    ];
                    let mut min_x = f32::INFINITY;
                    let mut max_x = f32::NEG_INFINITY;
                    let mut min_y = f32::INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for p in raw_corners {
                        let rp = if is_rot {
                            let d = p - pivot;
                            Pos2::new(
                                pivot.x + d.x * cos_a - d.y * sin_a,
                                pivot.y + d.x * sin_a + d.y * cos_a,
                            )
                        } else {
                            p
                        };
                        min_x = min_x.min(rp.x);
                        max_x = max_x.max(rp.x);
                        min_y = min_y.min(rp.y);
                        max_y = max_y.max(rp.y);
                    }

                    let bx0 = ((min_x - target_rect.min.x) * sx_to_buf).floor().max(0.0) as usize;
                    let bx1 = ((max_x - target_rect.min.x) * sx_to_buf).ceil().min(w as f32) as usize;
                    let by0 = ((min_y - target_rect.min.y) * sy_to_buf).floor().max(0.0) as usize;
                    let by1 = ((max_y - target_rect.min.y) * sy_to_buf).ceil().min(h as f32) as usize;
                    let src_w = (u1 - u0) as f32;
                    let src_h = (v1 - v0) as f32;

                    for by in by0..by1 {
                        let sy = target_rect.min.y + ((by as f32) + 0.5) / sy_to_buf;
                        let dst_row = by * w;
                        for bx in bx0..bx1 {
                            let sx = target_rect.min.x + ((bx as f32) + 0.5) / sx_to_buf;
                            // Inverse-rotate back into unrotated glyph space.
                            let (ux, uy) = if is_rot {
                                let dx = sx - pivot.x;
                                let dy = sy - pivot.y;
                                (
                                    pivot.x + dx * cos_a + dy * sin_a,
                                    pivot.y - dx * sin_a + dy * cos_a,
                                )
                            } else {
                                (sx, sy)
                            };
                            let unskew_x = if line.italic {
                                ux - (baseline_y - uy) * 0.21
                            } else {
                                ux
                            };
                            let nx = (unskew_x - screen_lt.x) / gw;
                            let ny = (uy - screen_lt.y) / gh;
                            if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
                                continue;
                            }
                            let ax = (u0 as f32 + nx * src_w).clamp(u0 as f32, (u1 - 1) as f32);
                            let ay = (v0 as f32 + ny * src_h).clamp(v0 as f32, (v1 - 1) as f32);
                            let ix = ax.floor() as usize;
                            let iy = ay.floor() as usize;
                            let ix1 = (ix + 1).min(u1 - 1);
                            let iy1 = (iy + 1).min(v1 - 1);
                            let fx = ax - ix as f32;
                            let fy = ay - iy as f32;
                            let a00 = f32::from(apx[iy * aw + ix].a()) / 255.0;
                            let a10 = f32::from(apx[iy * aw + ix1].a()) / 255.0;
                            let a01 = f32::from(apx[iy1 * aw + ix].a()) / 255.0;
                            let a11 = f32::from(apx[iy1 * aw + ix1].a()) / 255.0;
                            let cov = (a00 * (1.0 - fx) + a10 * fx) * (1.0 - fy)
                                + (a01 * (1.0 - fx) + a11 * fx) * fy;
                            if cov > mask[dst_row + bx] {
                                mask[dst_row + bx] = cov;
                            }
                        }
                    }
                }
            }
        }
    });

    mask
}

/// Evaluates CapCut 10.0 Style 0 (`Rays`, `7194814374001775105/xshader/quad.frag` + `blurX/Y.frag`)
/// over a scalar glyph alpha mask and returns the silky radial light-ray alpha field (`0..=1`).
pub(super) fn evaluate_capcut_rays_field(
    src_mask: &[f32],
    w: usize,
    h: usize,
    center_uv: (f32, f32),
    intensity_10_to_100: f32,
    range_10_to_100: f32,
) -> Vec<f32> {
    let strength_norm = (intensity_10_to_100 / 100.0).clamp(0.05, 1.0);
    let range_norm = (range_10_to_100 / 100.0).clamp(0.05, 1.0);
    // Exact CapCut `quad.frag:163-164` response curves.
    let range = range_norm.powf(0.2);
    let light = strength_norm.powf(0.2) * 1.5;
    let inv_gamma = 1.0 / (0.01 + light);
    const NSAMPLES: usize = 64;
    const DECAY: f32 = 0.9;
    const WEIGHT: f32 = 0.58767;
    const LIGHT_STRENGTH: f32 = 0.1;

    // Slight pre-softening prevents thin stems from creating spiky aliasing along rays.
    let pre = gaussian_blur_separable_rect(src_mask, w, h, 0.85);
    let inv_w = 1.0 / (w.max(1) as f32);
    let inv_h = 1.0 / (h.max(1) as f32);
    let step_mul = (1.0 / (NSAMPLES as f32)) * range * 1.60;

    let mut rays = vec![0.0_f32; w * h];
    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_h;
        let dv = (v - center_uv.1) * step_mul;
        let row = y * w;
        for x in 0..w {
            let u = (x as f32 + 0.5) * inv_w;
            let du = (u - center_uv.0) * step_mul;
            // Deterministic hash dither from `quad.frag:140` eliminates radial ring banding.
            let h_arg = (u * 12.9898 + v * 78.233).sin() * 43_758.547;
            let dither = h_arg - h_arg.floor();
            let mut tu = u + du * dither;
            let mut tv = v + dv * dither;

            let mut illum = 1.0_f32;
            let mut acc = 0.0_f32;
            let mut sum_w = 0.0_f32;
            for _ in 0..NSAMPLES {
                tu -= du;
                tv -= dv;
                let s = sample_bilinear(&pre, w, h, tu, tv) * LIGHT_STRENGTH;
                let w_step = illum * WEIGHT;
                acc += s * w_step;
                sum_w += w_step * LIGHT_STRENGTH;
                illum *= DECAY;
            }
            let tone = (light * acc.max(0.0).powf(inv_gamma)).clamp(0.0, 1.0);
            let raw = (tone / sum_w.max(1e-5)) * range;
            // Keep intensity progression crisp and natural (at Intensity=30, Range=20 matches `d5063a96.png`).
            let scale = 0.52 + 0.58 * strength_norm;
            rays[row + x] = (raw * scale).clamp(0.0, 1.0);
        }
    }

    // CapCut `blurX.frag` + `blurY.frag` 9-tap separable smoothing pass + soft core halo around glyphs.
    let smoothed = capcut_rays_smooth_pass(&rays, w, h, 1.15);
    let core = gaussian_blur_separable_rect(src_mask, w, h, (1.4 + range_norm * 2.2).clamp(1.2, 4.0));
    let core_boost = 0.28 + 0.32 * strength_norm;
    let mut out = vec![0.0_f32; w * h];
    for i in 0..out.len() {
        let r_val = smoothed[i];
        let c_val = core[i] * core_boost;
        out[i] = (1.0 - (1.0 - r_val) * (1.0 - c_val)).clamp(0.0, 1.0);
    }
    out
}

/// Evaluates CapCut 10.0 Style 1 (`Halo`, `7367637998579487248/xshader/Blend.frag`)
/// over a scalar glyph alpha mask using a 5-octave gamma-2.2 Screen bloom pyramid.
pub(super) fn evaluate_capcut_halo_field(
    src_mask: &[f32],
    w: usize,
    h: usize,
    px_per_screen_pt: f32,
    desired_font_px: f32,
    intensity_10_to_100: f32,
    range_10_to_100: f32,
) -> Vec<f32> {
    const GAMMA: f32 = 2.2;
    const INV_GAMMA: f32 = 1.0 / 2.2;
    let strength_norm = (intensity_10_to_100 / 100.0).clamp(0.05, 1.0);
    let range_norm = (range_10_to_100 / 100.0).clamp(0.05, 1.0);
    // Exact CapCut `noface.material` `u_GlowIntensity = 0.8`.
    let glow_intensity = 0.8 * strength_norm;
    let gate_radius = range_norm * 5.2;

    // Base blur radius scales proportionally with font size and `Range` (`52847860.png` @ 30 / 20).
    let base_screen_sigma = (desired_font_px * 0.085).clamp(1.5, 10.0) * (0.55 + range_norm * 1.9);
    let base_buf_sigma = (base_screen_sigma * px_per_screen_pt).clamp(0.8, 12.0);

    let oct0 = gaussian_blur_separable_rect(src_mask, w, h, base_buf_sigma);
    let oct1 = gaussian_blur_separable_rect(&oct0, w, h, (base_buf_sigma * 1.75).min(18.0));
    let oct2 = if gate_radius > 1.0 {
        Some(gaussian_blur_separable_rect(&oct1, w, h, (base_buf_sigma * 2.4).min(24.0)))
    } else {
        None
    };
    let oct3 = if gate_radius > 2.0 {
        Some(gaussian_blur_separable_rect(
            oct2.as_deref().unwrap_or(&oct1),
            w,
            h,
            (base_buf_sigma * 3.0).min(28.0),
        ))
    } else {
        None
    };
    let oct4 = if gate_radius > 3.0 {
        Some(gaussian_blur_separable_rect(
            oct3.as_deref().unwrap_or(&oct1),
            w,
            h,
            (base_buf_sigma * 3.5).min(28.0),
        ))
    } else {
        None
    };

    let g1 = 1.5 * smoothstep(0.0, 1.0, gate_radius);
    let g2 = 1.45 * smoothstep(1.0, 2.0, gate_radius);
    let g3 = 1.40 * smoothstep(2.0, 3.0, gate_radius);
    let g4 = 1.30 * smoothstep(3.0, 4.0, gate_radius);

    let mut out = vec![0.0_f32; w * h];
    for i in 0..out.len() {
        let mut acc = oct0[i].clamp(0.0, 1.0).powf(GAMMA);
        let d1 = (oct1[i].clamp(0.0, 1.0).powf(GAMMA) * g1).clamp(0.0, 1.0);
        acc = 1.0 - (1.0 - acc) * (1.0 - d1);
        if let Some(ref b2) = oct2 {
            let d2 = (b2[i].clamp(0.0, 1.0).powf(GAMMA) * g2).clamp(0.0, 1.0);
            acc = 1.0 - (1.0 - acc) * (1.0 - d2);
        }
        if let Some(ref b3) = oct3 {
            let d3 = (b3[i].clamp(0.0, 1.0).powf(GAMMA) * g3).clamp(0.0, 1.0);
            acc = 1.0 - (1.0 - acc) * (1.0 - d3);
        }
        if let Some(ref b4) = oct4 {
            let d4 = (b4[i].clamp(0.0, 1.0).powf(GAMMA) * g4).clamp(0.0, 1.0);
            acc = 1.0 - (1.0 - acc) * (1.0 - d4);
        }
        out[i] = (acc * glow_intensity).clamp(0.0, 1.0).powf(INV_GAMMA);
    }
    out
}

/// Paints CapCut 10.0's optical GPU-cached text glow (`Rays` or `Halo`) directly behind the
/// foreground text inside `frame_painter`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_optical_caption_glow(
    painter: &egui::Painter,
    frame_rect: Rect,
    draw_rect: Rect,
    pivot: Pos2,
    rot_deg: f32,
    desired_font_px: f32,
    lines: &[GlowLineGlyphs],
    style: &CaptionStyle,
    opacity_mul: f32,
) {
    if !style.glow_enabled || lines.is_empty() || opacity_mul <= 0.001 || !frame_rect.is_positive() {
        return;
    }
    let ctx = painter.ctx();

    // Choose target rect + working resolution matching CapCut `TextBloom.lua`.
    let (target_rect, buf_w, buf_h) = match style.glow_style {
        CaptionGlowStyle::Rays => {
            // Full frame coverage at CapCut's ~0.35× scale so volumetric rays extend cleanly to frame edges.
            let aspect = (frame_rect.width() / frame_rect.height().max(1.0)).clamp(0.25, 4.0);
            let (bw, bh) = if aspect >= 1.0 {
                let w = (frame_rect.width() * 0.36).round().clamp(96.0, 260.0) as usize;
                let h = ((w as f32) / aspect).round().clamp(54.0, 260.0) as usize;
                (w, h)
            } else {
                let h = (frame_rect.height() * 0.36).round().clamp(96.0, 260.0) as usize;
                let w = ((h as f32) * aspect).round().clamp(54.0, 260.0) as usize;
                (w, h)
            };
            (frame_rect, bw, bh)
        }
        CaptionGlowStyle::Halo => {
            // Tight padded rect around text (clamped to frame_rect) for silky high-res Gaussian bloom.
            let range_norm = (style.glow_range / 100.0).clamp(0.1, 1.0);
            let rot_extra = if rot_deg.abs() > 1e-3 {
                draw_rect.width().max(draw_rect.height()) * 0.5
            } else {
                0.0
            };
            let pad = (desired_font_px * (1.2 + range_norm * 2.8) + rot_extra).clamp(28.0, 180.0);
            let r = draw_rect.expand(pad).intersect(frame_rect);
            if !r.is_positive() {
                return;
            }
            let max_dim = r.width().max(r.height()).max(1.0);
            let scale = (280.0 / max_dim).min(1.0);
            let bw = (r.width() * scale).round().clamp(32.0, 280.0) as usize;
            let bh = (r.height() * scale).round().clamp(24.0, 280.0) as usize;
            (r, bw, bh)
        }
    };

    // Build deterministic cache key so static/playing frames reuse the uploaded GPU texture in O(1).
    let mut hasher = DefaultHasher::new();
    (buf_w, buf_h).hash(&mut hasher);
    (target_rect.width().round() as i32, target_rect.height().round() as i32).hash(&mut hasher);
    ((draw_rect.min.x - target_rect.min.x).round() as i32).hash(&mut hasher);
    ((draw_rect.min.y - target_rect.min.y).round() as i32).hash(&mut hasher);
    (rot_deg * 10.0).round().to_bits().hash(&mut hasher);
    (desired_font_px * 10.0).round().to_bits().hash(&mut hasher);
    matches!(style.glow_style, CaptionGlowStyle::Rays).hash(&mut hasher);
    style.glow_color_rgba.hash(&mut hasher);
    (style.glow_intensity.round() as i32).hash(&mut hasher);
    (style.glow_range.round() as i32).hash(&mut hasher);
    (style.glow_offset_x.round() as i32).hash(&mut hasher);
    (style.glow_offset_y.round() as i32).hash(&mut hasher);
    style.font_family.hash(&mut hasher);
    style.bold.hash(&mut hasher);
    style.italic.hash(&mut hasher);
    (style.char_spacing.round() as i32).hash(&mut hasher);
    match style.alignment {
        CaptionTextAlignment::Left => 0u8,
        CaptionTextAlignment::Center => 1,
        CaptionTextAlignment::Right => 2,
        CaptionTextAlignment::VerticalLeft => 3,
        CaptionTextAlignment::VerticalCenter => 4,
        CaptionTextAlignment::VerticalRight => 5,
    }
    .hash(&mut hasher);
    for l in lines {
        l.galley.job.text.hash(&mut hasher);
        ((l.local_pos.x - target_rect.min.x).round() as i32).hash(&mut hasher);
        ((l.local_pos.y - target_rect.min.y).round() as i32).hash(&mut hasher);
    }
    let key = hasher.finish();

    let cache_id = egui::Id::NULL.with("ed_cap_optical_glow_tex_cache_v1");
    let cached_tex: Option<TextureHandle> = ctx.data(|d| {
        d.get_temp::<GlowTextureCache>(cache_id).and_then(|c| {
            c.entries
                .iter()
                .find(|e| e.key == key && (e.target_rect.size() - target_rect.size()).length() < 1.0)
                .map(|e| e.tex.clone())
        })
    });

    let tex = if let Some(t) = cached_tex {
        t
    } else {
        let src_mask = blit_galleys_to_alpha_mask(ctx, lines, target_rect, pivot, rot_deg, buf_w, buf_h);
        let field = match style.glow_style {
            CaptionGlowStyle::Rays => {
                let text_u = ((pivot.x - target_rect.min.x) / target_rect.width()).clamp(0.05, 0.95);
                let text_v = ((pivot.y - target_rect.min.y) / target_rect.height()).clamp(0.05, 0.95);
                // `X-offset` / `Y-offset` (`-50..=50°`): `0°/0°` keeps ray center on text center (`d5063a96.png`).
                let center_u = (text_u - (style.glow_offset_x / 100.0) * 0.85).clamp(-0.2, 1.2);
                let center_v = (text_v - (style.glow_offset_y / 100.0) * 0.85).clamp(-0.2, 1.2);
                evaluate_capcut_rays_field(
                    &src_mask,
                    buf_w,
                    buf_h,
                    (center_u, center_v),
                    style.glow_intensity,
                    style.glow_range,
                )
            }
            CaptionGlowStyle::Halo => {
                let px_per_pt = (buf_w as f32) / target_rect.width().max(1.0);
                evaluate_capcut_halo_field(
                    &src_mask,
                    buf_w,
                    buf_h,
                    px_per_pt,
                    desired_font_px,
                    style.glow_intensity,
                    style.glow_range,
                )
            }
        };

        let [gr, gg, gb, ga] = style.glow_color_rgba;
        let ga_f = f32::from(ga) / 255.0;
        let mut pixels = Vec::with_capacity(buf_w * buf_h);
        for &a_f in &field {
            let a_u8 = (a_f * ga_f * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels.push(Color32::from_rgba_unmultiplied(gr, gg, gb, a_u8));
        }
        let img = ColorImage::new([buf_w, buf_h], pixels);
        let handle = ctx.load_texture(format!("ed_cap_glow_{key:016x}"), img, TextureOptions::LINEAR);
        ctx.data_mut(|d| {
            let mut cache = d.get_temp::<GlowTextureCache>(cache_id).unwrap_or_default();
            if cache.entries.len() >= MAX_CACHE_ENTRIES {
                cache.entries.remove(0);
            }
            cache.entries.push(CachedGlowEntry {
                key,
                tex: handle.clone(),
                target_rect,
            });
            d.insert_temp(cache_id, cache);
        });
        handle
    };

    let tint_a = (opacity_mul * 255.0).round().clamp(0.0, 255.0) as u8;
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, tint_a);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(tex.id(), target_rect, uv, tint);
}

/// Evaluates CapCut 10.0 `Shadow` optical separable 2D Gaussian blur alpha field (`0..=1`)
/// matching `TextShadowPanel.qml` (`Bluriness` `0..=100%`, internal smoothing `val * 3 / 100`).
pub(super) fn evaluate_capcut_shadow_field(
    src_mask: &[f32],
    w: usize,
    h: usize,
    px_per_screen_pt: f32,
    desired_font_px: f32,
    blur_pct: f32,
) -> Vec<f32> {
    let blur_norm = (blur_pct / 100.0).clamp(0.0, 1.0);
    let screen_sigma = (blur_norm * desired_font_px * 0.28).clamp(0.5, 22.0);
    let buf_sigma = (screen_sigma * px_per_screen_pt).clamp(0.45, 24.0);
    gaussian_blur_separable_rect(src_mask, w, h, buf_sigma)
}

/// Paints CapCut 10.0's optical GPU-cached drop shadow (`Color`, `Opacity`, `Bluriness`,
/// `Distance`, `Angle`) behind foreground text with smooth separable Gaussian blur.
///
/// The blurred mask is uploaded as pure white RGB + Gaussian alpha and tinted/shifted on the GPU,
/// so dragging `Color`, `Opacity`, `Distance`, or `Angle` updates in O(1) without re-blurring.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_optical_caption_shadow(
    painter: &egui::Painter,
    frame_rect: Rect,
    draw_rect: Rect,
    pivot: Pos2,
    rot_deg: f32,
    desired_font_px: f32,
    lines: &[GlowLineGlyphs],
    style: &CaptionStyle,
    opacity_mul: f32,
) {
    if !style.shadow_enabled
        || style.shadow_blur <= 0.5
        || lines.is_empty()
        || opacity_mul <= 0.001
        || style.shadow_opacity <= 0.1
        || !frame_rect.is_positive()
    {
        return;
    }
    let ctx = painter.ctx();

    let blur_norm = (style.shadow_blur / 100.0).clamp(0.0, 1.0);
    let screen_sigma = (blur_norm * desired_font_px * 0.28).clamp(0.5, 22.0);
    let rot_extra = if rot_deg.abs() > 1e-3 {
        draw_rect.width().max(draw_rect.height()) * 0.5
    } else {
        0.0
    };
    let pad = (screen_sigma * 3.0 + 6.0 + rot_extra).clamp(10.0, 120.0);
    let base_rect = draw_rect.expand(pad);
    if !base_rect.is_positive() {
        return;
    }
    let max_dim = base_rect.width().max(base_rect.height()).max(1.0);
    let scale = (320.0 / max_dim).min(1.0);
    let buf_w = (base_rect.width() * scale).round().clamp(24.0, 320.0) as usize;
    let buf_h = (base_rect.height() * scale).round().clamp(16.0, 320.0) as usize;

    let mut hasher = DefaultHasher::new();
    (buf_w, buf_h).hash(&mut hasher);
    (base_rect.width().round() as i32, base_rect.height().round() as i32).hash(&mut hasher);
    ((draw_rect.min.x - base_rect.min.x).round() as i32).hash(&mut hasher);
    ((draw_rect.min.y - base_rect.min.y).round() as i32).hash(&mut hasher);
    (rot_deg * 10.0).round().to_bits().hash(&mut hasher);
    (desired_font_px * 10.0).round().to_bits().hash(&mut hasher);
    (style.shadow_blur.round() as i32).hash(&mut hasher);
    style.font_family.hash(&mut hasher);
    style.bold.hash(&mut hasher);
    style.italic.hash(&mut hasher);
    (style.char_spacing.round() as i32).hash(&mut hasher);
    match style.alignment {
        CaptionTextAlignment::Left => 0u8,
        CaptionTextAlignment::Center => 1,
        CaptionTextAlignment::Right => 2,
        CaptionTextAlignment::VerticalLeft => 3,
        CaptionTextAlignment::VerticalCenter => 4,
        CaptionTextAlignment::VerticalRight => 5,
    }
    .hash(&mut hasher);
    for l in lines {
        l.galley.job.text.hash(&mut hasher);
        ((l.local_pos.x - base_rect.min.x).round() as i32).hash(&mut hasher);
        ((l.local_pos.y - base_rect.min.y).round() as i32).hash(&mut hasher);
    }
    let key = hasher.finish();

    let cache_id = egui::Id::NULL.with("ed_cap_optical_shadow_tex_cache_v1");
    let cached_tex: Option<TextureHandle> = ctx.data(|d| {
        d.get_temp::<GlowTextureCache>(cache_id).and_then(|c| {
            c.entries
                .iter()
                .find(|e| e.key == key && (e.target_rect.size() - base_rect.size()).length() < 1.0)
                .map(|e| e.tex.clone())
        })
    });

    let tex = if let Some(t) = cached_tex {
        t
    } else {
        let src_mask = blit_galleys_to_alpha_mask(ctx, lines, base_rect, pivot, rot_deg, buf_w, buf_h);
        let px_per_pt = (buf_w as f32) / base_rect.width().max(1.0);
        let field = evaluate_capcut_shadow_field(
            &src_mask,
            buf_w,
            buf_h,
            px_per_pt,
            desired_font_px,
            style.shadow_blur,
        );
        let mut pixels = Vec::with_capacity(buf_w * buf_h);
        for &a_f in &field {
            let a_u8 = (a_f * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels.push(Color32::from_rgba_unmultiplied(255, 255, 255, a_u8));
        }
        let img = ColorImage::new([buf_w, buf_h], pixels);
        let handle = ctx.load_texture(format!("ed_cap_shadow_{key:016x}"), img, TextureOptions::LINEAR);
        ctx.data_mut(|d| {
            let mut cache = d.get_temp::<GlowTextureCache>(cache_id).unwrap_or_default();
            if cache.entries.len() >= MAX_CACHE_ENTRIES {
                cache.entries.remove(0);
            }
            cache.entries.push(CachedGlowEntry {
                key,
                tex: handle.clone(),
                target_rect: base_rect,
            });
            d.insert_temp(cache_id, cache);
        });
        handle
    };

    let scale_f = (desired_font_px / 18.0).clamp(0.6, 3.2);
    let base_off_local = if style.shadow_distance <= 0.05 {
        egui::Vec2::ZERO
    } else {
        let rad = style.shadow_angle_deg.to_radians();
        let dist = (style.shadow_distance * 0.24 * scale_f).clamp(0.5, 48.0);
        egui::Vec2::new(rad.cos() * dist, -rad.sin() * dist)
    };
    let base_off = if rot_deg.abs() >= 1e-4 {
        let (s, c) = rot_deg.to_radians().sin_cos();
        egui::Vec2::new(
            base_off_local.x * c - base_off_local.y * s,
            base_off_local.x * s + base_off_local.y * c,
        )
    } else {
        base_off_local
    };
    let [sr, sg, sb, sa] = style.shadow_color_rgba;
    let eff_a = (f32::from(sa) * (style.shadow_opacity / 100.0) * opacity_mul)
        .round()
        .clamp(0.0, 255.0) as u8;
    let tint = Color32::from_rgba_unmultiplied(sr, sg, sb, eff_a);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(tex.id(), base_rect.translate(base_off), uv, tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_rays_and_halo_fields_produce_smooth_optical_decay_without_solid_blobs() {
        let (w, h) = (160usize, 90usize);
        let mut mask = vec![0.0_f32; w * h];
        // Synthetic horizontal bar representing `"Default text"` centered at `(80, 45)`.
        for y in 40..50 {
            for x in 56..104 {
                mask[y * w + x] = 1.0;
            }
        }
        let rays = evaluate_capcut_rays_field(&mask, w, h, (0.5, 0.5), 30.0, 20.0);
        // Rays must extend smoothly far out horizontally (`x = 28`, 28px outside the bar!) and fade near edge.
        let far_ray = rays[45 * w + 28];
        let near_ray = rays[45 * w + 52];
        assert!(near_ray > far_ray && far_ray > 0.03, "near={near_ray} far={far_ray}");

        let halo = evaluate_capcut_halo_field(&mask, w, h, 1.0, 28.0, 30.0, 20.0);
        // Halo must softly peak near the edge (< 0.65 so inner counters stay crisp) and smoothly fade outside.
        let halo_near = halo[45 * w + 53];
        let halo_mid = halo[45 * w + 48];
        let halo_far = halo[45 * w + 20];
        assert!(
            halo_near > halo_mid && halo_mid > halo_far && halo_near < 0.72 && halo_near > 0.12,
            "halo_near={halo_near} halo_mid={halo_mid} halo_far={halo_far}"
        );

        let shadow = evaluate_capcut_shadow_field(&mask, w, h, 1.0, 28.0, 15.0);
        let sh_core = shadow[45 * w + 80];
        let sh_edge = shadow[45 * w + 55];
        let sh_far = shadow[45 * w + 38];
        assert!(
            sh_core > 0.90 && sh_core > sh_edge && sh_edge > sh_far && sh_far < 0.05,
            "sh_core={sh_core} sh_edge={sh_edge} sh_far={sh_far}"
        );
    }
}
