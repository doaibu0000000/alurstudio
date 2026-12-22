//! Pure-Rust supersampled procedural thumbnail generator for CapCut 10.0's 22
//! `Text > Basic > Preset style` `Aa` cards (`TextPresetPanel.qml`).
//!
//! Renders each card at `80×80` (2× HiDPI for crisp `40×40` logical tiles) with:
//! - Heavy geometric sans-serif `Aa` vector silhouette (`x=9..55, y=20..45` in `64×64` space)
//! - Exact Euclidean distance-field outer stroke dilation (zero notches or gaps)
//! - Crisp bilinear-shifted offset drop shadows (`-45°`, `distance=8`)
//! - True separable 2D Gaussian blur for fuzzy black shadow (`blur=50, distance=0`)
//!   and luminous dual-sigma neon glows (`#FF0855`, `#FFDC00`, `#00E200`)
//! - Exact `LVColor.Fill_Background_Level5` (`#3B3B3B`) base + alpha-composited plates
//!   (`#FFFFFF @ 50%` translucent grey, `#FFDC00`, `#8100FF`, `#FFFFFF`, `#000000`)
//! - Smooth anti-aliased `8px` (`16px` @ 2×) rounded-rectangle `OpacityMask`.

use std::sync::Arc;

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use timeline::{TEXT_PRESET_STYLES, TextPresetStyleSpec};

use crate::svg_icons::{DrawOp, rasterize_linear_rect};

/// Internal 2× HiDPI raster resolution (`80×80` -> displayed at `40×40` logical px).
pub(super) const PRESET_THUMB_DIM: usize = 80;
/// Logical corner radius `8.0px` scaled 2× to physical pixels (`16.0px`).
const PRESET_THUMB_RADIUS_PX: f32 = 16.0;
/// `LVColor.Fill_Background_Level5` (`#3B3B3B`).
const CARD_BASE_RGB: [f32; 3] = [0x3B as f32 / 255.0, 0x3B as f32 / 255.0, 0x3B as f32 / 255.0];

/// Clean-room ultra-bold geometric sans-serif `"Aa"` vector path in `64×64` coordinates
/// matching CapCut 10.0's `Text > Basic > Preset style` thumbnail proportions
/// (`A`: `x=8.8..35.4, y=20.0..44.6`, `a`: `x=36.8..54.8, y=26.0..44.9`).
const AA_GLYPH_SVG_PATH: &str = "\
M 17.4 20.0 L 26.6 20.0 L 35.4 44.6 L 28.0 44.6 L 26.6 40.0 L 17.2 40.0 L 15.8 44.6 L 8.6 44.6 Z \
M 21.9 26.3 L 18.8 35.1 L 25.0 35.1 Z \
M 45.8 25.9 C 51.6 25.9 54.5 28.4 54.5 33.4 L 54.5 41.2 C 54.5 42.6 54.7 43.7 55.1 44.6 L 48.9 44.6 C 48.6 43.9 48.5 43.2 48.4 42.4 C 46.9 44.1 44.8 45.0 42.2 45.0 C 38.4 45.0 36.1 42.9 36.1 39.6 C 36.1 36.0 38.7 34.1 43.9 33.6 L 48.0 33.1 L 48.0 32.5 C 48.0 30.8 47.0 30.0 45.1 30.0 C 43.5 30.0 42.4 30.7 42.1 32.0 L 36.7 31.4 C 37.4 27.8 40.6 25.9 45.8 25.9 Z \
M 48.0 36.7 L 45.2 37.1 C 43.1 37.4 42.2 38.1 42.2 39.3 C 42.2 40.5 43.1 41.2 44.4 41.2 C 46.6 41.2 48.0 39.8 48.0 37.5 Z";

const AA_GLYPH_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: AA_GLYPH_SVG_PATH,
    color: Color32::WHITE,
}];

/// Returns cached `80×80` GPU textures for all 22 `TEXT_PRESET_STYLES`, creating them once per context.
pub(super) fn preset_style_textures(ctx: &egui::Context) -> Arc<Vec<TextureHandle>> {
    let cache_id = egui::Id::NULL.with("ed_cap_preset_style_thumb_textures_v1");
    if let Some(cached) = ctx.data(|d| d.get_temp::<Arc<Vec<TextureHandle>>>(cache_id)) {
        if cached.len() == TEXT_PRESET_STYLES.len() {
            return cached;
        }
    }
    let aa_mask = rasterize_aa_mask();
    let handles: Vec<TextureHandle> = TEXT_PRESET_STYLES
        .iter()
        .enumerate()
        .map(|(idx, spec)| {
            let img = rasterize_preset_style_card_with_mask(spec, &aa_mask);
            ctx.load_texture(
                format!("ed_cap_preset_style_card_{idx:02}"),
                img,
                TextureOptions::LINEAR,
            )
        })
        .collect();
    let arc = Arc::new(handles);
    ctx.data_mut(|d| d.insert_temp(cache_id, arc.clone()));
    arc
}

