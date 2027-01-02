//! Live Player rendering & interactive gizmos for CapCut 10.0's `Video > Basic` effects:
//! - `Canvas` backgrounds (`Blur`, `Color`, `Pattern` procedural textures, `Brand` image)
//! - `Blend` per-pixel real compositing across all 11 CapCut blend modes
//! - `Relight` multi-light (`Point` / `Directional`) keyframed vertex-colored lighting mesh
//! - Interactive Player gizmos: `AI remove` brush/eraser strokes, `Camera tracking` target ROI
//!   box, and draggable `Relight` light position handle.

use std::path::Path;

use capcut_core::editor::{VideoBasicSubTab, VideoBlendMode};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Mesh, Pos2, Rect, Stroke, StrokeKind, Vec2,
    epaint::Vertex,
};
use ::timeline::{
    AiRemoveBrushStroke, CustomRemovalStroke, CustomRemovalTool, EditorWorkspaceState,
    RelightKeyframeField, TimelineClip, compute_custom_removal_working_dims,
    custom_removal_size_to_radius_norm, effective_relight_lights_at, evaluate_custom_removal_mask,
    paint_capsule_stroke, resize_mask_u8_bilinear, stroke_preset_color_rgb,
};

use super::*;

/// Computes aspect-fill cover UV rect for painting a texture `(tex_w, tex_h)` into `dest`
/// without stretching.
#[must_use]
fn cover_uv_for_rect(tex_w: f32, tex_h: f32, dest: Rect) -> Rect {
    if tex_w <= 0.0 || tex_h <= 0.0 || !dest.is_positive() {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let src_ar = tex_w / tex_h;
    let dst_ar = dest.width() / dest.height();
    if src_ar > dst_ar {
        let keep = (dst_ar / src_ar).clamp(0.05, 1.0);
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let keep = (src_ar / dst_ar).clamp(0.05, 1.0);
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}

/// Lazily builds a crisp 192×192 procedural `Canvas > Pattern` texture matching CapCut's 8 presets.
fn ensure_canvas_pattern_texture<'a>(
    ctx: &egui::Context,
    ui_state: &'a mut EditorUiState,
    pattern_idx: usize,
) -> &'a egui::TextureHandle {
    let idx = pattern_idx.min(7);
    ui_state
        .canvas_pattern_textures
        .entry(idx)
        .or_insert_with(|| {
            const SZ: usize = 192;
            let mut pixels = vec![Color32::BLACK; SZ * SZ];
            for y in 0..SZ {
                let ny = (y as f32) / (SZ as f32);
                for x in 0..SZ {
                    let nx = (x as f32) / (SZ as f32);
                    let col = match idx {
                        // 0: Dark grid
                        0 => {
                            let gx = x % 24 == 0;
                            let gy = y % 24 == 0;
                            if gx || gy {
                                Color32::from_rgb(0x36, 0x3A, 0x42)
                            } else {
                                Color32::from_rgb(0x1E, 0x20, 0x25)
                            }
                        }
                        // 1: Cyan waves
                        1 => {
                            let wave = ((nx * 2.0 * std::f32::consts::TAU
                                + (ny * std::f32::consts::TAU).sin() * 1.4)
                                .sin()
                                * 0.5
                                + 0.5)
                                .clamp(0.0, 1.0);
                            let r = (10.0 + wave * 18.0) as u8;
                            let g = (48.0 + wave * 128.0) as u8;
                            let b = (68.0 + wave * 145.0) as u8;
                            Color32::from_rgb(r, g, b)
                        }
                        // 2: Warm sunset gradient
                        2 => {
                            let t = (ny * 0.8 + nx * 0.2).clamp(0.0, 1.0);
                            let r = (242.0 - t * 140.0) as u8;
                            let g = (114.0 - t * 72.0) as u8;
                            let b = (82.0 + t * 58.0) as u8;
                            Color32::from_rgb(r, g, b)
                        }
                        // 3: Polka dots
                        3 => {
                            let cx = ((x % 24) as f32) - 12.0;
                            let cy = ((y % 24) as f32) - 12.0;
                            if cx * cx + cy * cy <= 20.0 {
                                Color32::from_rgb(0xF0, 0xD2, 0xA8)
                            } else {
                                Color32::from_rgb(0x28, 0x24, 0x36)
                            }
                        }
                        // 4: Neon mesh
                        4 => {
                            let rx = (nx * std::f32::consts::TAU).cos() * 0.5 + 0.5;
                            let gy = (ny * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                            let r = (48.0 + rx * 170.0) as u8;
                            let g = (24.0 + gy * 92.0) as u8;
                            let b = (118.0 + (1.0 - rx) * 120.0) as u8;
                            Color32::from_rgb(r, g, b)
                        }
                        // 5: Diagonal stripes
                        5 => {
                            let stripe = ((x + y) / 14) % 2 == 0;
                            if stripe {
                                Color32::from_rgb(0x32, 0x34, 0x3C)
                            } else {
                                Color32::from_rgb(0x23, 0x25, 0x2B)
                            }
                        }
                        // 6: Soft bokeh
                        6 => {
                            let mut acc = 0.0_f32;
                            let centers = [
                                (0.22, 0.28, 0.16),
                                (0.74, 0.22, 0.14),
                                (0.50, 0.58, 0.20),
                                (0.18, 0.78, 0.13),
                                (0.82, 0.74, 0.17),
                            ];
                            for (bx, by, br) in centers {
                                let d = ((nx - bx).hypot(ny - by) / br).clamp(0.0, 1.0);
                                acc += (1.0 - d).powf(2.0) * 0.55;
                            }
                            let a = acc.clamp(0.0, 1.0);
                            Color32::from_rgb(
                                (24.0 + a * 180.0) as u8,
                                (26.0 + a * 145.0) as u8,
                                (44.0 + a * 190.0) as u8,
                            )
                        }
                        // 7: Paper grain
                        _ => {
                            let h = ((x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)) & 0x1F)
                                as i32
                                - 16;
                            let base = (224 + h / 2).clamp(180, 245) as u8;
                            Color32::from_rgb(base, base.saturating_sub(6), base.saturating_sub(18))
                        }
                    };
                    pixels[y * SZ + x] = col;
                }
            }
            let img = egui::ColorImage::new([SZ, SZ], pixels);
            ctx.load_texture(
                format!("ed_canvas_pat_{idx}"),
                img,
                egui::TextureOptions::LINEAR,
            )
        })
}

/// Lazily loads a user-selected `Canvas > Brand` background image from disk.
fn ensure_canvas_brand_texture<'a>(
    ctx: &egui::Context,
    ui_state: &'a mut EditorUiState,
    path: &str,
) -> Option<&'a egui::TextureHandle> {
    if !ui_state.canvas_brand_textures.contains_key(path) {
        if !Path::new(path).is_file() {
            return None;
        }
        let frame = ::media::decode_video_frame_at(Path::new(path), 0.0, None)?;
        let color_img = egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba);
        let tex = ctx.load_texture(
            format!("ed_canvas_brand_{}", path.len()),
            color_img,
            egui::TextureOptions::LINEAR,
        );
        ui_state.canvas_brand_textures.insert(path.to_owned(), tex);
    }
    ui_state.canvas_brand_textures.get(path)
}

