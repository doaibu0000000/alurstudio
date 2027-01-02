//! Pure-Rust transparent RGBA PNG generator and vector card artwork renderer
//! for CapCut 10.0 `Stickers`, `Shapes`, `GIPHY`, and `AI generated` stickers.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, Vec2};
use timeline::{EditorWorkspaceState, StickerShapeKind, StickerVisualMotif};

use super::{media_import, EditorUiState};

fn sticker_cache_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("alurstudio_sticker_cache_v3");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in data {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let mut crc_buf = Vec::with_capacity(4 + payload.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(payload);
    out.extend_from_slice(&crc32_ieee(&crc_buf).to_be_bytes());
}

/// Encodes `rgba` (`width * height * 4` bytes) into a standard transparent PNG file.
pub(crate) fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> bool {
    let row_bytes = (width as usize) * 4;
    if rgba.len() != row_bytes * (height as usize) || width == 0 || height == 0 {
        return false;
    }
    let mut raw = Vec::with_capacity((1 + row_bytes) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0); // Filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Valid zlib stream using uncompressed DEFLATE stored blocks (<= 65535 bytes each).
    let mut zlib = Vec::with_capacity(raw.len() + 32);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut offset = 0usize;
    while offset < raw.len() {
        let remain = raw.len() - offset;
        let blk_len = remain.min(65_535);
        let is_final = if offset + blk_len >= raw.len() { 1u8 } else { 0u8 };
        zlib.push(is_final);
        let len16 = blk_len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + blk_len]);
        offset += blk_len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, &png).is_ok()
}

struct RgbaCanvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl RgbaCanvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0u8; w * h * 4],
        }
    }

    fn blend_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let idx = ((y as usize) * self.w + (x as usize)) * 4;
        let sa = f32::from(rgba[3]) / 255.0;
        let inv = 1.0 - sa;
        self.px[idx] = (f32::from(rgba[0]) * sa + f32::from(self.px[idx]) * inv) as u8;
        self.px[idx + 1] = (f32::from(rgba[1]) * sa + f32::from(self.px[idx + 1]) * inv) as u8;
        self.px[idx + 2] = (f32::from(rgba[2]) * sa + f32::from(self.px[idx + 2]) * inv) as u8;
        let out_a = (sa + (f32::from(self.px[idx + 3]) / 255.0) * inv).min(1.0);
        self.px[idx + 3] = (out_a * 255.0).round() as u8;
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
        let min_x = (cx - r - 1.0).floor() as i32;
        let max_x = (cx + r + 1.0).ceil() as i32;
        let min_y = (cy - r - 1.0).floor() as i32;
        let max_y = (cy + r + 1.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy)) - r;
                if d <= 0.5 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(
                        x,
                        y,
                        [rgba[0], rgba[1], rgba[2], (f32::from(rgba[3]) * cov) as u8],
                    );
                }
            }
        }
    }

    fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgba: [u8; 4]) {
        for y in (y0.floor() as i32)..=(y1.ceil() as i32) {
            for x in (x0.floor() as i32)..=(x1.ceil() as i32) {
                self.blend_pixel(x, y, rgba);
            }
        }
    }

    fn draw_segment(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, rgba: [u8; 4]) {
        let dist = (x1 - x0).hypot(y1 - y0).max(1.0);
        let steps = (dist * 2.0).ceil() as usize;
        for i in 0..=steps {
            let t = (i as f32) / (steps as f32);
            let px = x0 + (x1 - x0) * t;
            let py = y0 + (y1 - y0) * t;
            self.fill_circle(px, py, radius, rgba);
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, stroke_half: f32, rgba: [u8; 4]) {
        let outer = r + stroke_half + 1.0;
        let min_x = (cx - outer).floor() as i32;
        let max_x = (cx + outer).ceil() as i32;
        let min_y = (cy - outer).floor() as i32;
        let max_y = (cy + outer).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - r).abs() - stroke_half;
                if d <= 0.5 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(
                        x,
                        y,
                        [rgba[0], rgba[1], rgba[2], (f32::from(rgba[3]) * cov) as u8],
                    );
                }
            }
        }
    }
}