/// Returns cached `124×124` (2× HiDPI for `62×62` tiles) CapCut 10.0 `Text > Basic > Glow`
/// style thumbnails (`[0]` = `Rays` radial light beams, `[1]` = `Halo` soft Gaussian bloom).
pub(super) fn glow_style_textures(ctx: &egui::Context) -> [TextureHandle; 2] {
    let cache_id = egui::Id::NULL.with("ed_cap_glow_style_thumb_textures_v1");
    if let Some(cached) = ctx.data(|d| d.get_temp::<[TextureHandle; 2]>(cache_id)) {
        return cached;
    }
    let rays_img = rasterize_glow_style_card(true);
    let halo_img = rasterize_glow_style_card(false);
    let pair = [
        ctx.load_texture("ed_cap_glow_style_rays", rays_img, TextureOptions::LINEAR),
        ctx.load_texture("ed_cap_glow_style_halo", halo_img, TextureOptions::LINEAR),
    ];
    ctx.data_mut(|d| d.insert_temp(cache_id, pair.clone()));
    pair
}

/// Pure helper rasterizing CapCut 10.0's `62×62` (@2× = `124×124`) Glow `Aa` style thumbnail.
pub(super) fn rasterize_glow_style_card(is_rays: bool) -> ColorImage {
    const N: usize = 124;
    const RADIUS_PX: f32 = 16.0;
    // Scale `Aa` to ~78% centered inside the 124×124 tile so rays & halo breathe cleanly around it
    // without colliding with the top-left VIP diamond badge (`d5063a96.png`).
    let inner_n: usize = 96;
    let pad = (N - inner_n) / 2;
    let small = rasterize_linear_rect(64.0, 64.0, inner_n, inner_n, AA_GLYPH_OPS);
    let small_px = small.pixels();
    let mut aa_mask = vec![0.0_f32; N * N];
    for sy in 0..inner_n {
        for sx in 0..inner_n {
            aa_mask[(sy + pad) * N + (sx + pad)] = (small_px[sy * inner_n + sx].a() as f32) / 255.0;
        }
    }

    let mut buf = vec![CARD_BASE_RGB; N * N];
    if is_rays {
        // Volumetric radial zoom-blur light rays radiating from slightly above center behind `Aa`.
        let cx = (N as f32) * 0.50;
        let cy = (N as f32) * 0.44;
        let mut rays = vec![0.0_f32; N * N];
        const STEPS: usize = 24;
        for y in 0..N {
            let dy = (y as f32 + 0.5) - cy;
            for x in 0..N {
                let dx = (x as f32 + 0.5) - cx;
                let mut acc = 0.0_f32;
                let mut w_sum = 0.0_f32;
                for s in 0..STEPS {
                    let t = (s as f32) / ((STEPS - 1) as f32);
                    // Sample inward along ray toward `(cx, cy)` so bright glyphs streak outward!
                    let scale = 1.0 - t * 0.65;
                    let sx = cx + dx * scale;
                    let sy = cy + dy * scale;
                    let ix = sx.floor() as isize;
                    let iy = sy.floor() as isize;
                    let fx = sx - ix as f32;
                    let fy = sy - iy as f32;
                    let sample = |px: isize, py: isize| -> f32 {
                        if px < 0 || py < 0 || px >= N as isize || py >= N as isize {
                            0.0
                        } else {
                            aa_mask[(py as usize) * N + (px as usize)]
                        }
                    };
                    let v = (sample(ix, iy) * (1.0 - fx) + sample(ix + 1, iy) * fx) * (1.0 - fy)
                        + (sample(ix, iy + 1) * (1.0 - fx) + sample(ix + 1, iy + 1) * fx) * fy;
                    let w = (1.0 - t * 0.72).powf(1.4);
                    acc += v * w;
                    w_sum += w;
                }
                let radial_dist = (dx * dx + dy * dy).sqrt() / ((N as f32) * 0.50);
                let edge_fade = (1.08 - radial_dist * 0.78).clamp(0.0, 1.0);
                rays[y * N + x] = ((acc / w_sum.max(1e-4)) * 1.40 * edge_fade).clamp(0.0, 1.0);
            }
        }
        let rays_soft = gaussian_blur_separable(&rays, N, 1.8);
        let core_halo = gaussian_blur_separable(&aa_mask, N, 4.5);
        composite_mask_over(&mut buf, &rays_soft, [1.0, 1.0, 1.0], 0.80);
        composite_mask_over(&mut buf, &core_halo, [1.0, 1.0, 1.0], 0.38);
    } else {
        // Soft dual-sigma isotropic Gaussian bloom around `Aa` (`52847860.png` right card).
        let outer = gaussian_blur_separable(&aa_mask, N, 7.2);
        let inner = gaussian_blur_separable(&aa_mask, N, 2.8);
        composite_mask_over(&mut buf, &outer, [1.0, 1.0, 1.0], 0.36);
        composite_mask_over(&mut buf, &inner, [1.0, 1.0, 1.0], 0.38);
    }

    // Crisp solid white `Aa` glyph on top.
    composite_mask_over(&mut buf, &aa_mask, [1.0, 1.0, 1.0], 1.0);

    // Anti-aliased `r=8` (`16px` @ 2×) rounded card opacity mask.
    let half = (N as f32) * 0.5;
    let inner_half = half - RADIUS_PX;
    let mut pixels = Vec::with_capacity(N * N);
    for y in 0..N {
        let py = (y as f32 + 0.5 - half).abs();
        for x in 0..N {
            let px = (x as f32 + 0.5 - half).abs();
            let qx = (px - inner_half).max(0.0);
            let qy = (py - inner_half).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() + (px - inner_half).max(py - inner_half).min(0.0)
                - RADIUS_PX;
            let cov = (0.5 - sdf).clamp(0.0, 1.0);
            let a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
            let rgb = buf[y * N + x];
            pixels.push(Color32::from_rgba_unmultiplied(
                (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                a,
            ));
        }
    }
    ColorImage::new([N, N], pixels)
}

/// Pure helper that rasterizes a single `80×80` preset card image (used by unit tests & audit).
#[cfg(test)]
pub(super) fn rasterize_preset_style_card_image(spec: &TextPresetStyleSpec) -> ColorImage {
    let aa_mask = rasterize_aa_mask();
    rasterize_preset_style_card_with_mask(spec, &aa_mask)
}

fn rasterize_aa_mask() -> Vec<f32> {
    let img = rasterize_linear_rect(
        64.0,
        64.0,
        PRESET_THUMB_DIM,
        PRESET_THUMB_DIM,
        AA_GLYPH_OPS,
    );
    img.pixels()
        .iter()
        .map(|px| (px.a() as f32) / 255.0)
        .collect()
}

fn rasterize_preset_style_card_with_mask(
    spec: &TextPresetStyleSpec,
    aa_mask: &[f32],
) -> ColorImage {
    let n = PRESET_THUMB_DIM;
    let total = n * n;

    // 1. Base surface: `#3B3B3B`, then optional translucent/opaque background plate composited over it.
    let mut base_rgb = CARD_BASE_RGB;
    if let Some((bg_rgba, bg_opacity)) = spec.background_rgba {
        let a = (bg_opacity / 100.0).clamp(0.0, 1.0) * (bg_rgba[3] as f32 / 255.0);
        let src = [
            bg_rgba[0] as f32 / 255.0,
            bg_rgba[1] as f32 / 255.0,
            bg_rgba[2] as f32 / 255.0,
        ];
        for c in 0..3 {
            base_rgb[c] = src[c] * a + base_rgb[c] * (1.0 - a);
        }
    }

    let mut buf = vec![base_rgb; total];

    // 2. Shadow layer (`distance == 0` centered fuzzy blur OR crisp offset drop shadow).
    if let Some((sh_rgba, opacity, blur, distance, angle_deg)) = spec.shadow_rgba {
        let src = [
            sh_rgba[0] as f32 / 255.0,
            sh_rgba[1] as f32 / 255.0,
            sh_rgba[2] as f32 / 255.0,
        ];
        let op = (opacity / 100.0).clamp(0.0, 1.0) * (sh_rgba[3] as f32 / 255.0);
        let (dx, dy) = if distance <= 0.05 {
            (0.0_f32, 0.0_f32)
        } else {
            let rad = angle_deg.to_radians();
            // `distance = 8` maps to ~5.6px diagonal shift in 80×80 (~2.8px logical in 40×40).
            let dist_px = (distance * 0.78).clamp(1.5, 10.0);
            (rad.cos() * dist_px, -rad.sin() * dist_px)
        };
        let mut sh_mask = shift_mask_bilinear(aa_mask, n, dx, dy);
        if blur > 0.5 {
            let sigma = (blur * 0.115).clamp(1.2, 8.0);
            let blurred = gaussian_blur_separable(&sh_mask, n, sigma);
            for v in &mut sh_mask {
                *v = 0.0;
            }
            for i in 0..total {
                sh_mask[i] = (blurred[i] * 1.90).clamp(0.0, 1.0);
            }
        }
        composite_mask_over(&mut buf, &sh_mask, src, op);
    }

    // 3. Glow layer (two-scale separable Gaussian neon halo matching `ic_font_update_two_cc_020..022`).
    if let Some((gl_rgba, intensity, range)) = spec.glow_rgba {
        let src = [
            gl_rgba[0] as f32 / 255.0,
            gl_rgba[1] as f32 / 255.0,
            gl_rgba[2] as f32 / 255.0,
        ];
        let range_scale = (range / 45.0).clamp(0.45, 1.8);
        let int_scale = (intensity / 40.0).clamp(0.35, 1.8);
        let inner = gaussian_blur_separable(aa_mask, n, 3.0 * range_scale);
        let outer = gaussian_blur_separable(aa_mask, n, 7.0 * range_scale);
        let mut glow_mask = vec![0.0_f32; total];
        for i in 0..total {
            let combined = (inner[i] * 1.50 + outer[i] * 1.35) * int_scale;
            glow_mask[i] = combined.clamp(0.0, 1.0);
        }
        composite_mask_over(&mut buf, &glow_mask, src, (gl_rgba[3] as f32) / 255.0);
    }

    // 4. Outer stroke layer (exact Euclidean radial dilation -> smooth rounded outline).
    if let Some((st_rgba, thickness)) = spec.stroke_rgba {
        let src = [
            st_rgba[0] as f32 / 255.0,
            st_rgba[1] as f32 / 255.0,
            st_rgba[2] as f32 / 255.0,
        ];
        // `thickness = 30.0` -> `4.8px` radius in 80×80 (`2.4px` logical in 40×40).
        let radius = ((thickness / 30.0) * 4.8).clamp(1.2, 8.0);
        let stroke_mask = dilate_mask_euclidean(aa_mask, n, radius);
        composite_mask_over(&mut buf, &stroke_mask, src, (st_rgba[3] as f32) / 255.0);
    }

    // 5. Crisp foreground `Aa` fill.
    let fill_rgb = [
        spec.fill_rgba[0] as f32 / 255.0,
        spec.fill_rgba[1] as f32 / 255.0,
        spec.fill_rgba[2] as f32 / 255.0,
    ];
    composite_mask_over(&mut buf, aa_mask, fill_rgb, (spec.fill_rgba[3] as f32) / 255.0);

    // 6. Smooth anti-aliased `8px` (`16px` @ 2×) rounded-rect `OpacityMask`.
    let half = (n as f32) * 0.5;
    let inner_half = half - PRESET_THUMB_RADIUS_PX;
    let mut pixels = Vec::with_capacity(total);
    for y in 0..n {
        let py = (y as f32 + 0.5 - half).abs();
        for x in 0..n {
            let px = (x as f32 + 0.5 - half).abs();
            let qx = (px - inner_half).max(0.0);
            let qy = (py - inner_half).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() + (px - inner_half).max(py - inner_half).min(0.0)
                - PRESET_THUMB_RADIUS_PX;
            let corner_cov = (0.5 - sdf).clamp(0.0, 1.0);
            let a = (corner_cov * 255.0).round().clamp(0.0, 255.0) as u8;
            let rgb = buf[y * n + x];
            let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }

    ColorImage::new([n, n], pixels)
}

fn composite_mask_over(buf: &mut [[f32; 3]], mask: &[f32], src: [f32; 3], opacity: f32) {
    if opacity <= 0.0 {
        return;
    }
    for (dst, &m) in buf.iter_mut().zip(mask.iter()) {
        let a = (m * opacity).clamp(0.0, 1.0);
        if a > 1e-4 {
            let inv = 1.0 - a;
            dst[0] = src[0] * a + dst[0] * inv;
            dst[1] = src[1] * a + dst[1] * inv;
            dst[2] = src[2] * a + dst[2] * inv;
        }
    }
}

fn shift_mask_bilinear(mask: &[f32], n: usize, dx: f32, dy: f32) -> Vec<f32> {
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return mask.to_vec();
    }
    let nf = n as f32;
    let mut out = vec![0.0_f32; n * n];
    for y in 0..n {
        let sy = (y as f32) - dy;
        let y0 = sy.floor() as isize;
        let fy = sy - (y0 as f32);
        for x in 0..n {
            let sx = (x as f32) - dx;
            if sx < -1.0 || sx >= nf + 1.0 || sy < -1.0 || sy >= nf + 1.0 {
                continue;
            }
            let x0 = sx.floor() as isize;
            let fx = sx - (x0 as f32);
            let sample = |ix: isize, iy: isize| -> f32 {
                if ix < 0 || iy < 0 || ix >= n as isize || iy >= n as isize {
                    0.0
                } else {
                    mask[(iy as usize) * n + (ix as usize)]
                }
            };
            let v00 = sample(x0, y0);
            let v10 = sample(x0 + 1, y0);
            let v01 = sample(x0, y0 + 1);
            let v11 = sample(x0 + 1, y0 + 1);
            let top = v00 * (1.0 - fx) + v10 * fx;
            let bot = v01 * (1.0 - fx) + v11 * fx;
            out[y * n + x] = top * (1.0 - fy) + bot * fy;
        }
    }
    out
}

fn dilate_mask_euclidean(mask: &[f32], n: usize, radius: f32) -> Vec<f32> {
    let ir = radius.ceil() as isize;
    let mut offsets: Vec<(isize, isize, f32)> = Vec::new();
    for dy in -ir..=ir {
        for dx in -ir..=ir {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            if d <= radius + 0.75 {
                let weight = (radius + 0.5 - d).clamp(0.0, 1.0);
                if weight > 0.0 {
                    offsets.push((dx, dy, weight));
                }
            }
        }
    }
    let mut out = vec![0.0_f32; n * n];
    let ni = n as isize;
    for y in 0..n {
        let yi = y as isize;
        for x in 0..n {
            let xi = x as isize;
            let mut best = 0.0_f32;
            for &(dx, dy, w) in &offsets {
                let sx = xi + dx;
                let sy = yi + dy;
                if sx >= 0 && sy >= 0 && sx < ni && sy < ni {
                    let v = mask[(sy as usize) * n + (sx as usize)] * w;
                    if v > best {
                        best = v;
                        if best >= 0.999 {
                            break;
                        }
                    }
                }
            }
            out[y * n + x] = best;
        }
    }
    out
}

fn gaussian_blur_separable(mask: &[f32], n: usize, sigma: f32) -> Vec<f32> {
    let rad = (sigma * 2.5).ceil().clamp(1.0, 20.0) as isize;
    let mut kernel = Vec::with_capacity((rad * 2 + 1) as usize);
    let mut sum = 0.0_f32;
    let inv_two_s2 = 1.0 / (2.0 * sigma * sigma);
    for k in -rad..=rad {
        let w = (-(k * k) as f32 * inv_two_s2).exp();
        kernel.push(w);
        sum += w;
    }
    for w in &mut kernel {
        *w /= sum;
    }

    let ni = n as isize;
    let mut tmp = vec![0.0_f32; n * n];
    for y in 0..n {
        let row = y * n;
        for x in 0..n {
            let xi = x as isize;
            let mut acc = 0.0_f32;
            for (ki, &w) in kernel.iter().enumerate() {
                let sx = xi + (ki as isize - rad);
                if sx >= 0 && sx < ni {
                    acc += mask[row + sx as usize] * w;
                }
            }
            tmp[row + x] = acc;
        }
    }
    let mut out = vec![0.0_f32; n * n];
    for y in 0..n {
        let yi = y as isize;
        for x in 0..n {
            let mut acc = 0.0_f32;
            for (ki, &w) in kernel.iter().enumerate() {
                let sy = yi + (ki as isize - rad);
                if sy >= 0 && sy < ni {
                    acc += tmp[(sy as usize) * n + x] * w;
                }
            }
            out[y * n + x] = acc;
        }
    }
    out
}