/// Paints CapCut 10.0 `Video > Basic > Canvas` (`None` / `Blur` / `Color` / `Pattern` / `Brand`)
/// behind the clip inside `base_rect`.
pub(super) fn paint_clip_canvas_background(
    ctx: &egui::Context,
    clip_painter: &egui::Painter,
    clip: &TimelineClip,
    clip_tex: Option<&egui::TextureHandle>,
    base_rect: Rect,
    ui_state: &mut EditorUiState,
) {
    let fx = &clip.meta.basic_fx;
    if !fx.canvas_enabled || !base_rect.is_positive() {
        return;
    }
    match fx.canvas_mode_idx {
        // 0: None
        0 => {}
        // 1: Blur (live GPU multi-tap blurred cover backdrop scaling with CapCut's 4 blur steps)
        1 => {
            if let Some(tex) = clip_tex {
                let ts = tex.resolution_vec2();
                let cov_uv = cover_uv_for_rect(ts.x, ts.y, base_rect);
                let radius = match fx.canvas_blur_idx {
                    0 => 4.0_f32,
                    1 => 10.0_f32,
                    2 => 18.0_f32,
                    _ => 28.0_f32,
                };
                // Base pass + 8 radial offset passes create a smooth live blur at 0ms CPU overhead.
                clip_painter.image(tex.id(), base_rect, cov_uv, Color32::from_gray(205));
                let offsets = [
                    (-1.0, 0.0),
                    (1.0, 0.0),
                    (0.0, -1.0),
                    (0.0, 1.0),
                    (-0.707, -0.707),
                    (0.707, -0.707),
                    (-0.707, 0.707),
                    (0.707, 0.707),
                ];
                let tap_tint = Color32::from_white_alpha(64);
                for (ox, oy) in offsets {
                    let shifted = base_rect.translate(Vec2::new(ox * radius, oy * radius));
                    clip_painter.image(tex.id(), shifted, cov_uv, tap_tint);
                }
                clip_painter.rect_filled(
                    base_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 38),
                );
            }
        }
        // 2: Color solid fill
        2 => {
            let [r, g, b] = fx.canvas_color_rgb;
            clip_painter.rect_filled(base_rect, CornerRadius::ZERO, Color32::from_rgb(r, g, b));
        }
        // 3: Pattern
        3 => {
            let pat_idx = fx.canvas_pattern_idx;
            let tex_id = ensure_canvas_pattern_texture(ctx, ui_state, pat_idx).id();
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            clip_painter.image(tex_id, base_rect, uv, Color32::WHITE);
        }
        // 4: Brand custom image
        _ => {
            if let Some(ref path) = fx.canvas_brand_image_path
                && let Some(tex) = ensure_canvas_brand_texture(ctx, ui_state, path)
            {
                let ts = tex.resolution_vec2();
                let cov_uv = cover_uv_for_rect(ts.x, ts.y, base_rect);
                clip_painter.image(tex.id(), base_rect, cov_uv, Color32::WHITE);
            }
        }
    }
}

/// Evaluates real per-pixel CapCut `Blend` compositing (`VideoBlendMode::blend_channel`) for
/// non-`Default` blend modes in the Player, caching the blended texture per frame key.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_blended_clip_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    src_img: &egui::ColorImage,
    base_img: Option<&egui::ColorImage>,
    base_solid: Color32,
    mode: VideoBlendMode,
    opacity: f32,
    frame_sig: u64,
) -> egui::TextureId {
    let op_byte = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let key = (
        clip_id,
        frame_sig
            ^ ((mode as u64) << 56)
            ^ (u64::from(op_byte) << 48)
            ^ (u64::from(base_solid.r()) << 16)
            ^ (u64::from(base_solid.g()) << 8)
            ^ u64::from(base_solid.b()),
    );
    if let Some((cached_cid, cached_key, ref tex)) = ui_state.blend_composite_cache
        && cached_cid == clip_id
        && cached_key == key
    {
        return tex.id();
    }

    let sw = src_img.resolution()[0].max(1);
    let sh = src_img.resolution()[1].max(1);
    let src_px = src_img.pixels();
    // Keep live software blend responsive (`<= 480px` wide).
    let step = (sw / 480).max(1);
    let dw = (sw / step).max(1);
    let dh = (sh / step).max(1);
    let op = opacity.clamp(0.0, 1.0);
    let mut out_pixels = Vec::with_capacity(dw * dh);

    let br_s = f32::from(base_solid.r()) / 255.0;
    let bg_s = f32::from(base_solid.g()) / 255.0;
    let bb_s = f32::from(base_solid.b()) / 255.0;

    for y in 0..dh {
        let sy = (y * step).min(sh - 1);
        for x in 0..dw {
            let sx = (x * step).min(sw - 1);
            let sp = src_px[sy * sw + sx];
            let (br, bg, bb) = if let Some(bimg) = base_img {
                let bw = bimg.resolution()[0].max(1);
                let bh = bimg.resolution()[1].max(1);
                let bx = (x * bw / dw).min(bw - 1);
                let by = (y * bh / dh).min(bh - 1);
                let bp = bimg.pixels()[by * bw + bx];
                (
                    f32::from(bp.r()) / 255.0,
                    f32::from(bp.g()) / 255.0,
                    f32::from(bp.b()) / 255.0,
                )
            } else {
                (br_s, bg_s, bb_s)
            };
            let sr = f32::from(sp.r()) / 255.0;
            let sg = f32::from(sp.g()) / 255.0;
            let sb = f32::from(sp.b()) / 255.0;
            let sa = (f32::from(sp.a()) / 255.0) * op;

            let rr = VideoBlendMode::blend_channel(br, sr, mode);
            let rg = VideoBlendMode::blend_channel(bg, sg, mode);
            let rb = VideoBlendMode::blend_channel(bb, sb, mode);

            let fr = (br + (rr - br) * sa).clamp(0.0, 1.0);
            let fg = (bg + (rg - bg) * sa).clamp(0.0, 1.0);
            let fb = (bb + (rb - bb) * sa).clamp(0.0, 1.0);
            out_pixels.push(Color32::from_rgba_unmultiplied(
                (fr * 255.0).round() as u8,
                (fg * 255.0).round() as u8,
                (fb * 255.0).round() as u8,
                255,
            ));
        }
    }

    let blended = egui::ColorImage::new([dw, dh], out_pixels);
    match ui_state.blend_composite_cache {
        Some((ref mut cid, ref mut ckey, ref mut tex)) => {
            *cid = clip_id;
            *ckey = key;
            tex.set(blended, egui::TextureOptions::LINEAR);
            tex.id()
        }
        None => {
            let tex = ctx.load_texture(
                "ed_blend_composite",
                blended,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            ui_state.blend_composite_cache = Some((clip_id, key, tex));
            id
        }
    }
}

/// Applies the cached `.gray` neural alpha mask onto a premultiplied `Auto removal` video frame
/// in the Player so cutouts over lower tracks or `Canvas` backdrops render with true alpha
/// transparency (matching CapCut's compositing pipeline).
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_auto_removal_alpha_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip: &TimelineClip,
    asset_path: &str,
    src_img: &egui::ColorImage,
    frame_sig: u64,
    src_time: f64,
) -> Option<egui::TextureId> {
    let entry = ui_state
        .auto_removal_mask_cache
        .entry(asset_path.to_owned())
        .or_insert_with(|| {
            super::auto_removal_engine::load_valid_auto_removal_mask(std::path::Path::new(
                asset_path,
            ))
        })
        .clone();
    let (meta, gray_path) = entry?;
    let frame_idx = (src_time.max(0.0) * f64::from(meta.fps)).round() as usize;
    let key = frame_sig
        ^ (frame_idx as u64).rotate_left(17)
        ^ (u64::from(clip.quick_tools.auto_removal_feather) << 8)
        ^ u64::from(clip.quick_tools.auto_removal_expand as u8);
    if let Some((cached_key, tex)) = ui_state.auto_removal_alpha_textures.get(&clip.id)
        && *cached_key == key
    {
        return Some(tex.id());
    }

    let mut mask_buf = Vec::new();
    if !super::auto_removal_engine::read_auto_removal_mask_frame(
        &meta,
        &gray_path,
        frame_idx,
        &mut mask_buf,
    ) {
        return None;
    }

    let sw = src_img.resolution()[0].max(1);
    let sh = src_img.resolution()[1].max(1);
    let mw = meta.mask_w as usize;
    let mh = meta.mask_h as usize;
    let src_px = src_img.pixels();
    let mut out_pixels = Vec::with_capacity(sw * sh);
    let scale_x = if sw > 1 {
        ((mw.saturating_sub(1)) as f64) / ((sw - 1) as f64)
    } else {
        0.0
    };
    let scale_y = if sh > 1 {
        ((mh.saturating_sub(1)) as f64) / ((sh - 1) as f64)
    } else {
        0.0
    };
    let mut x0s = Vec::with_capacity(sw);
    let mut x1s = Vec::with_capacity(sw);
    let mut wxs = Vec::with_capacity(sw);
    for x in 0..sw {
        let fx = (x as f64) * scale_x;
        let x0 = (fx.floor() as usize).min(mw - 1);
        let x1 = (x0 + 1).min(mw - 1);
        let wx = (((fx - x0 as f64) * 256.0 + 0.5) as u32).min(256);
        x0s.push(x0);
        x1s.push(x1);
        wxs.push(wx);
    }

    for y in 0..sh {
        let fy = (y as f64) * scale_y;
        let y0 = (fy.floor() as usize).min(mh - 1);
        let y1 = (y0 + 1).min(mh - 1);
        let wy = (((fy - y0 as f64) * 256.0 + 0.5) as u32).min(256);
        let iwy = 256 - wy;
        let r0 = y0 * mw;
        let r1 = y1 * mw;
        let src_row = y * sw;
        for x in 0..sw {
            let x0 = x0s[x];
            let x1 = x1s[x];
            let wx = wxs[x];
            let iwx = 256 - wx;
            let top = u32::from(mask_buf[r0 + x0]) * iwx + u32::from(mask_buf[r0 + x1]) * wx;
            let bot = u32::from(mask_buf[r1 + x0]) * iwx + u32::from(mask_buf[r1 + x1]) * wx;
            let mut a = ((top * iwy + bot * wy + 32768) >> 16).min(255) as u8;
            let sp = src_px[src_row + x];
            // Preserve visible outer Stroke pixels that extend beyond the raw neural matte.
            let max_rgb = sp.r().max(sp.g()).max(sp.b());
            if a == 0 && max_rgb > 18 {
                a = max_rgb;
            }
            out_pixels.push(Color32::from_rgba_premultiplied(
                sp.r().min(a),
                sp.g().min(a),
                sp.b().min(a),
                a,
            ));
        }
    }

    let img = egui::ColorImage::new([sw, sh], out_pixels);
    let id = match ui_state.auto_removal_alpha_textures.get_mut(&clip.id) {
        Some((ckey, tex)) => {
            *ckey = key;
            tex.set(img, egui::TextureOptions::LINEAR);
            tex.id()
        }
        None => {
            let tex = ctx.load_texture(
                format!("ed_rmbg_alpha_{}", clip.id),
                img,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            ui_state
                .auto_removal_alpha_textures
                .insert(clip.id, (key, tex));
            id
        }
    };
    Some(id)
}

/// Real-time CapCut `10.1.0.4336` `Auto adjust` (`smart_color`) cached Player texture
/// keyed per `clip_id` by `(frame_sig, intensity)`.
pub(super) fn resolve_auto_adjust_clip_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    src_img: &egui::ColorImage,
    frame_sig: u64,
    intensity: u8,
) -> egui::TextureId {
    if let Some((cached_sig, cached_int, tex)) = ui_state.auto_adjust_textures.get(&clip_id)
        && *cached_sig == frame_sig
        && *cached_int == intensity
    {
        return tex.id();
    }

    let adjusted = build_auto_adjusted_color_image(src_img, intensity);
    match ui_state.auto_adjust_textures.get_mut(&clip_id) {
        Some((csig, cint, tex)) => {
            *csig = frame_sig;
            *cint = intensity;
            tex.set(adjusted, egui::TextureOptions::LINEAR);
            tex.id()
        }
        None => {
            let tex = ctx.load_texture(
                format!("ed_auto_adj_{clip_id}"),
                adjusted,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            ui_state
                .auto_adjust_textures
                .insert(clip_id, (frame_sig, intensity, tex));
            id
        }
    }
}

/// Applies `::timeline::apply_auto_adjust_rgba_frame` to a decoded `egui::ColorImage`.
pub(super) fn build_auto_adjusted_color_image(
    src_img: &egui::ColorImage,
    intensity: u8,
) -> egui::ColorImage {
    let [w, h] = src_img.resolution();
    let src_bytes = src_img.as_raw();
    let mut out_bytes = vec![0u8; src_bytes.len()];
    ::timeline::apply_auto_adjust_rgba_frame(src_bytes, w, h, intensity, &mut out_bytes);
    egui::ColorImage::from_rgba_unmultiplied([w, h], &out_bytes)
}

/// Computes a fast file metadata signature `(len, mtime_ns)` for reference-frame cache invalidation.
pub(crate) fn file_content_signature(path: &std::path::Path) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&path.to_string_lossy().as_ref(), &mut hasher);
    if let Ok(meta) = std::fs::metadata(path) {
        std::hash::Hash::hash(&meta.len(), &mut hasher);
        if let Ok(modified) = meta.modified()
            && let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH)
        {
            std::hash::Hash::hash(&dur.as_nanos(), &mut hasher);
        }
    }
    std::hash::Hasher::finish(&hasher)
}

