//! Pure-Rust anti-aliased SDF parametric vector renderer for CapCut `10.2.0.4372`
//! Fundamental Shapes (`FundamentalShapeEditSubView.qml` + `Player.qml` + FFmpeg Export).
//!
//! Renders all 8 CapCut shapes (`Rectangle`, `Circle`, `Triangle`, `Parallelogram`, `Trapezoid`,
//! `Line`, `Arrow`, `Custom` polygon) with live Solid/Gradient Fill, Solid/Dashed/Dotted Stroke,
//! Line/Arrow Start & End Caps (`None`/`Arrow`/`Round`), uniform or 4-corner independent
//! Corner Radius, soft Drop Shadow, and Overall Opacity — shared 1:1 by Player & Export.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use timeline::{
    ClipShapeSpec, ShapeEndpointCap, ShapeFillMode, ShapeStrokeStyle, StickerShapeKind,
};

use super::sticker_raster::write_rgba_png;

/// Evaluates signed distance to a rounded rectangle centered at `(0, 0)` with half-extents `(bx, by)`
/// and per-corner radii `[tl, tr, br, bl]`.
#[inline]
fn sd_rounded_box(px: f32, py: f32, bx: f32, by: f32, radii: [f32; 4]) -> f32 {
    let r = if px >= 0.0 {
        if py >= 0.0 {
            radii[2] // bottom-right
        } else {
            radii[1] // top-right
        }
    } else if py >= 0.0 {
        radii[3] // bottom-left
    } else {
        radii[0] // top-left
    };
    let r = r.clamp(0.0, bx.min(by).max(0.0));
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Evaluates signed distance to an axis-aligned ellipse centered at `(0, 0)` with semi-axes `(rx, ry)`.
#[inline]
fn sd_ellipse(px: f32, py: f32, rx: f32, ry: f32) -> f32 {
    let rx = rx.max(1.0);
    let ry = ry.max(1.0);
    let nx = px / rx;
    let ny = py / ry;
    let k0 = nx.hypot(ny);
    if k0 < 1e-6 {
        return -rx.min(ry);
    }
    let k1 = (nx / rx).hypot(ny / ry);
    k0 * (k0 - 1.0) / k1.max(1e-6)
}

/// Distance from point `(px, py)` to line segment `a -> b`, plus closest parameter `t in 0..=1`.
#[inline]
fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let ex = bx - ax;
    let ey = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let denom = ex * ex + ey * ey;
    let t = if denom > 1e-6 {
        ((wx * ex + wy * ey) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = wx - ex * t;
    let dy = wy - ey * t;
    (dx.hypot(dy), t)
}

/// Signed distance to a closed simple polygon (`verts` in clockwise or CCW order) plus arc-length
/// coordinate along the perimeter for Dashed/Dotted strokes.
fn sd_polygon_with_perim(px: f32, py: f32, verts: &[(f32, f32)], cum_len: &[f32]) -> (f32, f32) {
    let n = verts.len();
    if n < 3 {
        return (1e6, 0.0);
    }
    let mut min_d = f32::INFINITY;
    let mut best_s = 0.0_f32;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (ax, ay) = verts[j];
        let (bx, by) = verts[i];
        let (d, t) = dist_to_segment(px, py, ax, ay, bx, by);
        if d < min_d {
            min_d = d;
            let seg_start = cum_len[j];
            let seg_len = (bx - ax).hypot(by - ay);
            best_s = seg_start + t * seg_len;
        }
        let cond = (ay > py) != (by > py);
        if cond {
            let x_int = ax + (py - ay) * (bx - ax) / (by - ay);
            if px < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    let signed = if inside { -min_d } else { min_d };
    (signed, best_s)
}

/// Signed distance to a filled triangle `(a, b, c)` for Arrow endpoint caps.
#[inline]
fn sd_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let verts = [a, b, c];
    let mut min_d = f32::INFINITY;
    let mut inside = false;
    let mut j = 2;
    for i in 0..3 {
        let (ax, ay) = verts[j];
        let (bx, by) = verts[i];
        let (d, _) = dist_to_segment(px, py, ax, ay, bx, by);
        if d < min_d {
            min_d = d;
        }
        if (ay > py) != (by > py) && px < ax + (py - ay) * (bx - ax) / (by - ay) {
            inside = !inside;
        }
        j = i;
    }
    if inside { -min_d } else { min_d }
}

#[inline]
fn dash_mask(s: f32, stroke_px: f32, style: ShapeStrokeStyle) -> f32 {
    match style {
        ShapeStrokeStyle::Solid => 1.0,
        ShapeStrokeStyle::Dashed => {
            let dash = (stroke_px * 2.6).max(6.0);
            let gap = (stroke_px * 1.5).max(4.0);
            let period = dash + gap;
            let m = s.rem_euclid(period);
            let edge = 0.85_f32;
            let in_a = (m / edge).clamp(0.0, 1.0);
            let out_a = ((dash - m) / edge).clamp(0.0, 1.0);
            in_a.min(out_a)
        }
        ShapeStrokeStyle::Dotted => {
            let period = (stroke_px * 2.1).max(5.0);
            let half_dot = (stroke_px * 0.55).max(1.4);
            let m = s.rem_euclid(period);
            let dist = (m - period * 0.5).abs();
            ((half_dot + 0.5 - dist) / 1.0).clamp(0.0, 1.0)
        }
    }
}

#[inline]
fn over_blend(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    let a = src_a.clamp(0.0, 1.0);
    if a <= 1e-5 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = src_rgb[0] * a + dst[0] * inv;
    dst[1] = src_rgb[1] * a + dst[1] * inv;
    dst[2] = src_rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

/// Rasterizes a CapCut `10.2.0.4372` parametric [`ClipShapeSpec`] into a sharp anti-aliased RGBA
/// buffer fitted within `max_dim` pixels. Returns `(tex_w, tex_h, pad_frac, rgba)` where `pad_frac`
/// is `[pad_x / inner_w, pad_y / inner_h]` so the Player & Export keep the logical `(W, H)` box
/// flush with the `1px` white gizmo (`0px` gap when Stroke & Shadow are off) while expanding Stroke
/// and Shadow cleanly outward.
#[must_use]
pub(crate) fn rasterize_parametric_shape_with_pad(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> (u32, u32, [f32; 2], Vec<u8>) {
    let (eff_w, eff_h) = spec.effective_dimensions();
    let max_d = max_dim.clamp(64, 1024) as f32;
    let ar = eff_w / eff_h.max(1.0);
    let (inner_w_f, inner_h_f) = if ar >= 1.0 {
        (max_d, (max_d / ar).max(32.0))
    } else {
        ((max_d * ar).max(32.0), max_d)
    };
    let min_inner = inner_w_f.min(inner_h_f);

    let stroke_px = if spec.stroke_enabled {
        let ref_side = if spec.is_line_shape() {
            inner_w_f * 0.35
        } else {
            min_inner
        };
        (spec.stroke_weight.clamp(1.0, 100.0) / 100.0 * (ref_side * 0.16)).max(2.4)
    } else {
        0.0
    };
    let half_stroke = stroke_px * 0.5;
    let shadow_dist_px = if spec.shadow_enabled {
        (spec.shadow_distance.clamp(0.0, 100.0) / 100.0) * (min_inner * 0.12)
    } else {
        0.0
    };
    let shadow_blur_px = if spec.shadow_enabled {
        (min_inner * 0.032).clamp(3.0, 18.0)
    } else {
        0.0
    };
    let shadow_rad = spec.shadow_angle_deg.to_radians();
    let sh_dx = shadow_rad.cos() * shadow_dist_px;
    let sh_dy = shadow_rad.sin() * shadow_dist_px;

    // Zero artificial gap when neither Stroke nor Shadow protrudes past the logical `(W, H)` box!
    let pad_px = if spec.is_line_shape() {
        (half_stroke + 4.0)
            .max(if spec.shadow_enabled {
                shadow_dist_px + shadow_blur_px + 3.0
            } else {
                0.0
            })
            .min(min_inner * 0.30)
    } else if spec.stroke_enabled || spec.shadow_enabled {
        (if spec.stroke_enabled { half_stroke + 2.0 } else { 0.0 })
            .max(if spec.shadow_enabled {
                shadow_dist_px + shadow_blur_px + 2.0
            } else {
                0.0
            })
            .min(min_inner * 0.28)
    } else {
        0.0
    };

    let tex_w = (((inner_w_f + pad_px * 2.0).round() as u32).max(32) + 1) & !1;
    let tex_h = (((inner_h_f + pad_px * 2.0).round() as u32).max(32) + 1) & !1;
    let fw = tex_w as f32;
    let fh = tex_h as f32;

    let bx = (fw * 0.5 - pad_px).max(4.0);
    let by = (fh * 0.5 - pad_px).max(4.0);
    let cx = fw * 0.5;
    let cy = fh * 0.5;
    let pad_frac = [pad_px / (bx * 2.0).max(1.0), pad_px / (by * 2.0).max(1.0)];

    // Precompute exact polygon vertices + Minkowski tangent-arc inner fillet polygon (`P_inner`)
    // so polygonal corner radii (`Triangle`, `Parallelogram`, `Trapezoid`, `Custom`) round corners
    // with geometrically exact circular arcs while keeping every straight edge flush on `(W, H)`!
    let mut poly_verts: Vec<(f32, f32)> = Vec::new();
    let mut poly_cum: Vec<f32> = Vec::new();
    let mut fillet_r_px = 0.0_f32;
    if matches!(
        spec.kind,
        StickerShapeKind::Triangle
            | StickerShapeKind::Parallelogram
            | StickerShapeKind::Trapezoid
            | StickerShapeKind::AnchorBox
    ) {
        let (r_max, fillet_verts) = spec.polygon_fillet_geometry(bx, by);
        let r_target = if spec.radius_enabled && spec.supports_corner_radius() {
            (spec.corner_radius.clamp(0.0, 100.0) / 100.0) * r_max
        } else {
            0.0
        };
        if r_target > 0.25 && !fillet_verts.is_empty() {
            fillet_r_px = r_target;
            poly_verts = fillet_verts
                .iter()
                .map(|&(v, bis, sin_ht)| {
                    let shift = r_target / sin_ht.max(0.05);
                    (v[0] + bis[0] * shift, v[1] + bis[1] * shift)
                })
                .collect();
        } else {
            poly_verts = spec
                .polygon_vertices_local(bx, by)
                .into_iter()
                .map(|v| (v[0], v[1]))
                .collect();
        }
        if !poly_verts.is_empty() {
            let mut acc = 0.0_f32;
            poly_cum.push(0.0);
            for i in 0..poly_verts.len() {
                let (ax, ay) = poly_verts[i];
                let (nx, ny) = poly_verts[(i + 1) % poly_verts.len()];
                acc += (nx - ax).hypot(ny - ay);
                poly_cum.push(acc);
            }
        }
    }

    // Corner radius in pixels for Rectangle (`sd_rounded_box`).
    let max_rad = bx.min(by).max(0.0);
    let corner_px = if spec.radius_enabled && spec.supports_corner_radius() {
        (spec.corner_radius.clamp(0.0, 100.0) / 100.0) * max_rad
    } else {
        0.0
    };
    let rect_radii = if spec.radius_enabled && spec.supports_per_corner_radius() {
        if spec.per_corner_enabled {
            [
                (spec.corner_radii[0].clamp(0.0, 100.0) / 100.0) * max_rad,
                (spec.corner_radii[1].clamp(0.0, 100.0) / 100.0) * max_rad,
                (spec.corner_radii[2].clamp(0.0, 100.0) / 100.0) * max_rad,
                (spec.corner_radii[3].clamp(0.0, 100.0) / 100.0) * max_rad,
            ]
        } else {
            [corner_px; 4]
        }
    } else {
        [0.0; 4]
    };

    // Line / Arrow endpoint geometry (safe for extreme narrow/flat shapes like `50×660` or `1×9999`).
    let cap_len_max = (bx * 0.45).max(1.0);
    let cap_len = (stroke_px * 2.2).clamp(cap_len_max.min(10.0), cap_len_max);
    let cap_half_h_max = (by * 0.88).max(1.0);
    let cap_half_h = (stroke_px * 1.25).clamp(cap_half_h_max.min(6.0), cap_half_h_max);
    let r_dot_max = (by * 0.75).max(1.0);
    let r_dot_val = (half_stroke * 1.85).clamp(r_dot_max.min(4.0), r_dot_max);
    let line_x0 = -bx + if spec.stroke_start_cap == ShapeEndpointCap::Arrow { cap_len * 0.72 } else { 0.0 };
    let line_x1 = bx - if spec.stroke_end_cap == ShapeEndpointCap::Arrow { cap_len * 0.72 } else { 0.0 };

    let eval_closed_sdf = |x: f32, y: f32| -> (f32, f32) {
        match spec.kind {
            StickerShapeKind::Square => {
                let d = sd_rounded_box(x, y, bx, by, rect_radii);
                // Monotonic clockwise perimeter arc-length so Dashed/Dotted strokes stay even around all 4 sides.
                let nx = x / bx.max(1.0);
                let ny = y / by.max(1.0);
                let perim_s = if ny.abs() >= nx.abs() {
                    if ny <= 0.0 {
                        x + bx
                    } else {
                        2.0 * bx + 2.0 * by + (bx - x)
                    }
                } else if nx >= 0.0 {
                    2.0 * bx + (y + by)
                } else {
                    4.0 * bx + 2.0 * by + (by - y)
                };
                (d, perim_s)
            }
            StickerShapeKind::Circle => {
                let d = sd_ellipse(x, y, bx, by);
                let ang = y.atan2(x).rem_euclid(std::f32::consts::TAU);
                let approx_r = 0.5 * (bx + by);
                (d, ang * approx_r)
            }
            StickerShapeKind::Triangle
            | StickerShapeKind::Parallelogram
            | StickerShapeKind::Trapezoid
            | StickerShapeKind::AnchorBox => {
                // Exact Minkowski offset `P_inner ⊕ Disk(fillet_r_px)` yields geometrically exact
                // circular tangent-arc fillets at every vertex with zero straight-edge shrinkage!
                let (d_inner, s) = sd_polygon_with_perim(x, y, &poly_verts, &poly_cum);
                (d_inner - fillet_r_px, s)
            }
            StickerShapeKind::Line | StickerShapeKind::Arrow => (1e6, 0.0),
        }
    };

    let eval_line_sdf = |x: f32, y: f32| -> (f32, f32) {
        let (d_seg, t_seg) = dist_to_segment(x, y, line_x0, 0.0, line_x1, 0.0);
        let d_shaft = d_seg - half_stroke;
        let s_along = t_seg * (line_x1 - line_x0).max(1.0);
        let dash_a = dash_mask(s_along, stroke_px, spec.stroke_style);
        let mut cap_d = f32::INFINITY;
        match spec.stroke_start_cap {
            ShapeEndpointCap::Arrow => {
                let tri = sd_triangle(
                    x,
                    y,
                    (-bx, 0.0),
                    (-bx + cap_len, -cap_half_h),
                    (-bx + cap_len, cap_half_h),
                );
                cap_d = cap_d.min(tri);
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x + bx - r_dot_val).hypot(y) - r_dot_val);
            }
            ShapeEndpointCap::None => {}
        }
        match spec.stroke_end_cap {
            ShapeEndpointCap::Arrow => {
                let tri = sd_triangle(
                    x,
                    y,
                    (bx, 0.0),
                    (bx - cap_len, -cap_half_h),
                    (bx - cap_len, cap_half_h),
                );
                cap_d = cap_d.min(tri);
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x - bx + r_dot_val).hypot(y) - r_dot_val);
            }
            ShapeEndpointCap::None => {}
        }
        let shaft_cov = (0.5 - d_shaft).clamp(0.0, 1.0) * dash_a;
        let cap_cov = (0.5 - cap_d).clamp(0.0, 1.0);
        (shaft_cov, cap_cov)
    };

    let fill_c0 = [
        f32::from(spec.fill_color_rgb[0]) / 255.0,
        f32::from(spec.fill_color_rgb[1]) / 255.0,
        f32::from(spec.fill_color_rgb[2]) / 255.0,
    ];
    let fill_c1 = [
        f32::from(spec.fill_gradient_end_rgb[0]) / 255.0,
        f32::from(spec.fill_gradient_end_rgb[1]) / 255.0,
        f32::from(spec.fill_gradient_end_rgb[2]) / 255.0,
    ];
    let stroke_c = [
        f32::from(spec.stroke_color_rgb[0]) / 255.0,
        f32::from(spec.stroke_color_rgb[1]) / 255.0,
        f32::from(spec.stroke_color_rgb[2]) / 255.0,
    ];
    let shadow_c = [
        f32::from(spec.shadow_color_rgb[0]) / 255.0,
        f32::from(spec.shadow_color_rgb[1]) / 255.0,
        f32::from(spec.shadow_color_rgb[2]) / 255.0,
    ];

    let grad_rad = spec.fill_gradient_angle_deg.to_radians();
    let grad_gx = grad_rad.cos();
    let grad_gy = grad_rad.sin();
    let overall_alpha = (spec.opacity_pct / 100.0).clamp(0.0, 1.0);
    let fill_alpha = (spec.fill_opacity_pct / 100.0).clamp(0.0, 1.0);
    let stroke_alpha = (spec.stroke_opacity_pct / 100.0).clamp(0.0, 1.0);
    let shadow_alpha = (spec.shadow_opacity_pct / 100.0).clamp(0.0, 1.0);
    let is_line = spec.is_line_shape();

    let mut out = vec![0u8; (tex_w as usize) * (tex_h as usize) * 4];
    for py in 0..tex_h {
        let y = (py as f32) + 0.5 - cy;
        for px in 0..tex_w {
            let x = (px as f32) + 0.5 - cx;
            let mut acc = [0.0_f32; 4];

            // 1. Soft Drop Shadow (`pc_shape_property_shadow`).
            if spec.shadow_enabled && shadow_alpha > 1e-4 {
                let sx = x - sh_dx;
                let sy = y - sh_dy;
                let sd_sh = if is_line {
                    let (d_sh, d_cap) = eval_line_sdf_raw(
                        sx,
                        sy,
                        line_x0,
                        line_x1,
                        bx,
                        by,
                        half_stroke,
                        cap_len,
                        cap_half_h,
                        spec.stroke_start_cap,
                        spec.stroke_end_cap,
                    );
                    d_sh.min(d_cap)
                } else {
                    let (d, _) = eval_closed_sdf(sx, sy);
                    if spec.stroke_enabled {
                        d - half_stroke
                    } else {
                        d
                    }
                };
                if sd_sh < shadow_blur_px * 1.5 {
                    let t = ((shadow_blur_px - sd_sh) / (shadow_blur_px * 2.0)).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    over_blend(&mut acc, shadow_c, smooth * shadow_alpha);
                }
            }

            if is_line {
                // 2a. Line / Arrow stroke + Start/End Caps.
                if spec.stroke_enabled && stroke_alpha > 1e-4 {
                    let (shaft_cov, cap_cov) = eval_line_sdf(x, y);
                    let final_cov = shaft_cov.max(cap_cov);
                    if final_cov > 1e-4 {
                        over_blend(&mut acc, stroke_c, final_cov * stroke_alpha);
                    }
                }
            } else {
                // 2b. Closed Shape Fill + Stroke.
                let (d, perim_s) = eval_closed_sdf(x, y);
                if spec.fill_enabled && fill_alpha > 1e-4 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov > 1e-4 {
                        let rgb = match spec.fill_mode {
                            ShapeFillMode::Solid => fill_c0,
                            ShapeFillMode::Gradient => {
                                let proj = (x / bx.max(1.0)) * grad_gx + (y / by.max(1.0)) * grad_gy;
                                let u = (proj * 0.5 + 0.5).clamp(0.0, 1.0);
                                [
                                    fill_c0[0] + (fill_c1[0] - fill_c0[0]) * u,
                                    fill_c0[1] + (fill_c1[1] - fill_c0[1]) * u,
                                    fill_c0[2] + (fill_c1[2] - fill_c0[2]) * u,
                                ]
                            }
                        };
                        over_blend(&mut acc, rgb, cov * fill_alpha);
                    }
                }
                if spec.stroke_enabled && stroke_alpha > 1e-4 && half_stroke > 0.25 {
                    let d_ring = d.abs() - half_stroke;
                    let cov = (0.5 - d_ring).clamp(0.0, 1.0);
                    if cov > 1e-4 {
                        let dm = dash_mask(perim_s, stroke_px, spec.stroke_style);
                        over_blend(&mut acc, stroke_c, cov * dm * stroke_alpha);
                    }
                }
            }

            let out_a = (acc[3] * overall_alpha).clamp(0.0, 1.0);
            let idx = ((py as usize) * (tex_w as usize) + (px as usize)) * 4;
            if out_a > 1e-4 && acc[3] > 1e-5 {
                // Convert straight-over premultiplied RGB back to unmultiplied RGBA for egui/PNG.
                let inv_a = 1.0 / acc[3];
                out[idx] = ((acc[0] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 1] = ((acc[1] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 2] = ((acc[2] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 3] = (out_a * 255.0).round() as u8;
            }
        }
    }

    (tex_w, tex_h, pad_frac, out)
}

/// Convenience wrapper returning `(tex_w, tex_h, rgba)`.
#[cfg(test)]
#[must_use]
pub(crate) fn rasterize_parametric_shape_rgba(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> (u32, u32, Vec<u8>) {
    let (w, h, _, rgba) = rasterize_parametric_shape_with_pad(spec, max_dim);
    (w, h, rgba)
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn eval_line_sdf_raw(
    x: f32,
    y: f32,
    line_x0: f32,
    line_x1: f32,
    bx: f32,
    by: f32,
    half_stroke: f32,
    cap_len: f32,
    cap_half_h: f32,
    start_cap: ShapeEndpointCap,
    end_cap: ShapeEndpointCap,
) -> (f32, f32) {
    let (d_seg, _) = dist_to_segment(x, y, line_x0, 0.0, line_x1, 0.0);
    let d_shaft = d_seg - half_stroke;
    let mut cap_d = f32::INFINITY;
    match start_cap {
        ShapeEndpointCap::Arrow => {
            cap_d = cap_d.min(sd_triangle(
                x,
                y,
                (-bx, 0.0),
                (-bx + cap_len, -cap_half_h),
                (-bx + cap_len, cap_half_h),
            ));
        }
        ShapeEndpointCap::Round => {
            let r_dot_max = (by * 0.75).max(1.0);
            let r_dot = (half_stroke * 1.85).clamp(r_dot_max.min(4.0), r_dot_max);
            cap_d = cap_d.min((x + bx - r_dot).hypot(y) - r_dot);
        }
        ShapeEndpointCap::None => {}
    }
    match end_cap {
        ShapeEndpointCap::Arrow => {
            cap_d = cap_d.min(sd_triangle(
                x,
                y,
                (bx, 0.0),
                (bx - cap_len, -cap_half_h),
                (bx - cap_len, cap_half_h),
            ));
        }
        ShapeEndpointCap::Round => {
            let r_dot_max = (by * 0.75).max(1.0);
            let r_dot = (half_stroke * 1.85).clamp(r_dot_max.min(4.0), r_dot_max);
            cap_d = cap_d.min((x - bx + r_dot).hypot(y) - r_dot);
        }
        ShapeEndpointCap::None => {}
    }
    (d_shaft, cap_d)
}

#[derive(Default)]
struct ShapeTextureCache {
    entries: HashMap<(u64, u64), (TextureHandle, [u32; 2], [f32; 2])>,
    lru: VecDeque<(u64, u64)>,
}

const SHAPE_TEX_LRU_MAX: usize = 32;

/// Resolves or rasterizes the live GPU texture for a parametric Shape clip on the Player canvas,
/// cached cleanly by `(clip_id, spec.content_hash())`. Returns `(tex, [w, h], pad_frac)`.
pub(crate) fn resolve_shape_texture(
    ctx: &egui::Context,
    clip_id: u64,
    spec: &ClipShapeSpec,
) -> (TextureHandle, [u32; 2], [f32; 2]) {
    let hash = spec.content_hash();
    let id = egui::Id::NULL.with("ed_shape_gpu_cache_v2");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<ShapeTextureCache>>>(id, || {
            Arc::new(Mutex::new(ShapeTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    let key = (clip_id, hash);
    if let Some((tex, sz, pad)) = guard.entries.get(&key) {
        return (tex.clone(), *sz, *pad);
    }

    // Drop stale hashes for the same clip_id so dragging sliders never leaks GPU memory.
    guard.entries.retain(|&(cid, _), _| cid != clip_id);
    guard.lru.retain(|&(cid, _)| cid != clip_id);

    let (w, h, pad_frac, rgba) = rasterize_parametric_shape_with_pad(spec, 512);
    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture(
        format!("ed_shape_{clip_id}_{hash:016x}"),
        img,
        TextureOptions::LINEAR,
    );
    guard.entries.insert(key, (tex.clone(), [w, h], pad_frac));
    guard.lru.push_back(key);
    while guard.lru.len() > SHAPE_TEX_LRU_MAX {
        if let Some(old) = guard.lru.pop_front() {
            guard.entries.remove(&old);
        }
    }
    (tex, [w, h], pad_frac)
}

/// Renders and caches a high-resolution transparent RGBA PNG on disk for FFmpeg Export,
/// guaranteeing 1:1 visual parity between the live Player and exported MP4/MOV/GIF.
#[must_use]
pub(crate) fn ensure_shape_export_png(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> Option<(PathBuf, u32, u32, [f32; 2])> {
    let hash = spec.content_hash();
    let dir = std::env::temp_dir().join("alurstudio_shape_export_cache_v2");
    let _ = std::fs::create_dir_all(&dir);
    let (rw, rh, pad_frac, rgba) = rasterize_parametric_shape_with_pad(spec, max_dim);
    let path = dir.join(format!("shape_{hash:016x}_{rw}x{rh}.png"));
    if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() > 64) {
        return Some((path, rw, rh, pad_frac));
    }
    if write_rgba_png(&path, rw, rh, &rgba) {
        Some((path, rw, rh, pad_frac))
    } else {
        None
    }
}
