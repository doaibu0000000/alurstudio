//! Pure-Rust anti-aliased SDF parametric vector renderer for CapCut `10.2.0.4372`
//! Fundamental Shapes (`FundamentalShapeEditSubView.qml` + `Player.qml` + FFmpeg Export).
//!
//! Renders all 8 CapCut shapes (`Rectangle`, `Circle`, `Triangle`, `Parallelogram`, `Trapezoid`,
//! `Line`, `Arrow`, `Custom` open/closed cubic Bezier) with live Solid/Gradient Fill,
//! Solid/Dashed/Dotted Stroke, Start & End Caps (`None`/`Arrow`/`Round`), uniform or 4-corner
//! independent Corner Radius, soft Drop Shadow, and Overall Opacity, shared 1:1 by Player & Export.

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
/// buffer fitted within `max_dim` pixels. Returns `(tex_w, tex_h, canvas_draw_dims, rgba)` where
/// `canvas_draw_dims = [draw_w_px, draw_h_px]` is the exact project-canvas-pixel footprint of the
/// texture so both Player & Export keep closed shapes flush (`0px` gap) with the white gizmo AND
/// align 2D `Line`/`Arrow` endpoints (`P0`, `P1`) subpixel-identically at any angle or `H == 0`.
#[cfg(test)]
#[must_use]
pub(crate) fn rasterize_parametric_shape_with_dims(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> (u32, u32, [f32; 2], Vec<u8>) {
    rasterize_parametric_shape_with_dims_for_canvas(spec, max_dim, 1920.0)
}

/// Exact CapCut `10.2.0.4372` canvas-aware parametric shape rasterizer (`VECreator.dll`
/// `0x182613423`: `border_width` is normalized in `720`-wide logical coordinates across `canvas_w`
/// so default `Weight = 4` renders a crisp `~2.0px` stroke on EVERY resolution: `736×736`,
/// `1080×1920`, `1920×1080`, and `3840×2160`).
#[must_use]
pub(crate) fn rasterize_parametric_shape_with_dims_for_canvas(
    spec: &ClipShapeSpec,
    max_dim: u32,
    canvas_w: f32,
) -> (u32, u32, [f32; 2], Vec<u8>) {
    if spec.is_awaiting_custom_draw() {
        return (32, 32, [32.0, 32.0], vec![0u8; 32 * 32 * 4]);
    }
    if spec.is_line_shape() {
        return rasterize_two_point_line_rgba(spec, max_dim, canvas_w);
    }
    if spec.is_custom_open_path() {
        return rasterize_custom_open_bezier_rgba(spec, max_dim, canvas_w);
    }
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
        if spec.is_custom_closed_bezier() {
            let ref_scale = canvas_w.clamp(64.0, 16384.0) / 720.0;
            let stroke_canvas = spec.stroke_weight.clamp(1.0, 100.0) * ref_scale;
            let canvas_to_tex = inner_w_f / eff_w.max(1.0);
            (stroke_canvas * canvas_to_tex).clamp(1.15, min_inner * 0.22)
        } else {
            (spec.stroke_weight.clamp(1.0, 100.0) / 100.0 * (min_inner * 0.16)).max(2.4)
        }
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
    let pad_px = if spec.stroke_enabled || spec.shadow_enabled {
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
    let canvas_draw_dims = [
        eff_w * (1.0 + 2.0 * (pad_px / (bx * 2.0).max(1.0))),
        eff_h * (1.0 + 2.0 * (pad_px / (by * 2.0).max(1.0))),
    ];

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
        if spec.is_custom_closed_bezier() {
            let mut sampled: Vec<(f32, f32)> = spec
                .sample_custom_bezier_local(bx, by, 18)
                .into_iter()
                .map(|v| (v[0], v[1]))
                .collect();
            if sampled.len() > 3 {
                let first = sampled[0];
                let last = *sampled.last().unwrap();
                if (last.0 - first.0).hypot(last.1 - first.1) <= 1e-3 {
                    sampled.pop();
                }
            }
            poly_verts = sampled;
        } else {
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
                let (d, _) = eval_closed_sdf(sx, sy);
                let sd_sh = if spec.stroke_enabled {
                    d - half_stroke
                } else {
                    d
                };
                if sd_sh < shadow_blur_px * 1.5 {
                    let t = ((shadow_blur_px - sd_sh) / (shadow_blur_px * 2.0)).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    over_blend(&mut acc, shadow_c, smooth * shadow_alpha);
                }
            }

            // 2. Closed Shape Fill + Stroke.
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

    (tex_w, tex_h, canvas_draw_dims, out)
}

/// Pure-Rust 2D diagonal vector SDF rasterizer for CapCut `10.2.0.4372` two-point `Line` & `Arrow`
/// (`isTwoPointsLine`), preserving subpixel alignment with `(line_dx, line_dy)` at ANY angle or `H=0`.
fn rasterize_two_point_line_rgba(
    spec: &ClipShapeSpec,
    max_dim: u32,
    canvas_w: f32,
) -> (u32, u32, [f32; 2], Vec<u8>) {
    let (dx, dy) = spec.line_vector_px();
    let log_w = dx.abs();
    let log_h = dy.abs();
    let seg_len_c = dx.hypot(dy).max(1.0);
    let max_d = max_dim.clamp(64, 1024) as f32;
    // Exact CapCut `10.2.0.4372` `border_width` scaling (`VECreator.dll` `0x182613423` +
    // `0x182ee694e`): `REF_W = 720.0` across `canvas_w` so default `border_width = 4.0` renders a
    // crisp `~2.0px` stroke regardless of whether the project is `736×736`, `1080×1920`, or `1920×1080`.
    let ref_scale = canvas_w.clamp(64.0, 16384.0) / 720.0;
    let stroke_canvas = spec.stroke_weight.clamp(1.0, 100.0) * ref_scale;
    let has_arrow = spec.stroke_start_cap == ShapeEndpointCap::Arrow
        || spec.stroke_end_cap == ShapeEndpointCap::Arrow;
    let has_round = spec.stroke_start_cap == ShapeEndpointCap::Round
        || spec.stroke_end_cap == ShapeEndpointCap::Round;
    let cap_len_max_c = (seg_len_c * 0.48).max(4.0);
    let cap_len_c = (stroke_canvas * 5.0).clamp(cap_len_max_c.min(6.0 * ref_scale), cap_len_max_c);
    let cap_half_h_c = (cap_len_c * 0.5).max(stroke_canvas * 0.85);
    let r_dot_c = (stroke_canvas * 1.4).max(2.5 * ref_scale);
    let cap_pad_c = if has_arrow {
        (cap_half_h_c + 3.0 * ref_scale).max(9.0 * ref_scale)
    } else if has_round {
        (r_dot_c + 3.0 * ref_scale).max(6.0 * ref_scale)
    } else {
        (stroke_canvas * 0.8 + 2.5 * ref_scale).max(5.5 * ref_scale)
    };
    let shadow_dist_c = if spec.shadow_enabled {
        spec.shadow_distance.clamp(0.0, 100.0) * 0.45 * ref_scale
    } else {
        0.0
    };
    let shadow_blur_c = if spec.shadow_enabled { 6.8 * ref_scale } else { 0.0 };
    let pad_c = (cap_pad_c + shadow_dist_c + shadow_blur_c + 2.5 * ref_scale).max(5.5 * ref_scale);

    let box_w_c = log_w + 2.0 * pad_c;
    let box_h_c = log_h + 2.0 * pad_c;
    let scale = max_d / box_w_c.max(box_h_c).max(1.0);

    let tex_w = (((box_w_c * scale).round() as u32).max(32) + 1) & !1;
    let tex_h = (((box_h_c * scale).round() as u32).max(32) + 1) & !1;
    let canvas_draw_dims = [(tex_w as f32) / scale, (tex_h as f32) / scale];

    let cx = (tex_w as f32) * 0.5;
    let cy = (tex_h as f32) * 0.5;
    let p0 = (-dx * 0.5 * scale, -dy * 0.5 * scale);
    let p1 = (dx * 0.5 * scale, dy * 0.5 * scale);
    let seg_len = (p1.0 - p0.0).hypot(p1.1 - p0.1).max(1e-4);
    let tx = (p1.0 - p0.0) / seg_len;
    let ty = (p1.1 - p0.1) / seg_len;
    let nx = -ty;
    let ny = tx;

    let stroke_px = (stroke_canvas * scale).max(1.15);
    let half_stroke = stroke_px * 0.5;
    let cap_len = (cap_len_c * scale).max(4.0);
    let cap_half_h = (cap_half_h_c * scale).max(3.5);
    let r_dot = (r_dot_c * scale).max(3.0);

    let shaft_p0 = if spec.stroke_start_cap == ShapeEndpointCap::Arrow {
        (p0.0 + tx * cap_len * 0.92, p0.1 + ty * cap_len * 0.92)
    } else {
        p0
    };
    let shaft_p1 = if spec.stroke_end_cap == ShapeEndpointCap::Arrow {
        (p1.0 - tx * cap_len * 0.92, p1.1 - ty * cap_len * 0.92)
    } else {
        p1
    };
    let shaft_len = (shaft_p1.0 - shaft_p0.0).hypot(shaft_p1.1 - shaft_p0.1).max(1.0);

    let shadow_rad = spec.shadow_angle_deg.to_radians();
    let sh_dx = shadow_rad.cos() * (shadow_dist_c * scale);
    let sh_dy = shadow_rad.sin() * (shadow_dist_c * scale);
    let shadow_blur_px = (shadow_blur_c * scale).clamp(2.0, 18.0);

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
    let overall_alpha = (spec.opacity_pct / 100.0).clamp(0.0, 1.0);
    let stroke_alpha = (spec.stroke_opacity_pct / 100.0).clamp(0.0, 1.0);
    let shadow_alpha = (spec.shadow_opacity_pct / 100.0).clamp(0.0, 1.0);

    // Precompute start/end Arrow triangles oriented along exact 2D `(tx, ty)`.
    let start_tri = (
        p0,
        (p0.0 + tx * cap_len + nx * cap_half_h, p0.1 + ty * cap_len + ny * cap_half_h),
        (p0.0 + tx * cap_len - nx * cap_half_h, p0.1 + ty * cap_len - ny * cap_half_h),
    );
    let end_tri = (
        p1,
        (p1.0 - tx * cap_len + nx * cap_half_h, p1.1 - ty * cap_len + ny * cap_half_h),
        (p1.0 - tx * cap_len - nx * cap_half_h, p1.1 - ty * cap_len - ny * cap_half_h),
    );

    let eval_caps = |x: f32, y: f32| -> f32 {
        let mut cap_d = f32::INFINITY;
        match spec.stroke_start_cap {
            ShapeEndpointCap::Arrow => {
                cap_d = cap_d.min(sd_triangle(x, y, start_tri.0, start_tri.1, start_tri.2));
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x - p0.0).hypot(y - p0.1) - r_dot);
            }
            ShapeEndpointCap::None => {}
        }
        match spec.stroke_end_cap {
            ShapeEndpointCap::Arrow => {
                cap_d = cap_d.min(sd_triangle(x, y, end_tri.0, end_tri.1, end_tri.2));
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x - p1.0).hypot(y - p1.1) - r_dot);
            }
            ShapeEndpointCap::None => {}
        }
        cap_d
    };

    let mut out = vec![0u8; (tex_w as usize) * (tex_h as usize) * 4];
    for py in 0..tex_h {
        let y = (py as f32) + 0.5 - cy;
        for px in 0..tex_w {
            let x = (px as f32) + 0.5 - cx;
            let mut acc = [0.0_f32; 4];

            if spec.shadow_enabled && shadow_alpha > 1e-4 {
                let sx = x - sh_dx;
                let sy = y - sh_dy;
                let (d_seg, _) =
                    dist_to_segment(sx, sy, shaft_p0.0, shaft_p0.1, shaft_p1.0, shaft_p1.1);
                let sd_sh = (d_seg - half_stroke).min(eval_caps(sx, sy));
                if sd_sh < shadow_blur_px * 1.5 {
                    let t = ((shadow_blur_px - sd_sh) / (shadow_blur_px * 2.0)).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    over_blend(&mut acc, shadow_c, smooth * shadow_alpha);
                }
            }

            if spec.stroke_enabled && stroke_alpha > 1e-4 {
                let (d_seg, t_seg) =
                    dist_to_segment(x, y, shaft_p0.0, shaft_p0.1, shaft_p1.0, shaft_p1.1);
                let d_shaft = d_seg - half_stroke;
                let dm = dash_mask(t_seg * shaft_len, stroke_px, spec.stroke_style);
                let shaft_cov = (0.5 - d_shaft).clamp(0.0, 1.0) * dm;
                let cap_cov = (0.5 - eval_caps(x, y)).clamp(0.0, 1.0);
                let final_cov = shaft_cov.max(cap_cov);
                if final_cov > 1e-4 {
                    over_blend(&mut acc, stroke_c, final_cov * stroke_alpha);
                }
            }

            let out_a = (acc[3] * overall_alpha).clamp(0.0, 1.0);
            let idx = ((py as usize) * (tex_w as usize) + (px as usize)) * 4;
            if out_a > 1e-4 && acc[3] > 1e-5 {
                let inv_a = 1.0 / acc[3];
                out[idx] = ((acc[0] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 1] = ((acc[1] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 2] = ((acc[2] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 3] = (out_a * 255.0).round() as u8;
            }
        }
    }

    (tex_w, tex_h, canvas_draw_dims, out)
}

/// Pure-Rust anti-aliased cubic Bezier SDF rasterizer for CapCut `10.2.0.4372` open `Custom`
/// pen paths (`!custom_closed`, `>= 2` nodes). Preserves exact alignment with `width_px`/`height_px`
/// even for degenerate horizontal/vertical open paths (`W == 0` or `H == 0`, matching `frame_011`).
fn rasterize_custom_open_bezier_rgba(
    spec: &ClipShapeSpec,
    max_dim: u32,
    canvas_w: f32,
) -> (u32, u32, [f32; 2], Vec<u8>) {
    let log_w = spec.width_px.clamp(0.0, 9999.0);
    let log_h = spec.height_px.clamp(0.0, 9999.0);
    let raw_pts_c = spec.sample_custom_bezier_local(log_w * 0.5, log_h * 0.5, 24);
    if raw_pts_c.len() < 2 {
        return (32, 32, [32.0, 32.0], vec![0u8; 32 * 32 * 4]);
    }

    let mut total_len_c = 0.0_f32;
    for w in raw_pts_c.windows(2) {
        total_len_c += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
    }
    let total_len_c = total_len_c.max(1.0);
    let max_d = max_dim.clamp(64, 1024) as f32;

    // Exact CapCut `10.2.0.4372` `REF_W = 720.0` normalization (`VECreator.dll` `0x182613423`):
    // `border_width = 4.0` yields `4.0 / 720.0` of `canvas_w` (`~2.0px` sleek stroke on preview
    // across `736×736`, `1080×1920`, `1920×1080`, and `4K`).
    let ref_scale = canvas_w.clamp(64.0, 16384.0) / 720.0;
    let stroke_canvas = spec.stroke_weight.clamp(1.0, 100.0) * ref_scale;
    let has_arrow = spec.stroke_start_cap == ShapeEndpointCap::Arrow
        || spec.stroke_end_cap == ShapeEndpointCap::Arrow;
    let has_round = spec.stroke_start_cap == ShapeEndpointCap::Round
        || spec.stroke_end_cap == ShapeEndpointCap::Round;
    let cap_len_max_c = (total_len_c * 0.45).max(4.0);
    let cap_len_c = (stroke_canvas * 5.0).clamp(cap_len_max_c.min(6.0 * ref_scale), cap_len_max_c);
    let cap_half_h_c = (cap_len_c * 0.5).max(stroke_canvas * 0.85);
    let r_dot_c = (stroke_canvas * 1.4).max(2.5 * ref_scale);
    let cap_pad_c = if has_arrow {
        (cap_half_h_c + 3.0 * ref_scale).max(9.0 * ref_scale)
    } else if has_round {
        (r_dot_c + 3.0 * ref_scale).max(6.0 * ref_scale)
    } else {
        (stroke_canvas * 0.8 + 2.5 * ref_scale).max(5.5 * ref_scale)
    };
    let shadow_dist_c = if spec.shadow_enabled {
        spec.shadow_distance.clamp(0.0, 100.0) * 0.45 * ref_scale
    } else {
        0.0
    };
    let shadow_blur_c = if spec.shadow_enabled { 6.8 * ref_scale } else { 0.0 };
    let pad_c = (cap_pad_c + shadow_dist_c + shadow_blur_c + 2.5 * ref_scale).max(5.5 * ref_scale);

    let box_w_c = log_w + 2.0 * pad_c;
    let box_h_c = log_h + 2.0 * pad_c;
    let scale = max_d / box_w_c.max(box_h_c).max(1.0);

    let tex_w = (((box_w_c * scale).round() as u32).max(32) + 1) & !1;
    let tex_h = (((box_h_c * scale).round() as u32).max(32) + 1) & !1;
    let canvas_draw_dims = [(tex_w as f32) / scale, (tex_h as f32) / scale];

    let cx = (tex_w as f32) * 0.5;
    let cy = (tex_h as f32) * 0.5;

    let pts_px: Vec<(f32, f32)> = raw_pts_c
        .iter()
        .map(|p| (p[0] * scale, p[1] * scale))
        .collect();
    let mut segs: Vec<((f32, f32), (f32, f32), f32, f32, f32, f32, f32, f32)> =
        Vec::with_capacity(pts_px.len().saturating_sub(1));
    let mut acc_s = 0.0_f32;
    let mut p_min_x = f32::INFINITY;
    let mut p_min_y = f32::INFINITY;
    let mut p_max_x = f32::NEG_INFINITY;
    let mut p_max_y = f32::NEG_INFINITY;
    for w in pts_px.windows(2) {
        let a = w[0];
        let b = w[1];
        let seg_len = (b.0 - a.0).hypot(b.1 - a.1);
        p_min_x = p_min_x.min(a.0).min(b.0);
        p_min_y = p_min_y.min(a.1).min(b.1);
        p_max_x = p_max_x.max(a.0).max(b.0);
        p_max_y = p_max_y.max(a.1).max(b.1);
        if seg_len > 1e-4 {
            segs.push((
                a,
                b,
                acc_s,
                seg_len,
                a.0.min(b.0),
                a.1.min(b.1),
                a.0.max(b.0),
                a.1.max(b.1),
            ));
            acc_s += seg_len;
        }
    }
    if segs.is_empty() {
        let p = pts_px[0];
        segs.push((p, (p.0 + 0.5, p.1), 0.0, 0.5, p.0, p.1, p.0 + 0.5, p.1));
    }

    let stroke_px = (stroke_canvas * scale).max(1.15);
    let half_stroke = stroke_px * 0.5;
    let cap_len = (cap_len_c * scale).max(4.0);
    let cap_half_h = (cap_half_h_c * scale).max(3.5);
    let r_dot = (r_dot_c * scale).max(3.0);

    let first_seg = segs.first().unwrap();
    let last_seg = segs.last().unwrap();
    let p0 = first_seg.0;
    let p1 = last_seg.1;
    let (stx, sty) = {
        let d = (first_seg.1.0 - first_seg.0.0).hypot(first_seg.1.1 - first_seg.0.1).max(1e-4);
        ((first_seg.1.0 - first_seg.0.0) / d, (first_seg.1.1 - first_seg.0.1) / d)
    };
    let (etx, ety) = {
        let d = (last_seg.1.0 - last_seg.0.0).hypot(last_seg.1.1 - last_seg.0.1).max(1e-4);
        ((last_seg.1.0 - last_seg.0.0) / d, (last_seg.1.1 - last_seg.0.1) / d)
    };
    let (snx, sny) = (-sty, stx);
    let (enx, eny) = (-ety, etx);

    let start_tri = (
        p0,
        (p0.0 + stx * cap_len + snx * cap_half_h, p0.1 + sty * cap_len + sny * cap_half_h),
        (p0.0 + stx * cap_len - snx * cap_half_h, p0.1 + sty * cap_len - sny * cap_half_h),
    );
    let end_tri = (
        p1,
        (p1.0 - etx * cap_len + enx * cap_half_h, p1.1 - ety * cap_len + eny * cap_half_h),
        (p1.0 - etx * cap_len - enx * cap_half_h, p1.1 - ety * cap_len - eny * cap_half_h),
    );

    let shadow_rad = spec.shadow_angle_deg.to_radians();
    let sh_dx = shadow_rad.cos() * (shadow_dist_c * scale);
    let sh_dy = shadow_rad.sin() * (shadow_dist_c * scale);
    let shadow_blur_px = (shadow_blur_c * scale).clamp(2.0, 18.0);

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
    let overall_alpha = (spec.opacity_pct / 100.0).clamp(0.0, 1.0);
    let stroke_alpha = (spec.stroke_opacity_pct / 100.0).clamp(0.0, 1.0);
    let shadow_alpha = (spec.shadow_opacity_pct / 100.0).clamp(0.0, 1.0);

    let eval_caps = |x: f32, y: f32| -> f32 {
        let mut cap_d = f32::INFINITY;
        match spec.stroke_start_cap {
            ShapeEndpointCap::Arrow => {
                cap_d = cap_d.min(sd_triangle(x, y, start_tri.0, start_tri.1, start_tri.2));
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x - p0.0).hypot(y - p0.1) - r_dot);
            }
            ShapeEndpointCap::None => {}
        }
        match spec.stroke_end_cap {
            ShapeEndpointCap::Arrow => {
                cap_d = cap_d.min(sd_triangle(x, y, end_tri.0, end_tri.1, end_tri.2));
            }
            ShapeEndpointCap::Round => {
                cap_d = cap_d.min((x - p1.0).hypot(y - p1.1) - r_dot);
            }
            ShapeEndpointCap::None => {}
        }
        cap_d
    };

    let eval_polyline_dist = |x: f32, y: f32, cutoff: f32| -> (f32, f32) {
        if x < p_min_x - cutoff
            || x > p_max_x + cutoff
            || y < p_min_y - cutoff
            || y > p_max_y + cutoff
        {
            return (cutoff + 10.0, 0.0);
        }
        let mut min_d = cutoff + 10.0;
        let mut best_s = 0.0_f32;
        for &(a, b, s0, slen, sx0, sy0, sx1, sy1) in &segs {
            if x < sx0 - min_d || x > sx1 + min_d || y < sy0 - min_d || y > sy1 + min_d {
                continue;
            }
            let (d, t) = dist_to_segment(x, y, a.0, a.1, b.0, b.1);
            if d < min_d {
                min_d = d;
                best_s = s0 + t * slen;
            }
        }
        (min_d, best_s)
    };

    let stroke_cutoff = half_stroke + 2.0;
    let shadow_cutoff = half_stroke + shadow_blur_px * 1.6 + 2.0;

    let mut out = vec![0u8; (tex_w as usize) * (tex_h as usize) * 4];
    for py in 0..tex_h {
        let y = (py as f32) + 0.5 - cy;
        for px in 0..tex_w {
            let x = (px as f32) + 0.5 - cx;
            let mut acc = [0.0_f32; 4];

            if spec.shadow_enabled && shadow_alpha > 1e-4 {
                let sx = x - sh_dx;
                let sy = y - sh_dy;
                let (d_poly, _) = eval_polyline_dist(sx, sy, shadow_cutoff);
                let sd_sh = (d_poly - half_stroke).min(eval_caps(sx, sy));
                if sd_sh < shadow_blur_px * 1.5 {
                    let t = ((shadow_blur_px - sd_sh) / (shadow_blur_px * 2.0)).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    over_blend(&mut acc, shadow_c, smooth * shadow_alpha);
                }
            }

            if spec.stroke_enabled && stroke_alpha > 1e-4 {
                let (d_poly, s_poly) = eval_polyline_dist(x, y, stroke_cutoff);
                let d_shaft = d_poly - half_stroke;
                let dm = dash_mask(s_poly, stroke_px, spec.stroke_style);
                let shaft_cov = (0.5 - d_shaft).clamp(0.0, 1.0) * dm;
                let cap_cov = (0.5 - eval_caps(x, y)).clamp(0.0, 1.0);
                let final_cov = shaft_cov.max(cap_cov);
                if final_cov > 1e-4 {
                    over_blend(&mut acc, stroke_c, final_cov * stroke_alpha);
                }
            }

            let out_a = (acc[3] * overall_alpha).clamp(0.0, 1.0);
            let idx = ((py as usize) * (tex_w as usize) + (px as usize)) * 4;
            if out_a > 1e-4 && acc[3] > 1e-5 {
                let inv_a = 1.0 / acc[3];
                out[idx] = ((acc[0] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 1] = ((acc[1] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 2] = ((acc[2] * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                out[idx + 3] = (out_a * 255.0).round() as u8;
            }
        }
    }

    (tex_w, tex_h, canvas_draw_dims, out)
}

/// Convenience wrapper returning `(tex_w, tex_h, rgba)`.
#[cfg(test)]
#[must_use]
pub(crate) fn rasterize_parametric_shape_rgba(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> (u32, u32, Vec<u8>) {
    let (w, h, _, rgba) = rasterize_parametric_shape_with_dims(spec, max_dim);
    (w, h, rgba)
}

#[derive(Default)]
struct ShapeTextureCache {
    entries: HashMap<(u64, u64, u32), (TextureHandle, [u32; 2], [f32; 2])>,
    lru: VecDeque<(u64, u64, u32)>,
}

const SHAPE_TEX_LRU_MAX: usize = 32;

/// Resolves or rasterizes the live GPU texture for a parametric Shape clip on the Player canvas,
/// cached cleanly by `(clip_id, spec.content_hash(), canvas_w_u32)`. Returns `(tex, [w, h], canvas_draw_dims)`.
pub(crate) fn resolve_shape_texture(
    ctx: &egui::Context,
    clip_id: u64,
    spec: &ClipShapeSpec,
    canvas_w: f32,
) -> (TextureHandle, [u32; 2], [f32; 2]) {
    let hash = spec.content_hash();
    let cw_u32 = canvas_w.round().clamp(64.0, 16384.0) as u32;
    let id = egui::Id::NULL.with("ed_shape_gpu_cache_v5");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<ShapeTextureCache>>>(id, || {
            Arc::new(Mutex::new(ShapeTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    let key = (clip_id, hash, cw_u32);
    if let Some((tex, sz, dims)) = guard.entries.get(&key) {
        return (tex.clone(), *sz, *dims);
    }

    // Drop stale hashes for the same clip_id so dragging sliders never leaks GPU memory.
    guard.entries.retain(|&(cid, _, _), _| cid != clip_id);
    guard.lru.retain(|&(cid, _, _)| cid != clip_id);

    let (w, h, canvas_draw_dims, rgba) =
        rasterize_parametric_shape_with_dims_for_canvas(spec, 512, canvas_w);
    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    let tex = ctx.load_texture(
        format!("ed_shape_{clip_id}_{hash:016x}_{cw_u32}"),
        img,
        TextureOptions::LINEAR,
    );
    guard.entries.insert(key, (tex.clone(), [w, h], canvas_draw_dims));
    guard.lru.push_back(key);
    while guard.lru.len() > SHAPE_TEX_LRU_MAX {
        if let Some(old) = guard.lru.pop_front() {
            guard.entries.remove(&old);
        }
    }
    (tex, [w, h], canvas_draw_dims)
}

/// Renders and caches a high-resolution transparent RGBA PNG on disk for FFmpeg Export,
/// returning `(path, tex_w, tex_h, canvas_draw_dims)` for 1:1 Player/Export parity.
#[must_use]
pub(crate) fn ensure_shape_export_png(
    spec: &ClipShapeSpec,
    max_dim: u32,
) -> Option<(PathBuf, u32, u32, [f32; 2])> {
    ensure_shape_export_png_for_canvas(spec, max_dim, 1920.0)
}

#[must_use]
pub(crate) fn ensure_shape_export_png_for_canvas(
    spec: &ClipShapeSpec,
    max_dim: u32,
    canvas_w: f32,
) -> Option<(PathBuf, u32, u32, [f32; 2])> {
    let hash = spec.content_hash();
    let cw_u32 = canvas_w.round().clamp(64.0, 16384.0) as u32;
    let dir = std::env::temp_dir().join("alurstudio_shape_export_cache_v5");
    let _ = std::fs::create_dir_all(&dir);
    let (rw, rh, canvas_draw_dims, rgba) =
        rasterize_parametric_shape_with_dims_for_canvas(spec, max_dim, canvas_w);
    let path = dir.join(format!("shape_{hash:016x}_w{cw_u32}_{rw}x{rh}.png"));
    if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() > 64) {
        return Some((path, rw, rh, canvas_draw_dims));
    }
    if write_rgba_png(&path, rw, rh, &rgba) {
        Some((path, rw, rh, canvas_draw_dims))
    } else {
        None
    }
}