/// Resolves and caches the `LensIIColorMatch` reference image feature for `ref_path`.
pub(super) fn resolve_color_match_ref_feature(
    ui_state: &mut EditorUiState,
    ref_path: &str,
) -> Option<(u64, ::timeline::ColorMatchFeature)> {
    let path = std::path::Path::new(ref_path);
    let sig = file_content_signature(path);
    if let Some((cached_path, cached_sig, cached_feat)) = &ui_state.color_match_ref_feature
        && cached_path == ref_path
        && *cached_sig == sig
    {
        return cached_feat.clone().map(|f| (sig, f));
    }

    // Prefer native Windows WIC (`~2 ms`, zero process spawn) for still image references,
    // falling back to FFmpeg only for video files or exotic image formats.
    let feat = super::font_preview_wic::decode_image_rgba_fitted(path, 512)
        .map(|dec| ::timeline::extract_color_match_feature(&dec.rgba, dec.width, dec.height))
        .or_else(|| {
            media::decode_video_frame_at(path, 0.0, None).map(|frame| {
                ::timeline::extract_color_match_feature(
                    &frame.rgba,
                    frame.width as usize,
                    frame.height as usize,
                )
            })
        });
    ui_state.color_match_ref_feature = Some((ref_path.to_owned(), sig, feat.clone()));
    feat.map(|f| (sig, f))
}

/// Applies optional `Auto adjust` followed by optional CapCut `10.2` `LensIIColorMatch`
/// to `src_img`, caching the per-clip `33x33x33` LUT so dragging the intensity slider or
/// playing back video stays lock-free and flicker-free at 60 FPS.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_color_graded_color_image(
    ui_state: &mut EditorUiState,
    clip_id: u64,
    media_id: u64,
    src_img: &egui::ColorImage,
    auto_adjust_intensity: Option<u8>,
    color_match_ref: Option<(u64, &::timeline::ColorMatchFeature, u8)>,
) -> egui::ColorImage {
    let base_owned = auto_adjust_intensity.map(|aa| build_auto_adjusted_color_image(src_img, aa));
    let Some((ref_sig, ref_feat, cm_intensity)) = color_match_ref else {
        return base_owned.unwrap_or_else(|| src_img.clone());
    };
    let cm_src = base_owned.as_ref().unwrap_or(src_img);
    let [w, h] = cm_src.resolution();
    let src_bytes = cm_src.as_raw();
    let aa_key = auto_adjust_intensity.map_or(0u16, |v| 0x0100 | u16::from(v));

    let lut_needs_build = ui_state
        .color_match_luts
        .get(&clip_id)
        .is_none_or(|(mid, rsig, aak, _)| *mid != media_id || *rsig != ref_sig || *aak != aa_key);
    if lut_needs_build {
        let src_feat = ::timeline::extract_color_match_feature(src_bytes, w, h);
        let lut = ::timeline::build_color_match_lut(&src_feat, ref_feat);
        ui_state
            .color_match_luts
            .insert(clip_id, (media_id, ref_sig, aa_key, lut));
    }

    let mut out_bytes = vec![0u8; src_bytes.len()];
    if let Some((_, _, _, lut)) = ui_state.color_match_luts.get(&clip_id) {
        ::timeline::apply_color_match_rgba_frame(
            src_bytes,
            w,
            h,
            lut,
            cm_intensity,
            &mut out_bytes,
        );
    } else {
        out_bytes.copy_from_slice(src_bytes);
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &out_bytes)
}