fn rasterize_sticker_rgba(size: usize, motif: StickerVisualMotif, accent: [u8; 3]) -> Vec<u8> {
    let mut c = RgbaCanvas::new(size, size);
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let col = [accent[0], accent[1], accent[2], 255];
    let white = [255, 255, 255, 255];
    let dark = [28, 28, 34, 255];
    let gold = [246, 206, 76, 255];

    match motif {
        StickerVisualMotif::ShapeOutline(shape) => {
            let sw = s * 0.024;
            let fill = [0x30, 0x30, 0x30, 235];
            match shape {
                StickerShapeKind::Square => {
                    let pad = s * 0.24;
                    c.fill_rect(pad, pad, s - pad, s - pad, fill);
                    c.draw_segment(pad, pad, s - pad, pad, sw, col);
                    c.draw_segment(s - pad, pad, s - pad, s - pad, sw, col);
                    c.draw_segment(s - pad, s - pad, pad, s - pad, sw, col);
                    c.draw_segment(pad, s - pad, pad, pad, sw, col);
                }
                StickerShapeKind::Circle => {
                    c.fill_circle(cx, cy, s * 0.26, fill);
                    c.stroke_circle(cx, cy, s * 0.26, sw, col);
                }
                StickerShapeKind::Triangle => {
                    let p0 = (cx, s * 0.23);
                    let p1 = (s * 0.78, s * 0.75);
                    let p2 = (s * 0.22, s * 0.75);
                    c.draw_segment(p0.0, p0.1, p1.0, p1.1, sw, col);
                    c.draw_segment(p1.0, p1.1, p2.0, p2.1, sw, col);
                    c.draw_segment(p2.0, p2.1, p0.0, p0.1, sw, col);
                }
                StickerShapeKind::Parallelogram => {
                    // Exact CapCut 10.2 `diamond_fundamental_shape.svg` parallelogram coordinates.
                    c.draw_segment(s * 0.32, s * 0.29, s * 0.78, s * 0.29, sw, col);
                    c.draw_segment(s * 0.78, s * 0.29, s * 0.67, s * 0.71, sw, col);
                    c.draw_segment(s * 0.67, s * 0.71, s * 0.21, s * 0.71, sw, col);
                    c.draw_segment(s * 0.21, s * 0.71, s * 0.32, s * 0.29, sw, col);
                }
                StickerShapeKind::Trapezoid => {
                    // Exact CapCut 10.2 `trapezoid_fundamental_shape.svg`.
                    c.draw_segment(s * 0.31, s * 0.30, s * 0.70, s * 0.30, sw, col);
                    c.draw_segment(s * 0.70, s * 0.30, s * 0.77, s * 0.70, sw, col);
                    c.draw_segment(s * 0.77, s * 0.70, s * 0.24, s * 0.70, sw, col);
                    c.draw_segment(s * 0.24, s * 0.70, s * 0.31, s * 0.30, sw, col);
                }
                StickerShapeKind::Line => {
                    c.draw_segment(s * 0.22, cy, s * 0.78, cy, sw, col);
                }
                StickerShapeKind::Arrow => {
                    // Exact CapCut 10.2 `arrow_fundamental_shape.svg`: shaft + solid filled arrowhead.
                    c.draw_segment(s * 0.22, cy, s * 0.66, cy, sw, col);
                    for step in 0..=16 {
                        let t = (step as f32) / 16.0;
                        let x = s * (0.62 + 0.16 * t);
                        let half_h = s * 0.085 * (1.0 - t);
                        c.draw_segment(x, cy - half_h, x, cy + half_h, sw * 0.65, col);
                    }
                }
                StickerShapeKind::AnchorBox => {
                    // Exact CapCut 10.2 `multi_point_fundamental_shape.svg`: folded 4-vertex polygon
                    // + 4 corner anchors + diagonal fountain-pen nib in the bottom-right notch.
                    let tl = (s * 0.25, s * 0.25);
                    let tr = (s * 0.75, s * 0.25);
                    let mr = (s * 0.75, s * 0.46);
                    let bl = (s * 0.25, s * 0.74);
                    c.draw_segment(tl.0, tl.1, tr.0, tr.1, sw, col);
                    c.draw_segment(tr.0, tr.1, mr.0, mr.1, sw, col);
                    c.draw_segment(mr.0, mr.1, bl.0, bl.1, sw, col);
                    c.draw_segment(bl.0, bl.1, tl.0, tl.1, sw, col);
                    for pt in [tl, tr, mr, bl] {
                        c.fill_circle(pt.0, pt.1, s * 0.036, col);
                    }
                    let tip = (s * 0.52, s * 0.52);
                    let nr = (s * 0.74, s * 0.62);
                    let ne = (s * 0.72, s * 0.72);
                    let nl = (s * 0.62, s * 0.74);
                    let eye = (s * 0.63, s * 0.63);
                    let nib_sw = (sw * 0.85).max(1.2);
                    c.draw_segment(tip.0, tip.1, nr.0, nr.1, nib_sw, col);
                    c.draw_segment(nr.0, nr.1, ne.0, ne.1, nib_sw, col);
                    c.draw_segment(ne.0, ne.1, nl.0, nl.1, nib_sw, col);
                    c.draw_segment(nl.0, nl.1, tip.0, tip.1, nib_sw, col);
                    c.draw_segment(tip.0, tip.1, eye.0, eye.1, nib_sw * 0.8, col);
                    c.fill_circle(eye.0, eye.1, s * 0.028, col);
                    c.draw_segment(s * 0.68, s * 0.77, s * 0.77, s * 0.68, sw, col);
                }
            }
        }
        StickerVisualMotif::HeartSparkle => {
            c.fill_circle(cx - s * 0.13, cy - s * 0.06, s * 0.16, col);
            c.fill_circle(cx + s * 0.13, cy - s * 0.06, s * 0.16, col);
            c.draw_segment(cx - s * 0.22, cy + s * 0.02, cx, cy + s * 0.28, s * 0.11, col);
            c.draw_segment(cx + s * 0.22, cy + s * 0.02, cx, cy + s * 0.28, s * 0.11, col);
        }
        StickerVisualMotif::PanahArrow => {
            c.draw_segment(s * 0.14, cy, s * 0.82, cy, s * 0.055, col);
            c.draw_segment(s * 0.54, s * 0.24, s * 0.84, cy, s * 0.055, col);
            c.draw_segment(s * 0.54, s * 0.76, s * 0.84, cy, s * 0.055, col);
        }
        StickerVisualMotif::EqualizerBars => {
            let heights = [0.28, 0.54, 0.40, 0.64, 0.48, 0.30];
            let bw = s * 0.07;
            let gap = s * 0.03;
            let total = (heights.len() as f32) * (bw + gap) - gap;
            let sx = cx - total * 0.5;
            for (i, &h_r) in heights.iter().enumerate() {
                let x0 = sx + (i as f32) * (bw + gap);
                let bh = s * h_r;
                c.fill_rect(x0, s * 0.80 - bh, x0 + bw, s * 0.80, col);
            }
        }
        StickerVisualMotif::CupcakeCherry => {
            c.fill_rect(cx - s * 0.20, cy + s * 0.06, cx + s * 0.20, cy + s * 0.32, [218, 152, 86, 255]);
            c.fill_circle(cx, cy - s * 0.04, s * 0.22, col);
            c.fill_circle(cx, cy - s * 0.26, s * 0.07, [238, 48, 72, 255]);
        }
        StickerVisualMotif::SmpteColorBars => {
            let stripes = [
                [232, 232, 236, 255],
                [242, 214, 48, 255],
                [46, 224, 232, 255],
                [68, 222, 74, 255],
                [232, 64, 222, 255],
                [234, 54, 56, 255],
                [56, 78, 238, 255],
            ];
            let x0 = s * 0.08;
            let x1 = s * 0.92;
            let y0 = s * 0.16;
            let y_mid = s * 0.64;
            let y_cast = s * 0.71;
            let y_bot = s * 0.84;
            let w = (x1 - x0) / stripes.len() as f32;
            for (i, sc) in stripes.into_iter().enumerate() {
                let sx = x0 + (i as f32) * w;
                c.fill_rect(sx, y0, sx + w, y_mid, sc);
            }
            let rev = [
                [56, 78, 238, 255],
                [22, 22, 26, 255],
                [232, 64, 222, 255],
                [22, 22, 26, 255],
                [46, 224, 232, 255],
                [22, 22, 26, 255],
                [232, 232, 236, 255],
            ];
            for (i, rc) in rev.into_iter().enumerate() {
                let sx = x0 + (i as f32) * w;
                c.fill_rect(sx, y_mid, sx + w, y_cast, rc);
            }
            c.fill_rect(x0, y_cast, x0 + (x1 - x0) * 0.18, y_bot, [24, 34, 118, 255]);
            c.fill_rect(x0 + (x1 - x0) * 0.18, y_cast, x0 + (x1 - x0) * 0.42, y_bot, white);
            c.fill_rect(x0 + (x1 - x0) * 0.42, y_cast, x0 + (x1 - x0) * 0.62, y_bot, [96, 32, 134, 255]);
            c.fill_rect(x0 + (x1 - x0) * 0.62, y_cast, x1, y_bot, [28, 28, 34, 255]);
        }
        StickerVisualMotif::CatHeartHands => {
            let outline = [255, 255, 255, 255];
            let fur_hi = [238, 234, 228, 255];
            let tabby = [132, 120, 108, 255];
            let bow = [228, 38, 48, 255];
            let skin = [248, 210, 174, 255];
            let skin_edge = [176, 124, 92, 255];

            // White die-cut halo around head, ears, bows, and heart hands
            c.fill_circle(cx, cy - s * 0.06, s * 0.255, outline);
            for sign in [-1.0_f32, 1.0_f32] {
                c.fill_circle(cx + sign * s * 0.16, cy - s * 0.24, s * 0.095, outline);
                c.fill_circle(cx + sign * s * 0.14, cy + s * 0.19, s * 0.135, outline);
            }
            c.fill_circle(cx, cy + s * 0.26, s * 0.11, outline);

            // Ears + cat head base
            for sign in [-1.0_f32, 1.0_f32] {
                c.fill_circle(cx + sign * s * 0.15, cy - s * 0.22, s * 0.075, tabby);
                c.fill_circle(cx + sign * s * 0.14, cy - s * 0.20, s * 0.042, [242, 168, 178, 255]);
            }
            c.fill_circle(cx, cy - s * 0.06, s * 0.22, fur_hi);
            // Tabby forehead stripes
            c.draw_segment(cx - s * 0.05, cy - s * 0.24, cx - s * 0.03, cy - s * 0.16, s * 0.015, tabby);
            c.draw_segment(cx + s * 0.05, cy - s * 0.24, cx + s * 0.03, cy - s * 0.16, s * 0.015, tabby);
            // Butterfly red bows + sparkly eyes + pink tongue blep
            for sign in [-1.0_f32, 1.0_f32] {
                let bx = cx + sign * s * 0.14;
                let by = cy - s * 0.25;
                c.fill_circle(bx - s * 0.04, by, s * 0.035, bow);
                c.fill_circle(bx + s * 0.04, by, s * 0.035, bow);
                c.fill_circle(bx, by, s * 0.02, [252, 82, 92, 255]);
                c.fill_circle(cx + sign * s * 0.08, cy - s * 0.08, s * 0.032, dark);
                c.fill_circle(cx + sign * s * 0.07, cy - s * 0.09, s * 0.012, white);
            }
            c.fill_circle(cx, cy - s * 0.02, s * 0.024, [242, 128, 152, 255]);
            c.fill_circle(cx + s * 0.02, cy + s * 0.02, s * 0.026, [238, 108, 138, 255]);
            // Two cupped hands forming a heart silhouette
            c.fill_circle(cx - s * 0.12, cy + s * 0.18, s * 0.095, skin);
            c.fill_circle(cx + s * 0.12, cy + s * 0.18, s * 0.095, skin);
            c.draw_segment(cx - s * 0.16, cy + s * 0.22, cx, cy + s * 0.30, s * 0.055, skin);
            c.draw_segment(cx + s * 0.16, cy + s * 0.22, cx, cy + s * 0.30, s * 0.055, skin);
            c.stroke_circle(cx - s * 0.12, cy + s * 0.18, s * 0.095, s * 0.012, skin_edge);
            c.stroke_circle(cx + s * 0.12, cy + s * 0.18, s * 0.095, s * 0.012, skin_edge);
        }
        StickerVisualMotif::RedCalloutLoop => {
            let red = [242, 22, 30, 255];
            let sw = s * 0.032;
            let loop_cx = cx + s * 0.02;
            let loop_cy = cy + s * 0.12;
            for i in 0..28 {
                let a0 = -0.35 + (i as f32 / 28.0) * (std::f32::consts::TAU + 0.50);
                let a1 = -0.35 + ((i + 1) as f32 / 28.0) * (std::f32::consts::TAU + 0.50);
                c.draw_segment(
                    loop_cx + s * 0.37 * a0.cos(),
                    loop_cy + s * 0.22 * a0.sin(),
                    loop_cx + s * 0.37 * a1.cos(),
                    loop_cy + s * 0.22 * a1.sin(),
                    sw,
                    red,
                );
            }
            c.draw_segment(s * 0.18, s * 0.12, s * 0.32, s * 0.29, sw, red);
            c.draw_segment(s * 0.22, s * 0.29, s * 0.32, s * 0.29, sw, red);
            c.draw_segment(s * 0.32, s * 0.19, s * 0.32, s * 0.29, sw, red);
        }
        StickerVisualMotif::ScribbleHeart => {
            let sw = s * 0.030;
            c.fill_circle(cx - s * 0.13, cy - s * 0.06, s * 0.175, white);
            c.fill_circle(cx + s * 0.13, cy - s * 0.06, s * 0.175, white);
            c.draw_segment(cx - s * 0.24, cy + s * 0.02, cx, cy + s * 0.30, s * 0.10, white);
            c.draw_segment(cx + s * 0.24, cy + s * 0.02, cx, cy + s * 0.30, s * 0.10, white);

            c.stroke_circle(cx - s * 0.13, cy - s * 0.07, s * 0.14, sw, col);
            c.stroke_circle(cx + s * 0.13, cy - s * 0.07, s * 0.14, sw, col);
            c.draw_segment(cx - s * 0.26, cy - s * 0.02, cx, cy + s * 0.26, sw, col);
            c.draw_segment(cx + s * 0.26, cy - s * 0.02, cx, cy + s * 0.26, sw, col);
            c.draw_segment(cx - s * 0.18, cy - s * 0.06, cx + s * 0.18, cy + s * 0.02, sw * 0.75, col);
            c.draw_segment(cx - s * 0.14, cy + s * 0.08, cx + s * 0.14, cy + s * 0.01, sw * 0.75, col);
        }
        StickerVisualMotif::CherryBlossom => {
            let outer_p = [255, 224, 236, 255];
            let mid_p = [250, 152, 190, 255];
            let deep_p = [224, 72, 126, 255];
            for i in 0..5 {
                let a = (i as f32) * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
                let left_a = a - 0.18;
                let right_a = a + 0.18;
                c.fill_circle(cx + left_a.cos() * s * 0.21, cy + left_a.sin() * s * 0.21, s * 0.115, outer_p);
                c.fill_circle(cx + right_a.cos() * s * 0.21, cy + right_a.sin() * s * 0.21, s * 0.115, outer_p);
                c.fill_circle(cx + a.cos() * s * 0.145, cy + a.sin() * s * 0.145, s * 0.11, mid_p);
                c.fill_circle(cx + a.cos() * s * 0.085, cy + a.sin() * s * 0.085, s * 0.065, deep_p);
            }
            for i in 0..8 {
                let sa = (i as f32) * std::f32::consts::TAU / 8.0;
                c.draw_segment(cx, cy, cx + sa.cos() * s * 0.10, cy + sa.sin() * s * 0.10, s * 0.008, [212, 58, 108, 255]);
                c.fill_circle(cx + sa.cos() * s * 0.105, cy + sa.sin() * s * 0.105, s * 0.016, [252, 230, 118, 255]);
            }
            c.fill_circle(cx, cy, s * 0.045, [224, 72, 126, 255]);
        }
        StickerVisualMotif::EmojiChef => {
            let outline = [255, 255, 255, 255];
            let hat_shade = [228, 230, 236, 255];
            let brim = [178, 182, 192, 255];
            // White die-cut sticker outline halo
            c.fill_circle(cx - s * 0.02, cy + s * 0.07, s * 0.275, outline);
            for dx in [-s * 0.12, 0.0, s * 0.12] {
                c.fill_circle(cx - s * 0.03 + dx, cy - s * 0.20, s * 0.125, outline);
            }
            c.fill_circle(cx + s * 0.21, cy + s * 0.20, s * 0.115, outline);

            // Golden emoji face + glossy highlight
            c.fill_circle(cx - s * 0.02, cy + s * 0.07, s * 0.24, col);
            c.fill_circle(cx - s * 0.08, cy + s * 0.01, s * 0.12, [255, 228, 108, 255]);
            // Puffed white chef toque hat + creases
            for dx in [-s * 0.11, 0.0, s * 0.11] {
                c.fill_circle(cx - s * 0.03 + dx, cy - s * 0.20, s * 0.10, white);
                c.stroke_circle(cx - s * 0.03 + dx, cy - s * 0.20, s * 0.10, s * 0.008, hat_shade);
            }
            c.fill_rect(cx - s * 0.21, cy - s * 0.16, cx + s * 0.15, cy - s * 0.06, white);
            c.draw_segment(cx - s * 0.21, cy - s * 0.07, cx + s * 0.15, cy - s * 0.07, s * 0.01, brim);
            // Closed happy eyes, arched brows, kiss mouth & chef pinch hand
            c.draw_segment(cx - s * 0.14, cy + s * 0.03, cx - s * 0.06, cy + s * 0.03, s * 0.016, dark);
            c.draw_segment(cx + s * 0.01, cy + s * 0.03, cx + s * 0.09, cy + s * 0.03, s * 0.016, dark);
            c.fill_circle(cx + s * 0.06, cy + s * 0.16, s * 0.032, [176, 86, 36, 255]);
            c.fill_circle(cx + s * 0.20, cy + s * 0.20, s * 0.085, col);
            c.stroke_circle(cx + s * 0.20, cy + s * 0.20, s * 0.085, s * 0.012, [198, 148, 22, 255]);
        }
        StickerVisualMotif::NeonSubscribe | StickerVisualMotif::ShopNowTag => {
            let pill_col = [252, 22, 24, 255];
            c.fill_rect(s * 0.10, cy - s * 0.13, s * 0.90, cy + s * 0.13, pill_col);
            c.fill_circle(s * 0.23, cy - s * 0.01, s * 0.055, white);
            c.draw_segment(s * 0.17, cy + s * 0.04, s * 0.29, cy + s * 0.04, s * 0.018, white);
            c.fill_rect(s * 0.34, cy - s * 0.032, s * 0.83, cy + s * 0.032, white);
        }
        StickerVisualMotif::GiftRibbon => {
            c.fill_rect(s * 0.22, s * 0.30, s * 0.78, s * 0.78, col);
            c.fill_rect(cx - s * 0.04, s * 0.30, cx + s * 0.04, s * 0.78, gold);
            c.fill_rect(s * 0.22, cy - s * 0.02, s * 0.78, cy + s * 0.06, gold);
            c.stroke_circle(cx - s * 0.10, s * 0.24, s * 0.08, s * 0.025, gold);
            c.stroke_circle(cx + s * 0.10, s * 0.24, s * 0.08, s * 0.025, gold);
        }
        StickerVisualMotif::SantaHat => {
            c.draw_segment(cx, s * 0.20, s * 0.26, s * 0.64, s * 0.10, col);
            c.draw_segment(cx, s * 0.20, s * 0.74, s * 0.64, s * 0.10, col);
            c.fill_rect(s * 0.20, s * 0.62, s * 0.80, s * 0.76, white);
            c.fill_circle(s * 0.66, s * 0.22, s * 0.07, white);
        }
        StickerVisualMotif::CandleGlow => {
            c.fill_circle(cx, cy - s * 0.16, s * 0.14, [248, 198, 72, 110]);
            c.fill_rect(cx - s * 0.11, cy - s * 0.04, cx + s * 0.11, cy + s * 0.30, [246, 238, 224, 255]);
            c.fill_circle(cx, cy - s * 0.15, s * 0.065, col);
        }
        StickerVisualMotif::Snowflake => {
            for i in 0..3 {
                let a = (i as f32) * std::f32::consts::PI / 3.0;
                let dx = a.cos() * s * 0.30;
                let dy = a.sin() * s * 0.30;
                c.draw_segment(cx - dx, cy - dy, cx + dx, cy + dy, s * 0.03, col);
            }
            c.fill_circle(cx, cy, s * 0.06, col);
        }
        StickerVisualMotif::WeatherSun => {
            c.fill_circle(cx, cy, s * 0.19, col);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::TAU / 8.0;
                c.draw_segment(
                    cx + a.cos() * s * 0.24,
                    cy + a.sin() * s * 0.24,
                    cx + a.cos() * s * 0.34,
                    cy + a.sin() * s * 0.34,
                    s * 0.024,
                    col,
                );
            }
            c.fill_rect(cx - s * 0.12, cy - s * 0.04, cx - s * 0.02, cy + s * 0.04, dark);
            c.fill_rect(cx + s * 0.02, cy - s * 0.04, cx + s * 0.12, cy + s * 0.04, dark);
        }
        StickerVisualMotif::WeatherCloud => {
            c.fill_circle(cx - s * 0.14, cy + s * 0.04, s * 0.14, col);
            c.fill_circle(cx, cy - s * 0.05, s * 0.17, col);
            c.fill_circle(cx + s * 0.14, cy + s * 0.04, s * 0.13, col);
            c.fill_rect(cx - s * 0.18, cy + s * 0.03, cx + s * 0.18, cy + s * 0.18, col);
        }
        StickerVisualMotif::AnimalPuppy | StickerVisualMotif::AnimalCat => {
            c.fill_circle(cx - s * 0.22, cy - s * 0.08, s * 0.10, col);
            c.fill_circle(cx + s * 0.22, cy - s * 0.08, s * 0.10, col);
            c.fill_circle(cx, cy, s * 0.24, col);
            c.fill_circle(cx - s * 0.09, cy - s * 0.03, s * 0.035, dark);
            c.fill_circle(cx + s * 0.09, cy - s * 0.03, s * 0.035, dark);
            c.fill_circle(cx, cy + s * 0.04, s * 0.04, [242, 114, 146, 255]);
        }
        StickerVisualMotif::PandaWave => {
            c.fill_circle(cx - s * 0.20, cy - s * 0.18, s * 0.09, dark);
            c.fill_circle(cx + s * 0.20, cy - s * 0.18, s * 0.09, dark);
            c.fill_circle(cx, cy, s * 0.24, col);
            c.fill_circle(cx - s * 0.09, cy - s * 0.03, s * 0.06, dark);
            c.fill_circle(cx + s * 0.09, cy - s * 0.03, s * 0.06, dark);
            c.fill_circle(cx + s * 0.26, cy + s * 0.08, s * 0.07, dark);
        }
        StickerVisualMotif::PixelCandy => {
            let bs = s * 0.11;
            for step in 0..5 {
                let bx = cx - s * 0.22 + (step as f32) * s * 0.09;
                let by = cy + s * 0.18 - (step as f32) * s * 0.09;
                c.fill_rect(bx, by, bx + bs, by + bs, if step % 2 == 0 { col } else { white });
            }
        }
        StickerVisualMotif::MusicNote => {
            c.fill_circle(cx - s * 0.14, cy + s * 0.16, s * 0.085, col);
            c.fill_circle(cx + s * 0.14, cy + s * 0.11, s * 0.085, col);
            c.draw_segment(cx - s * 0.08, cy + s * 0.16, cx - s * 0.08, cy - s * 0.20, s * 0.035, col);
            c.draw_segment(cx + s * 0.20, cy + s * 0.11, cx + s * 0.20, cy - s * 0.24, s * 0.035, col);
            c.draw_segment(cx - s * 0.08, cy - s * 0.20, cx + s * 0.20, cy - s * 0.24, s * 0.045, col);
        }
        StickerVisualMotif::SpeechBubble => {
            c.fill_rect(s * 0.20, s * 0.28, s * 0.80, s * 0.64, col);
            c.draw_segment(s * 0.32, s * 0.64, s * 0.26, s * 0.78, s * 0.045, col);
            for dx in [-s * 0.14, 0.0, s * 0.14] {
                c.fill_circle(cx + dx, cy - s * 0.04, s * 0.038, dark);
            }
        }
        StickerVisualMotif::FilmFrame => {
            let sw = s * 0.03;
            c.draw_segment(s * 0.20, s * 0.26, s * 0.80, s * 0.26, sw, col);
            c.draw_segment(s * 0.80, s * 0.26, s * 0.80, s * 0.74, sw, col);
            c.draw_segment(s * 0.80, s * 0.74, s * 0.20, s * 0.74, sw, col);
            c.draw_segment(s * 0.20, s * 0.74, s * 0.20, s * 0.26, sw, col);
            c.stroke_circle(cx, cy, s * 0.14, sw * 0.7, col);
        }
        StickerVisualMotif::SparkleFrame => {
            c.fill_rect(s * 0.24, s * 0.18, s * 0.76, s * 0.82, white);
            c.fill_rect(s * 0.28, s * 0.22, s * 0.72, s * 0.68, [36, 118, 136, 255]);
            c.fill_circle(s * 0.70, s * 0.22, s * 0.07, gold);
        }
    }
    c.px
}