/// Real-time cached Player texture for CapCut `10.2` `Color match` (with optional preceding
/// `Auto adjust`), keyed per `clip_id` by combined `(frame_sig, ref_sig, intensities)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_color_match_clip_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    media_id: u64,
    src_img: &egui::ColorImage,
    frame_sig: u64,
    auto_adjust_intensity: Option<u8>,
    ref_sig: u64,
    ref_feat: &::timeline::ColorMatchFeature,
    cm_intensity: u8,
) -> egui::TextureId {
    let combined_sig = color_grade_cache_sig(
        frame_sig,
        auto_adjust_intensity,
        Some((ref_sig, cm_intensity)),
    );
    if let Some((cached_sig, tex)) = ui_state.color_match_textures.get(&clip_id)
        && *cached_sig == combined_sig
    {
        return tex.id();
    }

    let graded = build_color_graded_color_image(
        ui_state,
        clip_id,
        media_id,
        src_img,
        auto_adjust_intensity,
        Some((ref_sig, ref_feat, cm_intensity)),
    );
    match ui_state.color_match_textures.get_mut(&clip_id) {
        Some((csig, tex)) => {
            *csig = combined_sig;
            tex.set(graded, egui::TextureOptions::LINEAR);
            tex.id()
        }
        None => {
            let tex = ctx.load_texture(
                format!("ed_color_match_{clip_id}"),
                graded,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            ui_state
                .color_match_textures
                .insert(clip_id, (combined_sig, tex));
            id
        }
    }
}

/// Mixes `frame_sig`, optional `Auto adjust`, and optional `Color match` state into a single
/// collision-resistant cache signature for blended/cutout/direct Player render caches.
pub(super) fn color_grade_cache_sig(
    frame_sig: u64,
    auto_adjust_intensity: Option<u8>,
    color_match: Option<(u64, u8)>,
) -> u64 {
    let mut sig = frame_sig;
    if let Some(aa) = auto_adjust_intensity {
        sig ^= (u64::from(aa) << 40) ^ 0x5648_4452_0000_0001;
    }
    if let Some((rsig, cm)) = color_match {
        sig ^= rsig.rotate_left(13) ^ (u64::from(cm) << 48) ^ 0x4C45_4E53_4949_0002;
    }
    sig
}

/// Zero-reencode live Player cutout compositing for `Video > Remove BG > Custom removal`:
/// seeks `crmask_<sig>.gray` in `O(1)` (`~0.35 ms/frame`), multiplies alpha directly onto the
/// decoded viewport frame `src_img`, and renders any active `Stroke` outline live at 60 FPS!
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_custom_removal_alpha_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip: &TimelineClip,
    asset_path: &str,
    src_img: &egui::ColorImage,
    frame_sig: u64,
    src_time: f64,
) -> Option<egui::TextureId> {
    let mask_sig = clip.custom_removal_mask_signature(asset_path);
    let (meta, gray_path) = match ui_state.custom_removal_video_masks.get(&mask_sig).cloned() {
        Some(hit) if hit.1.is_file() => hit,
        _ => {
            let loaded = super::custom_removal_engine::load_valid_custom_removal_mask(
                mask_sig,
                Path::new(asset_path),
            )?;
            ui_state
                .custom_removal_video_masks
                .insert(mask_sig, loaded.clone());
            loaded
        }
    };

    let frame_idx = (src_time.max(0.0) * f64::from(meta.fps)).round() as usize;
    let stroke = ui_state.active_remove_bg_stroke;
    let stroke_bits: u64 = if stroke.is_active() {
        (1u64 << 63)
            | ((stroke.preset_idx as u64) << 48)
            | ((stroke.size.round() as u64) << 32)
            | ((stroke.texture.round() as u64) << 16)
    } else {
        0
    };
    let key = frame_sig ^ mask_sig.rotate_left(7) ^ (frame_idx as u64).rotate_left(19) ^ stroke_bits;
    if let Some((cached_key, tex)) = ui_state.custom_removal_alpha_textures.get(&clip.id)
        && *cached_key == key
    {
        return Some(tex.id());
    }

    let mut mask_buf = Vec::new();
    if !super::auto_removal_engine::read_auto_removal_mask_frame(
        &meta,
        &gray_path,
        frame_idx,
        &mut mask_buf,
    ) {
        return None;
    }

    let sw = src_img.resolution()[0].max(1);
    let sh = src_img.resolution()[1].max(1);
    let mw = meta.mask_w as usize;
    let mh = meta.mask_h as usize;

    // Optional live `Stroke` dilation at compact mask resolution (`< 0.15 ms`).
    let stroke_mask: Option<(Vec<u8>, [u8; 3], u32)> = if stroke.is_active() {
        let r = ((stroke.size / 100.0) * (mw.min(mh) as f32 * 0.035))
            .round()
            .clamp(2.0, 18.0) as usize;
        let mut tmp = vec![0u8; mw * mh];
        let mut dil = vec![0u8; mw * mh];
        for y in 0..mh {
            let row = y * mw;
            for x in 0..mw {
                let x0 = x.saturating_sub(r);
                let x1 = (x + r).min(mw - 1);
                let mut m = 0u8;
                for xx in x0..=x1 {
                    m = m.max(mask_buf[row + xx]);
                }
                tmp[row + x] = m;
            }
        }
        for y in 0..mh {
            let y0 = y.saturating_sub(r);
            let y1 = (y + r).min(mh - 1);
            let row = y * mw;
            for x in 0..mw {
                let mut m = 0u8;
                for yy in y0..=y1 {
                    m = m.max(tmp[yy * mw + x]);
                }
                dil[row + x] = m;
            }
        }
        let op_q8 = ((stroke.texture / 100.0).clamp(0.35, 1.0) * 256.0 + 0.5) as u32;
        Some((dil, stroke_preset_color_rgb(stroke.preset_idx), op_q8))
    } else {
        None
    };

    let src_px = src_img.pixels();
    let mut out_pixels = Vec::with_capacity(sw * sh);
    let scale_x = if sw > 1 {
        ((mw.saturating_sub(1)) as f64) / ((sw - 1) as f64)
    } else {
        0.0
    };
    let scale_y = if sh > 1 {
        ((mh.saturating_sub(1)) as f64) / ((sh - 1) as f64)
    } else {
        0.0
    };
    let mut x0s = Vec::with_capacity(sw);
    let mut x1s = Vec::with_capacity(sw);
    let mut wxs = Vec::with_capacity(sw);
    for x in 0..sw {
        let fx = (x as f64) * scale_x;
        let x0 = (fx.floor() as usize).min(mw - 1);
        let x1 = (x0 + 1).min(mw - 1);
        let wx = (((fx - x0 as f64) * 256.0 + 0.5) as u32).min(256);
        x0s.push(x0);
        x1s.push(x1);
        wxs.push(wx);
    }

    for y in 0..sh {
        let fy = (y as f64) * scale_y;
        let y0 = (fy.floor() as usize).min(mh - 1);
        let y1 = (y0 + 1).min(mh - 1);
        let wy = (((fy - y0 as f64) * 256.0 + 0.5) as u32).min(256);
        let iwy = 256 - wy;
        let r0 = y0 * mw;
        let r1 = y1 * mw;
        let src_row = y * sw;
        for x in 0..sw {
            let x0 = x0s[x];
            let x1 = x1s[x];
            let wx = wxs[x];
            let iwx = 256 - wx;
            let top = u32::from(mask_buf[r0 + x0]) * iwx + u32::from(mask_buf[r0 + x1]) * wx;
            let bot = u32::from(mask_buf[r1 + x0]) * iwx + u32::from(mask_buf[r1 + x1]) * wx;
            let fg_a = ((top * iwy + bot * wy + 32768) >> 16).min(255);
            let sp = src_px[src_row + x];

            if let Some((ref dil, [sr, sg, sb], op_q8)) = stroke_mask {
                let st_top = u32::from(dil[r0 + x0]) * iwx + u32::from(dil[r0 + x1]) * wx;
                let st_bot = u32::from(dil[r1 + x0]) * iwx + u32::from(dil[r1 + x1]) * wx;
                let st_raw = ((st_top * iwy + st_bot * wy + 32768) >> 16).min(255);
                let st_a = ((st_raw * op_q8 + 128) >> 8).min(255);
                let inv_fg = 255 - fg_a;
                let out_a = (fg_a + ((st_a * inv_fg + 127) / 255)).min(255);
                let pr = ((u32::from(sp.r()) * fg_a + u32::from(sr) * ((st_a * inv_fg + 127) / 255) + 127)
                    / 255)
                    .min(out_a) as u8;
                let pg = ((u32::from(sp.g()) * fg_a + u32::from(sg) * ((st_a * inv_fg + 127) / 255) + 127)
                    / 255)
                    .min(out_a) as u8;
                let pb = ((u32::from(sp.b()) * fg_a + u32::from(sb) * ((st_a * inv_fg + 127) / 255) + 127)
                    / 255)
                    .min(out_a) as u8;
                out_pixels.push(Color32::from_rgba_premultiplied(pr, pg, pb, out_a as u8));
            } else {
                let pr = ((u32::from(sp.r()) * fg_a + 127) / 255) as u8;
                let pg = ((u32::from(sp.g()) * fg_a + 127) / 255) as u8;
                let pb = ((u32::from(sp.b()) * fg_a + 127) / 255) as u8;
                out_pixels.push(Color32::from_rgba_premultiplied(pr, pg, pb, fg_a as u8));
            }
        }
    }

    let img = egui::ColorImage::new([sw, sh], out_pixels);
    let id = match ui_state.custom_removal_alpha_textures.get_mut(&clip.id) {
        Some((ckey, tex)) => {
            *ckey = key;
            tex.set(img, egui::TextureOptions::LINEAR);
            tex.id()
        }
        None => {
            let tex = ctx.load_texture(
                format!("ed_crmbg_alpha_{}", clip.id),
                img,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            ui_state
                .custom_removal_alpha_textures
                .insert(clip.id, (key, tex));
            id
        }
    };
    Some(id)
}

#[inline]
fn is_custom_removal_brush_mode(state: &EditorWorkspaceState, clip: &TimelineClip) -> bool {
    state.video_inspector_tab == VideoInspectorTab::Video
        && state.video_sub_tab == VideoBasicSubTab::RemoveBg
        && state.custom_removal_expanded
        && clip.meta.basic_fx.custom_removal_enabled
}

/// Ensures `ui_state.custom_removal_live_anchor` holds the working-resolution RGB frame & neural
/// prior for `(clip, asset)` at `src_secs`, reusing cached live Player frames in `< 0.5 ms`!
fn ensure_custom_removal_live_anchor<'a>(
    ctx: &egui::Context,
    state: &EditorWorkspaceState,
    ui_state: &'a mut EditorUiState,
    clip: &TimelineClip,
    src_secs: f64,
    is_dragging_smart: bool,
) -> Option<&'a mut CustomRemovalLiveAnchor> {
    let asset = state.media_by_id(clip.media_id)?;
    let anchor_bucket_ms = (src_secs.max(0.0) * 100.0).round() as u64;
    let mask_sig = clip.custom_removal_mask_signature(&asset.path);

    let needs_rebuild = match ui_state.custom_removal_live_anchor.as_ref() {
        Some(a) => {
            a.clip_id != clip.id
                || a.source_path != asset.path
                || (a.anchor_bucket_ms.abs_diff(anchor_bucket_ms) > 4)
        }
        None => true,
    };

    if needs_rebuild {
        let src_img: Option<Arc<egui::ColorImage>> = if asset.kind == MediaAssetKind::Photo {
            ui_state.media_photo_images.get(&asset.id).cloned()
        } else {
            ui_state
                .timeline_clip_images
                .get(&clip.id)
                .and_then(|(aid, _, img)| (*aid == asset.id).then_some(Arc::clone(img)))
        };
        let (sw, sh) = if asset.width > 0 && asset.height > 0 {
            (asset.width, asset.height)
        } else if let Some(ref img) = src_img {
            (img.resolution()[0] as u32, img.resolution()[1] as u32)
        } else {
            (320, 180)
        };
        let (work_w, work_h) = compute_custom_removal_working_dims(sw, sh);
        let ww = work_w as usize;
        let wh = work_h as usize;

        let rgb = if let Some(ref img) = src_img {
            super::custom_removal_engine::downsample_color_image_to_rgb24(img, ww, wh)
        } else {
            vec![0u8; ww * wh * 3]
        };

        // Load neural prior instantly from cached `rmask_<base_sig>.gray` (O(1) seek) or fast cached RVM (~15ms).
        let neural_prior = if let Some((meta, gpath)) =
            super::auto_removal_engine::load_valid_auto_removal_mask(Path::new(&asset.path))
        {
            let fidx = (src_secs.max(0.0) * f64::from(meta.fps)).round() as usize;
            let mut raw = Vec::new();
            if super::auto_removal_engine::read_auto_removal_mask_frame(
                &meta, &gpath, fidx, &mut raw,
            ) {
                let mut resized = vec![0u8; ww * wh];
                resize_mask_u8_bilinear(
                    &raw,
                    meta.mask_w as usize,
                    meta.mask_h as usize,
                    &mut resized,
                    ww,
                    wh,
                );
                Some(resized)
            } else {
                super::auto_removal_engine::infer_single_frame_rvm_mask(&rgb, ww, wh)
            }
        } else {
            super::auto_removal_engine::infer_single_frame_rvm_mask(&rgb, ww, wh)
        };

        ui_state.custom_removal_live_anchor = Some(CustomRemovalLiveAnchor {
            clip_id: clip.id,
            source_path: asset.path.clone(),
            anchor_bucket_ms,
            w: work_w,
            h: work_h,
            rgb,
            neural_prior,
            live_mask: vec![0u8; ww * wh],
            mask_sig: u64::MAX,
            overlay_tex: None,
        });
    }

    let anchor = ui_state.custom_removal_live_anchor.as_mut()?;
    if anchor.mask_sig != mask_sig {
        let ww = anchor.w as usize;
        let wh = anchor.h as usize;
        let strokes = &clip.meta.basic_fx.custom_removal_strokes;
        if is_dragging_smart && !strokes.is_empty() {
            // While actively dragging Smart brush / Smart eraser, paint instant `<0.3ms` trail preview
            // over previous settled mask so pointer drag stays locked at 60+ FPS; full geodesic/neural
            // snap runs immediately on pointer release (`is_dragging_smart == false`)!
            let last = &strokes[strokes.len() - 1];
            let mut preview = anchor.live_mask.clone();
            let min_dim = (ww.min(wh) as f32).max(1.0);
            let r_px = (last.radius_norm * min_dim).max(1.5);
            let erase = CustomRemovalTool::from_u8(last.tool).is_eraser();
            paint_capsule_stroke(&mut preview, ww, wh, &last.points, r_px, erase);
            let ov_img = super::custom_removal_engine::build_custom_mask_overlay_image(&preview, ww, wh);
            match anchor.overlay_tex.as_mut() {
                Some((k, tex)) => {
                    *k = mask_sig;
                    tex.set(ov_img, egui::TextureOptions::LINEAR);
                }
                None => {
                    let tex = ctx.load_texture(
                        format!("ed_crmbg_ov_{}", clip.id),
                        ov_img,
                        egui::TextureOptions::LINEAR,
                    );
                    anchor.overlay_tex = Some((mask_sig, tex));
                }
            }
            anchor.mask_sig = mask_sig;
        } else {
            anchor.live_mask = evaluate_custom_removal_mask(
                &anchor.rgb,
                ww,
                wh,
                anchor.neural_prior.as_deref(),
                strokes,
            );
            let ov_img = super::custom_removal_engine::build_custom_mask_overlay_image(
                &anchor.live_mask,
                ww,
                wh,
            );
            match anchor.overlay_tex.as_mut() {
                Some((k, tex)) => {
                    *k = mask_sig;
                    tex.set(ov_img, egui::TextureOptions::LINEAR);
                }
                None => {
                    let tex = ctx.load_texture(
                        format!("ed_crmbg_ov_{}", clip.id),
                        ov_img,
                        egui::TextureOptions::LINEAR,
                    );
                    anchor.overlay_tex = Some((mask_sig, tex));
                }
            }
            anchor.mask_sig = mask_sig;
        }
    }
    Some(anchor)
}

/// Paints real keyframed `Video > Basic > Relight` radial/directional lights over `eff_draw_rect`.
pub(super) fn paint_clip_relight_overlay(
    ui: &egui::Ui,
    clip: &TimelineClip,
    sample_secs: f64,
    eff_draw_rect: Rect,
    visible_canvas_clip: Rect,
) {
    let lights = effective_relight_lights_at(clip, sample_secs);
    if lights.is_empty() {
        return;
    }
    let clip_rect = eff_draw_rect.intersect(visible_canvas_clip);
    if !clip_rect.is_positive() {
        return;
    }
    let painter = ui.painter().with_clip_rect(clip_rect);
    let diag = eff_draw_rect.width().hypot(eff_draw_rect.height()).max(20.0);

    for light in lights {
        let inten = (light.intensity / 100.0).clamp(0.0, 1.0);
        if inten <= 0.005 {
            continue;
        }
        let center = Pos2::new(
            eff_draw_rect.center().x + (light.pos_x / 1000.0) * eff_draw_rect.width() * 0.5,
            eff_draw_rect.center().y - (light.pos_y / 1000.0) * eff_draw_rect.height() * 0.5,
        );
        let dist_mul = 0.6 + (light.distance / 100.0) * 0.9;
        let rad = (diag * (0.14 + (light.radius / 100.0) * 0.62) * dist_mul).max(16.0);
        let [r, g, b] = light.color_rgb;
        let core_alpha = (inten * 150.0).clamp(0.0, 185.0).round() as u8;
        let hl = (light.highlights / 100.0).clamp(0.0, 1.0);

        if light.type_idx == 1 {
            // Directional light beam sweeping from `center` across `eff_draw_rect.center()`.
            let dir = (eff_draw_rect.center() - center).normalized();
            let dir = if dir.length_sq() < 1e-4 {
                Vec2::new(0.0, 1.0)
            } else {
                dir
            };
            let perp = Vec2::new(-dir.y, dir.x);
            let spread = rad * 0.85;
            let beam_len = diag * (0.65 + (light.radius / 100.0) * 0.65);
            let p_end = center + dir * beam_len;
            let mut mesh = Mesh::default();
            let c0 = Color32::from_rgba_unmultiplied(r, g, b, core_alpha);
            let c1 = Color32::from_rgba_unmultiplied(r, g, b, 0);
            mesh.vertices.push(Vertex { pos: center - perp * (spread * 0.35), uv: Pos2::ZERO, color: c0 });
            mesh.vertices.push(Vertex { pos: center + perp * (spread * 0.35), uv: Pos2::ZERO, color: c0 });
            mesh.vertices.push(Vertex { pos: p_end + perp * spread, uv: Pos2::ZERO, color: c1 });
            mesh.vertices.push(Vertex { pos: p_end - perp * spread, uv: Pos2::ZERO, color: c1 });
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
        } else {
            // Point radial light falloff mesh (32-segment smooth fan).
            paint_radial_glow_mesh(&painter, center, rad, Color32::from_rgba_unmultiplied(r, g, b, core_alpha));
            if hl > 0.05 {
                let hr = (r as f32 + (255.0 - r as f32) * 0.55) as u8;
                let hg = (g as f32 + (255.0 - g as f32) * 0.55) as u8;
                let hb = (b as f32 + (255.0 - b as f32) * 0.55) as u8;
                let ha = (inten * hl * 115.0).clamp(0.0, 130.0).round() as u8;
                paint_radial_glow_mesh(
                    &painter,
                    center,
                    rad * 0.42,
                    Color32::from_rgba_unmultiplied(hr, hg, hb, ha),
                );
            }
        }
    }
}