/// Generates or reuses a cached transparent 160x160 PNG sticker file on disk.
pub(super) fn ensure_sticker_png(
    id: &str,
    motif: StickerVisualMotif,
    accent_rgb: [u8; 3],
) -> Option<(String, u32, u32)> {
    let size = 160u32;
    let png_path = sticker_cache_dir().join(format!("{id}.png"));
    if !png_path.is_file() {
        let rgba = rasterize_sticker_rgba(size as usize, motif, accent_rgb);
        if !write_rgba_png(&png_path, size, size, &rgba) {
            return None;
        }
    }
    Some((png_path.to_string_lossy().replace('\\', "/"), size, size))
}

/// Inserts a sticker PNG file onto the timeline overlay track (`track_index >= 1`)
/// at the active playhead and updates Player preview cache.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_sticker_png_to_overlay_track(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    path: String,
    file_name: String,
    duration_secs: f64,
    width: u32,
    height: u32,
    toast_title: &str,
    now: f64,
) {
    let start_secs = state.timeline_playhead_secs;
    insert_sticker_png_to_overlay_track_at(
        state,
        ui_state,
        path,
        file_name,
        duration_secs,
        width,
        height,
        start_secs,
        toast_title,
        now,
    );
}

/// Inserts a sticker PNG file onto the timeline overlay track (`track_index >= 1`)
/// at `start_secs` and updates Player preview cache.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_sticker_png_to_overlay_track_at(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    path: String,
    file_name: String,
    duration_secs: f64,
    width: u32,
    height: u32,
    start_secs: f64,
    toast_title: &str,
    now: f64,
) -> bool {
    insert_sticker_png_to_overlay_track_with_meta(
        state,
        ui_state,
        path,
        file_name,
        duration_secs,
        width,
        height,
        start_secs,
        toast_title,
        None,
        None,
        None,
        now,
    )
}

/// Inserts a parametric CapCut `10.2.0.4372` Fundamental Shape clip (`ClipShapeSpec`) onto the
/// timeline overlay track (`track_index >= 1`) at `start_secs`, backed by a crisp high-res PNG.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_shape_to_overlay_track(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    effect_id: &str,
    title: &str,
    shape_kind: StickerShapeKind,
    duration_secs: f64,
    start_secs: f64,
    now: f64,
) -> bool {
    let default_spec = timeline::ClipShapeSpec::default_for(shape_kind);
    let (png_path, width, height) = if let Some((p, w, h, _)) =
        super::shape_render::ensure_shape_export_png(&default_spec, 512)
    {
        (p.to_string_lossy().replace('\\', "/"), w, h)
    } else if let Some(fb) = ensure_sticker_png(
        effect_id,
        StickerVisualMotif::ShapeOutline(shape_kind),
        [0xE0, 0xE0, 0xE0],
    ) {
        fb
    } else {
        return false;
    };

    let was_empty = state.timeline_clips.is_empty();
    let eff_start = if was_empty { 0.0 } else { start_secs.max(0.0) };
    let ts = media_import::local_time_hms();
    if state
        .add_shape_overlay_clip(
            png_path,
            format!("{title}.png"),
            duration_secs,
            width,
            height,
            eff_start,
            ts,
            effect_id.to_owned(),
            shape_kind,
        )
        .is_some()
    {
        if was_empty {
            let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
            state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
            ui_state.timeline_scroll_x = 0.0;
        }
        ui_state.previewing_sticker = None;
        ui_state.hover_preview_sticker = None;
        ui_state.reset_player_cache();
        ui_state.show_toast(format!("Added shape \"{title}\" to track"), now);
        true
    } else {
        false
    }
}