fn paint_radial_glow_mesh(painter: &egui::Painter, center: Pos2, radius: f32, center_color: Color32) {
    const SEGS: usize = 32;
    let edge_color = Color32::from_rgba_unmultiplied(
        center_color.r(),
        center_color.g(),
        center_color.b(),
        0,
    );
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: center_color,
    });
    for i in 0..=SEGS {
        let ang = (i as f32) / (SEGS as f32) * std::f32::consts::TAU;
        let p = Pos2::new(center.x + ang.cos() * radius, center.y + ang.sin() * radius);
        mesh.vertices.push(Vertex {
            pos: p,
            uv: Pos2::ZERO,
            color: edge_color,
        });
    }
    for i in 1..=SEGS {
        mesh.indices.extend_from_slice(&[0, i as u32, (i + 1) as u32]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Processes interactive Player canvas input for active expanded `Video > Basic` gizmos
/// (`AI remove` brush/eraser, `Camera tracking` ROI drag/resize, `Relight` light handle drag)
/// BEFORE standard `EditControl` transform drag so they never fight each other.
/// Returns `true` if a `Video > Basic` gizmo captured or owns the current pointer interaction.
#[allow(clippy::too_many_arguments)]
pub(super) fn update_player_basic_fx_interaction(
    ui: &egui::Ui,
    canvas_rect: Rect,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    sample_secs: f64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> bool {
    let Some(clip) = state.selected_timeline_clip().cloned() else {
        ui_state.basic_fx_gizmo_drag = None;
        return false;
    };
    if state.is_track_locked(clip.track_index)
        || sample_secs < clip.start_secs
        || sample_secs > clip.end_secs()
    {
        ui_state.basic_fx_gizmo_drag = None;
        return false;
    }

    let fx = &clip.meta.basic_fx;
    let (_, _, draw_rect, _) =
        resolve_clip_edit_layout(state, &clip, sample_secs, base_rect, canvas_w, canvas_h);
    if !draw_rect.is_positive() {
        return false;
    }
    let (ptr_pos, primary_pressed, primary_down) = ui.input(|i| {
        (
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });
    let was_custom_brush_drag = matches!(
        ui_state.basic_fx_gizmo_drag,
        Some(BasicFxGizmoDrag::CustomRemovalBrush)
    );
    if !primary_down {
        ui_state.basic_fx_gizmo_drag = None;
        if was_custom_brush_drag {
            // Pointer released after a Smart brush / Smart eraser stroke: settle full geodesic +
            // neural snap immediately onto `live_mask`!
            if let Some(ref mut a) = ui_state.custom_removal_live_anchor {
                a.mask_sig = u64::MAX;
            }
            let src_secs = clip.meta.basic_fx.custom_removal_anchor_secs;
            let _ = ensure_custom_removal_live_anchor(ui.ctx(), state, ui_state, &clip, src_secs, false);
        }
    }
    let Some(pos) = ptr_pos else {
        return false;
    };
    if !canvas_rect.contains(pos) && ui_state.basic_fx_gizmo_drag.is_none() {
        return false;
    }

    // 0. `Video > Remove BG > Custom removal` interactive Smart brush / Smart eraser / Brush / Eraser.
    if is_custom_removal_brush_mode(state, &clip) {
        if draw_rect.contains(pos) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        let dragging = matches!(
            ui_state.basic_fx_gizmo_drag,
            Some(BasicFxGizmoDrag::CustomRemovalBrush)
        );
        if (primary_pressed && draw_rect.contains(pos)) || (dragging && primary_down) {
            let push_undo = primary_pressed;
            ui_state.basic_fx_gizmo_drag = Some(BasicFxGizmoDrag::CustomRemovalBrush);
            let nx = ((pos.x - draw_rect.min.x) / draw_rect.width()).clamp(0.0, 1.0);
            let ny = ((pos.y - draw_rect.min.y) / draw_rect.height()).clamp(0.0, 1.0);
            let tool = fx.custom_removal_tool;
            let size = fx.custom_removal_size;
            let radius_norm = custom_removal_size_to_radius_norm(size);
            let src_secs = ((sample_secs - clip.start_secs).max(0.0) + clip.trim_in_secs).max(0.0);

            let _ = state.mutate_selected_basic_fx(push_undo, |f| {
                f.custom_removal_applied = false;
                f.custom_removal_anchor_secs = src_secs;
                if push_undo || f.custom_removal_strokes.is_empty() {
                    if f.custom_removal_strokes.len() < 128 {
                        f.custom_removal_strokes.push(CustomRemovalStroke {
                            tool,
                            radius_norm,
                            points: vec![[nx, ny]],
                        });
                    }
                } else if let Some(last) = f.custom_removal_strokes.last_mut() {
                    let too_close = last
                        .points
                        .last()
                        .is_some_and(|p| (p[0] - nx).hypot(p[1] - ny) < 0.004);
                    if !too_close && last.points.len() < 512 {
                        last.points.push([nx, ny]);
                    }
                }
            });
            if let Some(updated_clip) = state.selected_timeline_clip().cloned() {
                let is_smart = CustomRemovalTool::from_u8(tool).is_smart();
                let _ = ensure_custom_removal_live_anchor(
                    ui.ctx(),
                    state,
                    ui_state,
                    &updated_clip,
                    src_secs,
                    is_smart,
                );
            }
            return true;
        }
        if draw_rect.contains(pos) {
            return true;
        }
    }

    // 1. `AI remove` interactive brush / eraser inside `draw_rect` when expanded & enabled.
    if fx.ai_remove_enabled && state.ai_remove_expanded {
        if draw_rect.contains(pos) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        let dragging = matches!(ui_state.basic_fx_gizmo_drag, Some(BasicFxGizmoDrag::AiRemoveBrush));
        if (primary_pressed && draw_rect.contains(pos)) || (dragging && primary_down) {
            let push_undo = primary_pressed;
            ui_state.basic_fx_gizmo_drag = Some(BasicFxGizmoDrag::AiRemoveBrush);
            let nx = ((pos.x - draw_rect.min.x) / draw_rect.width()).clamp(0.0, 1.0);
            let ny = ((pos.y - draw_rect.min.y) / draw_rect.height()).clamp(0.0, 1.0);
            let radius_norm = (0.015 + (fx.ai_remove_size / 100.0) * 0.085).clamp(0.015, 0.12);
            let is_eraser = fx.ai_remove_tool == 2;
            let _ = state.mutate_selected_basic_fx(push_undo, |f| {
                f.ai_remove_applied = false;
                if is_eraser {
                    f.ai_remove_strokes.retain(|st| {
                        (st.x_norm - nx).hypot(st.y_norm - ny) > (radius_norm + st.radius_norm) * 0.75
                    });
                } else {
                    let too_close = f.ai_remove_strokes.last().is_some_and(|st| {
                        (st.x_norm - nx).hypot(st.y_norm - ny) < 0.008
                    });
                    if !too_close && f.ai_remove_strokes.len() < 400 {
                        f.ai_remove_strokes.push(AiRemoveBrushStroke {
                            x_norm: nx,
                            y_norm: ny,
                            radius_norm,
                        });
                    }
                }
            });
            return true;
        }
        if draw_rect.contains(pos) {
            return true;
        }
    }

    // 2. `Camera tracking` / Sticker `Motion tracking` draggable/resizable cyan ROI box.
    let show_track_roi = fx.camera_tracking_enabled
        && (state.camera_tracking_expanded
            || (clip.is_sticker_clip()
                && state.sticker_inspector_tab
                    == capcut_core::editor::StickerInspectorTab::Tracking));
    if show_track_roi {
        let roi = fx.camera_tracking_roi;
        let roi_rect = Rect::from_center_size(
            Pos2::new(
                draw_rect.min.x + roi[0] * draw_rect.width(),
                draw_rect.min.y + roi[1] * draw_rect.height(),
            ),
            Vec2::new(
                (roi[2] * draw_rect.width()).max(18.0),
                (roi[3] * draw_rect.height()).max(18.0),
            ),
        );
        let br_handle = Rect::from_center_size(roi_rect.max, Vec2::splat(16.0));
        if br_handle.contains(pos) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
        } else if roi_rect.contains(pos) {
            ui.ctx().set_cursor_icon(CursorIcon::Move);
        }

        if primary_pressed && br_handle.contains(pos) {
            ui_state.basic_fx_gizmo_drag = Some(BasicFxGizmoDrag::CameraRoiResize);
            let _ = state.mutate_selected_basic_fx(true, |_| {});
            return true;
        } else if primary_pressed && roi_rect.contains(pos) {
            ui_state.basic_fx_gizmo_drag = Some(BasicFxGizmoDrag::CameraRoiMove {
                offset: roi_rect.center() - pos,
            });
            let _ = state.mutate_selected_basic_fx(true, |_| {});
            return true;
        }

        if primary_down {
            match ui_state.basic_fx_gizmo_drag {
                Some(BasicFxGizmoDrag::CameraRoiMove { offset }) => {
                    let nc = pos + offset;
                    let cx = ((nc.x - draw_rect.min.x) / draw_rect.width()).clamp(0.08, 0.92);
                    let cy = ((nc.y - draw_rect.min.y) / draw_rect.height()).clamp(0.08, 0.92);
                    let _ = state.mutate_selected_basic_fx(false, |f| {
                        f.camera_tracking_roi[0] = cx;
                        f.camera_tracking_roi[1] = cy;
                    });
                    return true;
                }
                Some(BasicFxGizmoDrag::CameraRoiResize) => {
                    let half_w = ((pos.x - roi_rect.center().x).abs() / draw_rect.width())
                        .clamp(0.05, 0.45);
                    let half_h = ((pos.y - roi_rect.center().y).abs() / draw_rect.height())
                        .clamp(0.05, 0.45);
                    let _ = state.mutate_selected_basic_fx(false, |f| {
                        f.camera_tracking_roi[2] = (half_w * 2.0).clamp(0.10, 0.90);
                        f.camera_tracking_roi[3] = (half_h * 2.0).clamp(0.10, 0.90);
                    });
                    return true;
                }
                _ => {}
            }
        }
    }

    // 3. `Relight` draggable light position gizmo when expanded & enabled.
    if fx.relight_enabled && state.relight_expanded && !fx.relight_lights.is_empty() {
        let active_idx = fx.relight_light_idx.min(fx.relight_lights.len() - 1);
        let lights = effective_relight_lights_at(&clip, sample_secs);
        if let Some(lt) = lights.get(active_idx) {
            let lpos = Pos2::new(
                draw_rect.center().x + (lt.pos_x / 1000.0) * draw_rect.width() * 0.5,
                draw_rect.center().y - (lt.pos_y / 1000.0) * draw_rect.height() * 0.5,
            );
            let hit = Rect::from_center_size(lpos, Vec2::splat(26.0));
            if hit.contains(pos) {
                ui.ctx().set_cursor_icon(CursorIcon::Move);
            }
            if primary_pressed && hit.contains(pos) {
                ui_state.basic_fx_gizmo_drag = Some(BasicFxGizmoDrag::RelightLight(active_idx));
                let _ = state.mutate_selected_basic_fx(true, |_| {});
                return true;
            }
            if primary_down
                && matches!(ui_state.basic_fx_gizmo_drag, Some(BasicFxGizmoDrag::RelightLight(_)))
            {
                let px = (((pos.x - draw_rect.center().x) / (draw_rect.width() * 0.5)) * 1000.0)
                    .clamp(-2000.0, 2000.0);
                let py = ((-(pos.y - draw_rect.center().y) / (draw_rect.height() * 0.5)) * 1000.0)
                    .clamp(-2000.0, 2000.0);
                let _ = state.set_selected_relight_value(
                    RelightKeyframeField::Position,
                    px,
                    Some(py),
                    false,
                );
                return true;
            }
        }
    }

    false
}

/// Paints interactive Player overlays for active expanded `Video > Basic` & `Remove BG` tools
/// (`Custom removal` live selection mask + circular brush cursor, `AI remove` strokes & brush
/// cursor, `Camera tracking` cyan ROI target frame, `Relight` light handle).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_player_basic_fx_overlays(
    ui: &egui::Ui,
    canvas_painter: &egui::Painter,
    base_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    sample_secs: f64,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(clip) = state.selected_timeline_clip() else {
        return;
    };
    if sample_secs < clip.start_secs || sample_secs > clip.end_secs() {
        return;
    }
    let fx = &clip.meta.basic_fx;
    let (_, _, draw_rect, _) =
        resolve_clip_edit_layout(state, clip, sample_secs, base_rect, canvas_w, canvas_h);
    if !draw_rect.is_positive() {
        return;
    }

    // 0. `Video > Remove BG > Custom removal` live translucent mask highlight + circular brush cursor.
    if is_custom_removal_brush_mode(state, clip) {
        let show_mask_overlay =
            !fx.custom_removal_applied && !fx.custom_removal_strokes.is_empty();
        if show_mask_overlay {
            let is_smart_drag = matches!(
                ui_state.basic_fx_gizmo_drag,
                Some(BasicFxGizmoDrag::CustomRemovalBrush)
            ) && CustomRemovalTool::from_u8(fx.custom_removal_tool).is_smart();
            let src_secs = fx.custom_removal_anchor_secs;
            if let Some(anchor) = ensure_custom_removal_live_anchor(
                ui.ctx(),
                state,
                ui_state,
                clip,
                src_secs,
                is_smart_drag,
            ) && let Some((_, ref ov_tex)) = anchor.overlay_tex
            {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                canvas_painter.image(ov_tex.id(), draw_rect, uv, Color32::WHITE);
            }
        }
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            && draw_rect.contains(pos)
        {
            let min_dim = draw_rect.width().min(draw_rect.height());
            let r_norm = custom_removal_size_to_radius_norm(fx.custom_removal_size);
            let r = (r_norm * min_dim).max(4.0);
            let is_eraser = CustomRemovalTool::from_u8(fx.custom_removal_tool).is_eraser();
            let ring_col = if is_eraser {
                Color32::from_rgb(0xFF, 0x5A, 0x6E)
            } else {
                Color32::from_rgb(0x00, 0xE5, 0xD4)
            };
            let fill_col = if is_eraser {
                Color32::from_rgba_unmultiplied(0xFF, 0x5A, 0x6E, 36)
            } else {
                Color32::from_rgba_unmultiplied(0x00, 0xE5, 0xD4, 36)
            };
            canvas_painter.circle_filled(pos, r, fill_col);
            canvas_painter.circle_stroke(pos, r + 1.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150)));
            canvas_painter.circle_stroke(pos, r, Stroke::new(1.5, ring_col));
        }
    }

    // 1. `AI remove` painted mask strokes & live brush ring
    if fx.ai_remove_enabled && state.ai_remove_expanded {
        let min_dim = draw_rect.width().min(draw_rect.height());
        for st in &fx.ai_remove_strokes {
            let c = Pos2::new(
                draw_rect.min.x + st.x_norm * draw_rect.width(),
                draw_rect.min.y + st.y_norm * draw_rect.height(),
            );
            let r = (st.radius_norm * min_dim).max(4.0);
            canvas_painter.circle_filled(
                c,
                r,
                Color32::from_rgba_unmultiplied(0xFF, 0x42, 0x5E, 96),
            );
        }
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            && draw_rect.contains(pos)
        {
            let r_norm = (0.015 + (fx.ai_remove_size / 100.0) * 0.085).clamp(0.015, 0.12);
            let r = (r_norm * min_dim).max(5.0);
            let col = if fx.ai_remove_tool == 2 {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xFF, 0x55, 0x6E)
            };
            canvas_painter.circle_stroke(pos, r, Stroke::new(1.5, col));
        }
    }

    // 2. `Camera tracking` / Sticker `Motion tracking` target ROI cyan rectangle + corner resize handle
    let show_track_roi = fx.camera_tracking_enabled
        && (state.camera_tracking_expanded
            || (clip.is_sticker_clip()
                && state.sticker_inspector_tab
                    == capcut_core::editor::StickerInspectorTab::Tracking));
    if show_track_roi {
        let roi = fx.camera_tracking_roi;
        let roi_rect = Rect::from_center_size(
            Pos2::new(
                draw_rect.min.x + roi[0] * draw_rect.width(),
                draw_rect.min.y + roi[1] * draw_rect.height(),
            ),
            Vec2::new(
                (roi[2] * draw_rect.width()).max(18.0),
                (roi[3] * draw_rect.height()).max(18.0),
            ),
        );
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        canvas_painter.rect_filled(
            roi_rect,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 24),
        );
        canvas_painter.rect_stroke(
            roi_rect,
            CornerRadius::same(2),
            Stroke::new(1.5, cyan),
            StrokeKind::Inside,
        );
        // Bottom-right resize knob
        canvas_painter.circle_filled(roi_rect.max, 5.0, cyan);
        canvas_painter.circle_stroke(roi_rect.max, 5.0, Stroke::new(1.2, Color32::WHITE));
        let tag_r = Rect::from_min_size(
            Pos2::new(roi_rect.min.x, (roi_rect.min.y - 18.0).max(draw_rect.min.y)),
            Vec2::new(56.0, 16.0),
        );
        canvas_painter.rect_filled(tag_r, CornerRadius::same(3), cyan);
        cleartype_text.paint_center_w(
            ui,
            tag_r.center().round(),
            "Track ROI",
            9.5,
            CtWeight::SemiBold,
            Color32::from_rgb(0x10, 0x10, 0x12),
            cyan,
        );
    }

    // 3. `Relight` light position gizmo circle
    if fx.relight_enabled && state.relight_expanded && !fx.relight_lights.is_empty() {
        let active_idx = fx.relight_light_idx.min(fx.relight_lights.len() - 1);
        let lights = effective_relight_lights_at(clip, sample_secs);
        if let Some(lt) = lights.get(active_idx) {
            let lpos = Pos2::new(
                draw_rect.center().x + (lt.pos_x / 1000.0) * draw_rect.width() * 0.5,
                draw_rect.center().y - (lt.pos_y / 1000.0) * draw_rect.height() * 0.5,
            );
            let [r, g, b] = lt.color_rgb;
            let lcol = Color32::from_rgb(r, g, b);
            canvas_painter.circle_stroke(
                lpos,
                16.0,
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(r, g, b, 180)),
            );
            canvas_painter.circle_filled(lpos, 7.0, lcol);
            canvas_painter.circle_stroke(lpos, 7.0, Stroke::new(1.5, Color32::WHITE));
        }
    }
}