/// Inserts a sticker PNG file with CapCut `10.2.0.4372` sticker metadata (`effect_id`,
/// optional animated `.awebp` path, optional thumbnail path) onto the timeline overlay track.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_sticker_png_to_overlay_track_with_meta(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    path: String,
    file_name: String,
    duration_secs: f64,
    width: u32,
    height: u32,
    start_secs: f64,
    toast_title: &str,
    effect_id: Option<String>,
    anim_source_path: Option<String>,
    thumb_source_path: Option<String>,
    now: f64,
) -> bool {
    let was_empty = state.timeline_clips.is_empty();
    let eff_start = if was_empty { 0.0 } else { start_secs.max(0.0) };
    let ts = media_import::local_time_hms();
    if state
        .add_sticker_overlay_clip_with_meta(
            path,
            file_name,
            duration_secs,
            width,
            height,
            eff_start,
            ts,
            effect_id,
            anim_source_path,
            thumb_source_path,
        )
        .is_some()
    {
        if was_empty {
            let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
            state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
            ui_state.timeline_scroll_x = 0.0;
        }
        ui_state.previewing_sticker = None;
        ui_state.hover_preview_sticker = None;
        ui_state.reset_player_cache();
        ui_state.show_toast(format!("Added sticker \"{toast_title}\" to track"), now);
        true
    } else {
        false
    }
}

fn paint_vector_heart(painter: &egui::Painter, center: Pos2, radius: f32, col: Color32) {
    painter.circle_filled(
        Pos2::new(center.x - radius * 0.35, center.y - radius * 0.18),
        radius * 0.48,
        col,
    );
    painter.circle_filled(
        Pos2::new(center.x + radius * 0.35, center.y - radius * 0.18),
        radius * 0.48,
        col,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - radius * 0.78, center.y - radius * 0.02),
            Pos2::new(center.x + radius * 0.78, center.y - radius * 0.02),
            Pos2::new(center.x, center.y + radius * 0.85),
        ],
        col,
        Stroke::NONE,
    ));
}

fn paint_four_point_sparkle(painter: &egui::Painter, center: Pos2, arm: f32, col: Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - arm),
            Pos2::new(center.x + arm * 0.28, center.y - arm * 0.28),
            Pos2::new(center.x + arm, center.y),
            Pos2::new(center.x + arm * 0.28, center.y + arm * 0.28),
            Pos2::new(center.x, center.y + arm),
            Pos2::new(center.x - arm * 0.28, center.y + arm * 0.28),
            Pos2::new(center.x - arm, center.y),
            Pos2::new(center.x - arm * 0.28, center.y - arm * 0.28),
        ],
        col,
        Stroke::NONE,
    ));
}

/// Paints crisp vector artwork inside a panel sticker preview card (`72×72` / `92×92`).
pub(super) fn paint_sticker_card_artwork(
    painter: &egui::Painter,
    rect: Rect,
    motif: StickerVisualMotif,
    accent_rgb: [u8; 3],
) {
    let col = Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.34;

    match motif {
        StickerVisualMotif::ShapeOutline(shape) => {
            // Exact CapCut 10.2 `*_fundamental_shape.svg`: `#303030` interior fill + `2.0px` `#E0E0E0` stroke.
            let shape_fill = Color32::from_rgb(0x30, 0x30, 0x30);
            let shape_st = Stroke::new(2.0, Color32::from_rgb(0xE0, 0xE0, 0xE0));
            let shape_ink = Color32::from_rgb(0xE0, 0xE0, 0xE0);
            match shape {
                StickerShapeKind::Square => {
                    let sq = Rect::from_center_size(c, Vec2::splat(r * 1.56));
                    painter.rect_filled(sq, CornerRadius::ZERO, shape_fill);
                    painter.rect_stroke(sq, CornerRadius::ZERO, shape_st, egui::StrokeKind::Middle);
                }
                StickerShapeKind::Circle => {
                    painter.circle_filled(c, r * 0.86, shape_fill);
                    painter.circle_stroke(c, r * 0.86, shape_st);
                }
                StickerShapeKind::Triangle => {
                    let pts = vec![
                        Pos2::new(c.x, c.y - r * 0.86),
                        Pos2::new(c.x + r * 0.92, c.y + r * 0.76),
                        Pos2::new(c.x - r * 0.92, c.y + r * 0.76),
                    ];
                    painter.add(egui::Shape::convex_polygon(pts, shape_fill, shape_st));
                }
                StickerShapeKind::Parallelogram => {
                    let pts = vec![
                        Pos2::new(c.x - r * 0.56, c.y - r * 0.68),
                        Pos2::new(c.x + r * 0.92, c.y - r * 0.68),
                        Pos2::new(c.x + r * 0.56, c.y + r * 0.68),
                        Pos2::new(c.x - r * 0.92, c.y + r * 0.68),
                    ];
                    painter.add(egui::Shape::convex_polygon(pts, shape_fill, shape_st));
                }
                StickerShapeKind::Trapezoid => {
                    let pts = vec![
                        Pos2::new(c.x - r * 0.52, c.y - r * 0.66),
                        Pos2::new(c.x + r * 0.52, c.y - r * 0.66),
                        Pos2::new(c.x + r * 0.88, c.y + r * 0.66),
                        Pos2::new(c.x - r * 0.88, c.y + r * 0.66),
                    ];
                    painter.add(egui::Shape::convex_polygon(pts, shape_fill, shape_st));
                }
                StickerShapeKind::Line => {
                    painter.line_segment([Pos2::new(c.x - r * 0.86, c.y), Pos2::new(c.x + r * 0.86, c.y)], shape_st);
                }
                StickerShapeKind::Arrow => {
                    // Exact CapCut 10.2 `arrow_fundamental_shape.svg`: horizontal shaft + solid filled arrowhead.
                    let x0 = c.x - r * 0.86;
                    let tip_x = c.x + r * 0.86;
                    let head_base_x = tip_x - r * 0.42;
                    painter.line_segment([Pos2::new(x0, c.y), Pos2::new(head_base_x + 1.0, c.y)], shape_st);
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(tip_x, c.y),
                            Pos2::new(head_base_x, c.y - r * 0.28),
                            Pos2::new(head_base_x, c.y + r * 0.28),
                        ],
                        shape_ink,
                        Stroke::NONE,
                    ));
                }
                StickerShapeKind::AnchorBox => {
                    // Exact CapCut 10.2 `multi_point_fundamental_shape.svg`: folded 4-vertex polygon
                    // + 4 `#E0E0E0` vertex dots + bottom-right fountain pen nib (`#636363` fill, `#E0E0E0` outline).
                    let tl = Pos2::new(c.x - r * 0.78, c.y - r * 0.78);
                    let tr = Pos2::new(c.x + r * 0.78, c.y - r * 0.78);
                    let mr = Pos2::new(c.x + r * 0.78, c.y - r * 0.14);
                    let bl = Pos2::new(c.x - r * 0.78, c.y + r * 0.76);
                    painter.add(egui::Shape::convex_polygon(vec![tl, tr, mr, bl], shape_fill, shape_st));
                    for pt in [tl, tr, mr, bl] {
                        painter.circle_filled(pt, 2.5, shape_ink);
                    }
                    // Fountain pen nib (`M44.1 44.1 L54.3 46.9 ...` in 86×86 viewBox).
                    let tip = Pos2::new(c.x + r * 0.04, c.y + r * 0.04);
                    let nib_r = Pos2::new(c.x + r * 0.72, c.y + r * 0.34);
                    let nib_end = Pos2::new(c.x + r * 0.68, c.y + r * 0.68);
                    let nib_l = Pos2::new(c.x + r * 0.34, c.y + r * 0.72);
                    let nib_bg = Color32::from_rgb(0x63, 0x63, 0x63);
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip, nib_r, nib_end, nib_l],
                        nib_bg,
                        Stroke::new(1.4, shape_ink),
                    ));
                    // Pen split line + center eyelet hole + handle cuff.
                    let eye = Pos2::new(c.x + r * 0.39, c.y + r * 0.39);
                    painter.line_segment([tip, eye], Stroke::new(1.2, shape_ink));
                    painter.circle_filled(eye, 2.1, shape_ink);
                    painter.line_segment(
                        [
                            Pos2::new(c.x + r * 0.56, c.y + r * 0.80),
                            Pos2::new(c.x + r * 0.80, c.y + r * 0.56),
                        ],
                        Stroke::new(2.2, shape_ink),
                    );
                }
            }
        }
        StickerVisualMotif::EqualizerBars => {
            let heights = [0.35_f32, 0.72, 0.5, 0.88, 0.62, 0.4];
            let bw = 4.0_f32;
            let gap = 2.0_f32;
            let sx = c.x - (heights.len() as f32 * (bw + gap) - gap) * 0.5;
            for (i, &h) in heights.iter().enumerate() {
                let bx = sx + (i as f32) * (bw + gap);
                let bh = r * 1.5 * h;
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(bx, c.y + r * 0.75 - bh), Vec2::new(bw, bh)),
                    CornerRadius::same(1),
                    col,
                );
            }
        }
        StickerVisualMotif::SmpteColorBars => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 2.40, r * 1.72));
            let stripes = [
                Color32::from_rgb(232, 232, 236),
                Color32::from_rgb(242, 214, 48),
                Color32::from_rgb(46, 224, 232),
                Color32::from_rgb(68, 222, 74),
                Color32::from_rgb(232, 64, 222),
                Color32::from_rgb(234, 54, 56),
                Color32::from_rgb(56, 78, 238),
            ];
            let sw = box_r.width() / stripes.len() as f32;
            let top_h = box_r.height() * 0.70;
            for (idx, sc) in stripes.into_iter().enumerate() {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(box_r.min.x + idx as f32 * sw, box_r.min.y),
                        Vec2::new(sw + 0.5, top_h),
                    ),
                    CornerRadius::ZERO,
                    sc,
                );
            }
            let mid_y = box_r.min.y + top_h;
            let mid_h = box_r.height() * 0.10;
            let rev = [
                Color32::from_rgb(56, 78, 238),
                Color32::from_rgb(20, 20, 24),
                Color32::from_rgb(232, 64, 222),
                Color32::from_rgb(20, 20, 24),
                Color32::from_rgb(46, 224, 232),
                Color32::from_rgb(20, 20, 24),
                Color32::from_rgb(232, 232, 236),
            ];
            for (idx, rc) in rev.into_iter().enumerate() {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(box_r.min.x + idx as f32 * sw, mid_y),
                        Vec2::new(sw + 0.5, mid_h),
                    ),
                    CornerRadius::ZERO,
                    rc,
                );
            }
            let bot_y = mid_y + mid_h;
            let bot_h = box_r.max.y - bot_y;
            let widths_frac = [0.18_f32, 0.24, 0.20, 0.38];
            let bot_cols = [
                Color32::from_rgb(24, 34, 118),
                Color32::WHITE,
                Color32::from_rgb(96, 32, 134),
                Color32::from_rgb(26, 26, 32),
            ];
            let mut bx = box_r.min.x;
            for (wf, bc) in widths_frac.into_iter().zip(bot_cols) {
                let bw = box_r.width() * wf;
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(bx, bot_y), Vec2::new(bw + 0.5, bot_h)),
                    CornerRadius::ZERO,
                    bc,
                );
                bx += bw;
            }
        }
        StickerVisualMotif::CatHeartHands => {
            let head = Pos2::new(c.x, c.y - r * 0.10);
            // Crisp white die-cut sticker outline halo
            painter.circle_filled(head, r * 0.72, Color32::WHITE);
            for sign in [-1.0_f32, 1.0_f32] {
                painter.circle_filled(Pos2::new(head.x + sign * r * 0.44, head.y - r * 0.66), r * 0.25, Color32::WHITE);
                painter.circle_filled(Pos2::new(c.x + sign * r * 0.36, c.y + r * 0.48), r * 0.35, Color32::WHITE);
            }
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.64), r * 0.28, Color32::WHITE);

            let fur = Color32::from_rgb(236, 232, 226);
            let tabby = Color32::from_rgb(138, 124, 112);
            let bow_col = Color32::from_rgb(228, 36, 48);
            for sign in [-1.0_f32, 1.0_f32] {
                let ear = vec![
                    Pos2::new(head.x + sign * r * 0.54, head.y - r * 0.16),
                    Pos2::new(head.x + sign * r * 0.48, head.y - r * 0.84),
                    Pos2::new(head.x + sign * r * 0.12, head.y - r * 0.50),
                ];
                painter.add(egui::Shape::convex_polygon(ear, tabby, Stroke::NONE));
                let inner_ear = vec![
                    Pos2::new(head.x + sign * r * 0.46, head.y - r * 0.26),
                    Pos2::new(head.x + sign * r * 0.43, head.y - r * 0.68),
                    Pos2::new(head.x + sign * r * 0.22, head.y - r * 0.46),
                ];
                painter.add(egui::Shape::convex_polygon(inner_ear, Color32::from_rgb(242, 168, 178), Stroke::NONE));
            }
            painter.circle_filled(head, r * 0.62, fur);
            for dx in [-0.14_f32, 0.0, 0.14] {
                painter.line_segment(
                    [Pos2::new(head.x + dx * r, head.y - r * 0.54), Pos2::new(head.x + dx * r * 0.7, head.y - r * 0.34)],
                    Stroke::new(1.5, tabby),
                );
            }
            for sign in [-1.0_f32, 1.0_f32] {
                // Butterfly red ribbon bow (left & right wing triangles + knot)
                let bc = Pos2::new(head.x + sign * r * 0.44, head.y - r * 0.68);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        bc,
                        Pos2::new(bc.x - r * 0.22, bc.y - r * 0.12),
                        Pos2::new(bc.x - r * 0.20, bc.y + r * 0.12),
                    ],
                    bow_col,
                    Stroke::NONE,
                ));
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        bc,
                        Pos2::new(bc.x + r * 0.22, bc.y - r * 0.12),
                        Pos2::new(bc.x + r * 0.20, bc.y + r * 0.12),
                    ],
                    bow_col,
                    Stroke::NONE,
                ));
                painter.circle_filled(bc, r * 0.08, Color32::from_rgb(252, 82, 94));
                painter.circle_filled(
                    Pos2::new(head.x + sign * r * 0.23, head.y - r * 0.12),
                    2.6,
                    Color32::from_rgb(32, 30, 36),
                );
                painter.circle_filled(
                    Pos2::new(head.x + sign * r * 0.21, head.y - r * 0.14),
                    0.9,
                    Color32::WHITE,
                );
            }
            // Tiny pink nose + pink tongue blep
            painter.circle_filled(Pos2::new(head.x, head.y + r * 0.02), 2.1, Color32::from_rgb(242, 128, 152));
            painter.circle_filled(Pos2::new(head.x + r * 0.06, head.y + r * 0.14), 2.3, Color32::from_rgb(238, 108, 138));

            // Cupped human heart hands below face
            let hand_col = Color32::from_rgb(248, 210, 174);
            let hand_st = Stroke::new(1.1, Color32::from_rgb(176, 124, 92));
            painter.circle_filled(Pos2::new(c.x - r * 0.34, c.y + r * 0.48), r * 0.28, hand_col);
            painter.circle_filled(Pos2::new(c.x + r * 0.34, c.y + r * 0.48), r * 0.28, hand_col);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - r * 0.50, c.y + r * 0.50),
                    Pos2::new(c.x + r * 0.50, c.y + r * 0.50),
                    Pos2::new(c.x, c.y + r * 0.86),
                ],
                hand_col,
                hand_st,
            ));
            painter.circle_stroke(Pos2::new(c.x - r * 0.34, c.y + r * 0.48), r * 0.28, hand_st);
            painter.circle_stroke(Pos2::new(c.x + r * 0.34, c.y + r * 0.48), r * 0.28, hand_st);
        }
        StickerVisualMotif::RedCalloutLoop => {
            let red = Stroke::new(2.3, Color32::from_rgb(242, 22, 30));
            let loop_c = Pos2::new(c.x + r * 0.04, c.y + r * 0.22);
            let pts: Vec<Pos2> = (0..=26)
                .map(|i| {
                    let a = -0.35 + (i as f32 / 26.0) * (std::f32::consts::TAU + 0.50);
                    Pos2::new(loop_c.x + r * 1.06 * a.cos(), loop_c.y + r * 0.62 * a.sin())
                })
                .collect();
            for seg in pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], red);
            }
            let tail = Pos2::new(c.x - r * 0.80, c.y - r * 0.90);
            let tip = Pos2::new(c.x - r * 0.36, c.y - r * 0.44);
            painter.line_segment([tail, tip], red);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.26, tip.y - r * 0.04)], red);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.03, tip.y - r * 0.26)], red);
        }
        StickerVisualMotif::ScribbleHeart => {
            paint_vector_heart(painter, c, r * 0.96, Color32::WHITE);
            let red = Stroke::new(2.0, col);
            let lobe_l = Pos2::new(c.x - r * 0.32, c.y - r * 0.18);
            let lobe_r = Pos2::new(c.x + r * 0.32, c.y - r * 0.18);
            painter.circle_stroke(lobe_l, r * 0.34, red);
            painter.circle_stroke(lobe_r, r * 0.34, red);
            let bot = Pos2::new(c.x, c.y + r * 0.78);
            painter.line_segment([Pos2::new(c.x - r * 0.64, c.y - r * 0.04), bot], red);
            painter.line_segment([Pos2::new(c.x + r * 0.64, c.y - r * 0.04), bot], red);
            painter.line_segment([Pos2::new(c.x - r * 0.44, c.y - r * 0.02), Pos2::new(c.x + r * 0.44, c.y - r * 0.10)], red);
            painter.line_segment([Pos2::new(c.x - r * 0.40, c.y + r * 0.16), Pos2::new(c.x + r * 0.40, c.y + r * 0.08)], red);
            painter.line_segment([Pos2::new(c.x - r * 0.24, c.y + r * 0.36), Pos2::new(c.x + r * 0.26, c.y + r * 0.28)], red);
        }
        StickerVisualMotif::CherryBlossom => {
            let outer_col = Color32::from_rgb(255, 224, 236);
            let mid_col = Color32::from_rgb(250, 152, 190);
            let deep_col = Color32::from_rgb(224, 72, 126);
            for i in 0..5 {
                let ang = (i as f32) * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
                let left_a = ang - 0.18;
                let right_a = ang + 0.18;
                painter.circle_filled(Pos2::new(c.x + left_a.cos() * r * 0.58, c.y + left_a.sin() * r * 0.58), r * 0.33, outer_col);
                painter.circle_filled(Pos2::new(c.x + right_a.cos() * r * 0.58, c.y + right_a.sin() * r * 0.58), r * 0.33, outer_col);
                painter.circle_filled(Pos2::new(c.x + ang.cos() * r * 0.42, c.y + ang.sin() * r * 0.42), r * 0.31, mid_col);
                painter.circle_filled(Pos2::new(c.x + ang.cos() * r * 0.24, c.y + ang.sin() * r * 0.24), r * 0.18, deep_col);
            }
            for i in 0..8 {
                let sa = (i as f32) * std::f32::consts::TAU / 8.0;
                let tip = Pos2::new(c.x + sa.cos() * r * 0.28, c.y + sa.sin() * r * 0.28);
                painter.line_segment([c, tip], Stroke::new(1.0, Color32::from_rgb(212, 58, 108)));
                painter.circle_filled(tip, 1.5, Color32::from_rgb(252, 230, 118));
            }
            painter.circle_filled(c, r * 0.14, deep_col);
        }
        StickerVisualMotif::EmojiChef => {
            let face_c = Pos2::new(c.x - r * 0.04, c.y + r * 0.18);
            // Crisp white die-cut sticker outline halo
            painter.circle_filled(face_c, r * 0.72, Color32::WHITE);
            for dx in [-r * 0.34, 0.0, r * 0.34] {
                painter.circle_filled(Pos2::new(c.x - r * 0.06 + dx, c.y - r * 0.54), r * 0.34, Color32::WHITE);
            }
            painter.circle_filled(Pos2::new(face_c.x + r * 0.54, face_c.y + r * 0.28), r * 0.30, Color32::WHITE);

            // Golden gradient emoji head
            painter.circle_filled(face_c, r * 0.64, col);
            painter.circle_filled(Pos2::new(face_c.x - r * 0.16, face_c.y - r * 0.16), r * 0.34, Color32::from_rgb(255, 228, 108));
            painter.circle_stroke(face_c, r * 0.64, Stroke::new(1.2, Color32::from_rgb(198, 148, 22)));

            // Pleated white chef toque hat + brim shadow
            let hat_shade = Stroke::new(1.1, Color32::from_rgb(206, 210, 218));
            for dx in [-r * 0.30, 0.0, r * 0.30] {
                let l_c = Pos2::new(c.x - r * 0.06 + dx, c.y - r * 0.52);
                painter.circle_filled(l_c, r * 0.27, Color32::WHITE);
                painter.circle_stroke(l_c, r * 0.27, hat_shade);
            }
            let band = Rect::from_center_size(Pos2::new(c.x - r * 0.06, c.y - r * 0.31), Vec2::new(r * 1.02, r * 0.28));
            painter.rect_filled(band, CornerRadius::same(3), Color32::WHITE);
            painter.line_segment(
                [Pos2::new(band.min.x + 2.0, band.max.y - 1.0), Pos2::new(band.max.x - 2.0, band.max.y - 1.0)],
                hat_shade,
            );

            // Serene curved closed eyes, raised brows, kiss mouth & 👌 chef pinch hand
            let dark = Color32::from_rgb(42, 30, 16);
            painter.line_segment([Pos2::new(face_c.x - r * 0.32, face_c.y - r * 0.16), Pos2::new(face_c.x - r * 0.10, face_c.y - r * 0.22)], Stroke::new(1.2, dark));
            painter.line_segment([Pos2::new(face_c.x + r * 0.08, face_c.y - r * 0.22), Pos2::new(face_c.x + r * 0.30, face_c.y - r * 0.16)], Stroke::new(1.2, dark));
            painter.line_segment([Pos2::new(face_c.x - r * 0.32, face_c.y - r * 0.04), Pos2::new(face_c.x - r * 0.10, face_c.y + r * 0.02)], Stroke::new(1.5, dark));
            painter.line_segment([Pos2::new(face_c.x + r * 0.10, face_c.y + r * 0.02), Pos2::new(face_c.x + r * 0.32, face_c.y - r * 0.04)], Stroke::new(1.5, dark));
            painter.circle_filled(Pos2::new(face_c.x + r * 0.12, face_c.y + r * 0.24), 2.5, Color32::from_rgb(176, 86, 36));

            let hand_c = Pos2::new(face_c.x + r * 0.50, face_c.y + r * 0.26);
            painter.circle_filled(hand_c, r * 0.22, col);
            painter.circle_stroke(hand_c, r * 0.22, Stroke::new(1.1, Color32::from_rgb(198, 148, 22)));
            painter.circle_stroke(Pos2::new(hand_c.x - r * 0.04, hand_c.y + r * 0.04), r * 0.08, Stroke::new(1.2, dark));
        }
        StickerVisualMotif::PanahArrow => {
            let thick = Stroke::new(3.0, col);
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], thick);
            painter.line_segment([Pos2::new(c.x + r * 0.2, c.y - r * 0.62), Pos2::new(c.x + r, c.y)], thick);
            painter.line_segment([Pos2::new(c.x + r * 0.2, c.y + r * 0.62), Pos2::new(c.x + r, c.y)], thick);
        }
        StickerVisualMotif::ShopNowTag => {
            let pill = Rect::from_center_size(c, Vec2::new(r * 2.1, r * 0.88));
            painter.rect_filled(pill, CornerRadius::same(6), col);
            painter.text(
                pill.center(),
                Align2::CENTER_CENTER,
                "Shop Now",
                FontId::new(8.5, FontFamily::Proportional),
                Color32::WHITE,
            );
        }
        StickerVisualMotif::NeonSubscribe => {
            let pill = Rect::from_center_size(c, Vec2::new(r * 2.28, r * 0.82));
            painter.rect_filled(pill, CornerRadius::same(4), Color32::from_rgb(252, 22, 24));
            let bx = pill.min.x + 11.0;
            painter.circle_filled(Pos2::new(bx, pill.center().y - 1.0), 3.3, Color32::WHITE);
            painter.line_segment(
                [Pos2::new(bx - 4.0, pill.center().y + 2.4), Pos2::new(bx + 4.0, pill.center().y + 2.4)],
                Stroke::new(1.4, Color32::WHITE),
            );
            painter.circle_filled(Pos2::new(bx, pill.center().y + 3.8), 1.1, Color32::WHITE);
            painter.text(
                Pos2::new(pill.center().x + 6.0, pill.center().y),
                Align2::CENTER_CENTER,
                "SUBSCRIBE",
                FontId::new(7.4, FontFamily::Proportional),
                Color32::WHITE,
            );
        }
        StickerVisualMotif::HeartSparkle => {
            paint_vector_heart(painter, c, r * 0.9, col);
        }
        StickerVisualMotif::GiftRibbon => {
            let box_r = Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.12), Vec2::new(r * 1.45, r * 1.2));
            painter.rect_filled(box_r, CornerRadius::same(3), col);
            let gold = Color32::from_rgb(246, 206, 76);
            painter.rect_filled(
                Rect::from_center_size(box_r.center(), Vec2::new(r * 0.24, box_r.height())),
                CornerRadius::ZERO,
                gold,
            );
            painter.rect_filled(
                Rect::from_center_size(box_r.center(), Vec2::new(box_r.width(), r * 0.24)),
                CornerRadius::ZERO,
                gold,
            );
            painter.circle_stroke(Pos2::new(c.x - r * 0.26, box_r.min.y - r * 0.14), r * 0.22, Stroke::new(1.6, gold));
            painter.circle_stroke(Pos2::new(c.x + r * 0.26, box_r.min.y - r * 0.14), r * 0.22, Stroke::new(1.6, gold));
        }
        StickerVisualMotif::SantaHat => {
            let cone = vec![
                Pos2::new(c.x - r * 0.65, c.y + r * 0.42),
                Pos2::new(c.x + r * 0.65, c.y + r * 0.42),
                Pos2::new(c.x - r * 0.05, c.y - r * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(cone, col, Stroke::NONE));
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.48), Vec2::new(r * 1.45, r * 0.34)),
                CornerRadius::same(5),
                Color32::WHITE,
            );
            painter.circle_filled(Pos2::new(c.x + r * 0.24, c.y - r * 0.68), r * 0.18, Color32::WHITE);
        }
        StickerVisualMotif::CandleGlow => {
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.42), r * 0.38, Color32::from_rgba_unmultiplied(248, 198, 72, 65));
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.25), Vec2::new(r * 0.56, r * 0.96)),
                CornerRadius::same(3),
                Color32::from_rgb(246, 238, 224),
            );
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.40), r * 0.18, col);
        }
        StickerVisualMotif::Snowflake => {
            for i in 0..3 {
                let a = (i as f32) * std::f32::consts::PI / 3.0;
                let dx = a.cos() * r * 0.85;
                let dy = a.sin() * r * 0.85;
                painter.line_segment([Pos2::new(c.x - dx, c.y - dy), Pos2::new(c.x + dx, c.y + dy)], Stroke::new(1.8, col));
            }
            painter.circle_filled(c, r * 0.16, col);
        }
        StickerVisualMotif::WeatherSun => {
            painter.circle_filled(c, r * 0.50, col);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [
                        Pos2::new(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62),
                        Pos2::new(c.x + a.cos() * r * 0.88, c.y + a.sin() * r * 0.88),
                    ],
                    Stroke::new(1.6, col),
                );
            }
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - r * 0.18, c.y - r * 0.04), Vec2::new(r * 0.28, r * 0.16)),
                CornerRadius::same(2),
                Color32::from_rgb(24, 24, 30),
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + r * 0.18, c.y - r * 0.04), Vec2::new(r * 0.28, r * 0.16)),
                CornerRadius::same(2),
                Color32::from_rgb(24, 24, 30),
            );
        }
        StickerVisualMotif::WeatherCloud => {
            painter.circle_filled(Pos2::new(c.x - r * 0.36, c.y + r * 0.12), r * 0.36, col);
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.12), r * 0.44, col);
            painter.circle_filled(Pos2::new(c.x + r * 0.38, c.y + r * 0.12), r * 0.34, col);
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.26), Vec2::new(r * 0.96, r * 0.42)),
                CornerRadius::same(4),
                col,
            );
        }
        StickerVisualMotif::AnimalPuppy | StickerVisualMotif::AnimalCat => {
            painter.circle_filled(Pos2::new(c.x - r * 0.56, c.y - r * 0.24), r * 0.32, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x + r * 0.56, c.y - r * 0.24), r * 0.32, Color32::WHITE);
            painter.circle_filled(c, r * 0.69, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x - r * 0.56, c.y - r * 0.24), r * 0.25, col);
            painter.circle_filled(Pos2::new(c.x + r * 0.56, c.y - r * 0.24), r * 0.25, col);
            painter.circle_filled(c, r * 0.61, col);
            let dark = Color32::from_rgb(28, 28, 34);
            painter.circle_filled(Pos2::new(c.x - r * 0.22, c.y - r * 0.08), 2.4, dark);
            painter.circle_filled(Pos2::new(c.x + r * 0.22, c.y - r * 0.08), 2.4, dark);
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.08), 2.6, Color32::from_rgb(242, 114, 146));
        }
        StickerVisualMotif::PandaWave => {
            let dark = Color32::from_rgb(30, 32, 38);
            painter.circle_filled(Pos2::new(c.x - r * 0.52, c.y - r * 0.48), r * 0.22, dark);
            painter.circle_filled(Pos2::new(c.x + r * 0.52, c.y - r * 0.48), r * 0.22, dark);
            painter.circle_filled(c, r * 0.60, col);
            painter.circle_filled(Pos2::new(c.x - r * 0.24, c.y - r * 0.08), r * 0.16, dark);
            painter.circle_filled(Pos2::new(c.x + r * 0.24, c.y - r * 0.08), r * 0.16, dark);
            painter.circle_filled(Pos2::new(c.x - r * 0.22, c.y - r * 0.08), 1.6, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x + r * 0.22, c.y - r * 0.08), 1.6, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x + r * 0.68, c.y + r * 0.18), r * 0.18, dark);
        }
        StickerVisualMotif::PixelCandy => {
            let px = (r * 0.26).round().max(4.0);
            for step in 0..5 {
                let x = c.x - r * 0.55 + (step as f32) * px * 0.85;
                let y = c.y + r * 0.45 - (step as f32) * px * 0.85;
                let block_col = if step % 2 == 0 { col } else { Color32::WHITE };
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::splat(px)), CornerRadius::ZERO, block_col);
            }
        }
        StickerVisualMotif::MusicNote => {
            let beam = Stroke::new(2.5, col);
            let h1 = Pos2::new(c.x - r * 0.34, c.y + r * 0.46);
            let h2 = Pos2::new(c.x + r * 0.34, c.y + r * 0.34);
            painter.circle_filled(h1, r * 0.22, col);
            painter.circle_filled(h2, r * 0.22, col);
            let t1 = Pos2::new(h1.x + r * 0.16, c.y - r * 0.54);
            let t2 = Pos2::new(h2.x + r * 0.16, c.y - r * 0.64);
            painter.line_segment([Pos2::new(h1.x + r * 0.16, h1.y), t1], beam);
            painter.line_segment([Pos2::new(h2.x + r * 0.16, h2.y), t2], beam);
            painter.line_segment([t1, t2], Stroke::new(3.2, col));
        }
        StickerVisualMotif::SpeechBubble => {
            let bub = Rect::from_center_size(Pos2::new(c.x, c.y - r * 0.08), Vec2::new(r * 1.65, r * 1.15));
            painter.rect_filled(bub, CornerRadius::same(7), col);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(bub.min.x + r * 0.32, bub.max.y - 1.0),
                    Pos2::new(bub.min.x + r * 0.68, bub.max.y - 1.0),
                    Pos2::new(bub.min.x + r * 0.20, bub.max.y + r * 0.36),
                ],
                col,
                Stroke::NONE,
            ));
            for i in -1..=1 {
                painter.circle_filled(
                    Pos2::new(bub.center().x + i as f32 * r * 0.34, bub.center().y),
                    2.2,
                    Color32::from_rgb(28, 30, 38),
                );
            }
        }
        StickerVisualMotif::FilmFrame => {
            let fr = Rect::from_center_size(c, Vec2::new(r * 1.65, r * 1.3));
            painter.rect_stroke(fr, CornerRadius::same(3), Stroke::new(1.8, col), egui::StrokeKind::Inside);
            painter.circle_stroke(fr.center(), r * 0.38, Stroke::new(1.3, col));
            for i in 0..3 {
                let x = fr.min.x + 5.0 + i as f32 * ((fr.width() - 14.0) / 2.0);
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, fr.min.y + 3.0), Vec2::new(4.0, 3.0)), CornerRadius::ZERO, col);
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, fr.max.y - 6.0), Vec2::new(4.0, 3.0)), CornerRadius::ZERO, col);
            }
        }
        StickerVisualMotif::SparkleFrame => {
            let fr = Rect::from_center_size(c, Vec2::new(r * 1.48, r * 1.68));
            painter.rect_filled(fr, CornerRadius::same(3), Color32::WHITE);
            let inner = Rect::from_min_max(
                Pos2::new(fr.min.x + 4.0, fr.min.y + 4.0),
                Pos2::new(fr.max.x - 4.0, fr.max.y - 10.0),
            );
            painter.rect_filled(inner, CornerRadius::same(2), Color32::from_rgb(36, 118, 136));
            paint_four_point_sparkle(painter, Pos2::new(fr.max.x - 4.0, fr.min.y + 4.0), r * 0.30, col);
        }
        StickerVisualMotif::CupcakeCherry => {
            let cup = Rect::from_center_size(Pos2::new(c.x, c.y + r * 0.32), Vec2::new(r * 0.96, r * 0.64));
            painter.rect_filled(cup, CornerRadius::same(3), Color32::from_rgb(218, 152, 86));
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.08), r * 0.50, col);
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.60), r * 0.16, Color32::from_rgb(238, 48, 72));
        }
    }
}
